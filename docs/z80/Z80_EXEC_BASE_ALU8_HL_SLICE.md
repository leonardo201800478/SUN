# Z80-EXEC-BASE — ALU-8 memory source through (HL)

Status: merged in PR #1830; coverage follow-up PR #1831 is also merged. This document records only the eight ALU operations with memory source (HL).

## Scope

Implemented opcodes:

| Opcode | Instruction |
|---|---|
| 86 | ADD A,(HL) |
| 8E | ADC A,(HL) |
| 96 | SUB (HL) |
| 9E | SBC A,(HL) |
| A6 | AND (HL) |
| AE | XOR (HL) |
| B6 | OR (HL) |
| BE | CP (HL) |

The byte is read from the 16-bit address held in HL. M1 completes first; the existing memory-read T1/T2/T3 state machine then performs the operand read. No memory write is part of this slice.

INC/DEC (HL) is implemented separately in [Z80_EXEC_BASE_INC_DEC_HL_SLICE.md](Z80_EXEC_BASE_INC_DEC_HL_SLICE.md). Indexed IX/IY operands, DAA/NEG, 16-bit arithmetic, rotate/shift, IRQ/NMI, HALT/EI/DI remain outside this slice.

## Evidence classification

### FACT — documented instruction contract

Source: ZiLOG, *Z80 CPU User's Manual*, UM008001-1000:
https://www.zilog.com/docs/z80/z80cpu_um.pdf

- The 8-bit arithmetic/logical group documents the eight operations with register-indirect memory source.
- The memory-source form consists of opcode fetch plus one memory-read M-cycle; the nominal total is 7 T-states (4+3).
- Status flags are S/Z/H/P/V/N/C. P/V represents overflow for arithmetic and even parity for logical operations.

### OBSERVATION — implementation

- M1 T4 advances PC past the opcode, captures the current HL address into a pending MemoryRead and records the exact opcode in Alu8IndirectHl.
- The memory byte is sampled only at MemoryRead T3; A/F are updated at that sample.
- The memory-read path preserves the existing WAIT observation and transaction identity contract. WAIT extends the existing read cycle; no new WAIT phase or bus boundary is invented.
- `MemoryReadT3` remains the existing software sample boundary and retains its prior INFERENCE classification; this slice does not promote it to a physical FACT or infer an electrical sampling edge.
- Snapshot v3 preserves the pending purpose, opcode, address, transaction identity and phase. Restore validates that the opcode belongs to the supported (HL) ALU set and that the pending address equals the snapshot's HL register.
- Versions 1 and 2 are rejected. No cross-version migration or composite SMS snapshot/G5 support is claimed.
- The instruction completes after M1 (4 T) + memory read (3 T) = 7 nominal T-states, excluding externally asserted WAIT extension.

### UNKNOWN — deliberately not inferred

- F bits 3 and 5 remain preserved verbatim; no silicon-specific X/Y behavior is claimed.
- INC/DEC (HL) timing and read-modify-write commit semantics are outside this slice.
- Indexed IX/IY forms and undocumented flag behavior remain UNKNOWN.

## Flag contract

The same ALU primitive used by register-source and immediate forms is reused:

- ADD/ADC: S, Z, H, overflow P/V, N=0, C.
- SUB/SBC/CP: S, Z, H, overflow P/V, N=1, borrow C.
- AND: S/Z, H=1, even parity P/V, N=0, C=0.
- XOR/OR: S/Z, H=0, even parity P/V, N=0, C=0.
- CP computes subtraction flags without writing A.
- ADC/SBC consume the incoming carry.
- F bits 3 and 5 remain preserved as UNKNOWN.

## Required tests

- All eight (HL) ALU opcodes with discriminating flag vectors, including explicit carry/borrow, half-carry/half-borrow, overflow, zero, parity-even/parity-odd and CP-no-write cases.
- F3/F5 preservation for all eight operations with all four combinations of the two bits.
- Memory read address equals the pre-sample HL value.
- M1 + memory-read path, PC/R updates and nominal seven T-state boundary.
- WAIT assert/release, multiple consecutive Tw samples, and snapshot/restore with continuation identical to uninterrupted execution.
- Invalid snapshots with mismatched HL address or unsupported ALU opcode are rejected.
- INC/DEC (HL) remains explicitly unsupported.
- Workspace debug/release tests, fmt, Clippy, diff hygiene, exact-HEAD CI and R4 bus probes.

No ROM/BIOS artifacts are required or permitted in the repository.
