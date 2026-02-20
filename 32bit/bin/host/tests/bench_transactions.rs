/*
# Run with a custom report name:
REPORT_NAME=lto-fat cargo test --release --test bench_transactions -- --ignored --nocapture

# Defaults to a unix timestamp (e.g. report_1739378400.csv) if REPORT_NAME is not set:
cargo test --release --test bench_transactions -- --ignored --nocapture
*/
use std::{fs, path::PathBuf, time::SystemTime};

use ckb_host::{HostConfig, HostExecutor};

#[derive(Debug)]
struct TransactionConf {
    network: String,
    rpc_url: String,
    tx_hash: String,
    #[allow(dead_code)]
    name: String,
}

impl TransactionConf {
    pub fn new(network: String, rpc_url: String, tx_hash: String, name: String) -> Self {
        Self { network, rpc_url, tx_hash, name }
    }

    pub fn get_rpc_url(network: String) -> String {
        match network.to_lowercase().as_str() {
            "testnet" => "https://testnet.ckbapp.dev".to_string(),
            "mainnet" => "https://mainnet.ckbapp.dev".to_string(),
            _ => network,
        }
    }
}

struct TransactionBencher {
    transactions: Vec<TransactionConf>,
    report_name: String,
}

impl TransactionBencher {
    fn new(transactions: Vec<TransactionConf>, report_name: String) -> Self {
        Self { transactions, report_name }
    }

    fn get_report_path(&self) -> PathBuf {
        PathBuf::from(format!("../../benchmark/report_{}.csv", self.report_name))
    }

    fn run_all(&self) {
        let report_path = self.get_report_path();
        println!("Running benchmark: {}", self.report_name);
        println!("Report will be saved to: {:?}", report_path);
        println!();

        for transaction in &self.transactions {
            let config = HostConfig {
                network: transaction.network.clone(),
                rpc_url: transaction.rpc_url.clone(),
                report_path: Some(report_path.clone()),
                proof: false,
            };

            let executor = HostExecutor::new(config).unwrap_or_else(|e| {
                eprintln!("Failed to create executor for {}: {}", transaction.name, e);
                std::process::exit(1);
            });

            if let Err(e) = executor.run(&transaction.tx_hash) {
                eprintln!("Execution failed for {}: {}", transaction.name, e);
            }
        }
    }
}

#[test]
#[ignore] // Ignore by default - requires --release flag
fn test_transactions() {
    let report_name = std::env::var("REPORT_NAME").unwrap_or_else(|_| {
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system clock before UNIX epoch")
            .as_secs();
        timestamp.to_string()
    });

    // Load transactions from file
    let mut transactions = Vec::new();
    let load_tx_file = fs::read_to_string("../../benchmark/transactions.txt").unwrap();
    for line in load_tx_file.lines() {
        let splitted: Vec<&str> = line.split("-").map(|s| s.trim()).collect();
        if let [network, name, tx_hash] = &splitted[..] {
            let rpc_url = TransactionConf::get_rpc_url(network.to_string());
            transactions.push(TransactionConf::new(
                network.to_string(),
                rpc_url,
                tx_hash.to_string(),
                name.to_string(),
            ));
        } else {
            panic!("Expected 3 fields, got {}", splitted.len());
        }
    }

    // Run all transactions
    let bencher = TransactionBencher::new(transactions, report_name);
    bencher.run_all();
}
