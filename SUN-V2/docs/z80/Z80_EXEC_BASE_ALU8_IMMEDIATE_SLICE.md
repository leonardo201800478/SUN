# Z80-EXEC-BASE — ALU-8 immediate operand slice

Status: implementation candidate in PR; extends the previously merged register-source slice.

## Scope

Implemented immediate forms:

| Opcode | Instruction |
|---|---|
| C6 | ADD A,n |
| CE | ADC A,n |
| D6 | SUB n |
| DE | SBC A,n |
| E6 | AND n |
| EE | XOR n |
| F6 | OR n |
| FE | CP n |

The immediate byte is fetched from the address immediately following the opcode. The M1 fetch completes first; the operand is then read through the existing memory-read T1/T2/T3 state machine. WAIT remains externally sampled and snapshot/restore preserves the read purpose, transaction identity and phase.

Not implemented here: source (HL), INC/DEC (HL), indexed IX/IY operands, DAA/NEG, 16-bit arithmetic, rotate/shift, IRQ/NMI, HALT/EI/DI.

## Evidence classification

### FACT — ZiLOG primary reference

Source: ZiLOG, *Z80 CPU User's Manual*, UM008001-1000:
https://www.zilog.com/docs/z80/z80cpu_um.pdf

- The 8-bit arithmetic group begins on printed page 140.
- ADD A,n is listed on printed page 142; the immediate form is 2 M-cycles / 7 T-states (4+3).
- ADC A,n is listed in the ADC description on printed page 146; the immediate form is 2 M-cycles / 7 T-states (4+3).
- SUB n, SBC A,n, AND n, XOR n, OR n and CP n are described in the same 8-bit arithmetic group, printed pages 148–158; the immediate form uses the opcode-fetch M1 plus an operand memory-read M-cycle.
- The documented status flags are S/Z/H/P/V/N/C; P/V is overflow for arithmetic and even parity for logical operations.

### OBSERVATION — implementation

- M1 T4 advances PC to the immediate byte and creates a MemoryRead purpose carrying the exact ALU opcode.
- The operand is sampled only at the existing MemoryRead T3 boundary; A/F are updated at that sample.
- Nominal path is M1 (4 T) + operand read (3 T) = 7 T-states. External WAIT extends the existing read cycle; no new WAIT phase or bus timing is invented.
- Snapshot/restore during asserted WAIT resumes with the same release observation and operand sample as uninterrupted execution.
- Snapshot contract advances to version 2 because the pending execution state adds the Alu8Immediate purpose; version 1 snapshots are rejected and no cross-version migration is defined.
- Snapshot restore validates both the immediate opcode and the pending operand address.
- InstructionBoundary restore accepts the completed immediate ALU opcode.

### UNKNOWN — deliberately not inferred

- F bits 3 and 5 are described as unused by the manual; the implementation preserves them verbatim. No silicon-specific X/Y behavior is claimed.
- Any undocumented behavior for (HL), IX/IY, or other addressing modes remains UNKNOWN until its own evidence and tests exist.

## Flag contract

Uses the same ALU primitive as the register-source slice:

- ADD/ADC: S, Z, H, overflow P/V, N=0, C.
- SUB/SBC/CP: S, Z, H, overflow P/V, N=1, borrow C.
- AND: S/Z, H=1, even parity P/V, N=0, C=0.
- XOR/OR: S/Z, H=0, even parity P/V, N=0, C=0.
- CP computes subtraction flags without writing A.
- F bits 3 and 5 remain preserved as UNKNOWN.

## Required tests

- All eight immediate opcodes with discriminating flag vectors.
- M1 + operand memory read path, PC/R updates and nominal seven T-state boundary.
- Unsupported (HL) and INC/DEC (HL) forms remain explicit UnsupportedOpcode.
- Snapshot/restore during asserted WAIT; same WAIT release, sample, flags and final state as uninterrupted execution.
- Invalid snapshot with an operand address inconsistent with PC is rejected.
- Workspace debug/release tests, fmt, Clippy, diff hygiene, exact-HEAD CI and quality aggregate.

No ROM/BIOS artifacts are required or permitted in the repository.
