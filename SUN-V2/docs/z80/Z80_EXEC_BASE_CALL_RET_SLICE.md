# SUN V2 — Z80 EXEC BASE: CALL nn / RET

**Status:** implementation candidate in PR #1863; not merged until applicable checks PASS.
**Branch:** `feat/z80-call-ret-20261219`
**Base:** `bdaa969570b26c66c2f00d203068514cce1cad23`
**Architecture:** R5 / Model F; serial execution; CHRONOS owns common time.

## 1. Scope

Implement only the unconditional base opcodes:

- `CALL nn` — `0xCD`
- `RET` — `0xC9`

No conditional CALL/RET, PUSH/POP, RST, interrupt acceptance, HALT, I/O authorization, mapper writes or VDP/PSG effects are included.

## 2. Evidence and timing

**FACT — ZiLOG UM008001-1000:** CALL nn is five M-cycles / 17 T-states with the documented lengths `4,3,4,3,3`. RET is three M-cycles / 10 T-states with lengths `4,3,3`. CALL pushes the return address high byte before the low byte; RET reads low before high.

Reference: [ZiLOG Z80 CPU User Manual](https://www.zilog.com/docs/z80/z80cpu_um.pdf), sections `CALL nn` and `RET`.

**FACT — architectural result:** CALL reads the 16-bit target little-endian, pushes the PC following the operand bytes, and transfers PC to the target. RET pops the little-endian return address and advances SP by two.

**OBSERVATION — existing core contract:** the core already represents a no-bus T4 continuation for the INC/DEC (HL) read/modify/write path.

**HYPOTHESIS / MODEL CONVENTION — CALL M3 T4:** this slice reuses that continuation for the fourth T-state in CALL's 4T high-address operand M-cycle. The manual establishes the M-cycle length, but this slice does not establish the physical pin state or a silicon bus-completion edge during T4. The no-bus representation is deterministic software behavior, not a FACT about the die.

## 3. Deterministic model boundaries

- CALL reads low and high target bytes in separate memory transactions.
- The high-address read remains open through its fourth T-state; its bus transaction completes at T4.
- At the transition to the first stack write, SP is decremented once and the high return byte is written at the resulting address.
- After the first write commits, SP is decremented again and the low return byte is written at the resulting address.
- RET reads the low byte at SP, increments SP at the read sample boundary, then reads the high byte at the incremented SP and increments SP again at its sample boundary.
- PC is committed to the CALL target after the low-byte stack write commits; RET commits PC after the high-byte stack sample.

These are deterministic software commit boundaries that preserve the documented operation order. They are **not** claims about an undocumented sub-T-state SP/PC edge.

## 4. State, WAIT and snapshots

- CALL and RET preserve F; R advances once for the M1 fetch.
- Memory reads/writes use the existing typed sample, WAIT and commit-receipt contracts.
- Snapshot v12 records CALL operand continuation, M3 T4 pending state, both stack writes, and RET low/high stack reads.
- Restore validates transaction IDs, operand/stack addresses, payload bytes, SP, sequential/target PC, flags and refresh state.
- Versions v1–v11 are rejected; no migration is defined.
- WZ/MEMPTR, undocumented internal state and interrupt acceptance during these sequences remain UNKNOWN/out of scope.

## 5. SMS machine integration

The integration test runs CALL followed by RET through `SmsMachine::step_tstate`, CHRONOS, the Z80 bus adapter and bounded system RAM. The synthetic stack occupies `CFFF/CFFE`. The round trip validates 17T + 10T, PC restoration and SP restoration.

The machine continues to block stack writes outside the supported system-RAM window. This slice does not authorize mapper/cartridge writes or any SMS I/O.

## 6. Validation plan

- [ ] CALL nominal 17T and high-then-low stack write order.
- [ ] RET nominal 10T and low-then-high stack read order.
- [ ] CALL high-write WAIT and snapshot/restore without repeating SP decrement.
- [ ] SMS machine CALL→RET round trip through system RAM.
- [ ] Snapshot mutation rejection for invalid IDs, addresses, SP, PC and payload.
- [ ] Rustfmt, Clippy `-D warnings`, workspace tests, Release, `git diff --check`.
- [ ] Applicable CI checks PASS on exact final PR HEAD; SKIPPED is not PASS.

**Non-claim:** this slice does not establish complete Z80 compatibility, SMS gameplay, physical edge timing, VDP/PSG clock integration or G5 composite snapshot/replay.
