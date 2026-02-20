# Block Fetcher Usage Guide

Fetches CKB blocks by height and processes each transaction with the host binary (SP1). Requires `curl`, `jq`, and the `host` binary.

## Basic Example

```bash
# From repo root (ncp/)
./benchmark/scripts/block-fetcher --height 18539893 --count 5

# With RPC URL
./benchmark/scripts/block-fetcher --height 18539893 --count 5 --rpc-url https://mainnet.ckb.dev/
```

## Options

```bash
./benchmark/scripts/block-fetcher --height 18539893 --count 5 \
  --rpc-url https://mainnet.ckb.dev \
  --network mainnet \
  --report-path report.csv
```

To use an installed host binary instead of `cargo run --bin host`:

```bash
./benchmark/scripts/block-fetcher --height 18539893 --count 5 --host-cmd "ckb-host"
```
