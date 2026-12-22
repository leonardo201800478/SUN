# Z80-EXEC-BASE — ALU-8 register-source slice

Status: implementation candidate in PR; this document defines only the register-source subset.

## Scope

Implemented in this slice:

- `ADD A,r`, `ADC A,r`, `SUB r`, `SBC A,r`
- `AND r`, `XOR r`, `OR r`, `CP r`
- `INC r`, `DEC r`

Register field values accepted: B=000, C=001, D=010, E=011, H=100, L=101, A=111.

Explicitly not implemented by this slice:

- Source `(HL)` (register field 110)
- Immediate operands `n`
- `INC (HL)` and `DEC (HL)`
- Indexed `(IX+d)` / `(IY+d)` forms
- DAA, NEG, 16-bit arithmetic, rotate/shift, interrupt or HALT/EI/DI semantics

Those opcodes continue to fault as unsupported. This slice does not change the bus adapter or create new memory/I/O cycles.

## Evidence classification

### FACT — ZiLOG primary reference

Source: ZiLOG, *Z80 CPU User's Manual*, document UM008001-1000, official PDF:
https://www.zilog.com/docs/z80/z80cpu_um.pdf

- Table 7, printed pages 60–61: 8-bit arithmetic/logical opcode families and register encodings.
- Printed pages 76–78: status flags S, Z, H, P/V, N and C; arithmetic P/V is overflow, logical P/V is even parity; H is carry/borrow across bit 3; N distinguishes subtraction.
- Printed page 140: `ADD A,r` is one M-cycle / four T-states.
- Printed page 146: `ADC A,r` is one M-cycle / four T-states.
- Printed pages 148–158: SUB/SBC/AND/OR/XOR/CP register forms and their flag effects; CP leaves A unchanged.
- Printed page 160: `INC r` is one M-cycle / four T-states; C is not affected and P/V is set when the pre-increment value is 7Fh.
- Printed page 164: `DEC r` is one M-cycle / four T-states; C is not affected and P/V is set when the pre-decrement value is 80h.

The manual identifies F bits 3 and 5 as unused and says they are not among the six status bits.

### OBSERVATION — implementation policy

- Only the six documented status bits are recomputed.
- F bits 3 and 5 are preserved verbatim. This is a conservative state-preservation policy, not a claim that every Z80 silicon revision preserves those bits.
- Register-source ALU operations and INC/DEC complete at the existing M1 T4 boundary. The documented register forms add no memory M-cycle.
- Snapshot validation accepts only the newly implemented register opcodes at an instruction boundary.

### UNKNOWN — deliberately not inferred

- Silicon-specific behavior of F bits 3 and 5.
- Any undocumented flag behavior not specified by UM008001-1000.
- Timing or semantics for the unimplemented immediate, (HL), IX/IY, prefixed, or interrupt-related forms.

## Flag contract

- ADD/ADC: S, Z, H, overflow P/V, N=0, carry C.
- SUB/SBC/CP: S, Z, H, overflow P/V, N=1, borrow C.
- AND: S/Z, H=1, even parity P/V, N=0, C=0.
- XOR/OR: S/Z, H=0, even parity P/V, N=0, C=0.
- INC/DEC: S/Z/H/PV/N updated as specified; C preserved.
- CP computes subtraction flags without writing A.
- Bits 3 and 5 are preserved as UNKNOWN, not synthesized.

## Required tests

- Discriminating arithmetic cases for carry, borrow, half-carry, signed overflow, zero, sign and parity.
- Carry-in consumption by ADC/SBC.
- Carry preservation by INC/DEC.
- CP leaves A unchanged.
- All seven register encodings accepted for each supported family; code 110 remains unsupported.
- Four-T-state M1 completion with no extra bus cycle.
- Snapshot/restore at M1 T4 yields the same committed result.
- Workspace debug/release tests, fmt, Clippy, diff hygiene, exact-HEAD CI and quality aggregate.

No ROM/BIOS artifacts are required or permitted in the repository.
