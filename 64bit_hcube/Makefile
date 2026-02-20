# Makefile to automatically set CC_riscv64im_succinct_zkvm_elf for RISC-V builds

# export CC_riscv64im_succinct_zkvm_elf=riscv64-unknown-elf-gcc
# export CC_riscv64im_succinct_zkvm_elf := riscv64-unknown-elf-gcc

.PHONY: build build-release test clean sp1-execute help

help:
	@echo "Available targets:"
	@echo "  build          - Build in debug mode"
	@echo "  build-release  - Build in release mode"
	@echo "  test           - Run tests"
	@echo "  clean          - Clean build artifacts"
	@echo "  sp1-execute    - Run SP1 execution/proof (use TX_HASH=..., NETWORK=..., PROOF=...)"
	@echo ""
	@echo "Example: make sp1-execute TX_HASH=0x123... NETWORK=testnet"
	@echo "Example: make sp1-execute TX_HASH=0x123... NETWORK=testnet PROOF=cuda"
	@echo "Example: make sp1-execute TX_HASH=0x123... NETWORK=testnet PROOF=http://cluster:3000"

build:
	cargo build

build-release:
	cargo build --release

test:
	cargo test

clean:
	cargo clean
	rm -rf bin/guest/target

sp1-execute:
	@if [ -z "$(TX_HASH)" ]; then \
		echo "Error: TX_HASH is required."; \
		echo "Usage: make sp1-execute TX_HASH=0x... NETWORK=testnet [PROOF=cuda|<cluster-url>]"; \
		echo "Note: Use TX_HASH=... (not --tx-hash)"; \
		exit 1; \
	fi
	@if [ -z "$(NETWORK)" ]; then \
		echo "Error: NETWORK is required."; \
		echo "Usage: make sp1-execute TX_HASH=0x... NETWORK=testnet [PROOF=cuda|<cluster-url>]"; \
		exit 1; \
	fi
	@if [ -z "$(PROOF)" ]; then \
		cargo sp1-execute --tx-hash $(TX_HASH) --network $(NETWORK); \
	else \
		cargo sp1-execute --tx-hash $(TX_HASH) --network $(NETWORK) --proof $(PROOF); \
	fi

# Benchmarks for different optimization levels and bit widths
test-bench:
	cargo test --release --test bench_transactions -- --ignored --nocapture
	
bench-no-opt-64bit:
	OPT_LEVEL=no_opt BIT_WIDTH=64bit cargo test --release --test bench_transactions -- --ignored --nocapture

bench-opt-64bit:
	OPT_LEVEL=optimized BIT_WIDTH=64bit cargo test --release --test bench_transactions -- --ignored --nocapture