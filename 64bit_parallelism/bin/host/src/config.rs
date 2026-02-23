use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub network: String,
    pub rpc_url: String,
    pub report_path: Option<PathBuf>,
    pub gpus: usize,
    pub proof: bool,
    pub mock: bool,
}
