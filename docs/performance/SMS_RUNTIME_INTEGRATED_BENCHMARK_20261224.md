> **BASELINE HISTÓRICA — 24/12/2026.** Este relatório continua válido apenas para o workload sintético, build, ferramenta e SHAs indicados no próprio documento. Não representa desempenho da main atual nem execução de jogo comercial. Resultados posteriores de benchmarks também devem ser classificados por workload e SHA; não comparar diretamente métricas sintéticas distintas nem converter FPS sintético em compatibilidade/gameplay.

---

# SMS Runtime Integrated Benchmark — 2026-12-24

**Status:** reproducible synthetic benchmark baseline; measurement only. This report does not approve G6 or `SMS_PERF_BUDGET_001`.

## Provenance

- Repository: `leonardo201800478/SUN`
- PR: [#2075](https://github.com/leonardo201800478/SUN/pull/2075)
- Source PR HEAD: `1d802f9c95c3a469187968b4d3a91eb1b33cc00c`
- Tested PR merge commit: `7d2fee99179808ad4c053996db862872a3759092`
- Workflow: `SUN V2 integrated SMS runtime benchmarks`, run `51634260319` (run #40)
- Job: `159600909392`
- Artifact: `sun-v2-sms-runtime-benchmark-7d2fee99179808ad4c053996db862872a3759092`
- Artifact SHA-256: `5cd8ca77f3879c2bb516b29119d83a0a6585b15998f55895fd2bd92c477f1f05`
- Toolchain: Rust 1.100.1, Windows x64, MSVC Release.

## Workload and boundaries

Each of three independent processes performed 101 samples per required metric. `IntegratedMachineFrame` measures serial Z80 + CHRONOS + bus/memory + VDP + PSG digital advancement, including active-line assembly and frame completion.

Inputs are synthetic and explicit: 1:1 clock ratio, fixed 4-T-state raster intervals, NOP cartridge, supplied PSG snapshot, identity FIR and deasserted fixture WAIT. The benchmark does not establish a physical SMS clock, raster phase, power-on profile or hardware timing.

Excluded from `IntegratedMachineFrame`: PSG capture, PCM/DSP, WASAPI, WGPU, GUI and host pacing. These are measured as separate stages where the runner supports them.

## Integrated frame results

Times are milliseconds; throughput is completed synthetic frames per second.

| Process | Samples | p50 | p95 | p99 | Max | Throughput |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 101 | 1.375 | 2.322 | 2.373 | 2.375 | 653.250 |
| 2 | 101 | 1.393 | 1.478 | 1.597 | 1.618 | 714.803 |
| 3 | 101 | 1.548 | 2.408 | 2.594 | 2.691 | 587.000 |

All three processes produced the same `integrated_machine_frame_digest`: `dd2b852f7c61c735`.

## Allocation validation

The workflow validates both `vdp_frame_path_inclusive` and `integrated_machine_frame` in every process.

| Metric | Main-thread allocations | Main-thread allocated bytes |
|---|---:|---:|
| `vdp_frame_path_inclusive` | 0 | 0 |
| `integrated_machine_frame` | 0 | 0 |

Allocation instrumentation is main-thread scoped. Allocations performed by WGPU/WASAPI worker threads are excluded. Frame-buffer recycling preserves the scanline vector allocation while clearing its length before the next frame; the runtime tests verify 192 scanlines per completed frame and pointer reuse.

## Host availability

- WGPU: available; adapter was **Microsoft Basic Render Driver** (`device_type=Cpu`, DX12). Readback matched. This is not physical-GPU performance evidence.
- WASAPI: unavailable on the hosted runner. Endpoint creation failed with Windows error `0x80070490` (`Element not found`). No physical audio-output result is claimed.

## Evidence classification and limits

- **FACT:** the named workflow completed three independent processes, 101 samples per required metric, matching frame digests, and zero measured main-thread allocations in both frame paths.
- **OBSERVATION:** the reported timings and throughput describe this hosted Windows x64 runner and the explicit synthetic workload only.
- **UNKNOWN:** physical SMS timing, production I/O/IRQ, YM2413/FM, commercial-ROM gameplay, physical audio endpoint behavior and physical-GPU throughput are not measured here.
- **HYPOTHESIS:** none promoted.

`SMS_PERF_BUDGET_001` / 8 ms remains **NOT SIGNED OFF**. These results do not close G6, prove 60 FPS gameplay, or authorize changes to CHRONOS timing semantics.
