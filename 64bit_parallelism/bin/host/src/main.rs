//! Host binary: fetch CKB transactions and dispatch proving to GPU workers.

use ckb_host::{HostArgs, HostExecutor};
use clap::Parser;

#[tokio::main]
async fn main() {
    let args = HostArgs::parse();

    let tx_hash = args.tx_hash.as_deref().unwrap_or_else(|| {
        eprintln!("Error: --tx-hash is required");
        std::process::exit(2);
    });

    let mut executor = HostExecutor::new(args.as_config()).await;

    if let Err(e) = executor.run(tx_hash).await {
        eprintln!("Execution failed: {}", e);
        std::process::exit(1);
    }
}
