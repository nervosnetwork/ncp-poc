
#![no_main]
sp1_zkvm::entrypoint!(main);

mod error;

use error::AggregatorError;
use ncp_dto::{AggregatorGuestOutput, AggregatorInput, WorkerGuestOutput};
use sha2::{Digest, Sha256};
use sp1_zkvm::lib::verify::verify_sp1_proof;

fn main() {
    if let Err(e) = run() {
        panic!("Aggregator failed: {}", e);
    }
}

fn run() -> Result<(), AggregatorError> {
    println!("cycle-tracker-report-start: ncp-sp1-cycles");

    let input_bytes: Vec<u8> = sp1_zkvm::io::read_vec();
    let input: AggregatorInput = rkyv::from_bytes::<_, rkyv::rancor::Error>(&input_bytes)
        .map_err(|_| AggregatorError::InputDeserializationError)?;

    let mut script_hashes: Vec<[u8; 32]> = Vec::with_capacity(input.proof_inputs.len());

    for proof_input in &input.proof_inputs {
        let pv_digest: [u8; 32] = Sha256::digest(&proof_input.public_values).into();

        verify_sp1_proof(&proof_input.vkey, &pv_digest);

        let worker_output: WorkerGuestOutput =
            rkyv::from_bytes::<_, rkyv::rancor::Error>(&proof_input.public_values)
                .map_err(|_| AggregatorError::InputDeserializationError)?;

        script_hashes.push(worker_output.script_hash);
    }

    let output = AggregatorGuestOutput {
        count: input.proof_inputs.len() as u32,
        script_hashes,
    };

    let output_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&output)
        .map_err(|_| AggregatorError::OutputSerializationError)?;
    sp1_zkvm::io::commit_slice(&output_bytes);

    println!("cycle-tracker-report-end: ncp-sp1-cycles");
    Ok(())
}