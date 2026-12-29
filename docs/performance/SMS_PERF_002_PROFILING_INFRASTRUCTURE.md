# SMS-PERF-002 — Profiling infrastructure (first increment)

**Status:** operational integration candidate implemented on the telemetry branch; exact-SHA validation and the paired overhead result are pending. Gameplay baseline remains NOT AVAILABLE.

## Purpose

Provide a small, opt-in measurement primitive for locating host-side execution
costs without changing guest time, CHRONOS scheduling, device state, or hardware
semantics. This is profiling infrastructure, not a claim that the current SMS
machine has a complete frame execution path.

## Implementation

The sun-performance crate provides:

- fixed attribution buckets: CHRONOS, Z80, bus/memory, VDP, PSG and independently
  measured machine total;
- disabled-by-default profiling;
- fixed-size counters and logarithmic duration histograms;
- sample count, total, maximum, mean and approximate p50/p95/p99 upper bounds;
- no allocation, locks, I/O or host callback in the recording path;
- explicit reset and copyable snapshots.

The enabled measure helper uses host Instant. It never reads or advances
CHRONOS time. The disabled path invokes the operation without reading the clock.

## Attribution rules

1. Component measurements are exclusive only when instrumentation spans
   non-overlapping code regions.
2. Nested spans are inclusive and must not be summed as component costs.
3. MachineTotal is an independent inclusive measurement; never derive it by
   summing component buckets.
4. Record frame, instruction, transaction and device-advance sample counts
   separately in workload/harness metadata; this crate does not invent a
   frame boundary.
5. Compare NORMAL (always-on counters, duration timing disabled) with PROFILE
   (the same counters plus host-clock spans and histograms) to quantify the
   incremental profiler cost. This does not isolate the cost of NORMAL counters
   against a pre-instrumentation build; that requires a separate baseline.
6. Report raw histogram/counters, exact source SHA, build profile, toolchain,
   host, workload and configuration. Hosted CI is regression evidence, not
   target-machine sign-off.

## Current evidence boundary

- **FACT:** the workspace has an SMS composition root and device-local PSG
  benchmark, but no accepted complete SMS step_frame() path.
- **FACT:** the 8.00 ms no-FM frame ceiling is already recorded in
  SMS_PERF_BUDGET_001.md; it is not currently measured.
- **OBSERVATION:** existing sun-observability is a bounded event ring, not a
  duration profiler; this increment does not repurpose it.
- **UNKNOWN:** integrated per-component exclusive costs and total SMS frame
  cost. No value is inferred from the new infrastructure.

## Next safe instrumentation points

Add opt-in spans only around existing, well-defined operations after confirming
their exact boundaries in source: Z80 grant/step, bus transaction stages,
CHRONOS coordinator advance/dispatch, VDP device-local advance/render, and PSG
input-clock advancement. Keep spans non-overlapping where exclusive attribution
is intended. The complete machine-total sample must wait for a real frame API.

No production hardware behavior, clock ratio, phase, reset value, I/O
authorization, or BlockUnresolved policy is changed by this increment.


## Addendum — Production-path integration candidate (2026-12-29)

This addendum records the current implementation candidate; it does not promote CI or gameplay evidence before those gates run.

`ProfileRecorder::measure_work` associates each duration sample with explicit workload units. Units describe the measured call and may count attempted work when the operation returns an error; they do not replace cumulative completed-operation counters.

### Connected production boundaries

- `SmsMachine`: cumulative Z80 T-states/instructions, CHRONOS clock cycles, bus transactions, memory and I/O reads/writes, WAIT samples and PSG input clocks. PROFILE spans cover the CHRONOS grant path (inclusive), Z80 grant completion, memory transaction endpoints/commits, I/O transaction samples/commits and PSG input-clock work.
- `SmsRuntime`: dispatched raster scanlines, rendered/unconfigured scanlines and completed frames. PROFILE measures the Mode 4 scanline render call; VDP device advancement remains NOT INSTRUMENTED.
- `SmsAudioSession`: runtime slices, backend frame active time excluding host sink submission, integrated frame active time including host submission, audio DSP and host submission. The backend-frame budget defaults to 8,000 microseconds and is evaluated only when PROFILE/DEEP PROFILE supplies a real duration.
- `SmsWgpuPresenter`: RGBA packing and upload submission. GPU completion/presentation latency remains NOT INSTRUMENTED; the measured upload boundary is CPU-side submission.
- Desktop host: produced/presented/dropped frame counts, audio queue depth, sink underrun/overflow counters and pending bus/audio gauges are reported where the underlying host API exposes them.

### Modes and reporting

- `NORMAL`: cumulative counters only; no profiler clock reads or histogram updates.
- `PROFILE`: duration samples, fixed histograms, mean and approximate p50/p95/p99 upper bounds.
- `DEEP`: PROFILE plus Z80 instruction-family counts (BASE, CB, ED, DD, FD, DDCB, FDCB). Per-family duration attribution is not yet instrumented.
- Host configuration: `SUN_OBSERVABILITY_MODE`, `SUN_OBSERVABILITY_INTERVAL_MS` (default 1,000; bounded 100–60,000), and `SUN_OBSERVABILITY_FRAME_BUDGET_US` (default 8,000).
- Desktop operational log: `%LOCALAPPDATA%/SUN/logs/runtime.log` on Windows; `$XDG_STATE_HOME/sun/logs/runtime.log` or `~/.local/state/sun/logs/runtime.log` on Linux. The host UI enqueues aggregate summaries to a bounded queue; a dedicated writer thread performs file/console I/O. The emulation worker and hardware paths do not perform file I/O. See ADR-0013.
- Snapshot merging and interval deltas preserve sample/work-unit/histogram counts. Inclusive measurements are labelled and excluded from exclusive bottleneck attribution.

### Explicitly uninstrumented / N/A

- CHRONOS event-dispatch count and event-queue pending count.
- Full bus-adapter time outside the measured transaction sample/commit boundaries; pending bus request is a 0/1 gauge.
- VDP device-advance time and hardware render work outside the instrumented Mode 4 scanline call.
- Z80 per-family duration (DEEP currently reports family counts only).
- GPU completion/presentation latency, host callback execution time where not exposed by the sink, allocation counts and bytes.
- Any subsystem cost without a measured span remains N/A; inclusive totals are never summed as exclusive costs.

### Overhead and evidence boundary

The benchmark executable now has `--profile-overhead-only`, which runs paired NORMAL/PROFILE measurements against the existing synthetic NOP runtime workload, alternates run order, checks machine snapshot/time/counter equivalence and prints mean/p50/p95/p99 plus measured overhead. CI runs it without an arbitrary performance threshold. This is explicitly **synthetic machine-only evidence**, not gameplay.

No gameplay baseline, OutRun throughput, full desktop end-to-end overhead or 10x improvement is claimed by this candidate. Those require the corresponding accepted workload and exact-SHA measurements.
