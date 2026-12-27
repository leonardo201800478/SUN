# VDP-SMS1-001 — SMS1 VDP implementation status and acceptance boundaries

**Target:** SMS1 / Sega 315-5124, first software profile SMS1 NTSC Japan
**Original PR branch base:** 0cda9eb2a6893a733945e88dda8d79debb255748

**Latest main audited on 21/12/2026:** f91e10c75a62fa88eb5c32029a9ff246b7b52cd1 (merge PR #1960)
**Architecture:** R5 / Model F approved; initial execution is serial and CHRONOS-owned
**Status:** **PARTIALLY IMPLEMENTED — NOT COMPLETE / NOT GAMEPLAY-READY**

This document supersedes the original scope-only status below. It distinguishes the implemented device-state and static-rendering capabilities from the missing production I/O, autonomous raster progression, interrupt delivery, and composed frame pipeline. An implemented API or passing unit test is not evidence of hardware-level timing.

## 1. Executive disposition

The SUN V2 SMS1 VDP is not an empty stub. The current code contains:

- a deterministic SMS1 device-state core for registers, VRAM, CRAM, control/data ports, read buffer, status flags, and line-counter state;
- a pure VCounter sequence mapping for explicit region, display mode, and line index;
- pure SMS1 Mode 4 background and sprite scanline renderers, a scanline compositor, static 192-line frame composition, and RGB8 conversion;
- a CHRONOS-authorized external scanline-boundary dispatch path in `sun-sms-machine`;
- a typed, device-local, in-memory VDP snapshot.

However, the VDP does **not** autonomously advance from elapsed CHRONOS time. The machine does not generate raster events, does not have an accepted VDP clock ratio/phase/epoch/reset alignment, and does not integrate production Z80 I/O or deliver VDP IRQ to the CPU. Static rendering is not a temporally produced frame and cannot represent mid-frame writes.

**Acceptance decision:** keep the VDP open. Do not label it complete, do not enable uncharacterized production operations, and do not infer timing. Preserve `BlockUnresolved` and every UNKNOWN.

## 2. Implemented capabilities

| Area | Current implementation | Status and boundary |
|---|---|---|
| SMS1 port decode | A7/A6/A0 decode with mirrored data/control ports | IMPLEMENTED in device core; not a production Z80 I/O route |
| Control command | First-byte latch, second-byte address/code, commands 0–3 | IMPLEMENTED as an operation-local state transition |
| VRAM data path | Buffered reads, read-ahead, writes, 14-bit wrap | IMPLEMENTED in device core |
| CRAM data path | 32-byte SMS CRAM window and six-bit stored values | IMPLEMENTED in device core |
| Registers | R0–R10 storage and register-write command | IMPLEMENTED as register state; not all raster-visible latch behavior is modeled |
| Status | Frame, overflow and collision bits; destructive status read; lower bits unknown | IMPLEMENTED for documented logical flags; bits 4–0 and electrical bus drive remain UNKNOWN |
| IRQ source state | VINT/HINT pending flags and R0/R1 enable gating | IMPLEMENTED inside VDP state; not delivered to Z80 in production |
| Line counter | Caller-supplied logical scanline transition, decrement/reload and frame flag | IMPLEMENTED as line-level transition; no HPos/sub-line phase |
| VCounter | Pure sequence mapping for NTSC 192/224 and PAL 192/224/240 | IMPLEMENTED as a pure mapping; no live port read or current-line authority |
| Background | SMS1 Mode 4, 256 pixels × 192 lines, tile planes, palette selection, flips, priority, scroll and backdrop | IMPLEMENTED as stable-state scanline rendering |
| Sprites | SMS1 Mode 4 SAT selection and scanline pixel composition, 8×8 and 8×16 | IMPLEMENTED as stable-state scanline rendering; horizontal zoom selection remains BlockUnresolved |
| Composition | Background/sprite priority and per-line palette-index output | IMPLEMENTED |
| RGB conversion | SMS1 CRAM palette conversion and static RGB8 frame result | IMPLEMENTED as pure conversion |
| Raster dispatch | Caller supplies identity, frame/line and MachineTime; CHRONOS must select and reach the exact external boundary before dispatch | PARTIAL integration; no autonomous event producer or profile-derived schedule |
| Snapshot | `SmsVdpSnapshotV1` captures VDP-owned mutable state and validates before restore | IMPLEMENTED in memory, device-local only |

Relevant code:
- [VDP device-state core](../../crates/sms-vdp/src/lib.rs)
- [Background/static frame renderer](../../crates/sms-vdp/src/render.rs)
- [Sprite renderer/compositor](../../crates/sms-vdp/src/render/sprites.rs)
- [CHRONOS raster dispatch](../../crates/sms-machine/src/raster_dispatch.rs)
- [SMS machine composition root](../../crates/sms-machine/src/lib.rs)

## 3. Temporal and bus integration gaps

### 3.1 Raster clock and phase — NOT IMPLEMENTED / BLOCKED

`SmsMachine::run_until_vdp_line_boundary` can run the currently supported CPU/PSG path up to a line boundary that an external owner has already placed on the CHRONOS timeline. Dispatch checks identity, generation, exact current time, CHRONOS selection, causal ties, and frame/line order before mutating VDP line state.

This is a guarded dispatch mechanism, not an autonomous raster clock. The VDP does not currently:

- derive or schedule line boundaries from elapsed virtual time;
- establish VDP input/pixel clock domains or a rational VDP/Z80 relationship for the selected physical profile;
- establish line-start epoch, phase, reset alignment, or the relation between pixel phase and Z80 T-states;
- model HPos or sub-line event ordering;
- perform dot-level fetch arbitration for tile, bitplane, SAT, sprite pattern, VRAM or CRAM;
- autonomously publish frames or status changes independent of CPU execution.

The operational record keeps the VDP/Z80 phase, pixel phase, line-start epoch, reset alignment, candidate board clock and ASIC revision UNKNOWN. A nominal ratio reported for another documented profile is not sufficient to configure the candidate board. Do not add a guessed 228-T-state line scheduler or import a reference emulator's HPos as physical truth.

### 3.2 Production I/O and operation-local boundaries

R5 Model F approves an operation-local software compatibility event for the bounded VDP operations accepted by R4-N02. For the tested scope, a completed I/O write can be treated as one atomic compatibility operation without claiming a physical 315-5124 WR acceptance edge.

This architectural decision does **not** mean production I/O is enabled. The current production authorization registry is empty; `SmsMachine` keeps production `IoRead`/`IoWrite` blocked. The VDP's `read_port`/`write_port` APIs are device-state methods called only after a caller-established sample/commit boundary. The production Z80 I/O path and its exact bus integration remain pending the applicable G2/SMS-IO-001 work.

Do not:
- infer a generic Z80 memory-write boundary for VDP I/O;
- treat Mesen2's pending slot, MAME's callback, or ares's handler as a physical ASIC edge;
- silently enable untested operations or aliases;
- replace `BlockUnresolved` with a guessed callback timestamp.

### 3.3 Interrupts and counters

The VDP can maintain frame/line pending flags and expose an IRQ-line predicate. The line event returns whether the VDP's logical IRQ output is asserted after the transition. This does not implement the complete CPU-side interrupt path.

Production VDP-to-Z80 INT delivery, CPU sampling, device-side acknowledge semantics and end-to-end interrupt service remain unimplemented or blocked in the SMS runtime. The pure VCounter function is not a live VCounter port. HCounter sampling, TH latch phase, HBlank sub-phase and CPU-visible HCounter behavior are not established by this V2 implementation.

### 3.4 Sprite status and raster visibility

The static sprite renderer computes line-local collision and overflow observations. The VDP exposes an explicit latch method to transfer those observations into sticky status flags, but the caller must choose the visibility boundary. The static renderer itself does not advance time or mutate status.

Consequently, the current implementation does not establish a dot-accurate collision pipeline, physical overflow-flag phase, or sprite pattern fetch schedule. SMS1 horizontal sprite zoom selection explicitly returns `BlockUnresolved` when an intersecting sprite makes that unresolved rule relevant.

### 3.5 Snapshot and frame publication

The VDP snapshot preserves the fields owned by the VDP crate. It is not a serialized codec, a composite `SmsMachine` snapshot, a bus transaction/effect ledger, or an exactly-once machine replay guarantee. The raster cursor and external boundary producer are not a complete persisted raster schedule.

The static RGB8 frame API returns a pure result from one stable VDP state. It does not publish a host framebuffer, establish frame pacing, represent mid-frame writes, or demonstrate a working game session.

## 4. Evidence already available

### 4.1 Production-code evidence

- PR #1903 integrated the SMS1 Mode 4 background scanline renderer. Its validated CI included the workspace and Release checks and 14 new VDP tests.
- PR #1904 integrated the SMS1 Mode 4 sprite renderer and background/sprite compositor, with 16 synthetic tests and applicable CI checks.
- The current source exposes the static frame and RGB conversion path, plus the guarded CHRONOS line-boundary dispatch described above.
- The VDP device-state snapshot is typed and validates schema/address/command code before restore mutation.

These results prove the named software implementations and tests, not autonomous raster accuracy, full ROM compatibility, or physical hardware timing.

### 4.2 R4-N02 VDP software-visible differential

R4-N02 was owner-accepted as **PASS WITH ACCEPTED LIMITATION** for its exact tested software-visible scope. Five generated SMS1 diagnostic fixtures were run against pinned Mesen2 2.1.1 and ares v148, three cold starts per scenario, with both references matching the expected results:

- VRAM back-to-back readback;
- write/status/write/readback;
- one-byte control/read-address;
- one-byte control/write-address;
- write-then-read.

The portable reference run is workflow [#49218763768](https://github.com/leonardo201800478/SUN/actions/runs/49218763768), at the exact SUN HEAD recorded in the R4 disposition. This is emulator software-visible evidence for those exact fixtures. It is not a physical 315-5124 trace, not an exhaustive read-ahead test, and not evidence that the SUN production Z80 I/O path is enabled.

Still not covered by that differential: exhaustive multi-byte read-ahead, wrap, CRAM write, active-flag destructive status read, and external snapshot/restore/exactly-once replay. The baseline diagnostic cadence was 29 T-states OUT-start-to-OUT-start and did not perform a controlled active-display phase sweep.

See [R4-N02 software compatibility disposition](../temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md) and [VDP diagnostic fixture set](../temporal-core/R4_VDP_DIAGNOSTIC_FIXTURES_20261213.md).

### 4.3 Performance evidence is separate

PR #1958's interleaved A/B and throughput workflows passed at candidate SHA `de53495b6fd40c7215b8a455ea8c47a61332ba77`. It measured a static renderer path and preserved output digests. Its CI #50863777070 later completed SUCCESS, including Windows workspace fmt, Clippy, tests and Release build. VDP diagnostic ROM generator tests were SKIPPED in that run.

This performance result does not establish raster timing, production I/O, IRQ delivery, frame publication or gameplay. PR #1958 is a separate benchmark-branch change and is not part of the audited `main` baseline above. Do not use its throughput numbers as a claim of 60 FPS gameplay.

## 5. Acceptance matrix for completion

| ID | Required capability | Current disposition | Evidence needed to close |
|---|---|---|---|
| VDP-DEV-01 | Device registers, ports, VRAM/CRAM and read buffer | IMPLEMENTED, bounded | Maintain unit/regression tests; expand only for evidenced cases |
| VDP-RENDER-01 | Mode 4 background/sprite/static RGB output | IMPLEMENTED, bounded | Pixel-level regression corpus and supported-mode tests |
| VDP-RENDER-02 | All relevant scroll, zoom and display modes | PARTIAL / BLOCKED | Resolve each `BlockUnresolved` only with discriminating specification/test evidence |
| VDP-IO-01 | Production Z80 I/O transaction path | BLOCKED | Close G2 bus/authorization requirements and SMS-IO-001; verify sample/commit exactly once |
| VDP-TIME-01 | Autonomous CHRONOS raster progression | BLOCKED | Accepted profile-specific clock, ratio, phase, epoch, reset and causal ordering evidence |
| VDP-RASTER-01 | Mid-line register/VRAM/CRAM visibility | PARTIAL / NOT IMPLEMENTED | Operation-specific boundaries and deterministic tests; no invented fetch/latch timing |
| VDP-COUNTER-01 | CPU-visible H/V counters and TH interaction | PARTIAL / BLOCKED | Live counter state and sampling contracts with full-machine discriminating fixtures |
| VDP-IRQ-01 | VDP INT delivery and Z80 service | NOT INTEGRATED | End-to-end source, sampling, acknowledge and status-clear tests |
| VDP-SPRITE-01 | Timed sprite evaluation/collision/overflow | PARTIAL | Visibility phase and fetch/commit behavior established for the selected profile |
| VDP-SNAP-01 | Composite snapshot/restore/replay | NOT IMPLEMENTED | Causal machine cut including VDP cursor/deadlines, bus pending effects and exactly-once replay |
| VDP-FRAME-01 | Autonomous frame generation/publication | NOT IMPLEMENTED | Raster-produced frame, mailbox/publication and deterministic chunk-invariance tests |
| VDP-GAME-01 | Real SMS software compatibility | NOT DEMONSTRATED | Authorized local ROM workload, deterministic trace and gameplay regression evidence |

## 6. Recommended execution order

Do not attempt to close all VDP areas in one change. Keep the serial project sequence and the G0–G7 gate rules.

1. **Preserve current implementation and close the documentation drift.** The original VDP-SMS1-001 description was written for the initial device-state crate and predates the renderer and guarded line-boundary dispatch. This status record is the reconciliation; it must remain explicit that the newer APIs do not complete timing or production I/O.
2. **Complete the applicable G2 bus/authorization work before production VDP I/O.** R5 approved Model F; it did not authorize operations whose production bus contracts and authorization are still blocked.
3. **Keep the VDP raster clock blocked until profile evidence is accepted.** Do not synthesize a frequency/phase/epoch/reset from a different board, ASIC revision or emulator.
4. **After G2, integrate only the bounded R4-N02 VDP operation subset** through the approved operation-local event, with tests for sample/commit exactly-once, status side effects and blocked unsupported cases.
5. **Then establish the frame-producing path** using accepted CHRONOS boundaries, preserving deterministic event order and snapshot requirements. Expand sub-line effects only when a supported software workload demonstrates that they are required.
6. **Validate end-to-end with an authorized local homebrew/diagnostic workload** and trace the first divergence. Never commit ROM/BIOS binaries.
7. **Only declare VDP complete** after all required rows for the selected SMS1 profile are implemented, reproducibly tested, and the applicable checks pass on the exact PR HEAD. Unsupported profiles and unproven behavior must remain explicitly blocked.

## 7. Evidence and source policy

- `FACT`: directly established by current code, an accepted contract, or a reproducible test within its stated scope.
- `OBSERVATION`: behavior seen in a pinned emulator implementation or test result.
- `HYPOTHESIS`: bounded interpretation awaiting evidence.
- `UNKNOWN`: not established; preserve it and block dependent behavior.

Mesen2, ares and MAME are comparison sources, not votes and not physical hardware oracles. No source-code copying from V1 or third-party emulators is authorized. Do not version ROM/BIOS files. A successful compile, benchmark, static image or unit test is not by itself a VDP completion criterion.

## 8. SMS-TIME-001 source crosswalk — 21/12/2026

The pinned source comparison is recorded in [SMS-TIME-001 counter source crosswalk](../temporal-core/SMS_TIME_001_COUNTER_SOURCE_CROSSWALK_20261221.md).

The crosswalk pins ares v148 by source commit and verified executable SHA-256, and Gearsystem 3.9.28 by release source tag. It records exact HCounter table equivalence only after a software-coordinate transform, plus PAL-224 VCounter and TH-direction latch divergences. It also identifies different internal scheduling models for VCounter, HINT and VINT.

These are source-model observations, not hardware timing facts. The H/V/TH/IRQ synthetic diagnostic ROM has not yet been generated or run. No phase, epoch, reset alignment, live HCounter, raster clock or CPU IRQ delivery is authorized. Keep the VDP open and preserve BlockUnresolved.

## References

- [R5 formal closeout](../temporal-core/R5_CLOSEOUT_20261214.md)
- [R4-N02 software compatibility disposition](../temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md)
- [R4 VDP operation-boundary audit](../temporal-core/R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md)
- [R4 VDP diagnostic fixtures](../temporal-core/R4_VDP_DIAGNOSTIC_FIXTURES_20261213.md)
- [VDP observable boundaries](../architecture/VDP_OBSERVABLE_BOUNDARIES.md)
- [SMS machine raster dispatch](../../crates/sms-machine/src/raster_dispatch.rs)
- [SMS VDP core](../../crates/sms-vdp/src/lib.rs)


## 9. Reconciliation update — 27/12/2026

This addendum supersedes only the dated status statements above where explicitly noted; it does not promote physical timing UNKNOWNs to FACT.

### 9.1 Implemented after the original status snapshot

- PR #2184 merged R9 frame-latch integration into the desktop worker. R9 is captured once for a software frame, retained across resumable stops, and replaced only after FrameComplete. This removes the constant-zero input to the renderer; it does not claim a measured VBlank sampling edge.
- PR #2185 merged propagation of Mode 4 scanline renderer sprite_collision/sprite_overflow observations into the VDP sticky flags. The VDP status-read operation remains the acknowledgement owner. This does not establish dot-accurate collision/overflow timing.
- The VDP logical IRQ output is propagated to the Z80 INT input latch by SmsMachine::refresh_vdp_interrupt_line() after a CHRONOS-selected scanline boundary in raster_dispatch.rs. NMI level is preserved. This is a software integration path; end-to-end gameplay/physical phase remains unvalidated.
- The SMS1_NTSC_JAPAN software raster driver now publishes 228 Z80 T-states per line at three common CHRONOS ticks per T-state. This is an admitted software-compatibility cadence, not a measured VDP/Z80 physical clock phase, reset epoch, HPos, or silicon revision.

### 9.2 Still blocked / not connected

- Production `$BF` read remains BlockUnresolved. VdpStatusRead.known_mask=0xE0 identifies the logical status flags (bits 7–5); it is not an electrical data-bus drive mask. The Mark III reference manual calls bits 4–0 “no significance” but does not prove whether those lines are driven, floating, pulled, or retain bus state on the target SMS1. The read also acknowledges multiple sticky flags and the IRQ line, so it must commit only at an authorized sample/commit boundary. Do not return 0xE0 as a complete byte.
- VCounter `$7E` has only a pure sequence mapping from an explicit frame-line index. `decode_sms_io_read` does not yet route `$7E` to a live VDP counter sample. The exact intra-line update boundary is not inferred from the mapping alone.
- HCounter `$7F` is not a free-running CPU-visible counter. The SMS Power VDP documentation describes it as latched on a TH transition (lightgun/controller path); the current controller model does not yet provide an externally timed TH input edge and latch phase. Do not synthesize a free-running HCounter from elapsed CPU cycles.
- The scanline dispatcher is CHRONOS-authorized and serial, but its software cadence does not supply pixel phase, HBlank subphase, dot-level VRAM arbitration, or physical IRQ edge evidence.

### 9.3 Current code references

- `crates/sms-machine/src/raster_dispatch.rs`: software raster driver, line-boundary dispatch and VDP IRQ propagation.
- `crates/sms-vdp/src/lib.rs`: VCounter pure sequence mapping, logical status flags and status-read result/mask.
- `crates/sms-machine/src/io_decode.rs`: production VDP read decoder still admits only data/status targets; `$7E/$7F` are absent.
- `crates/sms-runtime/src/lib.rs`: runtime frame pipeline and R9 latch integration.

Classification: R9 latch and sprite-flag propagation are IMPLEMENTED + MERGED + CI VALIDATED; logical IRQ forwarding is IMPLEMENTED; `$BF` electrical mask and live H/V counter reads remain UNKNOWN/BLOCKED. No gameplay acceptance is implied.


## 9. Owner-authorized software-profile extension — VDP mirrors and VCounter (2026-12-27)

The 2026-12-27 sprint instruction authorizes a narrow extension for `SMS1_NTSC_JAPAN`, without changing physical device identity or closing the general G2/G0–G7 gates:

- VDP Data read/write mirrors are decoded on even ports `$80-$BE` (`A7/A6/A0 = 0x80/0xC1`). VDP Control writes are decoded on odd ports `$81-$BF` (`0x81/0xC1`).
- VDP Status reads on odd mirrors are recognized but remain `BlockUnresolved`; the electrical drive mask and atomic acknowledgement boundary are still not established. Do not return `0xE0` or another fabricated full byte.
- VCounter reads on even ports `$40-$7E` are admitted for NTSC 192-line mode only. The value is derived from the currently active line in the CHRONOS-owned raster cursor (`next_scanline_index` plus `last_vdp_boundary_at`) and the existing `v_counter_value_for_scanline` mapping. The read is a full-byte, no-state-mutation software-compatibility sample at the existing T3 inference boundary.
- This is a **line-level software compatibility contract / OBSERVATION**, not a physical HCounter/VCounter phase claim. It does not add sub-line timing, a new clock, or a physical ASIC revision claim. Cursor and last-boundary state are already part of `SmsMachineSnapshotV2`; the candidate adds a snapshot/restore regression.
- HCounter reads on odd ports `$41-$7F` are recognized but remain `BlockUnresolved` until TH edge/latch behavior and the sample boundary are admitted. External TH input/lightgun transitions remain unsupported.
- Candidate implementation: PR #2187 Draft, branch `feat/sms-vdp-mirrors-vcounter-20261227`, HEAD `77f7d6035c53879347ebd4760418e5835a29ac25` at the time of this addendum; CI #52190843176 is queued. CI #52190576698 passed component suites but found missing test imports in `sun-sms-machine`; corrected. Raster cursor owner/generation is checked against the machine's `TemporalIdentity`; foreign cursor state remains blocked. No completion gate is promoted.

This narrow owner authorization supersedes the earlier blanket statement in §8 that no live VCounter read was authorized. It does not authorize VDP Status reads, HCounter reads, sprite sub-line timing, IRQ delivery, or general VDP completion.
