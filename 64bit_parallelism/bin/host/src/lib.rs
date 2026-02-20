mod aggregator;
mod cli;
mod collect_vm_creation;
mod collect_vm_syscalls;
mod config;
mod macros;
mod report;
mod rpc_client;
mod tx_converter;
mod type_id;
mod vefier_context;
pub mod workers;

use ckb_script::{ScriptGroup, ScriptGroupType, ScriptVersion};
use ckb_types::bytes::Bytes;
use ckb_types::packed::Byte32;
use ckb_vm_syscall_tracer::generated::traces::Syscalls;
use ckb_vm_syscall_tracer::{BinaryLocator, CollectorKey, CollectorResult};
use sp1_sdk::{Elf, SP1ProofWithPublicValues, include_elf};

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::collect_vm_syscalls::collect_vm_syscalls_for_group;
use crate::report::{PersistExecutionReport, TransactionReport};
use crate::rpc_client::{DEFAULT_RPC_TIMEOUT_SECONDS, RpcClient};
use crate::tx_converter::tx_to_mock_tx;
use crate::type_id::is_type_id_group;
use crate::vefier_context::VerifierGroupContext;
use crate::workers::{GpuWorkerPool, WorkerResult};
use ncp_types::ScriptGroupTrace;
use ncp_types::error::{HostError, Result};

pub use crate::cli::HostArgs;
pub use crate::config::HostConfig;

/// Compiled guest programs in RISC-V ELF format
const GUEST_WORKER_ELF: Elf = include_elf!("ckb-guest-worker");
const GUEST_AGGREGATOR_ELF: Elf = include_elf!("ckb-guest-aggregator");

// const TYPE_ID_ELF: &[u8] = include_bytes!("../type-id");
#[allow(dead_code)]
pub struct HostExecutor {
    rpc_client: RpcClient,
    network: String,
    report_path: Option<PathBuf>,
    script_report_persister: Option<PersistExecutionReport>,
    gpus: usize,
    proof: bool,
    mock: bool,
}

impl HostExecutor {
    pub async fn new(config: HostConfig) -> Self {
        let script_report_persister =
            config.report_path.as_ref().map(|path| PersistExecutionReport::new(path.clone()));

        Self {
            rpc_client: RpcClient::new(config.rpc_url.as_str(), DEFAULT_RPC_TIMEOUT_SECONDS)
                .unwrap(),
            network: config.network,
            report_path: config.report_path,
            script_report_persister,
            gpus: config.gpus,
            proof: config.proof,
            mock: config.mock,
        }
    }

    pub async fn run(&mut self, tx_hash: &str) -> Result<()> {
        let total_start = Instant::now();

        let tx_hash =
            if tx_hash.starts_with("0x") { tx_hash.to_string() } else { format!("0x{}", tx_hash) };

        let transaction = self
            .rpc_client
            .get_transaction(&tx_hash)
            .exec(&self.rpc_client)
            .map_err(|e| HostError::TransactionFetch(e.to_string()))?;

        // Cellbase transactions (first tx in a block) have no scripts to verify.
        // They don't have real input cells - just a null OutPoint placeholder, and point to 0x0...0 transactions
        // Output scripts are verified when those cells are spent, not when created.
        if transaction.is_cellbase() {
            println!("Transaction is a cellbase (miner reward) - no scripts to verify");
            println!(
                "Cellbase transactions are validated by block-level rules, not script execution."
            );
            return Ok(());
        }

        let mock_transaction = tx_to_mock_tx(&self.rpc_client, &transaction)
            .map_err(|e| HostError::MockTransactionConversion(e.to_string()))?;

        let (verifier_base, groups) = VerifierGroupContext::from_mock_transaction_with_groups(
            &mock_transaction,
            ScriptVersion::V2,
        )
        .map_err(|e| HostError::VerifierContextCreation(e.to_string()))?;

        // Collect traces and track timing
        let (script_traces, _) =
            self.accumulate_traces_internal(&verifier_base, &groups)?;

        // Generate proofs/execute in parallel
        let script_count = script_traces.len();
        let (results, proof_generation_time) =
            self.generate_proofs_in_parallel(script_traces).await?;

        // Aggregate all proofs into a single proof (only when generating proofs)
        let aggregation_time = if self.proof {
            // Extract proofs from results (we know they're all Proof variants when self.proof is true)
            let proofs: Vec<SP1ProofWithPublicValues> = results
                .into_iter()
                .filter_map(|r| match r {
                    WorkerResult::Proof(p) => Some(p),
                    WorkerResult::PublicValues(_) => None,
                })
                .collect();

            // prove_aggregator returns (proof, proving_duration) - we only report the proving time
            let (_aggregated_proof, agg_proving_time) = self.prove_aggregator(proofs, 0, self.mock).await?;
            agg_proving_time
        } else {
            // Execute-only mode: just report success, no aggregation needed
            println!("Execute-only mode: {} scripts executed successfully", results.len());
            Duration::ZERO
        };

        let total_time = total_start.elapsed();

        // Write execution report if report_path is configured
        if let Some(ref path) = self.report_path {
            let report = TransactionReport {
                network: self.network.clone(),
                tx_hash: tx_hash.clone(),
                script_count,
                proof_generation_time,
                aggregation_time,
                total_time,
                gpu_count: self.gpus,
            };

            let persister = PersistExecutionReport::new(path.clone());
            persister.write_record(&report).expect("Failed to write execution report");
            println!("Report written to {:?}", path);
        }

        Ok(())
    }

    async fn generate_proofs_in_parallel(
        &self,
        script_traces: Vec<ScriptGroupTrace>,
    ) -> Result<(Vec<WorkerResult>, Duration)> {
        // Initialize worker pool (includes prover setup - not counted in proving time)
        println!("Initializing {} GPU worker(s)...", self.gpus);
        let init_start = Instant::now();
        let pool = GpuWorkerPool::new(self.gpus, self.mock)
            .await
            .map_err(|e| HostError::ProcessSpawnError(e.to_string()))?;
        println!("Worker pool initialized in {:?}", init_start.elapsed());

        // Measure ONLY the actual proving/execution time
        let proof_start = Instant::now();
        let results = pool.prove_all(script_traces, self.proof).await;
        let proof_generation_time = proof_start.elapsed();

        // Shutdown workers (not counted in proving time)
        pool.shutdown().await;

        // Collect results
        let mut successful_results = Vec::new();
        let mut errors = Vec::new();
        for (i, result) in results.into_iter().enumerate() {
            match result {
                Ok(r) => successful_results.push(r),
                Err(e) => errors.push((i, e)),
            }
        }

        if !errors.is_empty() {
            return Err(HostError::ScriptProofGenerationFailed(format!(
                "{} scripts failed: {:?}",
                errors.len(),
                errors
            )));
        }

        let action = if self.proof { "proofs generated" } else { "scripts executed" };
        println!(
            "All {} {} successfully in {:?}!",
            successful_results.len(),
            action,
            proof_generation_time
        );

        Ok((successful_results, proof_generation_time))
    }

    /// Aggregate worker proofs into a single proof
    async fn prove_aggregator(
        &self,
        proofs: Vec<SP1ProofWithPublicValues>,
        gpu_id: u32,
        mock: bool,
    ) -> Result<(SP1ProofWithPublicValues, Duration)> {
        aggregator::aggregate(proofs, GUEST_WORKER_ELF, GUEST_AGGREGATOR_ELF, gpu_id, mock).await
    }

    fn accumulate_traces_internal(
        &self,
        verifier_base: &VerifierGroupContext,
        groups: &[(ScriptGroupType, Byte32, ScriptGroup, ScriptVersion)],
    ) -> Result<(Vec<ScriptGroupTrace>, u64)> {
        let mut script_traces: Vec<ScriptGroupTrace> = Vec::with_capacity(groups.len());
        let mut collector_results: Vec<CollectorResult<(BinaryLocator, Syscalls)>> =
            Vec::with_capacity(groups.len());

        for (script_group_type, script_hash, group, script_version) in groups {
            // Skip Type ID scripts and perform a simple constraint check
            // TODO: we will need to perform a simple constraint check here
            if is_type_id_group(group) {
                println!(
                    "Skipping Type ID script {:?} hash={:x} (built-in, no binary)",
                    script_group_type, script_hash
                );
                continue;
            }

            // Collect syscalls for all VMs (root + children)
            let syscalls_collector_result: CollectorResult<(BinaryLocator, Syscalls)> =
                collect_vm_syscalls_for_group(verifier_base, group);

            // VM count from syscall collector (includes root VM + all children)
            let vm_count = syscalls_collector_result.traces.len();

            println!(
                "Script {:?} hash={:x} - Total VM instances: {}",
                script_group_type, script_hash, vm_count
            );

            // Print spawn tree if child VMs exist (spawn was called)
            if vm_count > 1 {
                println!("  -> Child VMs detected (spawn was called)");
                for key in syscalls_collector_result.traces.keys() {
                    println!("    VM id={}, generation={}", key.vm_id, key.generation_id);
                }
                // Run VmCreateCollector to get the spawn tree structure
                // let (vm_creation_result, _) = count_vm_instances_for_group(verifier_base, group);
                // print_vm_tree(&vm_creation_result);
            }

            // O(1) ELF lookup using pre-built map
            let machine_program_elf = verifier_base
                .get_program_elf(&group.script)
                .map_err(|_| HostError::ProgramElfNotFound)?;

            let machine_collector_key = CollectorKey { vm_id: 0, generation_id: 0 };
            let machine_trace_data =
                match syscalls_collector_result.traces.get(&machine_collector_key) {
                    Some(data) => {
                        let vec: Vec<u8> = data.1.clone().into();
                        Bytes::from(vec)
                    }
                    None => Bytes::new(),
                };
            script_traces.push(ScriptGroupTrace {
                script_version: *script_version,
                script_group_type: *script_group_type,
                script_hash: script_hash.clone(),
                code_hash: group.script.code_hash(),
                machine_trace_data,
                machine_program_elf,
            });
            collector_results.push(syscalls_collector_result);
        }

        let mut total_ckb_cycles: u64 = 0;
        for (i, (st, result)) in script_traces.iter().zip(collector_results.iter()).enumerate() {
            let root_key = CollectorKey { vm_id: 0, generation_id: 0 };
            let root_trace = result.traces.get(&root_key);
            total_ckb_cycles += result.cycles;
            println!(
                "script {}: version={:?} type={:?} hash={:x} exit_code={} ckb_cycles={} root_trace_present={} total_vms={}",
                i,
                st.script_version,
                st.script_group_type,
                st.script_hash,
                result.exit_code,
                result.cycles,
                root_trace.is_some(),
                result.traces.len(),
            );
        }

        Ok((script_traces, total_ckb_cycles))
    }
}
