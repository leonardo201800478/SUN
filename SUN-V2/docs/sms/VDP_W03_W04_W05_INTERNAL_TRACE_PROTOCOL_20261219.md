# VDP-W03/W04/W05 — pinned internal trace protocol

**Date:** 2026-12-19
**Status:** On PR HEAD `47356250c4d43bb1c3efc71ddd53fe370d71be96`, Mesen2, ares, Gearsystem and the three-reference comparator all completed PASS (workflow run `50504851952`). This is a reference-only OBSERVATION; the current PR HEAD has subsequent workflow/configuration changes and must be revalidated.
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
| ares v148 | `ares-emulator/ares@0aafd85789215e84e1e43415c07d4c88461b7899` | Existing I/O callback trace | Pinned callback/readback harness |
| Gearsystem 3.9.28 | `drhelius/Gearsystem@7191b4357f31cc113c3a898c6880e65e04ce9cd8` | Native MCP trace filters and memory inspection | Prebuilt Ubuntu 26.04 x64 binary; no local source build required |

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

### Gearsystem

The runner starts the pinned prebuilt executable with headless MCP stdio, loads each generated diagnostic ROM paused, enables native trace capture, steps two complete frames, reads the RAM window containing the ROM's IN results, and retrieves VDP/I/O trace entries. The trace filters are limited to software-visible/internal-model streams such as `io.control`, `io.counters`, `vdp.registers`, `vdp.status`, `vdp.data` and `vdp.state`. The runner records the binary SHA-256 and actual media/VDP status returned by the tool interface. These are Gearsystem observations, not physical timing.

## 5. Evidence handling

- **FACT:** exact source revision and exact instrumenter anchor checks, once CI confirms them.
- **OBSERVATION:** trace events, callback ordering, state values, readback and repeatability from the pinned emulator builds.
- **HYPOTHESIS:** any interpretation that attempts to relate a software callback/slot/handler to device-side acceptance.
- **UNKNOWN:** physical VDP write acceptance edge, physical status/data sample and clear edges, actual 315-5124 internal arbitration, and any universal CPU/VDP phase relation.

Do not use majority voting between Mesen2, ares and Gearsystem as hardware proof. Preserve disagreements. A Mesen2 pending-slot event and Gearsystem native VDP trace are different software abstractions; neither is the production COMMIT boundary.

## 6. Acceptance and current limitations

A runtime result is eligible for review only when its artifact records:

- exact SUN HEAD/PR HEAD;
- exact ROM and manifest SHA-256;
- exact emulator source commit/release identity, executable SHA-256, and instrumenter SHA-256 where source instrumentation applies;
- profile/region and BIOS mode actually selected by the runner;
- three independent cold starts per scenario, with raw trace hashes and structural repeatability reported separately (not by forcing randomized VDP coordinates to match);
- complete raw trace and readback, without dropping or reordering events;
- per-run reproducibility checks and explicit error status.

The SMS-only MAME build ran for approximately 24 minutes and then failed because the generic OSD SDL font module could not find SDL2/SDL_ttf.h. The build also compiled unrelated device/CPU sources despite the SMS-only system target. It was removed from the critical path; it is not counted as PASS or as a reference result. The updated workflow downloads the official Gearsystem 3.9.28 Ubuntu 26.04 x64 release and uses its headless MCP interface instead of compiling another emulator. Mesen2 and ares previously passed their applicable runtime steps on an earlier PR HEAD; those results do not transfer to the updated HEAD. The updated three-reference workflow must complete on the exact new HEAD before any reference-harness PASS is claimed.

No result from this protocol authorizes production VDP I/O, clock composition, display-phase assumptions, physical edges, or gate promotion. VDP-SNAP01 external differential and composed exactly-once replay remain NOT IMPLEMENTED.
