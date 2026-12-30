> **BASELINE HISTÓRICA DE MICROBENCH — 30/12/2026.** Os números abaixo pertencem ao SHA, toolchain, workload e ambiente indicados no relatório. PRs posteriores otimizaram PSG/DSP/resampling; não reutilizar essas métricas como desempenho atual sem rerun. Microbench PSG não representa custo do runtime completo nem FPS de gameplay.

---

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

Four independent workflow executions ran three Release processes each (12 processes total):

- [#47212792429](https://github.com/leonardo201800478/SUN/actions/runs/47212792429), artifact `15778995590`, benchmark source SHA `6418ca5f964dd69d523a3ad66206fd6d860d1c5a`.
- [#47212969529](https://github.com/leonardo201800478/SUN/actions/runs/47212969529), artifact `15777453014`, rustfmt-only source SHA `86a4f9f57c08854d74a6da53220c6696e8c886b8`.
- [#47213268800](https://github.com/leonardo201800478/SUN/actions/runs/47213268800), artifact `15779000530`, report-update PR head `fb654835fbe7df26acb72b3e1fef39d9919b7a9`; benchmark source unchanged.
- [#47213505634](https://github.com/leonardo201800478/SUN/actions/runs/47213505634), artifact `15778261524`, final benchmark PR head `5e223b8567cb347fc521b062e51e04465b2e7736`; benchmark source unchanged.

| Field | Value |
|---|---|
| Runner | Windows Server 2025 Datacenter x64 |
| CPU | AMD EPYC 7763 64-Core Processor |
| Rust/Cargo | 1.99.1 |
| Build | Release |
| Input clock | 3,579,545 Hz |
| Sample | 40 × approximately 100 ms virtual time per scenario/process |

### 7.3 Aggregate results

Values are medians across the 12 process runs and, within each family, across its three rate/period variants. Throughput is emulated seconds per measured wall-clock second.

| Workload family | Chunk | p50 (µs) | p95 (µs) | p99 (µs) | Throughput (× realtime) | ns/internal tick |
|---|---:|---:|---:|---:|---:|---:|
| Fixed periodic | Bulk | 56.1 | 63.4 | 88.8 | 1,683× | 2.51 |
| Fixed periodic | 256 clocks | 71.3 | 103.1 | 110.0 | 1,315× | 3.19 |
| Fixed periodic | 16 clocks | 232.0 | 280.1 | 311.0 | 421× | 10.37 |
| Fixed white | Bulk | 56.1 | 63.2 | 89.5 | 1,722× | 2.51 |
| Fixed white | 256 clocks | 70.1 | 81.6 | 98.9 | 1,394× | 3.13 |
| Fixed white | 16 clocks | 232.0 | 289.1 | 322.5 | 416× | 10.37 |
| Tone-2 periodic (experimental) | Bulk | 53.1 | 60.5 | 85.9 | 1,794× | 2.37 |
| Tone-2 periodic (experimental) | 256 clocks | 70.1 | 90.0 | 100.3 | 1,383× | 3.13 |
| Tone-2 periodic (experimental) | 16 clocks | 232.0 | 276.9 | 357.3 | 417× | 10.37 |
| Tone-2 white (experimental) | Bulk | 52.6 | 68.2 | 82.4 | 1,865× | 2.35 |
| Tone-2 white (experimental) | 256 clocks | 69.2 | 86.1 | 100.2 | 1,377× | 3.09 |
| Tone-2 white (experimental) | 16 clocks | 232.0 | 272.3 | 351.9 | 415× | 10.37 |

### 7.4 Runner variance and interpretation

Across the 36 process observations per workload family, hosted-runner throughput ranges were broad:

| Workload family | Bulk range | 256-clock range | 16-clock range |
|---|---:|---:|---:|
| Fixed periodic | 830–2,807× | 698–2,459× | 271–821× |
| Fixed white | 886–2,834× | 986–2,484× | 322–801× |
| Tone-2 periodic | 777–2,774× | 639–2,403× | 273–826× |
| Tone-2 white | 783–2,809× | 769–2,391× | 274–824× |

Runner scheduling noise is material, so these absolute throughput values are regression baselines, not desktop CPU predictions. The robust result is relative: 16-clock calls are approximately 4.0–4.5× slower than bulk advancement by median throughput. Bulk and 256-clock advancement are substantially closer. This is API-call overhead in the isolated digital core; it does not authorize changing machine-time boundaries or CHRONOS safe horizons.

For every individual scenario, the final-state checksum was identical across all three chunk sizes and all 12 process repetitions. White-noise and Tone-2 comparison workloads do not show a consistent large CPU penalty over fixed periodic noise in this benchmark. Small differences are not treated as meaningful because runner scheduling variance is substantial.

A paired run on the target Windows machine and an integrated SMS frame-level measurement are still required before performance sign-off.

### 7.5 What remains unresolved

This benchmark does not resolve Tone-2 hardware phase, divider reset/write phase, noise-clock node naming, SMS1 I/O acceptance, analog output gain, PCM generation or integrated frame cost. `BlockUnresolved` remains the default Tone-2 policy; no production PSG behavior was changed.


---

## Atualização de execução — 2026-12-22 (refresh de regressão)

**Workflow:** [SUN V2 PSG microbenchmarks #51034060259](https://github.com/leonardo201800478/SUN/actions/runs/51034060259)
**Execução SHA:** `75697f3b983c435a48fe22f9f622a0229f95baab`
**Job:** `157565209741` — PASS.
**Ambiente:** Windows Server 2025 Datacenter x64; AMD EPYC 7763; Rust/Cargo 1.100.1; Release.
**Repetições:** 3 processos independentes, 40 amostras por cenário/processo, 100 ms virtuais por amostra; 12 combinações de workload × 3 granularidades × 3 processos = 108 linhas CSV.
**Entrada:** 3,579,545 Hz; 357,954 input clocks por amostra; 22,372 ticks internos por amostra. O SHA executado é uma branch de integração desktop; o compare com main não contém alterações nos arquivos `crates/sms-psg/**` ou no harness de benchmark.

### Resultados atuais

Valores abaixo são medianas de nove observações por família (três períodos × três processos). p50/p95/p99 são medianas dos percentis por processo, em microssegundos. Throughput é tempo virtual emulado por segundo de tempo de parede.

| Família | Chunk | p50 (µs) | p95 (µs) | p99 (µs) | Throughput |
|---|---:|---:|---:|---:|---:|
| Fixed periodic | Bulk (357,954) | 57.3 | 62.8 | 91.1 | 1,755× |
| Fixed periodic | 256 clocks | 70.7 | 126.6 | 139.5 | 1,338× |
| Fixed periodic | 16 clocks | 232.1 | 291.8 | 329.2 | 407× |
| Fixed white | Bulk (357,954) | 56.6 | 77.1 | 85.0 | 1,611× |
| Fixed white | 256 clocks | 68.9 | 104.9 | 141.9 | 1,324× |
| Fixed white | 16 clocks | 232.2 | 357.9 | 367.3 | 401× |
| Tone-2 periodic* | Bulk (357,954) | 54.0 | 66.1 | 80.3 | 1,744× |
| Tone-2 periodic* | 256 clocks | 70.1 | 88.3 | 101.2 | 1,399× |
| Tone-2 periodic* | 16 clocks | 232.2 | 347.3 | 456.0 | 410× |
| Tone-2 white* | Bulk (357,954) | 56.1 | 65.6 | 75.3 | 1,757× |
| Tone-2 white* | 256 clocks | 68.8 | 83.0 | 95.9 | 1,429× |
| Tone-2 white* | 16 clocks | 232.0 | 409.7 | 447.8 | 401× |

\* Tone-2 cases use `IndependentCounterObservation`, explicitly non-default and experimental. Their throughput is a software-cost measurement only, not approval of Tone-2/noise phase behavior.

### Interpretação e comparação com a campanha anterior

- Os checksums finais permaneceram idênticos entre chunks para cada cenário nas três repetições. Isso reforça chunk invariance nos estados e intervalos medidos; não substitui a validação integrada da máquina.
- O caminho de 16 clocks permanece aproximadamente 4.0–4.4× mais lento que bulk. Chunks de 256 clocks ficam aproximadamente 1.2–1.3× abaixo do bulk. A evidência aponta overhead de chamadas muito pequenas, não um motivo para alterar fronteiras temporais ou safe horizons de CHRONOS.
- Os resultados absolutos variam em relação à campanha histórica de 12 processos (Seção 7). Runner/hosted scheduling continuam sendo fonte de dispersão; use este refresh como regressão no mesmo tipo de runner, não como previsão de FPS do desktop.
- **Gearsystem 3.9.27:** a campanha disponível é funcional/diferencial, não um benchmark de throughput PSG. GEAR-001 observou avanço do LFSR no intervalo audível e ausência de avanço na janela atenuada; GEAR-002 observou razão 0.5 ao dobrar Tone 2 period 64→128; GEAR-003 passou 2,048 offsets × 2 fresh loads (4,096 pares, 4,094 discriminantes); GEAR-004 passou a sequência de atenuação 0→15→3. N02 12T passou 12/12 no Gearsystem e Mesen2, enquanto ares passou 6/12. Esses resultados sustentam observações de compatibilidade específicas, mas não fornecem um número de throughput comparável ao SUN. GEAR-006 ainda registra divergência Gearsystem/ares quanto ao avanço do LFSR durante mute.
- O antigo número de OutRun (Gearsystem 123.49 FPS com FM versus SUN 43–52 FPS com FM) é uma referência observacional de jogo completo, com metodologia não controlada equivalente; não é uma medição isolada do PSG e não pode ser usada como comparação direta deste microbenchmark.

### Disposição atual

**PASS WITH LIMITATIONS — PSG digital device-local core e desempenho do núcleo.** O refresh confirma execução Release e checksums estáveis no escopo medido. **Não declarar PSG completo:** produção `IoWrite`/resolver BUS-A07 permanece bloqueado; Tone-2/noise e fase do divisor continuam `BlockUnresolved`/UNKNOWN; reset universal, perfil PAL/PAL-M, PCM, mixer, filtros, CPAL e áudio de gameplay não são cobertos. Issue #1509 permanece aberta para esses limites. Nenhuma otimização de produção ou mudança temporal é autorizada apenas por este benchmark.
