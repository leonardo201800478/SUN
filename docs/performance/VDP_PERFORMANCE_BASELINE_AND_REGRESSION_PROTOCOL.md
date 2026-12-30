> **BASELINE HISTÓRICA / PROTOCOLO — 30/12/2026.** As medições antigas deste documento são específicas do renderer/workload e SHA indicados. PR #2243 adicionou caminhos VDP SMS2/224/240 e mudanças de apresentação; comparar desempenho atual exige o mesmo workload e part number, com build/configuração controlados. Não converter VDP-only FPS em FPS de gameplay nem inferir ganhos de runtime completo.

---

# SUN V2 — SMS1 VDP performance baseline and regression protocol

**Status:** experimental static-renderer performance evidence. This document does not certify VDP completeness or authorize gate promotion.

**Scope:** SMS1 Mode 4 static rendering, 256 × 192, without audio, Z80, scheduler, GUI, host presentation or frame pacing.

**Rule:** performance improvement never compensates for loss of correctness, determinism, or an already validated behavior.

## 1. What is measured

The benchmark example is `crates/sms-vdp/examples/vdp_bench.rs`. Its mainline A/B workflow is `.github/workflows/sms-vdp-mainline-ab.yml`.

It measures three paths independently:

- **sprites:** SAT evaluation and sprite scanline rendering for 192 lines; no background render or full-frame composition.
- **indexed:** static Mode 4 frame rendering, including background and sprite evaluation/composition, returning palette-indexed scanlines.
- **rgb8:** the indexed path plus conversion from the supplied CRAM snapshot to RGB8.

Deterministic synthetic workload:

- 256 × 192 output;
- 64 configured sprites, arranged in eight groups, with up to eight visible sprites per active scanline;
- non-uniform tile patterns, name-table attributes and CRAM;
- fixed vertical scroll (zero for all 192 lines);
- three warm-up batches per process;
- 101 measured samples per path and 16 frames per sample;
- five interleaved baseline/candidate process pairs per build profile.

The full-output digest covers every pixel and the sprite metadata for each path. It is calculated outside the timed region so digest work does not bias renderer throughput. The benchmark uses `cargo --locked`.

No ROM or BIOS is loaded. The benchmark has no PSG, YM2413, mixer, CPAL, Slint, WGPU, Z80 or CHRONOS dependency.

## 2. Accepted mainline A/B — planar row LUT

The LUT optimization was ported onto the mainline tile-row cache baseline. The accepted comparison uses:

- baseline main SHA: `9b2cb14c79feecde25abfa75c83c57ef3774956e`;
- candidate PR HEAD: `9b98bdc1a61f65a3a9c3fa258c713a40011ccd5d`;
- PR #1978 merge SHA: `5e9592c472849a4cd90dc302a8f9e50eb429588e`;
- A/B workflow run: `51132954990`;
- CI run on the exact candidate HEAD: `51132955034`;
- artifact: `17578817283`;
- artifact SHA-256: `a6a2c4070b82f5422365ebbedbd043ca734dde578938b584adfb6f3021c00702`;
- runner: Windows Server 2025 Datacenter, AMD EPYC 9V74 80-Core;
- rustc: `1.100.1`.

Five interleaved process pairs were measured separately for portable and `target-cpu=native`. Values below are medians across the five process results. Latency is in microseconds per frame.

| Profile/path | p50 baseline → candidate | p95 baseline → candidate | Median FPS gain |
|---|---:|---:|---:|
| Portable Indexed | 262.688 → 218.650 | 266.950 → 227.963 | +20.14% |
| Portable RGB8 | 293.619 → 249.275 | 297.769 → 254.750 | +17.79% |
| Native Indexed | 252.038 → 203.025 | 348.800 → 220.581 | +24.14% |
| Native RGB8 | 282.700 → 232.550 | 289.519 → 236.756 | +21.57% |

The sprites-only control does not execute the LUT. Its portable p50/p95 latency changed by +0.20%/−0.11%; native p50/p95 changed by +2.41%/+2.02%. This control is retained as a measure of run-to-run variation and is not attributed to the LUT.

Full digests were identical between baseline and candidate in all five process pairs and both build profiles:

- sprites: `0xD1FFDD63668D7D0F`;
- indexed: `0x8813A0A6534F31A5`;
- RGB8: `0x415F4BDEE49ACCC4`.

### Interpretation

The A/B shows an isolated static-renderer throughput improvement for indexed and RGB8 paths. It does not show an equivalent gain in the sprites-only control, and does not prove gameplay FPS, host presentation rate, physical VDP timing, raster behavior or commercial-game compatibility.

The benchmark prints an 800 FPS isolated p95 threshold as a workload target. That is not an integrated runtime gate and does not authorize gate promotion.

## 3. Tile-row cache provenance

PR #1977 ported the tile-row fetch cache and its differential test to mainline in merge SHA `9b2cb14c79feecde25abfa75c83c57ef3774956e`.

That PR's exact-HEAD CI and post-merge CI passed. Its test covers 12 deterministic VRAM states × 7 scanlines × 6 vertical-scroll values and compares the cached renderer against a pixel-reference implementation.

The original tile-row cache A/B results were measured on a different historical branch baseline. They are not presented here as a new mainline A/B result for #1977. The accepted LUT A/B above compares the mainline state after #1977 against the LUT candidate.

## 4. Mandatory protocol for future VDP changes

### A. Before changing the renderer

- Record the exact baseline SHA, toolchain, OS, runner/CPU, build flags and benchmark source revision.
- Run all three existing paths and retain all process outputs.
- Identify the expected affected path. If a feature is not represented by the current workload, add a dedicated benchmark rather than extrapolating.
- Keep portable and native CPU results separate.

### B. Prove correctness first

- Add functional or differential tests before interpreting performance.
- Compare full pixel output and relevant metadata against an independent reference or a preserved reference path.
- Cover relevant edge cases: tile and scanline boundaries, horizontal/vertical scroll, vertical-scroll lock, flips, R3/R4 masks, palette selection, priority, backdrop, clipping, sprite limits, collision and overflow.
- For register changes, test the applicable read/write, latch, mask and observable-state contracts.
- For raster or temporal behavior, the static benchmark is insufficient. Require an accepted temporal contract and CHRONOS-specific tests. Do not infer physical microtiming.
- Preserve determinism, snapshots, atomicity and `BlockUnresolved` for unresolved behavior.

### C. Measure baseline and candidate

- Compare exact baseline and candidate SHAs on the same runner and under equivalent conditions.
- Prefer interleaved baseline/candidate process pairs to reduce drift.
- Report p50, p95 and p99 latency, corresponding throughput, median/mean and all raw process results.
- Compare sprites, indexed and RGB8 independently.
- Investigate p95/p99 regressions even if median FPS improves.
- Verify full-output digests and retain differential correctness tests. A matching digest is not a substitute for adequate test coverage.

### D. Decision criteria

- **Accept:** relevant correctness tests pass; no unexplained output/determinism difference; applicable CI checks PASS on the exact HEAD; performance impact is measured and explained.
- **Investigate:** digest stable but coverage insufficient; high variance; p95/p99 regression; or inconsistent portable/native results.
- **Reject or correct:** functional divergence, determinism regression, unauthorized timing assumptions, or inconclusive evidence.
- **Do not promote:** any applicable check is failed or pending. `SKIPPED` is not `PASS`.

## 5. Regression matrix

| Changed area | Expected benchmark path | Additional correctness coverage |
|---|---|---|
| Planar fetch/decoding | Indexed, RGB8 | Exhaustive byte/bit-order and pixel differential tests |
| Background, scroll, name table | Indexed, RGB8 | Scroll, locks, masks, flips, priority, backdrop |
| SAT, sprites and clipping | Sprites, Indexed, RGB8 | Per-line limit, clipping, collision, overflow, ordering |
| CRAM/palette/conversion | RGB8; Indexed if selection changes | All palette entries, channel ordering and conversion |
| Layer composition | Indexed, RGB8 | Priority, transparency, backdrop and overlap |
| Registers/ports/latches | Affected path after integration | Read/write contracts, latch, masks and state |
| Raster/IRQ/mid-frame writes | Not covered by current benchmark | New temporal benchmark and CHRONOS tests, only with accepted timing evidence |

## 6. Execution

From the repository root:

```powershell
cargo run --manifest-path crates/sms-vdp/Cargo.toml --release --locked --example vdp_bench
```

The paired A/B workflow runs on PRs changing the VDP renderer, benchmark example, workspace manifests or the workflow itself, when the PR targets `main`. It checks out the exact base SHA, copies the identical benchmark source into the baseline worktree, then interleaves baseline/candidate process runs.

## 7. Evidence boundary

This is static SMS1 Mode 4 rendering evidence only. It does not establish VDP temporal accuracy, complete hardware behavior, gameplay readiness, integrated 60 FPS, raster stepping or CHRONOS behavior. It does not promote G0–G7.

Classify new claims explicitly as FACT, OBSERVATION, HYPOTHESIS or UNKNOWN. Preserve UNKNOWNs; do not infer reset values, mapper identity or microtiming from a performance benchmark.
