# SUN V2 — Operational State — 27/12/2026

**Verified main:** `7bae1c6d96201fe186d1c8823490d45b684fde56`.
**PR #2153:** MERGED (squash).
**Post-merge CI:** #52097172726 — SUCCESS on the exact merge SHA.
**Open production PR:** none. Draft research/independent work remains separate (#2134 YM2413; #2054 PSG probe).

## Z80 — current milestone

**Basic implementation milestone integrated.** E7 is CLOSED only for software profile `SMS1_NTSC_JAPAN`.

- RESET V2: MERGED; CPU snapshot schema v48.
- Interrupt milestones 07A–07E: integrated; SMS1 device authorization remains IM1-only.
- Decoder modularization: BASE, CB, ED and DD/FD classifiers integrated.
- Composite SMS machine/runtime snapshot: PR #2153 MERGED; in-memory/process-local only.

### Seven-space opcode inventory

| Space | Implemented | Remaining classification |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | none in the matrix |
| ED | 78 | 178 undefined/reserved, explicitly unsupported |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | differential probes pending |
| FDCB | 256 | differential probes pending |

Prefix-sequence matrix: 92 entries classified; 12 combined-sequence regressions remain PENDING (repeated prefixes, ED fallback, ignored-prefix EX DE, prefixed HALT and repeated-prefix NOP fallback).

ED probe evidence: `opcode_probe_classifies_every_base_and_ed_byte` enumerates all 256 second bytes and asserts the exact set of 78 implemented encodings. It does not yet assert the exact unsupported complement (178) or empty OtherError set. This is the next targeted production regression. The 178 undefined/reserved encodings are not a request to implement undocumented instructions.

## Snapshot boundary

`SmsMachineSnapshotV1` composes machine-owned CPU/bridge, memory, VDP, PSG, context, pending WAIT/I/O/mapper intent and raster state. `SmsRuntimeSnapshotV1` adds runtime authority and frame-assembler state. It is in-memory/process-local. It is not a disk codec, persistent rewind, complete global CHRONOS coordinator snapshot, external event/replay queue capture, PCM/CPAL, WGPU/Slint or OS state. G5 remains PARTIAL/OPEN.

## Next production sequence

1. Add ED reserved-opcode fail-closed regression and update the opcode TSV/inventory on the same PR.
2. Execute and evaluate E8/ZEXDOC/ZEXALL after this ED check; record exact SHA and distinguish PASS/FAIL/BLOCKED/NOT RUN.
3. Reconcile differential coverage for all seven opcode spaces, including prefix-sequence probes.
4. Continue SMS runtime vertical slice only through operations already authorized by `SMS1_NTSC_JAPAN`.

## Preserved constraints

- CHRONOS remains the unique virtual-time authority; execution is serial and deterministic.
- Software profile remains separate from physical hardware identity.
- No JIT, frame skipping, timing hacks or independent device clocks.
- Preserve UNKNOWNs and selective `BlockUnresolved`.
- PR #2050 remains HOLD; YM2413 is outside the SMS+PSG critical path.
- Never version ROMs/BIOS; no manual commercial-ROM tests before the authorized milestone.
- `SKIPPED`, absent and pending checks are never PASS.
