> **Atualização de estado — 30/12/2026:** o runtime SMS executável e os harnesses integrados de benchmark existem; portanto, “integrated SMS benchmark BLOCKED” por ausência de runtime está supersedida. O limite de 8,00 ms continua um requisito de aceitação, mas não há evidência de gameplay representativo que certifique sua conformidade. Benchmarks sintéticos e resultados de microbench não são PASS para o orçamento de frame completo. Consulte os relatórios vinculados ao SHA atual e registre workload, configuração e ambiente antes de declarar cumprimento.

---

# SMS V2 — frame performance budget and benchmark availability

**ID:** SMS-PERF-BUDGET-001
**Recorded:** 2026-12-04
**Status:** REQUIREMENT RECORDED; integrated SMS benchmark BLOCKED
**Scope:** Sega Master System V2, backend processing cost

## 1. Mandatory performance criterion

The SMS V2 base profile **without YM2413/FM, with PSG active**, has a hard maximum processing budget of **8.00 ms per guest frame**.

- A measured frame cost **greater than 8.00 ms is FAIL** for this acceptance criterion.
- The 8.00 ms value is a hard ceiling, not a target to approach. Lower is better; the implementation should preserve substantial headroom.
- **16.67 ms is not the performance target.** It is the approximate 60 Hz real-time deadline (16.666… ms) and must be treated only as a critical outer deadline. Meeting 16.67 ms does not compensate for exceeding the 8.00 ms acceptance ceiling.
- The measurement is backend emulation work for one guest frame. Exclude GUI rendering, WGPU/VSync, host audio callbacks, frame pacing, sleeps and other host-side waits. Record those separately when measuring end-to-end frame pacing.
- Report average, p50, p95, p99 and maximum; do not approve based on average alone. Preserve raw samples and runner metadata. An observed value above 8.00 ms must not be silently discarded; investigate and document any environmental contamination before classifying a run.

**FM-enabled profile:** the joint YM2413 + PSG workload must also be benchmarked before audio/FM integration can be approved. This record does not silently assign the 8.00 ms no-FM ceiling to the FM-enabled profile; its explicit budget must be recorded before that profile's performance sign-off.

## 2. Component-cost accounting

Every component/integration approval must include reproducible performance evidence for the code path being approved. For the integrated SMS machine, report:

| Measurement | Required scope |
|---|---|
| Z80 | CPU execution/decode cost, excluding nested bus and device work |
| Bus and memory | Transaction/decode/read/write cost |
| VDP | Device advancement and state work; rendering/publication separately when implemented |
| PSG | Digital advancement; PCM/DSP/mixer separately when implemented |
| CHRONOS | Coordination, grant/dispatch and deadline overhead |
| Integrated frame | Total backend cost of one step_frame() with all applicable SMS devices active |

Use exclusive component timings for attribution and an independently measured inclusive frame total. Do not sum nested inclusive timings or double-count bus/device work. Report allocations and bytes copied per frame where applicable. Instrumentation overhead must be measured or bounded.

A device-local microbenchmark is useful for module regression, but it does not establish the integrated frame budget. Do not add isolated microbenchmark durations and present the sum as a machine-frame result.

## 3. Available executable benchmark — PSG device-local

A Release microbenchmark already exists:

- Source: crates/sms-psg/examples/psg-microbench.rs
- Results and methodology: PSG_MICROBENCH_001.md
- Workflow: .github/workflows/sun-v2-psg-benchmarks.yml
- Latest recorded repeat workflow: [PSG microbenchmarks #47362725125](https://github.com/leonardo201800478/SUN/actions/runs/47362725125)

Run locally from the repository root:

```powershell
cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg --example psg-microbench
```

The workflow runs three Release repetitions on Windows x64 and uploads raw CSV artifacts. The existing report records environment, source SHA, percentiles, throughput, checksums and limitations.

**Evidence boundary:** this is a PSG digital-state device-local benchmark. It does not include Z80, CHRONOS, bus/memory, VDP, PCM/DSP, mixer, CPAL, GUI, frame pacing or a complete SMS machine. Its PASS status must not be interpreted as an 8.00 ms frame-budget PASS.

## 4. Current availability and blockers

| Subsystem / scope | Benchmark availability | Current interpretation |
|---|---|---|
| PSG digital core | Executable Release microbenchmark | Device-local baseline exists |
| Z80 | No accepted SMS frame-level benchmark | Limited instruction/CHRONOS slice; not full gameplay CPU |
| Bus/memory | No accepted integrated cost benchmark | SMS memory slice exists; measure transaction cost when benchmark harness is available |
| VDP | No accepted integrated cost benchmark | Device-state core only; no renderer or Z80 I/O integration |
| CHRONOS + Z80 + bus + VDP + PSG | Not available | No common integrated SMS frame path yet |
| SMS without FM, total frame | BLOCKED / NOT RUN | Cannot claim compliance with 8.00 ms |
| SMS with FM + PSG, total frame | BLOCKED / NOT RUN | YM2413 V2 integration and joint machine path do not yet exist |

The current architecture state explicitly limits the Z80, VDP and PSG to partial/device-local slices and records the first vertical SMS machine as blocked. See WORK_STATE.md, docs/z80/Z80_OPCODE_MATRIX_20261225.md, VDP_SMS1_001.md and SMS_MEM_001.md.

## 5. Integrated benchmark acceptance protocol

Once the vertical SMS machine can execute a complete guest frame:

1. Pin the exact source SHA, Rust toolchain, build profile, CPU, OS, power mode and workload/fixture identity.
2. Use a deterministic synthetic SMS workload initially; do not use the prohibited S0/OutRun baseline.
3. Warm up, then collect repeated frame samples in Release mode without host pacing or presentation.
4. Measure the total step_frame() backend cost and exclusive costs for Z80, bus/memory, VDP, PSG and CHRONOS.
5. Record p50/p95/p99/max, raw samples, allocations/frame, bytes copied/frame and instrumentation overhead.
6. Repeat on the target Windows x64 machine. Hosted CI is useful for regression detection but is not, by itself, target-machine sign-off.
7. Classify each result as PASS, FAIL, BLOCKED or NOT RUN and tie it to the exact source SHA. SKIPPED is not PASS.

**Approval rule:** the SMS no-FM integrated frame benchmark cannot PASS unless the measured backend frame cost respects the 8.00 ms hard ceiling. Component approvals additionally require their own cost evidence and must not hide an over-budget integrated result.

## 6. Explicit non-claims

As of this record, no current integrated SMS frame timing is available. No claim is made that the present SUN V2 completes a frame in 8.00 ms, 16.67 ms, or any other value. The existing PSG microbenchmark is the only directly runnable SMS V2 device-local performance benchmark identified here.
