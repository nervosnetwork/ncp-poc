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
    RUSTUP_TOOLCHAIN=succinct cargo --version # verify the succinct toolchain version
    ```

3. Install the GCC Toolchain
The build system specifically demands the standard `riscv64-unknown-elf-gcc` to handle the assembly files in `ckb-vm`, you need to install it on your host machine.

- On Ubuntu/Debian

    ```bash
    sudo apt update
    sudo apt install gcc-riscv64-unknown-elf
    ```

- On macOS

    ```bash
    brew tap riscv-software-src/riscv
    brew install riscv-tools
    ```


4. Build the guest ELF binary

```sh
make build-releaase
```

### Execute the host for a single transaction

```bash
# Execute only with CPU (default)
cargo sp1-execute --tx-hash <TX_HASH> --network mainnet --proof cpu

# Execute only with CUDA
cargo sp1-execute --tx-hash <TX_HASH> --network mainnet --proof execute-cuda

# Generate proof with CUDA
cargo sp1-execute --tx-hash <TX_HASH> --network mainnet --proof cuda

# Generate proof with remote cluster
cargo sp1-execute --tx-hash <TX_HASH> --network mainnet --proof http://cluster-api:3000
```

### CLI Options

| Option | Description | Default |
|--------|-------------|---------|
| `--tx-hash` | Transaction hash to prove | Required |
| `--network` | Network: `mainnet` or `testnet` | `mainnet` |
| `--rpc-url` | Custom RPC URL (overrides network default) | Auto |
| `--report-path` | CSV file for execution reports | `report.csv` |
| `--proof` | Execution/proof mode (see below) | `cpu` |

### Proof Modes

| Mode | Description |
|------|-------------|
| `cpu` | Execute only with CPU (no proof) |
| `execute-cuda` | Execute only with CUDA (no proof) |
| `cuda` | Generate ZK proof with CUDA |
| `http://...` | Generate ZK proof with remote cluster |

## Benchmarking

Run all test transactions and generate execution reports:

```bash
cargo test-transactions
```

This command executes the transactions defined in `benchmark/transactions.txt` and appends the results to `benchmark/report.csv`. The report includes the number of cycles required to generate a proof for each transaction, as well as the total execution time.

## Proof

When generating a ZK proof with CUDA using the --proof flag, the proof and its associated metadata are saved in this directory.

For each transaction, two files are created:
- proof_<tx_hash>.txt – contains metadata such as the proof generation duration, SP1 version, and other relevant details.
- proof_<tx_hash>.bin – contains the raw proof bytes.

## Requirements

- Rust 2024 edition
- SP1 toolchain
- CKB dependcies

## Troubleshooting

1. **Succinct toolchain issues** – Ensure the correct `succinct` toolchain is installed. If problems persist, remove it and reinstall via `sp1up`.

2. **Build errors** – Run `cargo clean` to clear cached artifacts, then rebuild. This often resolves stale or corrupted build state.


## License

See repository for license details.
