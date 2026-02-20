//! Guest types for deserialization
//!
//! These types are self-contained and don't depend on any external CKB crates.
//! They mirror the structure expected from the host but use only primitive types
//! and standard library types.

use rkyv::{Archive, Deserialize, Serialize};

/// Input data for the guest program
/// The host serializes this and the guest deserializes it from raw bytes
/// Transaction proof context containing all data needed to verify script execution
#[derive(Archive, Serialize, Deserialize)]
pub struct TransactionProofContext {
    /// Raw molecule-encoded RawTransaction
    /// https://github.com/nervosnetwork/ckb/blob/8384523c956b64d2cd406b8973788d9338e5b506/util/gen-types/schemas/blockchain.mol#L4
    pub raw_transaction_bytes: Vec<u8>,
    /// Traces for each script group
    pub vm_traces: Vec<ScriptGroupTraces>,
    /// Machine program ELFs
    pub machine_program_elfs: Vec<Vec<u8>>,
}

/// Traces for a single script group
#[derive(Archive, Serialize, Deserialize)]
pub struct ScriptGroupTraces {
    /// Script version (0, 1, or 2)
    pub script_version: u8,
    /// Script group type: 0 = Lock, 1 = Type
    pub script_group_type: u8,
    /// Script hash (32 bytes)
    pub script_hash: [u8; 32],
    /// Protobuf-encoded machine trace data
    pub machine_trace_data: Vec<u8>,
    /// ELF binary of the program that was executed
    pub machine_program_elf_index: u16,
}

/// Output committed by the SP1 guest
#[derive(Archive, Serialize, Deserialize)]
pub struct GuestOutput {
    pub transaction_hash: [u8; 32],
}
