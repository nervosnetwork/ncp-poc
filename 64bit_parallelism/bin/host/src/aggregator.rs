//! Proof Aggregation - combines multiple compressed proofs into one.

use std::time::{Duration, Instant};

use ncp_dto::{AggregatorInput, AggregatorProofInput};
use ncp_types::error::{HostError, Result};
use sp1_sdk::{Elf, HashableKey, ProveRequest, Prover, SP1Proof, SP1ProofWithPublicValues, SP1Stdin};

/// Aggregate proofs. Returns (proof, proving_duration).
pub async fn aggregate(
    proofs: Vec<SP1ProofWithPublicValues>,
    worker_elf: Elf,
    aggregator_elf: Elf,
    gpu_id: u32,
    mock: bool,
) -> Result<(SP1ProofWithPublicValues, Duration)> {
    let result = if mock {
        mock_aggregate(proofs)
    } else {
        cuda_aggregate(proofs, worker_elf, aggregator_elf, gpu_id).await
    };
    
    cleanup_gpu_servers().await;
    result
}

fn mock_aggregate(proofs: Vec<SP1ProofWithPublicValues>) -> Result<(SP1ProofWithPublicValues, Duration)> {
    println!("Mock mode: skipping aggregation");
    proofs.into_iter().next()
        .map(|p| (p, Duration::ZERO))
        .ok_or_else(|| HostError::AggregationFailed("No proofs".into()))
}

async fn cuda_aggregate(
    proofs: Vec<SP1ProofWithPublicValues>,
    worker_elf: Elf,
    aggregator_elf: Elf,
    gpu_id: u32,
) -> Result<(SP1ProofWithPublicValues, Duration)> {
    println!("Setting up aggregator on GPU {}...", gpu_id);
    let setup_start = Instant::now();
    
    let prover = sp1_sdk::ProverClient::builder().cuda().with_device_id(gpu_id).build().await;
    let agg_pk = prover.setup(aggregator_elf).await.map_err(|e| HostError::AggregatorProvingKeyError(e.to_string()))?;
    let worker_pk = prover.setup(worker_elf).await.map_err(|e| HostError::AggregatorProvingKeyError(e.to_string()))?;
    let worker_vk = worker_pk.verifying_key().clone();
    println!("Setup completed in {:?}", setup_start.elapsed());

    // Build input
    let vkey_hash = worker_vk.hash_u32();
    println!("Worker vkey hash: {:?}", vkey_hash);
    
    let input = AggregatorInput {
        proof_inputs: proofs.iter().enumerate().map(|(i, p)| {
            let pv = p.public_values.to_vec();
            println!("Proof {} public_values len: {}", i, pv.len());
            AggregatorProofInput {
                vkey: vkey_hash,
                public_values: pv,
            }
        }).collect(),
    };
    
    let mut stdin = SP1Stdin::new();
    stdin.write_vec(rkyv::to_bytes::<rkyv::rancor::Error>(&input).unwrap().into_vec());
    
    for proof in proofs {
        let SP1Proof::Compressed(c) = proof.proof else {
            return Err(HostError::AggregationFailed("Expected compressed".into()));
        };
        stdin.write_proof(*c, worker_vk.vk.clone());
    }

    // Prove (only this is timed)
    println!("Generating aggregated proof...");
    let prove_start = Instant::now();
    let proof = prover.prove(&agg_pk, stdin).compressed().await.map_err(|e| HostError::AggregationFailed(e.to_string()))?;
    let duration = prove_start.elapsed();
    println!("Aggregated in {:?}", duration);

    Ok((proof, duration))
}

#[cfg(unix)]
async fn cleanup_gpu_servers() {
    let _ = tokio::process::Command::new("pkill").args(["-9", "sp1-gpu-server"]).output().await;
}

#[cfg(not(unix))]
async fn cleanup_gpu_servers() {}
