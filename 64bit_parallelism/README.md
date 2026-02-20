# NCP - CKB Zero-Knowledge Proof System

A zero-knowledge proof system for [CKB](https://www.nervos.org/) transaction execution using [SP1](https://github.com/succinctlabs/sp1).

## Overview

NCP generates ZK proofs for CKB VM execution, enabling trustless verification of CKB transactions.

## Structure

- **`bin/host`** – Fetches CKB transactions, traces VM execution, and generates proofs
- **`bin/guest-worker`** – SP1 guest program that re-executes CKB VMs inside the zkVM
- **`bin/guest-aggregator`** – Aggregates the proofs generated in parallel
- **`bin/gpu-worker`** – Binary that is compiled and launched as separate processes for parallel proving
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
    sp1up # installs the sp1 toolchain, follow the TUI instructions
    ```

    ```sh
    cargo prove --version # verify the CLI version
    ```

3. Build the guest ELF binary

```sh
make build-release
```

### Execute the host for a single transaction

```sh
# Run the host (generates proof) using the CudaProver on the gpus
cargo sp1-execute --tx-hash <TX_HASH> --network <NETWORK> --proof --gpus 2
```

```sh
# Mocked, not using CudaProver
cargo sp1-execute --tx-hash <TX_HASH> --network <NETWORK> --proof --mock --gpus 2
```

```sh
# Without --proof it is going to only execute the script traces 
cargo sp1-execute --tx-hash <TX_HASH> --network <NETWORK> 
```

Parameters:

- `--tx-hash` (required) – The hash of the transaction to prove
- `--network` (optional) – The network to execute the transaction on (default: `mainnet`, values: `mainnet`, `testnet`)
- `--rpc-url` (optional) – The RPC URL to use for the transaction (default: auto-detected, based on `network`). Overrides the network-determined URL if provided
- `--gpus` (optional) – Number of GPUs to use for parallel script proof generation (default: 1)
- `--proof` (optional) – Enable script proof generation using CudaProver, without this it will execute only using CudaProver client.
- `--mock` (optional) – Use mock prover for testing without CUDA/GPU (no GPU required), use to test the proof generation in parallel
- `--report-path` (optional) – If provided, saves the execution report to the specified path (default: `report.csv`). Appends to the file if it already exists.

## Proof Report

Each run appends a row to `report.csv` (or the path specified by `--report-path`) with the following columns:

| Column | Description |
|--------|-------------|
| `network` | Network used (`mainnet` or `testnet`) |
| `tx_hash` | Transaction hash |
| `script_count` | Number of scripts in the transaction |
| `proof_generation_sec` | Time to generate all script proofs (seconds) |
| `aggregation_sec` | Time to aggregate proofs (seconds) |
| `total_sec` | Total execution time (seconds) |
| `gpu_count` | Number of GPUs used |

## Requirements

- Rust 2024 edition
- Docker (for proof generation)
- CUDA (for proof generation)
- SP1 toolchain
- CKB dependcies (installed automatically by `cargo`)

## Troubleshooting

1. **Succinct toolchain issues** – Ensure the correct `succinct` toolchain is installed. If problems persist, remove it and reinstall via `sp1up`.

2. **Build errors / Aggregation Errors** – Run `cargo clean` to clear cached artifacts, then rebuild. Since `guest-worker` and `guest-aggregator` are independent workspaces, clean and build them separately if issues persist.

3. **GPU memory issues** – If you see allocation errors or processes hanging, check `nvidia-smi` and kill orphaned processes with `pkill -9 sp1-gpu-server`.

## License

See repository for license details.
