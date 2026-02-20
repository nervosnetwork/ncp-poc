//! Append execution report rows to a CSV file (one row per transaction run).
//!
//! Mirrors the pattern used in RSP's `execute::PersistExecutionReport`: open file in append mode,
//! write header only when the file is new, then write one record per run. Includes all fields from
//! the SP1 [ExecutionReport] (total_cycles, syscalls_count, prover_gas, per-syscall counts).

use std::{
    fs::{File, OpenOptions},
    time::Duration,
};

use csv::{Writer, WriterBuilder};
use sp1_core_executor::SyscallCode;
use sp1_sdk::{ExecutionReport, SP1ProofWithPublicValues};
use strum::IntoEnumIterator;

/// Saves SP1 proof and metadata to files.
pub struct PersistProof;

impl PersistProof {
    /// Save proof binary and metadata txt file.
    /// Returns (proof_filename, metadata_filename).
    pub fn save(
        proof: &SP1ProofWithPublicValues,
        tx_hash_hex: &str,
        duration: Duration,
    ) -> Result<(String, String), Box<dyn std::error::Error + Send + Sync>> {
        let prefix = &tx_hash_hex[..16.min(tx_hash_hex.len())];

        // Save proof binary
        let proof_filename = format!("proof_{}.bin", prefix);
        proof.save(&proof_filename)?;

        // Save metadata txt
        let meta_filename = format!("proof_{}.txt", prefix);
        let metadata = format!(
            "SP1 Proof Metadata\n\
             ==================\n\
             Transaction Hash: {}\n\
             SP1 Version: {}\n\
             Duration: {:?}\n\
             Duration (ms): {}\n\
             Public Values Size: {} bytes\n\
             Proof File: {}\n",
            tx_hash_hex,
            proof.sp1_version,
            duration,
            duration.as_millis(),
            proof.public_values.as_slice().len(),
            proof_filename,
        );
        std::fs::write(&meta_filename, &metadata)?;

        Ok((proof_filename, meta_filename))
    }
}

/// Appends one row per CKB transaction run to a CSV file.
#[derive(Debug)]
pub struct PersistExecutionReport {
    report_path: std::path::PathBuf,
}

impl PersistExecutionReport {
    pub fn new(report_path: std::path::PathBuf) -> Self {
        Self { report_path }
    }

    fn write_header(&self, writer: &mut Writer<File>) -> csv::Result<()> {
        let mut headers = vec![
            "network".to_string(),
            "tx_hash".to_string(),
            "committed_tx_hash".to_string(),
            "total_cycles_count".to_string(),
            "syscalls_count".to_string(),
            "prover_gas".to_string(),
        ];
        for s in SyscallCode::iter() {
            headers.push(s.to_string().to_lowercase());
        }
        headers.push("script_groups_count".to_string());
        headers.push("input_bytes_len".to_string());
        headers.push("duration_sec".to_string());
        writer.write_record(&headers)
    }

    /// Appends one record for this run.
    /// Creates the file and writes the header if it doesn't exist.
    #[allow(clippy::too_many_arguments)]
    pub fn write_record(
        &self,
        network: &str,
        tx_hash: &str,
        committed_tx_hash_hex: &str,
        execution_report: &ExecutionReport,
        script_groups_count: usize,
        input_bytes_len: usize,
        duration: Duration,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let file = OpenOptions::new().append(true).create(true).open(self.report_path.as_path())?;
        let file_is_empty = file.metadata()?.len() == 0;
        let mut writer = WriterBuilder::new().from_writer(file);

        if file_is_empty {
            self.write_header(&mut writer)?;
        }

        let mut record = vec![
            network.to_string(),
            tx_hash.to_string(),
            committed_tx_hash_hex.to_string(),
            execution_report.total_instruction_count().to_string(),
            execution_report.total_syscall_count().to_string(),
            execution_report.gas().unwrap_or_default().to_string(),
        ];
        for s in SyscallCode::iter() {
            record.push(execution_report.syscall_counts[s].to_string());
        }
        record.push(script_groups_count.to_string());
        record.push(input_bytes_len.to_string());
        record.push(duration.as_secs_f64().to_string());

        let record_refs: Vec<&str> = record.iter().map(String::as_str).collect();
        writer.write_record(&record_refs)?;
        writer.flush()?;
        Ok(())
    }
}
