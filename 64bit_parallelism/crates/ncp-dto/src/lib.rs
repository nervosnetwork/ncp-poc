//! Guest types for deserialization
//!
//! These types are self-contained and don't depend on any external CKB crates.
//! They mirror the structure expected from the host but use only primitive types
//! and standard library types.

use rkyv::{Archive, Deserialize, Serialize};

/// Traces for a single script group
#[derive(Archive, Serialize, Deserialize)]
pub struct ScriptGroupTrace {
    /// Script version (0, 1, or 2)
    pub script_version: u8,
    /// Script group type: 0 = Lock, 1 = Type
    pub script_group_type: u8,
    /// Script hash (32 bytes)
    pub script_hash: [u8; 32],
    /// Protobuf-encoded machine trace data
    pub machine_trace_data: Vec<u8>,
    /// Machine program ELF
    pub machine_program_elf: Vec<u8>,
}

/// Output committed by the SP1 worker guest
#[derive(Debug, Archive, Serialize, Deserialize)]
pub struct WorkerGuestOutput {
    pub script_hash: [u8; 32],
}

/// Input for aggregator guest - one per worker proof
#[derive(Debug, Archive, Serialize, Deserialize)]
pub struct AggregatorProofInput {
    pub vkey: [u32; 8],
    pub public_values: Vec<u8>,
}

/// All inputs for the aggregator guest
#[derive(Debug, Archive, Serialize, Deserialize)]
pub struct AggregatorInput {
    pub proof_inputs: Vec<AggregatorProofInput>,
}

/// Output committed by the SP1 aggregator guest
#[derive(Debug, Archive, Serialize, Deserialize)]
pub struct AggregatorGuestOutput {
    /// Number of worker outputs aggregated
    pub count: u32,
    /// All script hashes from worker outputs
    pub script_hashes: Vec<[u8; 32]>,
}
