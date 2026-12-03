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

Three independent workflow executions were collected, each running three separate benchmark processes (nine processes total):
- Run [#47209169805](https://github.com/leonardo201800478/SUN/actions/runs/47209169805), artifact `15774368892`, at PR code SHA `b4549a9827e2c8b2a4c389e39c03b110fc2a510e`.
- Repeat [#47209631707](https://github.com/leonardo201800478/SUN/actions/runs/47209631707), artifact `15775338589`, at report-only PR HEAD `ed1dae09b762f3f4ad9975fe0aa8defbcc6eede3`.
- Repeat [#47209941113](https://github.com/leonardo201800478/SUN/actions/runs/47209941113), artifact `15776878748`, at report-only PR HEAD `d71a9b7e1890afe8dbce8ba3731035634b64775a`.

The benchmark source itself was unchanged after `b4549a9`; subsequent commits changed only documentation/checksum reporting.

The table reports the **median across all nine process runs**. p50/p95/p99 are medians of each process's per-sample percentile for approximately 100 ms of virtual PSG time. Throughput is the median of the nine process-level aggregate throughput values.

| Noise selection | Input-clock chunk | p50 (µs) | p95 (µs) | p99 (µs) | Throughput (× realtime) | ns/internal tick |
|---|---:|---:|---:|---:|---:|---:|
| Fixed rate 0 | 357,954 | 56.0 | 61.4 | 85.2 | 1,759× | 2.50 |
| Fixed rate 0 | 256 | 62.3 | 74.0 | 87.5 | 1,587× | 2.78 |
| Fixed rate 0 | 16 | 159.7 | 317.7 | 345.4 | 566× | 7.14 |
| Fixed rate 1 | 357,954 | 55.8 | 72.5 | 88.1 | 1,753× | 2.49 |
| Fixed rate 1 | 256 | 61.5 | 80.6 | 92.5 | 1,504× | 2.75 |
| Fixed rate 1 | 16 | 159.5 | 222.2 | 225.7 | 617× | 7.13 |
| Fixed rate 2 | 357,954 | 53.0 | 68.7 | 78.5 | 1,714× | 2.37 |
| Fixed rate 2 | 256 | 62.6 | 82.2 | 88.2 | 1,559× | 2.80 |
| Fixed rate 2 | 16 | 161.7 | 245.8 | 256.9 | 590× | 7.23 |

### 3.1 Runner variance and interpretation

The three campaigns show material process-to-process timing variance on the hosted runner, including outliers. Across all nine process runs, observed throughput ranges were:
- Bulk: approximately 776–2,919× realtime.
- 256-clock chunks: approximately 701–2,506×.
- 16-clock chunks: approximately 273–870×.

The medians above are a regression baseline, not a precise prediction for the user's desktop CPU. Shared-runner scheduling noise is material. Future A/B decisions must use paired runs on the same runner class and, before performance sign-off, repeat on the target Windows machine.

The robust result across all campaigns is the **relative call-granularity cost**: advancing one /16 PSG tick per API call is substantially slower than batching 256 or more input clocks. In the nine-run aggregate, 16-clock chunks achieved roughly 566–617× realtime, versus 1,714–1,759× for bulk chunks. This indicates measurable API-call overhead in extremely fine-grained advancement. It does not authorize changing machine-time boundaries; the integrated scheduler must choose safe horizons under CHRONOS contracts.

Matching final-state checksums across chunk sizes provide a useful chunk-invariance check for these tested states and intervals. They do not replace the complete machine-level trace/property suite.

The result indicates that **the PSG digital-state core is not an obvious standalone CPU bottleneck under coarse advancement**. The next performance gate is to measure it inside the integrated SMS machine, where scheduler call frequency, bus interactions, VDP and audio-output work may change the cost distribution.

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

## 7. Noise-mode coverage extension (2026-12-03)

### 7.1 Workloads

The benchmark harness covers:

- Fixed periodic noise at reload periods `0x10`, `0x20`, `0x40`.
- Fixed white noise at reload periods `0x10`, `0x20`, `0x40`.
- Tone-2-derived periodic noise at Tone-2 periods `0x20`, `0x40`, `0x80`.
- Tone-2-derived white noise at Tone-2 periods `0x20`, `0x40`, `0x80`.
- Bulk, 256-input-clock and 16-input-clock chunk sizes for every scenario.

The Tone-2 cases explicitly use `Tone2NoiseClockPolicy::IndependentCounterObservation`, which remains a **non-default experimental model**. These measurements establish software cost only; they do not approve its hardware phase semantics.

### 7.2 Environment and runs

Three independent workflow executions ran three Release processes each (nine processes total):

- [#47212792429](https://github.com/leonardo201800478/SUN/actions/runs/47212792429), artifact `15778995590`, benchmark source SHA `6418ca5f964dd69d523a3ad66206fd6d860d1c5a`.
- [#47212969529](https://github.com/leonardo201800478/SUN/actions/runs/47212969529), artifact `15777453014`, rustfmt-only source SHA `86a4f9f57c08854d74a6da53220c6696e8c886b8`.
- [#47213268800](https://github.com/leonardo201800478/SUN/actions/runs/47213268800), artifact `15779000530`, PR head `fb654835fbe7df26acb72b3e1fef39d9919b7a9d`; benchmark source unchanged from the previous run, documentation/report updates only.

| Field | Value |
|---|---|
| Runner | Windows Server 2025 Datacenter x64 |
| CPU | AMD EPYC 7763 64-Core Processor |
| Rust/Cargo | 1.99.1 |
| Build | Release |
| Input clock | 3,579,545 Hz |
| Sample | 40 × approximately 100 ms virtual time per scenario/process |

### 7.3 Aggregate results

Values are medians across the nine process runs and, within each family, across its three rate/period variants. Throughput is emulated seconds per measured wall-clock second.

| Workload family | Chunk | p50 (µs) | p95 (µs) | p99 (µs) | Throughput (× realtime) | ns/internal tick |
|---|---:|---:|---:|---:|---:|---:|
| Fixed periodic | Bulk | 59.3 | 88.7 | 104.2 | 1,578× | 2.65 |
| Fixed periodic | 256 clocks | 71.6 | 130.5 | 142.2 | 1,292× | 3.20 |
| Fixed periodic | 16 clocks | 232.7 | 291.9 | 355.8 | 400× | 10.40 |
| Fixed white | Bulk | 56.3 | 64.6 | 91.0 | 1,688× | 2.52 |
| Fixed white | 256 clocks | 71.4 | 88.2 | 101.2 | 1,375× | 3.19 |
| Fixed white | 16 clocks | 232.1 | 314.4 | 430.5 | 407× | 10.37 |
| Tone-2 periodic (experimental) | Bulk | 56.1 | 64.8 | 86.4 | 1,743× | 2.51 |
| Tone-2 periodic (experimental) | 256 clocks | 70.4 | 94.3 | 104.4 | 1,328× | 3.15 |
| Tone-2 periodic (experimental) | 16 clocks | 232.4 | 351.2 | 423.9 | 405× | 10.39 |
| Tone-2 white (experimental) | Bulk | 53.0 | 74.8 | 84.6 | 1,759× | 2.37 |
| Tone-2 white (experimental) | 256 clocks | 70.3 | 96.6 | 108.5 | 1,337× | 3.14 |
| Tone-2 white (experimental) | 16 clocks | 232.1 | 326.0 | 384.8 | 410× | 10.37 |

### 7.4 Runner variance and interpretation

Across the 27 process observations per workload family, hosted-runner throughput ranges were broad:

| Workload family | Bulk range | 256-clock range | 16-clock range |
|---|---:|---:|---:|
| Fixed periodic | 830–1,875× | 698–1,439× | 271–430× |
| Fixed white | 886–1,873× | 986–1,445× | 322–432× |
| Tone-2 periodic | 777–1,937× | 639–1,443× | 273–426× |
| Tone-2 white | 783–1,942× | 769–1,455× | 274–428× |

The robust result is the relative call-granularity cost: 16-clock calls are approximately 3.9–4.3× slower than bulk advancement by median throughput. Bulk and 256-clock advancement are substantially closer. This is API-call overhead in the isolated digital core; it does not authorize changing machine-time boundaries or CHRONOS safe horizons.

For every individual scenario, the final-state checksum was identical across all three chunk sizes and all nine process repetitions. White-noise and Tone-2 comparison workloads do not show a consistent large CPU penalty over fixed periodic noise in this benchmark. Small differences are not treated as meaningful because runner scheduling variance is substantial.

These figures are a regression baseline, not a prediction for the user's desktop CPU. A paired run on the target Windows machine and an integrated SMS frame-level measurement are still required before performance sign-off.

### 7.5 What remains unresolved

This benchmark does not resolve Tone-2 hardware phase, divider reset/write phase, noise-clock node naming, SMS1 I/O acceptance, analog output gain, PCM generation or integrated frame cost. `BlockUnresolved` remains the default Tone-2 policy; no production PSG behavior was changed.
