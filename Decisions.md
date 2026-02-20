# Technical Decisions

## Validation

For the primary purpose of this project, which is to serve as a PoC of the feasibility of using a zKVM to validate CKB transactions, the code's primary task is to replay the transaction scripts in the zkVM guest program, which is the most significant and computationally expensive part of the proving process. Validation checks (such as cellbase maturity) are avoided on purpose to keep the code simple and focused on the core goal.

## Forks

To make the proving process work, we had to make some modifications to the original codebase.

- `ckb-vm` - Created because when `sp1-buiLD` buiLDs the guest into a RISC-V binary, the assembly inside `ckb-vm` uses a `rand` dep, which is problematic for zKVM execution. Also we have a feature that encapsulates `rand` behind the `asm` feature.

- `ckb-vm-contrib/protobuf-ckb-syscalls` - Modified the checks for the data length because the Blake160 script calculates the input length via probings with empty buffers. Thus, even though the length is expected to be N (e.g. 8), we load 0 bytes on purpose. We also fixed a small issue related to `rust-lLD`: since `ckb-std` is pulled as a dependency of `ckb-vm` and defines a `memcpy` symbol, our fork compiles `ckb-std` without the libc feature enabled. This ensures that only the sp1-zkvm `memcpy` symbol exists.

## Script Handling

Apart from "regular" scripts, we identified several special cases that require unique handling:

1. TYPE_ID:
   - We think collecting syscalls traces from these Scripts is unnecessary, because it is handled by the node and consensus rules, therefore it's not a typical on-chain operation.
2. Cellbase:
   - Cellbase transactions have only one cellbase input. They are the first in the block. They cannot be executed, thus they cannot be replayed. We have to validate them with maturity checks.
3. Dao:
   - DAO transactions resolve in two stages. The second stages calculates rates based on block header information. Therefore, we have to load the block headers, too.
4. Scripts containing `spawn` or `exec` syscalls:
   - We only replay the parent trace, because we consider this to be sufficient to prove the entire execution, as well as to avoid deep recursive calls, which couLD violate SP1's memory constraints.

## Assembly Modifications

SP1 and SP1 Hypercube zkVMs enforce strict memory alignment for RISC-V memory-related instructions:

| Instruction         | Required Alignment |
| ------------------- | ------------------ |
| `LH` / `LHU` / `SH` | 2-byte aligned     |
| `LW` / `LWU` / `SW` | 4-byte aligned     |
| `LD` / `SD`         | 8-byte aligned     |

When we execute the CKB-VM inside SP1, it may attempt to perform memory operations, which are not byte-aligned.

To circumvent this contraint, we patched the CKB-VM assembly interpreter to operate on memory on a per-byte level using `LB`/`LBU`/`SB` instructions, which have no alignment requirements.

The instructions, requiring modification, can be grouped into three categories:

1. Load instructions: `LH`, `LHU`, `LW`, `LWU`, `LD`
2. Store instructions: `SH`, `SH`, `SD`

CKB-VM uses little-endian byte order (the least significant byte is stored at the first address). This means we can use these "reconstruction formulas":

```ignore
Value:   0xDEADBEEF

Address     : [A+0]  [A+1]  [A+2]  [A+3]
Content     :  0xEF   0xBE   0xAD   0xDE
Significance:  LSB                  MSB
```

The most significant bit preserves the sign of the value. We can preserve the sign by using `lb` (sign-extending byte load) instead of `lbu` (zero-extending byte load) for the final byte. Thus, for `LW`, we wouLD use a sequence of `lbu`, `lbu`, `lbu`, `lb` instructions.

When SHifted left by 24 bits and OR'd, the sign extension propagates correctly through the upper bits of the 64-bit register.

For example, for the `LW` instruction, we replaced it with:

```asm
lbu    t1, 0(t0)          # Load byte 0 (bits 0-7)
lbu    t2, 1(t0)          # Load byte 1 (bits 8-15)
slli   t2, t2, 8          # SHift left by 8
or     t1, t1, t2         # Combine bytes 0-1
lbu    t2, 2(t0)          # Load byte 2 (bits 16-23)
slli   t2, t2, 16         # SHift left by 16
or     t1, t1, t2         # Combine bytes 0-2
lb     t2, 3(t0)          # Load byte 3 (bits 24-31) - SIGNED
slli   t2, t2, 24         # SHift left by 24
or     RS1, t1, t2        # Final 32-bit value
```

Analogously, we replaced the `SW` instruction with:

```asm
sb     RS2, 0(t0)         # Store bits 0-7
srli   t1, RS2, 8         # SHift right by 8
sb     t1, 1(t0)          # Store bits 8-15
srli   t1, RS2, 16        # SHift right by 16
sb     t1, 2(t0)          # Store bits 16-23
srli   t1, RS2, 24        # SHift right by 24
sb     t1, 3(t0)          # Store bits 24-31
```

To avoid replacing all memory instructions inline, we defined helper macros for each instruction that we have to override:

| Macro                                | Instruction | Size    |
| ------------------------------------ | ----------- | ------- |
| `LOAD16U_UNALIGNED(dest, addr, tmp)` | `LHU`       | 2 bytes |
| `LOAD16S_UNALIGNED(dest, addr, tmp)` | `LH`        | 2 bytes |
| `LOAD32U_UNALIGNED(dest, addr, tmp)` | `LWU`       | 4 bytes |
| `LOAD32S_UNALIGNED(dest, addr, tmp)` | `LW`        | 4 bytes |
| `LOAD64_UNALIGNED(dest, addr, tmp)`  | `LD`        | 8 bytes |
|                                      |             |         |
| `STORE16_UNALIGNED(val, addr, tmp)`  | `SH`        | 2 bytes |
| `STORE32_UNALIGNED(val, addr, tmp)`  | `SW`        | 4 bytes |
| `STORE64_UNALIGNED(val, addr, tmp)`  | `SD`        | 8 bytes |

We also modified the atomic operations:

| Instruction               | Description               |
| ------------------------- | ------------------------- |
| `LR.W` / `LR.D`           | Load-reserved             |
| `SC.W` / `SC.D`           | Store-conditional         |
| `AMOSWAP.W` / `AMOSWAP.D` | Atomic swap               |
| `AMOADD.W` / `AMOADD.D`   | Atomic add                |
| `AMOXOR.W` / `AMOXOR.D`   | Atomic XOR                |
| `AMOAND.W` / `AMOAND.D`   | Atomic AND                |
| `AMOOR.W` / `AMOOR.D`     | Atomic OR                 |
| `AMOMIN.W` / `AMOMIN.D`   | Atomic minimum (signed)   |
| `AMOMAX.W` / `AMOMAX.D`   | Atomic maximum (signed)   |
| `AMOMINU.W` / `AMOMINU.D` | Atomic minimum (unsigned) |
| `AMOMAXU.W` / `AMOMAXU.D` | Atomic maximum (unsigned) |

In SP1, the guest program is always executed single-threaded. This means that the per-byte replacements are effectively atomic.

As a result of this change, each memory-related instruction is replaced with 7-15 instructions. This increases memory latency, requres 1-2 additional regiresters to store the intermediate values, and increases the code size.

However, this option is still preferable to modifying the assembly to aLWays write to and read from aligned memory addresses, which wouLD require additional checks, and wouLD leave empty unutilized regions in memory, which is undesirable, considering CKB-VM and SP1's memory contstraints.
