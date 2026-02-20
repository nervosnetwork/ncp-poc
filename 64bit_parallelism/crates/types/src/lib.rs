use ckb_script::{ScriptGroupType, ScriptVersion};
use ckb_types::{
    bytes::Bytes,
    packed::{Byte32, Header, Transaction},
    prelude::*,
};
use rkyv::rancor::Error;

pub mod error;
pub mod guest_output;
pub mod protocol;

#[derive(Clone, Debug)]
pub struct HistoricalWitness {
    pub header: Header,
    pub full_transactions: Vec<Transaction>,
}

/// One transaction has many scripts
/// For efficiency, we can group the scripts by (script_version, script_group_type, script_hash)
/// and collect in one collector the syscall traces for each script group
///
/// A collection of all traces for a script group
/// Where a script group is (script_version, script_group_type, script_hash)
#[derive(Clone, Debug)]
pub struct ScriptGroupTrace {
    pub script_version: ScriptVersion,
    pub script_group_type: ScriptGroupType,
    pub script_hash: Byte32,
    pub code_hash: Byte32,
    pub machine_trace_data: Bytes,
    pub machine_program_elf: Bytes,
}

impl ScriptGroupTrace {
    pub fn to_raw_bytes(&self) -> Vec<u8> {
        let raw_input: ncp_dto::ScriptGroupTrace = self.into();
        rkyv::to_bytes::<Error>(&raw_input).expect("Failed to serialize to raw bytes").into_vec()
    }
}

impl From<&ScriptGroupTrace> for ncp_dto::ScriptGroupTrace {
    fn from(trace: &ScriptGroupTrace) -> Self {
        let version_u8 = match trace.script_version {
            ScriptVersion::V0 => 0u8,
            ScriptVersion::V1 => 1u8,
            ScriptVersion::V2 => 2u8,
        };

        let group_type_u8 = match trace.script_group_type {
            ScriptGroupType::Lock => 0u8,
            ScriptGroupType::Type => 1u8,
        };

        let mut hash_arr = [0u8; 32];
        hash_arr.copy_from_slice(trace.script_hash.as_slice());

        ncp_dto::ScriptGroupTrace {
            script_version: version_u8,
            script_group_type: group_type_u8,
            script_hash: hash_arr,
            machine_trace_data: trace.machine_trace_data.to_vec(),
            machine_program_elf: trace.machine_program_elf.to_vec(),
        }
    }
}
