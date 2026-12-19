# VDP-W03/W04/W05 — pinned internal trace protocol

**Date:** 2026-12-19
**Status:** Mesen2 and ares runtime PASS in PR workflow; MAME instrumented runtime build/execution added and pending CI
**Baseline:** SUN `main` = `29d35ccc954a792c5cc99c3ec109efb8fec1a68d`
**Scope:** disposable reference instrumentation only. No SUN production VDP, bus, CHRONOS, registry, clock, renderer or gate changes.

## 1. Purpose

Extend the existing software-visible readback harness so W03/W04/W05-corresponding stimuli capture distinct internal emulator stages rather than collapsing a write into one callback:

1. CPU-facing VDP I/O callback entry;
2. write buffer / pending-operation state after callback handling;
3. VDP slot or synchronous memory-handler application;
4. VRAM/CRAM mutation marker;
5. address increment and pending-state completion;
6. data-read buffer transition and returned byte;
7. status-read sampled value and subsequent state clearing.

These are implementation traces. They do not identify a physical 315-5124 SAMPLE edge, /WR edge, acceptance edge, irreversible boundary or clock phase.

## 2. Pinned reference sources

| Reference | Revision | Instrumentation target | Status |
|---|---|---|---|
| Mesen2 2.1.1 | `SourMesen/Mesen2@b9fa69ddc6d0a331fb103fdb5eef6904305703c2` | `Core/SMS/SmsVdp.cpp` | Exact-anchor instrumenter added; workflow builds and executes the instrumented binary |
| MAME | `mamedev/mame@20d278a27f121c8ef0ca561622267775fa9cab9d` | `src/devices/video/315_5124.cpp` | Exact-anchor instrumenter plus SMS1-only runtime build/runner added; results pending CI |
| ares v148 | `ares-emulator/ares@0aafd85789215e84e1e43415c07d4c88461b7899` | Existing I/O callback trace | Existing third-reference callback/readback harness; not a substitute for MAME internal-state tracing |

Instrumenters require the exact checked-out commit and fail if any expected source anchor is absent or ambiguous. All modifications occur in disposable CI checkouts and must never be copied into SUN production source.

## 3. Fixture mapping

| Diagnostic requirement | Existing scenario | Required trace discrimination |
|---|---|---|
| VDP-W03 | `vram-back-to-back-readback` | Consecutive data callbacks versus each reference's pending/synchronous memory application and address advancement |
| VDP-W04 | `write-status-write-readback` | First write state, status sample/clear, second write state and final readback |
| VDP-W05 | `write-then-read` | Write state/application, read-command setup, data-buffer return/prefetch and address advancement |

The fixture ROM bytes and manifest schedule remain unchanged. Each reference run is a cold start and the current harness repeats each scenario three times.

## 4. Trace event contract

### Mesen2

The instrumenter emits CSV rows for:

- `io_write.enter`, `io_write.queued` and `io_write.exit` (including control-command state transitions);
- `vram_slot.enter` / `vram_slot.exit` only when a write or read is pending;
- `write.apply.enter`, `write.memory_applied`, `write.apply.exit`;
- `data_read.enter` / `data_read.exit`;
- `status_read.enter` / `status_read.cleared`.

Coordinates are Mesen2's internal VDP cycle and scanline. The pinned source initializes scanline from a pseudo-random value in its SMS initialization path when the no-BIOS path is used; therefore raw cycle/scanline equality across cold starts is not a valid universal acceptance condition. The runner records each raw trace hash and separately reports whether the event/state structure matches after excluding those coordinates. Neither coordinate is converted into SUN machine time or physical chip phases.

### MAME

The instrumenter emits CSV rows for:

- `control_write.enter` / `control_write.exit`;
- `data_write.enter`, `data_write.memory_return`, `data_write.address_incremented`;
- `write_memory.enter`, `memory.vram.applied`, `memory.cram.applied`, `write_memory.buffer_loaded`;
- `data_read.enter` / `data_read.exit`;
- `status_read.sampled` / `status_read.cleared`.

Coordinates are MAME screen frame/vertical/horizontal positions. They are implementation scheduling coordinates, not measured hardware timing.

## 5. Evidence handling

- **FACT:** exact source revision and exact instrumenter anchor checks, once CI confirms them.
- **OBSERVATION:** trace events, callback ordering, state values, readback and repeatability from the pinned emulator builds.
- **HYPOTHESIS:** any interpretation that attempts to relate a software callback/slot/handler to device-side acceptance.
- **UNKNOWN:** physical VDP write acceptance edge, physical status/data sample and clear edges, actual 315-5124 internal arbitration, and any universal CPU/VDP phase relation.

Do not use majority voting between Mesen2, MAME and ares as hardware proof. Preserve disagreements. A Mesen2 free-slot event and MAME synchronous handler are different software abstractions; neither is the production COMMIT boundary.

## 6. Acceptance and current limitations

A runtime result is eligible for review only when its artifact records:

- exact SUN HEAD/PR HEAD;
- exact ROM and manifest SHA-256;
- exact emulator source commit, instrumenter SHA-256 and built executable SHA-256;
- profile/region and BIOS mode actually selected by the runner;
- three independent cold starts per scenario, with raw trace hashes and structural repeatability reported separately (not by forcing randomized VDP coordinates to match);
- complete raw trace and readback, without dropping or reordering events;
- per-run reproducibility checks and explicit error status.

The PR workflow now builds a disposable SMS1-only MAME binary from the pinned source with the VDP instrumented, then runs the same generated ROM fixtures using MAME's Lua autoboot/readback interface. This is a software-model run, not a physical hardware oracle. Until the new job and three-reference comparison pass on the final PR HEAD, MAME runtime status remains PENDING. The previous Mesen2 and ares runs passed their applicable runtime steps on HEAD `3d7f96028298569e35f6171d5d4b5cd21babd2f6`; the ares build steps were skipped due to a validated cached binary, but its fixture runtime step executed.

No result from this protocol authorizes production VDP I/O, clock composition, display-phase assumptions, physical edges, or gate promotion. VDP-SNAP01 external differential and composed exactly-once replay remain NOT IMPLEMENTED.
