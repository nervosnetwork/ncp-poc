#![no_main]
sp1_zkvm::entrypoint!(main);

mod error;
mod exec_syscall_handler;
mod executor;

use error::GuestError;
use executor::VmExecutor;
use ncp_dto::{GuestOutput, TransactionProofContext};
use ckb_vm::Bytes;

fn main() {
    if let Err(e) = run() {
        panic!("Guest execution failed: {}", e);
    }
}

fn run() -> Result<(), GuestError> {
    println!("cycle-tracker-report-start: ncp-sp1-cycles");

    let input_bytes: Vec<u8> = sp1_zkvm::io::read_vec();

    let mut tx_context: TransactionProofContext =
        rkyv::from_bytes::<_, rkyv::rancor::Error>(&input_bytes)
            .map_err(|_| GuestError::InputDeserializationError)?;

    tx_context.vm_traces.into_iter().try_for_each(|trace| {
        VmExecutor::new(
            Bytes::from(trace.machine_trace_data),
            Bytes::from(std::mem::take(
                &mut tx_context.machine_program_elfs[trace.machine_program_elf_index as usize],
            )),
            trace.script_version,
        )
        .execute()
    })?;

    let tx_hash = ckb_hash::blake2b_256(&tx_context.raw_transaction_bytes);
    let output = GuestOutput { transaction_hash: tx_hash };

    let output_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&output)
        .map_err(|_| GuestError::OutputSerializationError)?;
    sp1_zkvm::io::commit_slice(&output_bytes);

    println!("cycle-tracker-report-end: ncp-sp1-cycles");
    Ok(())
}
