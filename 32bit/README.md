# NCP - CKB Zero-Knowledge Proof System

A zero-knowledge proof system for [CKB](https://www.nervos.org/) transaction execution using [SP1](https://github.com/succinctlabs/sp1).

## Overview

NCP generates ZK proofs for CKB VM execution, enabling trustless verification of CKB transactions.

## Structure

- **`bin/host`** – Fetches CKB transactions, traces VM execution, and generates proofs
- **`bin/guest`** – SP1 guest program that re-executes CKB VMs inside the zkVM
- **`crates/types`** – Shared types for proof context and outputs
- **`crates/ncp-dto`** – Data transfer objects for guest I/O

## Quick Start

### Preparation

1. Clone the ncp repo
2. Install the Succint SP1 toolchain

    ```sh
    curl -L https://sp1up.succinct.xyz | bash # installs sp1up
    ```

    ```sh
    sp1up # intalls the sp1 toolchain, follow the TUI instructions
    ```

    ```sh
    cargo prove --version # verify the CLI version
    RUSTUP_TOOLCHAIN=succint cargo --version # verify the version of the succing toolchain
    ```
    
3. Build the guest ELF binary

```sh
cargo build --release
```

### Execute the host for a single transaction

```sh
# Run the host, execute only
cargo sp1-execute --tx-hash <TX_HASH> [--network <NETWORK>] [--rpc-url <RPC_URL>] [--report-path <REPORT_PATH>]
```

```sh
# Run the host, generate a proof
cargo sp1-execute --tx-hash <TX_HASH> [--network <NETWORK>] [--rpc-url <RPC_URL>] [--report-path <REPORT_PATH>] --proof
```

Parameters:

- `--tx-hash`(required) - the hash of the transaction to prove
- `--network`(optional) - the network to execute the transaction on (default: mainnet, values: `mainnet`, `testnet`)
- `--rpc-url`(optional) - the RPC URL to use for the transaction (default: auto-detected, based on `network`). It overrides the network-determined URL, if provided
- `--report-path`(optional) - if provided, saves the execution report to the specified path (default: report.csv). It appends to the file, if it already exists.

### Execute the host for a batch of transactions

First, define the transactions in a `benchmark/transactions.txt` file in the format `<mainnet/testnet> - <NAME> - <TX_HASH>`.

Then, run the script via:

```sh
[REPORT_NAME=<REPORT_NAME>] cargo test --release --test bench_transactions -- --ignored --nocapture
```

The `REPORT_NAME` environment variable controls the output CSV filename (`benchmark/report_{REPORT_NAME}.csv`). If not set, it defaults to the unix timestamp of the time the execution started (e.g. `report_1739378400.csv`).

### Execute the host for a series of blocks

```sh
cargo run --release --bin block-fetcher -- --height <HEIGHT> [--count <COUNT>] [--network <NETWORK>] [--rpc-url <RPC_URL>] [--report-path <REPORT_PATH>]
```

Parameters:

- `--height` (required) - starting block height
- `--count` (optional) - number of blocks to fetch, max 100 (default: 5)
- `--network` (optional) - `mainnet` or `testnet` (default: `mainnet`)
- `--rpc-url` (optional) - CKB RPC URL (default: `https://mainnet.ckb.dev`)
- `--report-path` (optional) - path to CSV file for execution report (default: `report.csv`)

## Requirements

- Rust 2024 edition
- Docker (for proof generation)
- CUDA (for proof generation)
- SP1 toolchain
- CKB dependcies (installed automatically by `cargo`)

## License

See repository for license details.
