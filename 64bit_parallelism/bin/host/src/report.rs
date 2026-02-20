//! Append execution report rows to a CSV file (one row per transaction run).
//!
//! Records transaction-level metrics including script counts, timings, and proof generation stats.

#![allow(dead_code)]

use std::{
    fs::{File, OpenOptions},
    time::Duration,
};

use csv::{Writer, WriterBuilder};

/// Report data for a single transaction execution
#[derive(Debug, Clone)]
pub struct TransactionReport {
    pub network: String,
    pub tx_hash: String,
    pub script_count: usize,
    pub proof_generation_time: Duration,
    pub aggregation_time: Duration,
    pub total_time: Duration,
    pub gpu_count: usize,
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
        let headers = vec![
            "network",
            "tx_hash",
            "script_count",
            "proof_generation_sec",
            "aggregation_sec",
            "total_sec",
            "gpu_count",
        ];
        writer.write_record(&headers)
    }

    /// Appends one record for this transaction run.
    /// Creates the file and writes the header if it doesn't exist.
    pub fn write_record(
        &self,
        report: &TransactionReport,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let file = OpenOptions::new().append(true).create(true).open(self.report_path.as_path())?;
        let file_is_empty = file.metadata()?.len() == 0;
        let mut writer = WriterBuilder::new().from_writer(file);

        if file_is_empty {
            self.write_header(&mut writer)?;
        }

        let record = vec![
            report.network.clone(),
            report.tx_hash.clone(),
            report.script_count.to_string(),
            format!("{:.3}", report.proof_generation_time.as_secs_f64()),
            format!("{:.3}", report.aggregation_time.as_secs_f64()),
            format!("{:.3}", report.total_time.as_secs_f64()),
            report.gpu_count.to_string(),
        ];

        let record_refs: Vec<&str> = record.iter().map(String::as_str).collect();
        writer.write_record(&record_refs)?;
        writer.flush()?;
        Ok(())
    }
}
