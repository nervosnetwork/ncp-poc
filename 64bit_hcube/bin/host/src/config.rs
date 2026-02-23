use std::path::PathBuf;

/// Proof generation mode.
#[derive(Debug, Clone)]
pub enum ProofMode {
    ExecuteOnlyCpu,  // execute
    ExecuteOnlyCuda, // execute
    Cuda,            // prove
    Cluster(String), // prove
}

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub network: String,
    pub rpc_url: String,
    pub report_path: Option<PathBuf>,
    pub proof_mode: ProofMode,
}
