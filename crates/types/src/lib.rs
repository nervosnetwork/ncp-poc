use ckb_types::packed::{Header, Transaction};
use ckb_vm_syscall_tracer::generated::traces::Syscalls;
use ckb_vm_syscall_tracer::{BinaryLocator, CollectorResult};
pub mod error;

#[derive(Clone, Debug)]
pub struct HistoricalWitness {
    pub header: Header,
    pub full_transactions: Vec<Transaction>,
}

#[derive(Clone, Debug)]
pub struct TransactionProofContext {
    pub transaction: Transaction,
    pub vm_traces: CollectorResult<(BinaryLocator, Syscalls)>,
}

// TODO: Implement this based on what the trace looks like after the execution
#[derive(Clone, Debug)]
pub struct VmTrace {}
