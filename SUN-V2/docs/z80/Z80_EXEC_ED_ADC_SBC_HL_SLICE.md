# Z80-EXEC-ED — ADC/SBC HL,ss

**Status:** implementation candidate on branch `feat/z80-adc-sbc-hl-20261219`; exact-HEAD CI and final review pending.

**Base:** main after PR #1866 (PUSH/POP) merge SHA `a424a452af30b2f8f2a9487c844bc3820a7b50ef`.

## Scope

Implement the eight ED-prefixed opcodes:

| Instruction | Opcode | Source pair |
|---|---:|---|
| ADC HL,BC | ED 4A | BC |
| ADC HL,DE | ED 5A | DE |
| ADC HL,HL | ED 6A | HL |
| ADC HL,SP | ED 7A | SP |
| SBC HL,BC | ED 42 | BC |
| SBC HL,DE | ED 52 | DE |
| SBC HL,HL | ED 62 | HL |
| SBC HL,SP | ED 72 | SP |

## Evidence classification

### FACT — documented instruction contract

Primary source: ZiLOG, *Z80 CPU User's Manual*, UM008001-1000, entries **ADC HL,ss** and **SBC HL,ss**.

- Both instructions take 15 T-states across four M-cycles: `4,4,4,3`.
- `ss` selects BC, DE, HL or SP.
- ADC uses the incoming carry flag; SBC uses the incoming carry as borrow.
- Documented flags are S, Z, H, P/V, N and C.
- ADC sets N=0; SBC sets N=1. H is carry/borrow across bit 11; C is carry/borrow across bit 15.

Reference: https://www.zilog.com/docs/z80/z80cpu_um.pdf

### INFERENCE — executable software decomposition

- The two ED opcode bytes are fetched as two M1 cycles (four T-states each).
- The remaining seven T-states are represented as CPU-local internal obligations T9–T15, corresponding to the documented final two M-cycles (4T and 3T).
- HL and documented flags are committed at the final T15 continuation boundary.
- The seven internal T-states do not create memory, I/O, mapper or device transactions.
- This decomposition is a deterministic software model of the documented total timing. It does not assert physical pin levels, internal micro-operations, or a silicon latch edge.

### UNKNOWN — deliberately preserved

- F3/F5 behavior for these 16-bit operations is not asserted; the model preserves their prior values deterministically.
- WZ/MEMPTR effects and the physical sub-T-state commit edge remain UNKNOWN.
- No undocumented flag behavior or physical bus phase is inferred.

## Arithmetic and flags

- ADC: `HL + ss + C_in`, modulo 16 bits.
- SBC: `HL - ss - C_in`, modulo 16 bits.
- S and Z derive from the 16-bit result.
- H derives from carry/borrow across bit 11.
- P/V derives from signed overflow.
- N is cleared for ADC and set for SBC.
- C derives from carry/borrow across bit 15.
- F3/F5 are preserved from the previous flags state; this is a deterministic model policy, not a FACT about silicon.

The source pair and original HL are captured after the second M1. Neither source nor destination is mutated during T9–T15; HL and flags are published together at the final continuation boundary.

## Temporal and snapshot contract

- Two M1 fetches consume eight T-states and increment R twice.
- Seven CPU-local internal T-states consume the remaining seven T-states; total is exactly 15.
- WAIT on either M1 uses the existing M1 WAIT/resume path. Internal T-states do not accept bus samples.
- Snapshot version advances to v14. Internal phases T9–T15 validate opcode/pair, original HL, source pair, computed result, result flags, PC/R and transaction IDs.
- Versions 1–13 are rejected; no migration is defined.
- SMS integration exercises `ED 4A` through CHRONOS: two opcode fetches, seven internal T-states, no additional adapter transactions.

## Validation matrix

- All eight opcodes and all four source-pair selectors.
- ADC carry-in, carry-out, half-carry and signed overflow.
- SBC borrow-in, borrow-out, half-borrow and signed overflow.
- S/Z/N behavior and deterministic preservation of F3/F5.
- Exact 15-T duration, PC+2 and two R increments.
- Snapshot/restore and corrupted-result rejection at every T9–T15 boundary.
- WAIT/resume on the second M1 without repeating prefix fetch or R/PC increments.
- SMS machine/CHRONOS integration with adapter terminality.

## Explicitly out of scope

- 8-bit ADC/SBC families, CP, DAA and remaining ALU instructions.
- EX/EXX, LD SP,HL, conditional CALL/RET, RST, interrupts/NMI/HALT.
- WZ/MEMPTR changes, undocumented F3/F5 behavior and physical pin-level timing.
- I/O, mapper, VDP, PSG, YM2413, gameplay or compatibility claims.
- ROM/BIOS artifacts and new dependencies.

`BlockUnresolved`, UNKNOWN classifications and all existing operation authorizations remain unchanged.
