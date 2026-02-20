//! Host binary: fetch CKB transactions and prepare proof context.

use ckb_host::{HostArgs, HostExecutor};
use clap::Parser;

#[tokio::main]
async fn main() {
    let args = HostArgs::parse();
    let tx_hash = args.tx_hash.as_deref().unwrap_or_else(|| {
        eprintln!("Error: --tx-hash is required");
        std::process::exit(2);
    });
    let config = args.as_config();

    let executor = HostExecutor::new(config).unwrap_or_else(|e| {
        eprintln!("Failed to create executor: {}", e);
        std::process::exit(1);
    });

    if let Err(e) = executor.run(tx_hash).await {
        eprintln!("Execution failed: {}", e);
        std::process::exit(1);
    }
}
