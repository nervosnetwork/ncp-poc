# NCP - CKB Zero-Knowledge Proof System

ZK proofs for [CKB](https://www.nervos.org/) transaction execution using [SP1](https://github.com/succinctlabs/sp1).

## Structure

| Directory | Description |
|-----------|-------------|
| [32bit](./32bit) | Main 32-bit SP1 implementation |
| [64bit_hcube](./64bit_hcube) | 64-bit with Hypercube support |
| [64bit_parallelism](./64bit_parallelism) | 64-bit with multi-GPU parallelism |
| [forks/ckb-vm](./forks/ckb-vm) | Modified CKB-VM for zkVM |
| [forks/ckb-vm-contrib](./forks/ckb-vm-contrib) | Modified fork for the profobuf issue |

## Quick Start

```sh
# Install SP1
curl -L https://sp1up.succinct.xyz | bash && sp1up

# Build & run
cd 32bit && cargo build --release
cargo sp1-execute --tx-hash <TX_HASH> --network mainnet
```

See [Decisions.md](./Decisions.md) for architecture notes.
