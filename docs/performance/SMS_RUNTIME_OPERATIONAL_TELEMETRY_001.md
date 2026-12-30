# SMS Runtime Operational Telemetry — 001

- **Status:** implementation candidate; PR/CI validation pending
- **Date:** 2026-12-29
- **Scope:** SMS1 NTSC runtime, audio session, desktop presenter and host reporting
- **Architecture decision:** [ADR-0013](../decisions/ADR-0013-host-operational-telemetry.md)
- **Profiler foundation:** [SMS-PERF-002](SMS_PERF_002_PROFILING_INFRASTRUCTURE.md)
- **Frame budget:** [SMS-PERF-BUDGET-001](SMS_PERF_BUDGET_001.md)

## 1. Purpose

Expose measured operational costs during a desktop session without changing guest-visible state, CHRONOS time, device timing, snapshots or replay. The report is host-side observability, not a hardware timing authority.

The current increment connects the existing `sun-performance::ProfileRecorder` to actual SMS machine/runtime/audio/presenter boundaries. It does not replace `sun-observability`, whose bounded RAM diagnostic event ring remains separate.

## 2. Configuration

Configuration is read at application/worker startup. It does not require recompilation.

| Environment variable | Default | Meaning |
|---|---:|---|
| `SUN_OBSERVABILITY_MODE` | `NORMAL` | `NORMAL`, `PROFILE` or `DEEP` |
| `SUN_OBSERVABILITY_INTERVAL_MS` | `1000` | Aggregate report interval; clamped to 100–60,000 ms |
| `SUN_OBSERVABILITY_FRAME_BUDGET_US` | `8000` | Backend frame budget in microseconds |

The 8 ms default is the backend frame ceiling already defined by SMS-PERF-BUDGET-001. The 16.67 ms NTSC display period is a separate outer presentation deadline.

### Modes

- **NORMAL:** cumulative counters and queue gauges. No profiler clock reads or histogram updates in the machine recorder.
- **PROFILE:** duration spans, fixed histograms, sample counts, mean and approximate p50/p95/p99 upper bounds.
- **DEEP:** PROFILE plus Z80 instruction-family counts: BASE, CB, ED, DD, FD, DDCB and FDCB. Per-family duration attribution is not yet available. Prefix-family context is diagnostic-only and is not stored in machine snapshots; after restore, the first instruction-family attribution is skipped rather than guessed.

## 3. Output

The host emits a startup summary, one aggregate report per configured interval while frames are received, diagnostics when the worker reports an error, and a final session summary.

- Console-attached launch: the writer mirrors accepted summaries to stdout.
- Windows desktop launch: `%LOCALAPPDATA%\SUN\logs\runtime.log` (falls back to APPDATA when LOCALAPPDATA is absent).
- Linux desktop launch: `$XDG_STATE_HOME/sun/logs/runtime.log`, or `~/.local/state/sun/logs/runtime.log`.
- The GUI status text exposes the resolved log path.

The UI performs only a non-blocking enqueue to a bounded queue (capacity four). A dedicated host writer thread owns file and console I/O. If the queue fills, a summary is dropped and the writer records the number of dropped summaries on the next accepted line or at orderly shutdown. Deadline misses are counted in the backend worker before frame-packet enqueue, so a packet dropped by the GUI queue does not erase the cumulative count carried by the next packet. The count resets when the worker session is reset. No machine, CHRONOS, Z80, bus, memory, VDP, PSG or DSP path performs filesystem I/O.

Host log timestamps are wall-clock timestamps. They are not CHRONOS timestamps and never control virtual time.

## 4. Measured counters

| Area | Current measured counters |
|---|---|
| CHRONOS / Z80 | CHRONOS clock cycles, Z80 completed T-states and instructions |
| BUS / MEMORY | completed bus transactions, memory read/write and I/O read/write transactions, WAIT samples, pending request gauge (0/1) |
| VDP | dispatched scanlines, rendered scanlines, unconfigured scanlines and completed frames |
| PSG / audio | PSG input clocks, captured/consumed samples, PCM frames produced/delivered/dropped |
| Audio host | queued frames, frames successfully written to the host endpoint buffer, underrun and overflow counters exposed by the sink |
| Presentation | generated/submitted-to-presenter/dropped frames; display-presented is N/A, CPU-side RGBA pack and upload-submission spans |

A counter is reported only when its source is available. Missing counters are `N/A`, not estimated.

## 5. Duration boundaries

| Metric | Boundary | Classification |
|---|---|---|
| CHRONOS | preview/grant path in the Z80 bridge | Inclusive; do not sum with Z80/bus spans |
| Z80 | bridge grant completion | Completion span, not full decoder/executor time |
| BUS/MEM | memory endpoint read and write-commit regions | Measured transaction subregions |
| BUS I/O | I/O sample and commit regions | Measured transaction subregions |
| VDP | Mode 4 scanline render call | Does not include all VDP device advancement |
| PSG | input-clock candidate advancement | Does not represent complete analog/DSP audio cost |
| Machine runtime slice | runtime call | Inclusive slice; can be multiple slices for a resumable frame |
| Backend frame | active backend frame work, host sink submission subtracted | Inclusive backend frame boundary; used for the 8 ms budget |
| Integrated frame | active frame processing including host sink submission | Inclusive; not an exclusive subsystem |
| Audio DSP | PCM pipeline processing | DSP span |
| Audio host | sink queue submission | Host submission span; callback execution is not measured |
| Presenter pack/upload | CPU-side pixel packing and upload submission | Does not measure GPU completion or VSync presentation |

Inclusive spans are not added to exclusive components. The bottleneck selector considers only measured, separately bounded component spans; it excludes CHRONOS, machine runtime slices, backend-frame total and integrated-frame total.
### Work-unit metadata

PROFILE/DEEP summaries include the workload units associated with each duration metric:

| Metric | Work unit |
|---|---|
| CHRONOS | grant/preview operations |
| Z80 | T-state completion calls |
| BUS/MEM and BUS I/O | memory or I/O endpoint operations |
| VDP | scanline render calls |
| PSG | input-clock advancement attempts |
| Machine/runtime and frame totals | completed Z80 T-states |
| Audio DSP | PSG input samples |
| Audio host | PCM output frames submitted |
| Presenter pack | pixels |
| Presenter upload | bytes submitted |

Work units describe the workload associated with the measured call. If an operation returns an error, its units can represent attempted rather than completed work; cumulative hardware counters remain the authority for completed operations.


## 6. Explicit N/A boundaries

The current increment does not yet measure:

- CHRONOS event-dispatch count or pending event queue depth.
- Full bus adapter time outside the measured sample/commit regions.
- VDP device-advance duration.
- Full Z80 decode/execute duration or per-family duration (DEEP reports family counts only).
- GPU completion, VSync or actual scanout latency.
- Host audio callback execution duration where the sink does not expose it.
- Physical speaker playback/analog output confirmation; endpoint-buffer writes are not proof of audible playback.
- Reliable allocation counts/bytes.
- Gameplay-specific throughput or the project-wide 10x performance target.

The pending bus request is currently a 0/1 gauge, not a historical pending-transaction counter. The sink queue depth is a host gauge, not virtual audio work.

## 7. Measurement policy

This PR delivers instrumentation and reporting tools only. It does not run synthetic performance benchmarks or claim a measured runtime overhead. Performance measurement is deferred to local execution with commercial ROMs and representative gameplay, under the user's control. Unit tests may use deterministic fixtures only to verify counter semantics, profiling isolation and reporting correctness; fixture timings are not performance evidence.

## 8. Validation status

The implementation candidate includes discriminating tests for:

- actual Z80/CHRONOS/bus/PSG machine spans and instruction-family counters;
- VDP scanline/frame counters and render spans;
- audio-session runtime, DSP, host-submit and complete-frame boundaries;
- profile snapshot merge/delta correctness;
- deterministic machine state under NORMAL versus DEEP profiling;
- host log configuration, bounded queueing and orderly file flush.

The deterministic instrumentation and reporting tests must pass on the exact PR HEAD before the implementation is considered delivered. No runtime cost or profiling overhead is claimed as measured until the corresponding CI/local output is available. No gameplay baseline is claimed without the accepted real workload.


## Addendum — PR #2238 profiling boundary (2026-12-29)

The runtime now stages the PSG input-clock candidate in the CHRONOS grant preflight, before virtual-time commit. Consequently, `chronos_grant_path_inclusive` includes the preflight callback when a Z80 T-state crosses a PSG input-clock edge. The `psg_input_clock` span is nested within that inclusive grant path; these values must not be summed or interpreted as independent exclusive costs.

The reported approximately 18 ms for `chronos_grant_path_inclusive` remains an **OBSERVATION** supplied from a local run. It has not yet been reproduced by the controlled benchmark and is not evidence that CHRONOS alone consumes that duration. The benchmark now captures internal CHRONOS/Z80/bus/VDP/PSG profile histograms in a separate profiled replay, while retaining an unprofiled integrated-frame timing series.

The integrated benchmark remains a synthetic workload (all-NOP cartridge, 1:1 software clock, fixed raster boundaries). It can establish comparative host-cost evidence on the same runner, but it is not a gameplay-throughput or physical hardware-timing claim.
