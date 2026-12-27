# SUN V2 — Operational State — 27/12/2026

**Main após PR #2155:** `e1030e03e6dd2dfafdeced818a3749520014881c`.
**CI pós-merge da PR #2155:** #52101514461 — SUCCESS no SHA exato.
**PR #2153:** MERGED (squash); CI pós-merge #52097172726 SUCCESS.
**PR #2154:** MERGED (squash); CI pós-merge #52100242407 SUCCESS.
**PR #2155:** MERGED (squash); CI pós-merge #52101514461 SUCCESS.

**Open production PR:** none yet; candidate branch `test/z80-e8-zexdoc-harness-20261227` is being prepared. Draft research/independent work remains separate (#2134 YM2413; #2054 PSG probe). Draft research/independent work remains separate (#2134 YM2413; #2054 PSG probe).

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

ED regression (PR #2155): VALIDATED/MERGED; post-merge CI #52101514461 SUCCESS. The probe asserts all 256 second bytes, the exact set of 78 implemented, the complement of 178 as `EXPECTED_UNSUPPORTED` and empty `ed_other`. A dedicated test verifies each reserved encoding faults after two M1 cycles (8T), preserves the two-fetch PC/R state and produces no memory/I/O side effect or completed instruction. The 178 undefined/reserved encodings are not a request to implement undocumented instructions.

## Snapshot boundary

`SmsMachineSnapshotV1` composes machine-owned CPU/bridge, memory, VDP, PSG, context, pending WAIT/I/O/mapper intent and raster state. `SmsRuntimeSnapshotV1` adds runtime authority and frame-assembler state. It is in-memory/process-local. It is not a disk codec, persistent rewind, complete global CHRONOS coordinator snapshot, external event/replay queue capture, PCM/CPAL, WGPU/Slint or OS state. G5 remains PARTIAL/OPEN.

## Next production sequence

1. E8 CPU-only harness (PR #2156) IMPLEMENTED; ZEXDOC/ZEXALL ignored tests verify official SHA-1 and all 79 CRC groups.
2. E8 execution remains NOT RUN until local v0.21 ROM files are supplied and SHA-1 verified; execute ZEXDOC first, then ZEXALL.
3. Close 12 combined-prefix regressions in the 92-row prefix sequence matrix.
4. Reconcile differential coverage for all seven opcode spaces, then continue the SMS runtime vertical slice only through operations authorized by `SMS1_NTSC_JAPAN`.

## Preserved constraints

- CHRONOS remains the unique virtual-time authority; execution is serial and deterministic.
- Software profile remains separate from physical hardware identity.
- No JIT, frame skipping, timing hacks or independent device clocks.
- Preserve UNKNOWNs and selective `BlockUnresolved`.
- PR #2050 remains HOLD; YM2413 is outside the SMS+PSG critical path.
- Never version ROMs/BIOS; no manual commercial-ROM tests before the authorized milestone.
- `SKIPPED`, absent and pending checks are never PASS.
