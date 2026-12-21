# SUN V2 — SMS1 VDP throughput benchmark

## Objective

Measure the isolated throughput of the SMS1 Mode 4 static frame renderer with
no sound device, audio mixer, host audio callback, GUI, GPU presentation, or
frame pacing in the dependency graph.

The target is **800 complete frames per second** (1.25 ms/frame). The benchmark
reports p50, p95, p99 and mean frame time. The primary target gate is the
throughput implied by p95 frame latency: p95 frame time must be at most 1.25 ms
(equivalent to at least 800 frames/s at that latency percentile).

## Workload

- 256 x 192 SMS1 Mode 4 output.
- 64 configured 8x8 sprites, arranged as eight groups of eight.
- Up to eight visible sprites per active scanline in each sprite band.
- Deterministic, non-uniform background tile patterns and CRAM palette.
- Fixed vertical-scroll input (zero for all 192 lines).
- No ROM or BIOS is loaded or required.
- No PSG, YM2413, mixer, CPAL, Slint, WGPU, scheduler, or Z80 dependency.

Three paths are measured separately:

1. `sprites`: invokes `SmsVdp::render_sprites_scanline` for all 192 lines,
   isolating sprite SAT evaluation and sprite-layer pixel composition. It does
   not render the background or allocate a composed full-frame buffer.
2. `indexed`: `SmsVdp::render_mode4_static_frame` (background + sprite
   evaluation/composition, returning palette-indexed scanlines).
3. `rgb8`: the same full-frame path plus `VdpMode4StaticFrame::convert_to_rgb8`.

Each sample renders 16 frames. There are three warm-up batches and 101 measured
samples per path. The benchmark computes a digest over all output pixels and
sprite metadata and asserts that it remains identical across samples.

## Run

From the repository root:

```powershell
cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-vdp-bench --bin vdp-bench
```

For three independent process runs on Windows:

```powershell
.\SUN-V2\benchmarks\vdp\run_windows_benchmark.ps1
```

The script records CPU, Windows, Rust/Cargo versions, commit SHA, and each
process output. It does not change power plan, affinity, or process priority.
Add `-NativeCpu` to run a host-specific Release build with
`RUSTFLAGS=-C target-cpu=native`; this is an experimental upper-bound
measurement and must not be treated as a portable distribution build. Compare
default and native runs separately on the same machine.

## Interpretation and limitations

This is a **VDP-only stable-state frame-rendering microbenchmark**. It measures
the current pure 192-line Mode 4 rendering/composition API, not CHRONOS raster
advancement, per-dot or mid-scanline register writes, interrupt scheduling,
host presentation, or end-to-end gameplay. It must not be reported as full
emulator FPS.

The sprite-only, indexed and RGB8 paths must be compared separately. A gain in indexed
rendering does not establish a gain in RGB conversion or in the integrated
runtime. Compare runs on the same host, power profile, toolchain, commit, and
build flags. Retain all three process results and compare the median of their
p50/p95/p99 values; do not select only the best run.

The benchmark does not freeze or validate hardware accuracy. Its synthetic
state is a performance workload, not a conformance fixture. Changes made in
response to this benchmark still require the relevant correctness tests and
must preserve the renderer's documented unresolved cases.


## Baseline and regression protocol

For the recorded A/B results, interpretation, acceptance criteria, and mandatory comparison procedure for future VDP changes, see [VDP performance baseline and regression protocol](../../docs/VDP_PERFORMANCE_BASELINE_AND_REGRESSION_PROTOCOL.md). Every PR that changes VDP behavior or its hot paths should reference that protocol and attach relevant correctness and A/B evidence.
