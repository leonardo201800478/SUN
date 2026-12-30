> **Atualização de estado — 30/12/2026:** este documento continua sendo o contrato/evidence ledger do VDP SMS1/315-5124, mas o snapshot de main em 21/12 não é atual. A PR #2243 adicionou suporte de software SMS2/315-5246, alturas estendidas e opções de apresentação; não altera automaticamente as conclusões específicas do SMS1 sobre zoom horizontal, raster timing, sublinha, I/O e IRQ. Para estado por part number, consulte [SMS_VDP_PART_NUMBER_CAPABILITY_MATRIX.md](../architecture/SMS_VDP_PART_NUMBER_CAPABILITY_MATRIX.md). As seções abaixo preservam a evidência histórica e devem ser interpretadas dentro do SHA nelas declarado.

---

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
| Status | Frame, overflow and collision flags; destructive status read; first overflow SAT index | SMS1 software-compatibility byte implemented in PR #2192 candidate; physical electrical drive and silicon behavior remain UNKNOWN |
| IRQ source state | VINT/HINT pending flags and R0/R1 enable gating | Implemented; VDP INT propagates to Z80 at the CHRONOS scanline boundary; exact sub-line phase remains unmodeled |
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

Still not covered by that differential: exhaustive multi-byte read-ahead, wrap, CRAM write, and external snapshot/restore/exactly-once replay. The active-flag destructive status read and V1-compatible overflow index are implemented as a software-compatibility candidate in PR #2192 (ready for review); the ROM-level differential and physical sub-line timing remain unvalidated. The baseline diagnostic cadence was 29 T-states OUT-start-to-OUT-start and did not perform a controlled active-display phase sweep.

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

## Status-read software-compatibility addendum — 28/12/2026

The exact `SMS1_NTSC_JAPAN` software profile now has a separate status-read result contract in `docs/compatibility/SMS1_VDP_STATUS_READ_COMPATIBILITY_20261228.md`. The result byte carries the documented status flags in bits 7–5 and the first additional SAT index in bits 4–0 while overflow is pending, matching the retained V1 software behavior. This does not resolve physical electrical data-bus drive, board identity, or sub-scanline timing. The implementation is in PR #2192 and is not part of `main` until merged.
