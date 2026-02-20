use std::path::PathBuf;

/// Proof generation mode.
#[derive(Debug, Clone)]
pub enum ProofMode {
    /// Only execute the guest program, no proof generation.
    ExecuteOnlyCpu,
    ExecuteOnlyCuda,
    /// Generate proof using local CUDA prover.
    Cuda,
    /// Generate proof using a remote sp1-cluster at the given URL.
    Cluster(String),
}

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub network: String,
    pub rpc_url: String,
    /// store execution report here
    pub report_path: Option<PathBuf>,
    /// Proof generation mode: execute only, CUDA, or cluster.
    pub proof_mode: ProofMode,
}
