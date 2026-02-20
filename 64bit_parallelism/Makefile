# Makefile to automatically set CC_riscv64im_succinct_zkvm_elf for RISC-V builds

export CC_riscv64im_succinct_zkvm_elf := riscv64-unknown-elf-gcc

.PHONY: build build-release test clean sp1-execute help

help:
	@echo "Available targets:"
	@echo "  build          - Build in debug mode"
	@echo "  build-release  - Build in release mode"
	@echo "  test           - Run tests"
	@echo "  clean          - Clean build artifacts"
	@echo "  sp1-execute    - Run SP1 proof generation (use TX_HASH=... and NETWORK=...)"
	@echo ""
	@echo "Example: make sp1-execute TX_HASH=0x123... NETWORK=testnet"

build:
	cargo build

build-release:
	cargo build --release

test:
	cargo test

clean:
	cargo clean
	rm -rf bin/guest-worker/target
	rm -rf bin/guest-aggregator/target

sp1-execute:
	@if [ -z "$(TX_HASH)" ]; then \
		echo "Error: TX_HASH is required."; \
		echo "Usage: make sp1-execute TX_HASH=0x... NETWORK=testnet"; \
		echo "Note: Use TX_HASH=... (not --tx-hash)"; \
		exit 1; \
	fi
	@if [ -z "$(NETWORK)" ]; then \
		echo "Error: NETWORK is required."; \
		echo "Usage: make sp1-execute TX_HASH=0x... NETWORK=testnet"; \
		exit 1; \
	fi
	cargo sp1-execute --tx-hash $(TX_HASH) --network $(NETWORK)

# Benchmark transactions
test-bench:
	MOCK=false cargo test --release --test bench_transactions -- --ignored --nocapture

test-bench-mock:
	MOCK=true cargo test --release --test bench_transactions -- --ignored --nocapture
	