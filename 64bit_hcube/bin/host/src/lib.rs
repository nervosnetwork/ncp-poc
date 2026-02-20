mod cli;
mod cluster_prover;
mod collect_vm_creation;
mod collect_vm_syscalls;
mod config;
mod macros;
mod report;
mod rpc_client;
mod tx_converter;
mod type_id;
mod vefier_context;

use ckb_script::{ScriptGroup, ScriptGroupType, ScriptVersion};
use ckb_types::bytes::Bytes;
use ckb_types::packed::{Byte32, RawTransaction};
use ckb_types::prelude::*;
use ckb_vm_syscall_tracer::generated::traces::Syscalls;
use ckb_vm_syscall_tracer::{BinaryLocator, CollectorKey, CollectorResult};
use ncp_types::TransactionProofContext;
use ncp_types::error::{HostError, Result};
use ncp_types::guest_output::GuestOutput;
use sp1_sdk::{Elf, Prover, ProverClient, SP1Stdin, include_elf};

use std::path::PathBuf;
use std::time::Duration;

use crate::cluster_prover::ClusterProver;
use crate::collect_vm_syscalls::collect_vm_syscalls_for_group;
use crate::report::{PersistExecutionReport, PersistProof};
use crate::rpc_client::{DEFAULT_RPC_TIMEOUT_SECONDS, RpcClient};
use crate::tx_converter::tx_to_mock_tx;
use crate::type_id::is_type_id_group;
use crate::vefier_context::VerifierGroupContext;
use ncp_types::ScriptGroupTraces;

pub use crate::cli::HostArgs;
pub use crate::config::{HostConfig, ProofMode};

/// The ELF binary for the guest program (built by build.rs)
const GUEST_ELF: Elf = include_elf!("ckb-guest");

/// Default timeout for cluster proving (6 hours).
const DEFAULT_CLUSTER_TIMEOUT_HOURS: u64 = 6;

// const TYPE_ID_ELF: &[u8] = include_bytes!("../type-id");
pub struct HostExecutor {
    rpc_client: RpcClient,
    network: String,
    report_path: Option<PathBuf>,
    /// Proof generation mode: execute only, CUDA, or cluster.
    proof_mode: ProofMode,
}

impl HostExecutor {
    pub fn new(config: HostConfig) -> Result<Self> {
        let rpc_client = RpcClient::new(config.rpc_url.as_str(), DEFAULT_RPC_TIMEOUT_SECONDS)
            .map_err(|e| HostError::RpcClientCreation(e.to_string()))?;

        Ok(Self {
            rpc_client,
            network: config.network,
            report_path: config.report_path,
            proof_mode: config.proof_mode,
        })
    }

    pub async fn run(&self, tx_hash: &str) -> Result<()> {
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
        let raw_transaction = transaction.raw();

        // Inject Type ID ELF if the transaction uses Type ID scripts.
        // Type ID is a built-in CKB script with no on-chain binary, so we provide one.
        // We will also need to override the code_hash of the Type ID script
        // because we will never be able to match the magic constant TYPE_ID_CODE_HASH
        // inject_type_id_if_needed(&mut mock_transaction);

        let (verifier_base, groups) = VerifierGroupContext::from_mock_transaction_with_groups(
            &mock_transaction,
            ScriptVersion::V2,
        )
        .map_err(|e| HostError::VerifierContextCreation(e.to_string()))?;

        let script_traces = self.accumulate_traces(&verifier_base, &groups)?;

        // Call the SP1 guest with the collected traces
        self.execute(&tx_hash, &raw_transaction, script_traces).await?;
        Ok(())
    }

    fn accumulate_traces(
        &self,
        verifier_base: &VerifierGroupContext,
        groups: &[(ScriptGroupType, Byte32, ScriptGroup, ScriptVersion)],
    ) -> Result<Vec<ScriptGroupTraces>> {
        let mut script_traces: Vec<ScriptGroupTraces> = Vec::with_capacity(groups.len());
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
            script_traces.push(ScriptGroupTraces {
                script_version: *script_version,
                script_group_type: *script_group_type,
                script_hash: script_hash.clone(),
                code_hash: group.script.code_hash(),
                machine_trace_data,
                machine_program_elf,
            });
            collector_results.push(syscalls_collector_result);
        }

        for (i, (st, result)) in script_traces.iter().zip(collector_results.iter()).enumerate() {
            let root_key = CollectorKey { vm_id: 0, generation_id: 0 };
            let root_trace = result.traces.get(&root_key);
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

        Ok(script_traces)
    }

    /// Execute SP1 guest with the collected traces.
    ///
    /// **SP1 public vs private:**
    /// - **Private input**: Whatever we write to `stdin` (here: full `TransactionProofContext`).
    ///   The verifier never sees this; the proof only attests "guest was run with some input."
    /// - **Public output**: Whatever the guest passes to `commit_slice()` (the serialized
    ///   `GuestOutput`). Only that is revealed to the verifier.
    async fn execute(
        &self,
        tx_hash: &str,
        raw_tx: &RawTransaction,
        script_traces: Vec<ScriptGroupTraces>,
    ) -> Result<()> {
        let raw_encoded_tx: Vec<u8> = raw_tx.as_slice().to_vec();
        let traces_count = script_traces.len(); // Save before move

        // Build TransactionProofContext and serialize (PRIVATE — sent to guest via stdin)
        // TransactionProofContext is the private input to the zkVM (prover sees it, verifier does not)
        let proof_context =
            TransactionProofContext { transaction: raw_encoded_tx, vm_traces: script_traces };

        let input_bytes = proof_context.to_raw_bytes()?;
        let input_bytes_len = input_bytes.len();
        println!("\nSerialized input size: {} bytes", input_bytes_len);

        // stdin = private input to the zkVM (prover sees it, verifier does not)
        let mut stdin = SP1Stdin::new();
        stdin.write_vec(input_bytes);

        match &self.proof_mode {
            ProofMode::Cuda => {
                Self::generate_proof_cuda(stdin).await?;
            }
            ProofMode::Cluster(cluster_url) => {
                self.generate_proof_cluster(
                    stdin,
                    cluster_url,
                    tx_hash,
                    traces_count,
                    input_bytes_len,
                )
                .await?;
            }
            ProofMode::ExecuteOnlyCpu => {
                self.execute_without_proof_cpu(stdin, tx_hash, traces_count, input_bytes_len)
                    .await?;
            }
            ProofMode::ExecuteOnlyCuda => {
                self.execute_without_proof_cuda(stdin, tx_hash, traces_count, input_bytes_len)
                    .await?;
            }
        }

        Ok(())
    }

    /// Generate SP1 proof using local CUDA prover and save it to a file.
    async fn generate_proof_cuda(stdin: SP1Stdin) -> Result<()> {
        println!("Generating SP1 proof with CudaProver...");

        let client = ProverClient::builder().cuda().build().await;

        let pk =
            client.setup(GUEST_ELF).await.map_err(|e| HostError::Sp1Execution(e.to_string()))?;

        let start = std::time::Instant::now();
        let proof =
            client.prove(&pk, stdin).await.map_err(|e| HostError::Sp1Execution(e.to_string()))?;
        let duration = start.elapsed();

        println!("SP1 proof generation took: {:?}", duration);

        let committed_tx_hash_hex =
            Self::deserialize_and_print_output(proof.public_values.as_slice())?;
        println!("Committed tx hash: {:?}", committed_tx_hash_hex);

        // Save proof and metadata
        let (proof_filename, meta_filename) =
            PersistProof::save(&proof, &committed_tx_hash_hex, duration)
                .map_err(|e| HostError::Sp1Execution(format!("Failed to save proof: {}", e)))?;

        println!("Proof saved to: {}", proof_filename);
        println!("Metadata saved to: {}", meta_filename);

        Ok(())
    }

    /// Generate SP1 proof using remote cluster prover.
    async fn generate_proof_cluster(
        &self,
        stdin: SP1Stdin,
        cluster_url: &str,
        tx_hash: &str,
        traces_count: usize,
        input_bytes_len: usize,
    ) -> Result<()> {
        // First execute locally to validate the guest program via CPU to avoid GPU memory issues
        println!("Executing guest program locally first...");

        let client = ProverClient::builder().cpu().build().await;

        let ((output, report), duration) = time_it! {
            client.execute(GUEST_ELF, stdin.clone()).await.map_err(|e| HostError::Sp1Execution(e.to_string()))?
        };

        println!("SP1 execution took: {:?}", duration);
        println!("Report:\n{:#?}", report);

        let committed_tx_hash_hex = Self::deserialize_and_print_output(output.as_slice())?;
        println!("Committed tx hash: {:?}", committed_tx_hash_hex);

        // Persist execution report
        self.persist_report(
            tx_hash,
            &committed_tx_hash_hex,
            &report,
            traces_count,
            input_bytes_len,
            duration,
        )?;

        // Now submit to the cluster for proof generation
        println!("\nSubmitting proof to cluster: {}", cluster_url);
        let cluster_prover = ClusterProver::new(cluster_url.to_string());

        // Default proof mode for cluster (can be overridden via env var)
        let proof_mode_str =
            std::env::var("CLUSTER_PROOF_MODE").unwrap_or_else(|_| "core".to_string());
        let timeout = Duration::from_secs(DEFAULT_CLUSTER_TIMEOUT_HOURS * 3600);

        // Get the ELF bytes for cluster submission (Elf derefs to &[u8])
        let cluster_result =
            cluster_prover.prove(&*GUEST_ELF, &stdin, &proof_mode_str, timeout).await;

        match cluster_result {
            Ok(proof) => {
                if let Some(server_secs) = proof.server_duration_secs {
                    println!(
                        "Cluster proof completed: id={}, size={} bytes, server_duration={:.2}s, client_elapsed={:?}",
                        proof.proof_id,
                        proof.proof_bytes.len(),
                        server_secs,
                        proof.elapsed,
                    );
                } else {
                    println!(
                        "Cluster proof completed: id={}, size={} bytes, elapsed={:?}",
                        proof.proof_id,
                        proof.proof_bytes.len(),
                        proof.elapsed,
                    );
                }
            }
            Err(e) => {
                eprintln!("Cluster proving failed: {e}");
                return Err(HostError::Sp1Execution(format!("Cluster proving failed: {e}")));
            }
        }

        Ok(())
    }

    async fn execute_without_proof_cpu(
        &self,
        stdin: SP1Stdin,
        tx_hash: &str,
        traces_count: usize,
        input_bytes_len: usize,
    ) -> Result<()> {
        println!("Executing with CPU...");
        let client = ProverClient::builder().cpu().build().await;
        let ((output, report), duration) = time_it! {
            client.execute(GUEST_ELF, stdin).await.map_err(|e| HostError::Sp1Execution(e.to_string()))?
        };
        println!("SP1 execution took: {:?}", duration);
        let committed_tx_hash_hex = Self::deserialize_and_print_output(output.as_slice())?;
        println!("Committed tx hash: {:?}", committed_tx_hash_hex);
        self.persist_report(
            tx_hash,
            &committed_tx_hash_hex,
            &report,
            traces_count,
            input_bytes_len,
            duration,
        )
    }

    async fn execute_without_proof_cuda(
        &self,
        stdin: SP1Stdin,
        tx_hash: &str,
        traces_count: usize,
        input_bytes_len: usize,
    ) -> Result<()> {
        println!("Executing with CUDA...");
        let client = ProverClient::builder().cuda().build().await;
        let ((output, report), duration) = time_it! {
            client.execute(GUEST_ELF, stdin).await.map_err(|e| HostError::Sp1Execution(e.to_string()))?
        };
        println!("SP1 execution took: {:?}", duration);
        let committed_tx_hash_hex = Self::deserialize_and_print_output(output.as_slice())?;
        println!("Committed tx hash: {:?}", committed_tx_hash_hex);
        self.persist_report(
            tx_hash,
            &committed_tx_hash_hex,
            &report,
            traces_count,
            input_bytes_len,
            duration,
        )
    }

    /// Deserialize guest output and return the committed transaction hash as hex string.
    fn deserialize_and_print_output(output: &[u8]) -> Result<String> {
        let guest_output: GuestOutput =
            rkyv::from_bytes::<GuestOutput, rkyv::rancor::Error>(output)
                .map_err(|_| HostError::GuestOutputDeserialization)?;

        Ok(hex::encode(guest_output.transaction_hash))
    }

    /// Persist execution report to CSV if report_path is configured.
    fn persist_report(
        &self,
        tx_hash: &str,
        committed_tx_hash_hex: &str,
        report: &sp1_sdk::ExecutionReport,
        traces_count: usize,
        input_bytes_len: usize,
        duration: std::time::Duration,
    ) -> Result<()> {
        if let Some(ref path) = self.report_path {
            let persister = PersistExecutionReport::new(path.clone());
            persister
                .write_record(
                    &self.network,
                    tx_hash,
                    committed_tx_hash_hex,
                    report,
                    traces_count,
                    input_bytes_len,
                    duration,
                )
                .map_err(|e| HostError::ReportWrite(e.to_string()))?;
        }
        Ok(())
    }
}
