# Z80-EXEC-BASE — JP (HL)

**Status:** MERGED via PR #1840.
**Scope:** base, unprefixed opcode E9 only.

## Documented instruction

- **Opcode:** `E9`
- **Operation:** `PC ← HL`
- **Timing:** 1 M-cycle, 4 T-states.
- **Flags affected:** none.
- **Bus activity:** the instruction consists of its M1 opcode fetch; no immediate operand, data-memory read, write, or I/O cycle is specified.

Primary reference: [ZiLOG Z80 CPU User Manual UM008011-0816, JP (HL)](https://www.zilog.com/docs/z80/um0080.pdf#page=289), page 275 in the manual's printed numbering.

## Evidence classification

- **FACT — ZiLOG UM008011-0816:** opcode E9; operation `PC ← HL`; one M-cycle / four T-states; no condition bits affected.
- **FACT — existing V2 M1 contract:** opcode sample occurs at T3; refresh/R progression completes in T4. CHRONOS grants each local T-state; CPU does not own a clock.
- **INFERENCE — V2 software boundary:** the model assigns PC from HL when completing the M1 T4 obligation and then emits the instruction boundary. This deterministic software commit does not assert the physical edge at which the silicon samples HL or latches PC.
- **UNKNOWN:** WZ/MEMPTR side effects, undocumented internal behavior, and any physical latch edge not specified by the cited manual remain UNKNOWN and are not modeled.

## Execution contract

- Execute only when the active M1 prefix is the base prefix and opcode is E9.
- Complete the existing M1 T1/T2/T3/T4 path; preserve WAIT handling and the single opcode-fetch transaction.
- At M1 completion, assign `PC = HL`; do not increment the already selected target.
- Preserve HL, all flags, A, alternate registers, IX/IY, interrupt state and other architectural state.
- Preserve normal refresh behavior: one M1 refresh progression.
- Emit `InstructionBoundary { opcode: 0xE9 }` immediately after the M1; no operand transaction or CPU-local extra T-state.
- No change to snapshot layout/version 8; add E9 to the valid instruction-boundary opcode set.

## Tests

- Targets `0000`, `1234`, and `FFFF`, including the PC wrap boundary at opcode fetch.
- PC becomes exactly HL; HL and F remain unchanged.
- R advances once under the existing M1 rule.
- Snapshot/restore at M1 T4 and at the instruction boundary.
- Exactly four T-states through SMS machine/CHRONOS.
- Exactly one terminal M1 adapter transaction, no pending transaction, and no operand bus cycle.

## Explicit exclusions

No `JP (IX)` / `JP (IY)`; DD/FD prefix semantics remain unsupported. No `JR`, `DJNZ`, `CALL`, `RET`, `RST`, stack, interrupt, HALT, WZ/MEMPTR, or SMS I/O authorization. No production CHRONOS, bus adapter, VDP, PSG, memory map, or device code change. `BlockUnresolved` and existing UNKNOWNs remain unchanged. No ROM/BIOS added.

## Validation

Do not merge until the final PR HEAD has applicable Windows x64 workspace format, Clippy `-D warnings`, workspace tests, Release build, documentation patch hygiene, change-impact classification, R3 exact-source package, quality/unit aggregate and R4 bus adversarial probes PASS. SKIPPED is not PASS. Review and CI must reference the exact final PR HEAD.

## Final validation and integration

- PR #1840 HEAD: `6f56f1076fa1e001eb17e9329b850e7594e4dd4e`.
- Squash merge SHA: `caa0e28c9df9affedb335a607e7fbf51a6df189a`.
- SUN V2 CI [#50315888766](https://github.com/leonardo201800478/SUN/actions/runs/50315888766): SUCCESS — Windows x64 format, Clippy, workspace tests, Release build, documentation hygiene, change-impact classification, R3 source package and quality/unit aggregate PASS.
- R4 bus adversarial probes [#50315888965](https://github.com/leonardo201800478/SUN/actions/runs/50315888965): SUCCESS.
- Post-merge SUN V2 CI [#50316313333](https://github.com/leonardo201800478/SUN/actions/runs/50316313333): SUCCESS on merge SHA.
- CHRONOS/R2, diagnostic ROM generator, V1 legacy and unrelated workflow checks reported SKIPPED; they are not counted as PASS.

SKIPPED is not PASS. No gate outside the named CI jobs is promoted by this instruction slice.
