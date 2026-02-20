use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub network: String,
    pub rpc_url: String,
    /// store execution report here
    pub report_path: Option<PathBuf>,
    pub gpus: usize, // Number of processes for CudaProver
    pub proof: bool, // Whether to generate proofs for scripts
    pub mock: bool,  // Use MockProver instead of CudaProver (for testing without GPU)
}
