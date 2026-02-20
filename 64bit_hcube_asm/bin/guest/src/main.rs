//! SP1 Guest program for proving CKB VM execution
//!
//! This guest receives raw serialized bytes containing:
//! - The CKB transaction (molecule-encoded)
//! - VM traces (ScriptGroupTraces with protobuf-encoded syscall traces for each script group)
//!
//! All types are defined locally - no external type dependencies.
//! It runs all CKB VMs with traced syscalls and commits the results.

#![no_main]
sp1_zkvm::entrypoint!(main);

mod error;
mod exec_syscall_handler;
mod executor;

use error::GuestError;
use executor::VmExecutor;
use ncp_dto::{GuestOutput, TransactionProofContext};

fn main() {
    if let Err(e) = run() {
        panic!("Guest execution failed: {}", e);
    }
}

fn run() -> Result<(), GuestError> {
    // SP1 cycle tracking: entire guest run (report annotations → host can read report.cycle_tracker)
    println!("cycle-tracker-report-start: ncp-sp1-cycles");

    // Read raw bytes from SP1 host
    let input_bytes: Vec<u8> = sp1_zkvm::io::read_vec();

    // Deserialize using rkyv
    let tx_context: TransactionProofContext =
        rkyv::from_bytes::<_, rkyv::rancor::Error>(&input_bytes)
            .map_err(|_| GuestError::InputDeserializationError)?;

    // Execute all VM for each trace
    tx_context.vm_traces.iter().try_for_each(|trace| {
        VmExecutor::new(
            &trace.machine_trace_data,
            &tx_context.machine_program_elfs[trace.machine_program_elf_index as usize],
            trace.script_version,
        )
        .execute()
    })?;

    // Build and commit output (this is the only PUBLIC data — verifier sees this)
    let tx_hash = ckb_hash::blake2b_256(&tx_context.raw_transaction_bytes);
    let output = GuestOutput { transaction_hash: tx_hash };

    let output_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&output)
        .map_err(|_| GuestError::OutputSerializationError)?;
    sp1_zkvm::io::commit_slice(&output_bytes);

    println!("cycle-tracker-report-end: ncp-sp1-cycles");
    Ok(())
}
