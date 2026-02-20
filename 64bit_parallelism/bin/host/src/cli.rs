use std::path::PathBuf;

use crate::{
    config::HostConfig,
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
    /// Number of GPUs to use for parallel script proof generation (default: 1).
    #[arg(
        long,
        value_name = "GPUS",
        default_value_t = 1,
        help = "Number of GPUs for parallel script proof generation"
    )]
    pub gpus: usize,
    /// Enable script proof generation.
    #[arg(long, help = "Enable script proof generation")]
    pub proof: bool,
    /// Use mock prover for testing without CUDA/GPU.
    #[arg(long, help = "Use mock prover (no GPU required, for testing)")]
    pub mock: bool,
    /// Path to CSV file to append execution report (one row per run). Created if missing.
    #[arg(long, default_value = "report.csv")]
    pub report_path: PathBuf,
}

impl HostArgs {
    pub fn as_config(&self) -> HostConfig {
        HostConfig {
            network: self.network.clone(),
            rpc_url: self.effective_rpc_url(),
            report_path: Some(self.report_path.clone()),
            gpus: self.gpus,
            proof: self.proof,
            mock: self.mock,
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
}
