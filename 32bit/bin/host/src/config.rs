use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub network: String,
    pub rpc_url: String,
    /// store execution report here
    pub report_path: Option<PathBuf>,
    /// Generate SP1 proof. If false, only executes the guest program.
    pub proof: bool,
}
