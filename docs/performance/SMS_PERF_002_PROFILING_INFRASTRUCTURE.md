# SMS-PERF-002 — Profiling infrastructure (first increment)

**Status:** implementation foundation; component instrumentation and integrated
SMS frame measurements remain NOT RUN / BLOCKED.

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
5. Instrumentation must be disabled for the baseline comparison, then enabled
   in a paired run to quantify overhead.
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
