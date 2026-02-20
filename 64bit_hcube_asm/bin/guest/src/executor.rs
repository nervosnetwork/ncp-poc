use std::u64;

use crate::{error::GuestError, exec_syscall_handler::EXEC_OVERRIDE};
use ckb_vm::{Bytes, DefaultMachineRunner, SupportMachine};
use ckb_vm_fuzzing_utils::SynchronousSyscalls;
use protobuf_ckb_syscalls::ProtobufVmRunnerImpls;

pub struct VmExecutor {
    trace_data: Bytes, // Optimize Bytes converions to avoid copies
    script_elf: Bytes,
    script_version: u8,
}

impl VmExecutor {
    pub fn new(trace_data: &[u8], script_elf: &[u8], script_version: u8) -> Self {
        Self {
            trace_data: Bytes::copy_from_slice(trace_data),
            script_elf: Bytes::copy_from_slice(script_elf),
            script_version,
        }
    }

    /// Execute a single CKB VM with traced syscalls
    pub fn execute(&self) -> Result<(), GuestError> {
        // Decode protobuf trace and create syscall replay provider
        let machine_trace_impls = ProtobufVmRunnerImpls::new_with_bytes(&self.trace_data)
            .ok_or(GuestError::TraceDecodingError())?;

        // Get the recorded program arguments
        let args_data = machine_trace_impls.args().to_vec();
        let machine_args = args_data.iter().map(|e| Ok(Bytes::copy_from_slice(e)));

        // Create syscall handler that replays from trace
        let machine_syscall = SynchronousSyscalls::new(machine_trace_impls);

        // Determine VM version
        let machine_version = match self.script_version {
            0 => ckb_vm::machine::VERSION0,
            1 => ckb_vm::machine::VERSION1,
            2 => ckb_vm::machine::VERSION2,
            _ => return Err(GuestError::UnsupportedScriptVersion(self.script_version)),
        };

        // Create the ASM core machine, interpreter mode for zkVM compatibility
        let asm_core = <ckb_vm::machine::asm::AsmCoreMachine as SupportMachine>::new(
            ckb_vm::ISA_IMC | ckb_vm::ISA_B | ckb_vm::ISA_MOP,
            machine_version,
            u64::MAX,
        );

        // Build the machine builder with the Exec syscall handler first, every `exec` syscall will be handled by the ExecOverride handler and will return 0
        // if syscall is not `exec`, exec syscall handler will return false and the normal syscall handler will be called.
        let core = ckb_vm::machine::asm::AsmDefaultMachineBuilder::new(asm_core)
            .syscall(Box::new(EXEC_OVERRIDE))
            .syscall(Box::new(machine_syscall))
            .build();

        let mut machine = ckb_vm::machine::asm::AsmMachine::new(core);
        machine
            .load_program(&self.script_elf, machine_args)
            .map_err(|_| GuestError::ProgramLoadError())?;

        // Load and run the program

        if let Err(e) = machine.run() {
            return Err(GuestError::VmExecutionError(format!("{}", e)));
        }

        Ok(())
    }
}
