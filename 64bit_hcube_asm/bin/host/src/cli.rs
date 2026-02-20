use std::path::PathBuf;

use crate::{
    config::{HostConfig, ProofMode},
    rpc_client::{DEFAULT_RPC_URL_MAINNET, DEFAULT_RPC_URL_TESTNET},
};
use clap::Parser;

/// arguments for the host binary
#[derive(Parser, Debug)]
#[command(name = "ckb-host")]
#[command(about = "Fetch CKB transaction by its hash and replay it", long_about = None)]
pub struct HostArgs {
    /// CKB transaction hash (0x-prefixed or raw hex).
    #[arg(long, value_name = "TX_HASH")]
    pub tx_hash: Option<String>,
    /// Network: mainnet or testnet (used to pick default RPC if --rpc-url is not set).
    #[arg(long, default_value = "mainnet", value_name = "NETWORK")]
    pub network: String,
    /// CKB node RPC URL. Overrides the default for the chosen network if set.
    #[arg(long, value_name = "RPC_URL")]
    pub rpc_url: Option<String>,
    /// Path to CSV file to append execution report (one row per run). Created if missing.
    #[arg(long, default_value = "report.csv")]
    pub report_path: PathBuf,
    /// Generate SP1 proof. Values: "cuda" for local GPU proving, or a cluster URL
    /// (e.g., "http://cluster-api:3000") for remote cluster proving.
    /// If not set, only executes the guest program without generating a proof.
    #[arg(long, value_name = "MODE")]
    pub proof: Option<String>,
}

impl HostArgs {
    pub fn as_config(&self) -> HostConfig {
        HostConfig {
            network: self.network.clone(),
            rpc_url: self.effective_rpc_url(),
            report_path: Some(self.report_path.clone()),
            proof_mode: self.parse_proof_mode(),
        }
    }

    pub fn effective_rpc_url(&self) -> String {
        self.rpc_url.clone().unwrap_or_else(|| Self::default_rpc_url_for_network(&self.network))
    }

    fn default_rpc_url_for_network(network: &str) -> String {
        match network.to_lowercase().as_str() {
            "mainnet" => DEFAULT_RPC_URL_MAINNET.to_string(),
            "testnet" => DEFAULT_RPC_URL_TESTNET.to_string(),
            _ => DEFAULT_RPC_URL_MAINNET.to_string(),
        }
    }

    /// Parse the --proof argument into a ProofMode.
    /// - None or missing: Execute only, no proof
    /// - "cuda": Use local CUDA prover
    /// - URL (starts with http:// or https://): Use cluster prover at that URL
    fn parse_proof_mode(&self) -> ProofMode {
        match &self.proof {
            None => ProofMode::ExecuteOnlyCpu,
            Some(value) => match value.to_lowercase().as_str() {
                "cpu" => ProofMode::ExecuteOnlyCpu,
                "cuda" => ProofMode::Cuda,
                "execute-cuda" => ProofMode::ExecuteOnlyCuda,
                _ if value.starts_with("http://") || value.starts_with("https://") => {
                    ProofMode::Cluster(value.clone())
                }
                _ => {
                    eprintln!("Unknown --proof value '{}', using cpu", value);
                    ProofMode::ExecuteOnlyCpu
                }
            },
        }
    }
}
