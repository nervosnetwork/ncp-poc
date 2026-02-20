// cargo test --release --test bench_transactions -- --ignored --nocapture
use std::{fs, path::PathBuf};

use ckb_host::{HostConfig, HostExecutor, ProofMode};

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

    pub fn get_rpc_url(network: &str) -> String {
        match network.to_lowercase().as_str() {
            "testnet" => "https://testnet.ckbapp.dev".to_string(),
            "mainnet" => "https://mainnet.ckbapp.dev".to_string(),
            _ => network.to_string(),
        }
    }
}

struct TransactionBencher {
    transactions: Vec<TransactionConf>,
    report_path: PathBuf,
}

impl TransactionBencher {
    fn new(transactions: Vec<TransactionConf>) -> Self {
        Self { transactions, report_path: PathBuf::from("../../benchmark/report.csv") }
    }

    async fn run_all(&self) {
        println!("Report will be saved to: {:?}", self.report_path);
        println!();

        for transaction in &self.transactions {
            let config = HostConfig {
                network: transaction.network.clone(),
                rpc_url: transaction.rpc_url.clone(),
                report_path: Some(self.report_path.clone()),
                proof_mode: ProofMode::ExecuteOnlyCpu,
            };

            let executor = HostExecutor::new(config).unwrap_or_else(|e| {
                eprintln!("Failed to create executor for {}: {}", transaction.name, e);
                std::process::exit(1);
            });

            if let Err(e) = executor.run(&transaction.tx_hash).await {
                eprintln!("Execution failed for {}: {}", transaction.name, e);
            }
        }
    }
}

#[tokio::test]
#[ignore]
async fn test_transactions() {
    // Load transactions from file
    let mut transactions = Vec::new();
    let load_tx_file = fs::read_to_string("../../benchmark/transactions.txt").unwrap();
    for line in load_tx_file.lines() {
        let splitted: Vec<&str> = line.split('-').map(|s| s.trim()).collect();
        if let [network, name, tx_hash] = &splitted[..] {
            let rpc_url = TransactionConf::get_rpc_url(network);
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
    let bencher = TransactionBencher::new(transactions);
    bencher.run_all().await;
}
