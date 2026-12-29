# ADR-0013 — Host-owned operational runtime telemetry

- **Status:** Accepted
- **Date:** 2026-12-29
- **Scope:** SMS runtime operational metrics and desktop-host reporting
- **Authority:** Explicit project-owner instruction in the SUN V2 continuity request

## Context

SUN already has two distinct facilities:

1. `sun-performance` provides fixed-size profile snapshots, metrics and duration histograms. Its recorder was not sufficiently connected to the production SMS runtime.
2. `sun-observability` provides a bounded in-memory diagnostic event ring. Its contract deliberately excludes formatting, timestamps, filesystem I/O, synchronization and host integration.

The existing observability policy prohibits disk I/O while emulation is running. The project owner has explicitly requested operational summaries during execution and an accessible log when the desktop application has no attached console. This is not a request to turn the diagnostic event ring into a logger.

## Decision

1. Reuse and extend `sun-performance::ProfileRecorder`; do not create a competing profiler.
2. Instrument actual SMS runtime boundaries and publish cumulative counters/snapshots out of the backend session. Profiling state is diagnostic only and is excluded from hardware snapshots, replay state and CHRONOS.
3. Keep `sun-observability` unchanged as a bounded in-memory diagnostic event ring.
4. Permit a narrowly scoped host-only operational summary stream:
   - The desktop/UI host enqueues at most one aggregate summary per configured interval (default 1,000 ms; minimum 100 ms).
   - A dedicated writer thread owns the file and console output. The queue is bounded to four summaries; a full queue drops a summary and records a drop notice.
   - The emulation worker, Z80, CHRONOS, bus, memory, VDP, PSG and audio DSP never perform filesystem I/O.
   - The writer flushes only after an accepted summary or orderly shutdown; it never receives per-instruction or per-transaction events.
   - Host timestamps are explicitly host wall-clock timestamps and never influence virtual time.
5. Default observability mode is `NORMAL`; `PROFILE` enables duration histograms and percentiles; `DEEP` additionally enables Z80 instruction-family counters. Configuration is supplied through environment variables and requires no recompilation.
6. The default backend-frame budget is 8,000 microseconds, matching `SMS_PERF_BUDGET_001`. It measures active backend frame work excluding host sink submission. The 16.67 ms display period is a separate outer presentation deadline and must not replace the 8 ms backend budget.
7. Inclusive measurements (CHRONOS grant path, runtime slices, backend frame and integrated frame) must not be summed as exclusive subsystem costs. The diagnostic report identifies the measured boundary in its label.
8. Synthetic A/B profiling-overhead measurements are classified as synthetic. They are not gameplay baselines and do not establish the project performance target.

## Consequences

- The no-I/O rule remains absolute inside the emulation and hardware execution paths.
- Operational logging is a separate, low-frequency host service with bounded queueing and explicit loss reporting.
- The diagnostic event ring remains independent and RAM-only.
- Missing instrumentation is reported as `N/A`; no subsystem cost, allocation count, callback underrun or deadline result may be inferred from unrelated counters.
- Any future GUI dashboard consumes the same snapshots; it must not instrument or advance hardware itself.

## Validation required

- Deterministic machine-state equivalence with profiling disabled/enabled.
- Actual counter and duration assertions for machine, runtime and audio-session paths.
- Bounded host log queue and orderly flush test.
- Paired synthetic A/B measurement of profiling overhead, with no arbitrary CI performance threshold.
- Exact-SHA workspace gates before merge.
