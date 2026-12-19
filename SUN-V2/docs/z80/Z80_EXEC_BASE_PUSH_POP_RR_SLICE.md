# Z80-EXEC-BASE — PUSH/POP rr

**Status:** implementation candidate on branch feat/z80-push-pop-rr-20261219; exact-HEAD CI and final review pending.

## Scope

Implement the four documented base register-pair PUSH encodings and four POP encodings:

| Encoding | Instruction | Pair |
|---|---|---|
| C5 | PUSH BC | BC |
| D5 | PUSH DE | DE |
| E5 | PUSH HL | HL |
| F5 | PUSH AF | AF |
| C1 | POP BC | BC |
| D1 | POP DE | DE |
| E1 | POP HL | HL |
| F1 | POP AF | AF |

IX/IY-prefixed forms and all other stack instructions remain out of scope.

## Evidence classification

### FACT — documented Z80 instruction contract

Primary source: ZiLOG, *Z80 CPU User Manual*, UM008001-1000 / UM008011-0816, PUSH rr and POP rr instruction descriptions.

- PUSH uses three M-cycles and 11 T-states: (5,3,3).
- POP uses three M-cycles and 10 T-states: (4,3,3).
- PUSH decrements SP, writes the high byte, decrements SP again, then writes the low byte.
- POP reads the low byte at SP, increments SP, reads the high byte, then increments SP again.
- rr selects BC, DE, HL or AF.
- The instructions do not affect condition flags.

References:
- https://www.zilog.com/docs/z80/z80cpu_um.pdf
- https://www.zilog.com/docs/z80/um0080.pdf

### INFERENCE — executable software decomposition

- PUSH is represented as M1 (T1–T4), one CPU-local internal obligation T5, then two memory-write M-cycles (T1–T3 each).
- POP is represented as M1 (T1–T4), then two memory-read M-cycles (T1–T3 each).
- SP is updated in the software continuation immediately before each corresponding stack memory cycle or after each POP read sample, following the instruction's documented sequence.
- Each memory write uses the existing MemoryWriteWrDeassert bus-ledger commit contract; each memory read uses the existing MemoryReadT3 sample contract.
- These software continuations do not claim additional electrical pin edges, sub-T-state commit points or undocumented WAIT behavior.

### UNKNOWN — deliberately preserved

- No physical Z80/SMS stack-memory chip acceptance edge is inferred beyond the existing software bus contract.
- The reversibility of committed RAM writes remains UNKNOWN.
- Hardware reset values for SP and stack contents are not inferred; tests use explicit synthetic state.

## Architectural semantics

- PUSH captures the selected 16-bit pair before its internal T5 continuation.
- The high byte is written to SP-1, then the low byte to SP-2; final SP is original SP-2.
- POP reads low from original SP and high from original SP+1; final SP is original SP+2.
- PUSH AF serializes A as the high byte and the full F byte as the low byte.
- POP AF restores A and all eight stored F bits. This preserves F3/F5 as stored state; it does not assert undocumented flag-generation behavior.
- PUSH leaves F unchanged; POP BC/DE/HL leaves F unchanged; POP AF restores the stored F byte without computing new flags.
- All address arithmetic wraps at 16 bits.

## Temporal, bus and snapshot contract

- PUSH: exactly 11 T-states absent WAIT extension; POP: exactly 10 T-states absent WAIT extension.
- T5 of PUSH is a CPU-local CHRONOS obligation; it does not open a bus transaction or advance a device independently.
- Both stack writes/reads use existing resumable bus cycles, transaction identities, typed WAIT samples and receipts.
- Snapshots preserve the captured pair, SP, opcode, PC/R/flags, current bus phase and transaction IDs.
- Snapshot version advances to v13. Versions 1–12 are rejected; no migration is defined.
- Restore validates opcode/pair, stack address, byte value, SP, PC/R, flags, phase and transaction-ID progression.

## Validation

The candidate adds:
- All eight encodings and BC/DE/HL/AF.
- Correct high-first PUSH and low-first POP byte ordering.
- 11-T PUSH and 10-T POP totals.
- Full AF round-trip including F3/F5 storage.
- Snapshot/restore at PUSH internal T5, stack-write and stack-read continuations.
- SMS machine integration through system RAM and CHRONOS, with 21 total ticks for a PUSH/POP round-trip.
- Existing WAIT, exactly-once ledger and BlockUnresolved behavior retained.

## Explicitly out of scope

- PUSH/POP IX/IY, CALL conditional, RET conditional, RST, RETN, RETI, interrupt entry, EX (SP),HL and LD SP,HL.
- Any I/O, mapper, VDP, PSG or device-clock authorization.
- Any claim of complete Z80 instruction coverage, SMS gameplay, snapshot of the complete machine or physical timing.
- ROM/BIOS artifacts.

BlockUnresolved and all existing UNKNOWN classifications remain unchanged.
