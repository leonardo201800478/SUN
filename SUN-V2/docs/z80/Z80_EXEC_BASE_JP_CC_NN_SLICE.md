# Z80-EXEC-BASE — JP cc,nn

**Status:** MERGED via PR #1837.
**Scope:** only the eight unprefixed conditional absolute-jump opcodes. No other control-flow family is included.

## Implemented opcodes

| Opcode | Condition | Relevant flag |
|---|---|---|
| `C2` | NZ | Z = 0 |
| `CA` | Z | Z = 1 |
| `D2` | NC | C = 0 |
| `DA` | C | C = 1 |
| `E2` | PO | P/V = 0 |
| `EA` | PE | P/V = 1 |
| `F2` | P | S = 0 |
| `FA` | M | S = 1 |

The opcode pattern is `11 cc 010`. The low-order target byte is fetched before the high-order byte.

## Evidence classification

- **FACT — ZiLOG UM008011-0816:** `JP cc,nn` loads PC with `nn` when `cc` is true; otherwise execution continues sequentially. The condition encodings and relevant Z/C/PV/S flags are listed in the instruction description (PDF page 263). The instruction takes 3 M-cycles and 10 T-states, `(4,3,3)`, independent of the condition result. Condition bits are not modified.
- **FACT — operand order:** the first `n` byte is the low-order byte of the 16-bit target.
- **INFERENCE — software execution boundary:** the model captures the condition decision as part of the resumable instruction continuation and commits the PC result after the high-byte memory sample. This is a deterministic software boundary; it does not claim an undocumented physical flag-sampling edge or PC latch edge.
- **UNKNOWN:** physical internal microtiming, external pins during any internal interval, and WZ/MEMPTR effects are not promoted by this slice. WZ/MEMPTR is not represented in this V2 CPU state.

Primary reference: [ZiLOG Z80 CPU User Manual UM008011-0816, JP cc,nn](https://www.zilog.com/docs/z80/um0080.pdf#page=277).

## Execution contract

- M1 fetch remains the existing 4-T-state bus transaction.
- Both operand bytes are read through separate memory-read transaction IDs, low byte then high byte.
- Both taken and not-taken paths consume both operand reads and total 10 nominal T-states.
- WAIT suspends either operand read through the existing memory-read contract.
- PC advances with 16-bit wrapping while fetching operands. After the high-byte sample, taken paths load the target; not-taken paths advance past the high byte.
- All flags remain unchanged, including bits not used by the condition.
- The CPU does not own a clock or scheduler. CHRONOS grants each T-state.
- No bus write, I/O operation, device effect, or new bus authorization is introduced.

## Snapshot contract

Snapshot version 8 records the opcode, condition result, instruction address, and low-byte continuation. Restore validates the condition against the captured architectural F state and validates the operand address/phase. Versions 1–7 are rejected; no migration is defined.

## Tests

- All eight conditions, each in taken and not-taken states.
- PC target and sequential continuation.
- 10 T-states on both paths, unchanged flags, and normal refresh progression.
- Snapshot round-trip at low- and high-operand boundaries.
- Rejection when the saved condition result disagrees with the saved F register.
- SMS machine/CHRONOS integration for all 16 cases; separate bus transaction IDs; no pending adapter transaction after the instruction boundary.

## Explicit exclusions

No `JP (HL)`, `JR`, `DJNZ`, `CALL`, `RET`, `RST`, stack behavior, interrupt acceptance, HALT, DD/FD semantics, WZ/MEMPTR state, or SMS I/O authorization is implemented here. `BlockUnresolved`, UNKNOWN classifications, and all existing production device restrictions remain unchanged.

## Final validation and integration

- PR #1837 HEAD: `704e90942144de16e6313603ca373c8f7bdcae68`.
- Squash merge SHA: `59c170609584ffce63c5f881f5fb9e40b2a01ed5`.
- SUN V2 CI [#50314247027](https://github.com/leonardo201800478/SUN/actions/runs/50314247027): SUCCESS — Windows x64 format, Clippy, workspace tests, Release build, documentation hygiene, change-impact classification, R3 source package and quality/unit aggregate PASS.
- R4 bus adversarial probes [#50314246909](https://github.com/leonardo201800478/SUN/actions/runs/50314246909): SUCCESS.
- Post-merge SUN V2 CI [#50314577703](https://github.com/leonardo201800478/SUN/actions/runs/50314577703): SUCCESS on merge SHA.
- CHRONOS/R2 and unrelated ROM-generator jobs reported SKIPPED; they are not counted as PASS.

SKIPPED is not PASS. No gate outside the named CI jobs is promoted by this instruction slice.
