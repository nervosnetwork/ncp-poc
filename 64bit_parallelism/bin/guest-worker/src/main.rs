#![no_main]
sp1_zkvm::entrypoint!(main);

mod error;
mod exec_syscall_handler;
mod executor;

use error::GuestError;
use executor::VmExecutor;
use ncp_dto::{ScriptGroupTrace, WorkerGuestOutput};

fn main() {
    if let Err(e) = run() {
        panic!("Guest execution failed: {}", e);
    }
}

fn run() -> Result<(), GuestError> {
    println!("cycle-tracker-report-start: ncp-sp1-cycles");

    let input_bytes: Vec<u8> = sp1_zkvm::io::read_vec();

    let script_trace: ScriptGroupTrace = rkyv::from_bytes::<_, rkyv::rancor::Error>(&input_bytes)
        .map_err(|_| GuestError::InputDeserializationError)?;

    VmExecutor::new(
        &script_trace.machine_trace_data,
        &script_trace.machine_program_elf,
        script_trace.script_version,
    )
    .execute()?;

    let output = WorkerGuestOutput { script_hash: script_trace.script_hash };
    let output_bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&output)
        .map_err(|_| GuestError::OutputSerializationError)?;
    sp1_zkvm::io::commit_slice(&output_bytes);

    println!("cycle-tracker-report-end: ncp-sp1-cycles");
    Ok(())
}
