# SMS1 PSG — device-local Release microbenchmark 001

**Status:** PASS — reproducible device-local benchmark completed  
**Benchmark source:** `crates/sms-psg/examples/psg-microbench.rs`  
**Benchmark SHA:** `b4549a9827e2c8b2a4c389e39c03b110fc2a510e`  
**Workflow:** [SUN V2 PSG microbenchmarks — run 47209169805](https://github.com/leonardo201800478/SUN/actions/runs/47209169805)  
**Artifact:** `sun-v2-psg-microbench-ba4a1ba660dfacbbf5aad858a3734bcfb3d6a15d` (three raw CSV repetitions)

## 1. Scope and limitations

This measures only the V2 `sun-sms-psg` device-local digital state core. It includes its internal /16 divider, three tone counters, fixed-rate noise counter and 16-bit LFSR state transitions.

It excludes:
- CHRONOS, CPU, bus and complete SMS machine integration;
- PSG PCM generation, DAC/analog reconstruction, DSP and resampling;
- PSG/FM mixer, CPAL, GUI, WGPU, VSync and physical audio;
- actual game ROM execution and frame pacing.

Consequently, these figures are **not** whole-emulator FPS, audio-rendering throughput or a measurement of the user's desktop CPU. They establish a repeatable core-level baseline on a hosted Windows runner.

## 2. Environment and method

| Field | Value |
|---|---|
| OS | Microsoft Windows Server 2025 Datacenter, x64 |
| Runner image | `windows-2025-vs2026`, release `20261123.321` |
| CPU | AMD EPYC 7763 64-Core Processor |
| Rust | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| Cargo | `cargo 1.99.1 (5f94df478 2026-08-27)` |
| Build | Release |
| Input clock | 3,579,545 Hz (SMS1 NTSC test clock) |
| Sample size | 357,954 input clocks, approximately 100 ms virtual time |
| Repetitions | 3 independent process runs |
| Samples | 40 measured samples per scenario in each process |
| Noise modes | Fixed-rate selections 0, 1 and 2; Tone-2-derived mode intentionally excluded while unresolved |
| Chunk sizes | 357,954 clocks (bulk), 256 clocks, 16 clocks (one PSG /16 internal tick per call) |

Each measured sample restores an identical explicit starting snapshot outside the timed region, advances the same number of input clocks, and records the final state checksum. The checksum was identical across all three process repetitions and all chunk sizes within each noise scenario.

## 3. Results

The table reports the **median of the three process-level statistics**. p50/p95/p99 are per-sample elapsed times for approximately 100 ms of virtual PSG time. Throughput is emulated seconds per measured wall-clock second, calculated from the aggregate measured advance durations.

| Noise selection | Input-clock chunk | p50 (µs) | p95 (µs) | p99 (µs) | Throughput (× realtime) | ns/internal tick |
|---|---:|---:|---:|---:|---:|---:|
| Fixed rate 0 | 357,954 | 34.2 | 36.4 | 60.4 | 2,851× | 1.53 |
| Fixed rate 0 | 256 | 39.3 | 49.9 | 56.9 | 2,501× | 1.76 |
| Fixed rate 0 | 16 | 128.0 | 151.6 | 178.5 | 761× | 5.72 |
| Fixed rate 1 | 357,954 | 40.0 | 49.1 | 56.8 | 2,469× | 1.79 |
| Fixed rate 1 | 256 | 41.7 | 50.1 | 67.0 | 2,349× | 1.86 |
| Fixed rate 1 | 16 | 120.3 | 210.2 | 219.3 | 791× | 5.38 |
| Fixed rate 2 | 357,954 | 36.9 | 37.0 | 37.3 | 2,710× | 1.65 |
| Fixed rate 2 | 256 | 41.5 | 43.5 | 58.3 | 2,360× | 1.85 |
| Fixed rate 2 | 16 | 117.8 | 137.6 | 165.0 | 837× | 5.27 |

### 3.1 Interpretation

- In bulk mode, the isolated digital core processed approximately **2,469–2,851 seconds of virtual PSG time per wall-clock second** on this runner.
- At 256 input clocks per call, throughput remained approximately **2,349–2,501× realtime**.
- At 16 clocks per call, throughput fell to approximately **761–837× realtime**. The extra call overhead is measurable: around 2.9–3.4× the bulk per-tick cost in these fixtures.
- The relative cost ranking varies with chunk size; this small fixture does not support a robust claim that one fixed-noise selection is universally more expensive. These are software workload timings, not measurements of physical PSG power or sound level.
- Matching final-state checksums across chunk sizes provide a useful chunk-invariance check for these tested states and intervals; they do not replace the complete machine-level trace/property suite.

The result indicates that **the PSG digital-state core is not an obvious standalone CPU bottleneck** under coarse advancement. The next performance gate is to measure it inside the integrated SMS machine, where scheduler call frequency, bus interactions, VDP and audio-output work may change the cost distribution.

## 4. Validation

For benchmark SHA `b4549a9827e2c8b2a4c389e39c03b110fc2a510e`:

- Dedicated PSG Release benchmark workflow: **PASS**; three process repetitions and raw artifacts uploaded.
- Windows x64 Rust workspace: **PASS** — rustfmt, Clippy, workspace tests and Release build.
- Windows PowerShell tooling: **PASS**.
- V1 legacy isolation guard: **PASS**.
- GitHub Actions workflow validation: **PASS**.
- R2/R3 workflows: **SKIPPED**, not PASS; they were not relevant to this PSG benchmark change.

## 5. What this does not close

The benchmark does not resolve the PSG's remaining hardware/profile integration questions:
- SMS1 PSG write-acceptance edge and port decode/mirror discrepancy;
- Tone-2-derived noise phase relationship;
- noise-divider reset/write phase and universal power-on phase;
- Mark III manual Clock/2,/4,/8 naming versus the SMS Power counter model;
- regional clock profiles beyond the measured NTSC test input clock.

The PSG core remains a device-local digital implementation with its adversarial review status **PASS WITH LIMITATIONS**. Do not label the full PSG machine integration or gameplay audio as complete until these items are either evidenced or explicitly restricted by an approved machine profile.

## 6. Next performance steps

1. Complete the PSG profile and I/O integration gates without inventing the unknown latch edge.
2. Re-run the same core benchmark after any PSG hot-path change and compare exact state checksums.
3. Add an integrated frame-level PSG timing measurement once the SMS machine path is wired.
4. Only after the PSG/audio contract is stable, implement the independent V2 YM2413 core and benchmark FM-only, PSG-only, hybrid and muted-but-clocked modes under the same machine-time trace.
