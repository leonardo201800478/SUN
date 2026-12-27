# SUN V2 — Operational State — 27/12/2026

**Verified main:** `371e07648a7888c4db63013f4f315a9b6adb33a4` — PR #2152 squash merge.  
**Post-merge CI:** #52064238127 — SUCCESS on that exact SHA.  
**Active production candidate:** `feat/sms-machine-composite-snapshot-v1-20261227`.  
**Candidate tip observed:** `5bbd449001600b9317b2c32381b71eaf9c297bee` (documentation update; compare reports 17 commits ahead of main, 0 behind).  
**PR:** not yet opened at the time of this record.  
**Candidate CI:** NOT RUN / no workflow runs or commit statuses found for the candidate tip.

## Snapshot composite — candidate state

- **IMPLEMENTED:** `SmsMachineSnapshotV1` in `crates/sms-machine/src/snapshot.rs`.
- **IMPLEMENTED:** `SmsRuntimeSnapshotV1` in `crates/sms-runtime/src/snapshot.rs`.
- **IMPLEMENTED:** integration of the merged `SmsMemorySnapshot` v1, bridge/Z80 snapshot, VDP v2 and PSG v1 snapshots.
- **IMPLEMENTED:** machine context identity, controller port 3F, active instruction, WAIT sample/cursor, raster cursor/last boundary/software raster driver, pending I/O authorizations, pending mapper-write intent and receipt.
- **IMPLEMENTED:** runtime context-authority state, sprite-limit mode, partial frame assembler and pending completed frame.
- **IMPLEMENTED:** mapper-write reauthorization through the memory generation fence; the old opaque mapper credential is not restored.
- **TESTS PRESENT:** 4 machine snapshot tests and 5 runtime snapshot tests in the candidate modules.
- **VALIDATED:** PENDING. No CI run is associated with the candidate tip.
- **MERGED:** PENDING.

## Review limits to close before merge

- Explicit composed restore tests for pending WAIT sample/cursor are still needed.
- Explicit composed restore tests for pending I/O read/write authorization are still needed.
- Validate malformed pending transaction/cursor combinations and atomic rejection at the machine boundary.
- The current candidate tests cover DD-prefix continuation and one pending mapper-write reauthorization path; do not generalize those results to every Z80 prefix, transaction type or external side effect.
- Runtime tests cover synthetic partial-frame continuation and a pending completed frame, not hardware-timed full-frame execution.
- The snapshot is in-memory and process-local. It does not capture external event/replay queues, PCM/audio queues, CPAL, WGPU, Slint or OS input state. It is not disk persistence, a byte codec, rewind or a complete G5 replay contract.

## Next production sequence

1. Finish the candidate review and add missing discriminating tests.
2. Open one production PR against `main`.
3. Run exact-HEAD workflows; diagnose and fix failures on the same branch.
4. Merge only after all applicable required checks PASS; confirm post-merge CI on the merge SHA.
5. Continue Z80 closure: reconcile BASE/CB/ED/DD/FD/DDCB/FDCB opcode spaces; then E8/ZEXDOC/ZEXALL and BUSREQ/BUSACK according to prerequisites. E7 remains CLOSED only for `SMS1_NTSC_JAPAN`.
6. Continue the SMS vertical slice only through operations already authorized by the software-compatibility profile. Preserve UNKNOWNs and `BlockUnresolved`.

## Preserved constraints

- CHRONOS remains the unique virtual-time authority; execution is serial and deterministic.
- Software profile `SMS1_NTSC_JAPAN` remains separate from physical hardware identity.
- No JIT, frame skipping, timing hacks, or independent device clocks.
- PR #2050 remains HOLD; PR #2134 YM2413 remains outside the SMS+PSG critical path.
- Never version ROMs/BIOS. No manual ROM/BIOS tests before the authorized milestone.
- `SKIPPED`, absent and pending checks are never PASS.

