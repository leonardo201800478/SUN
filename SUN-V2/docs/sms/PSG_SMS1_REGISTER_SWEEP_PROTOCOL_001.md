# SMS1 PSG — eight-register data sweep and four-emulator capture protocol 001

**Status:** ROM corpus generated; static validation PASS; four-emulator runtime capture and identity collation PASS on SUN HEAD `b0c3c37a526e2f27f3eb52e4edda1029e513fda2` (workflow `49058934185`).
**Target profile:** SMS1 NTSC-U diagnostic stimulus. Emulator-reported SMS profile is not a physical ASIC identity.
**Research item:** R4-N02 / PSG write-select, latch persistence and observable output.
**Production impact:** none. No production PSG, CHRONOS, V2, mixer, CPAL or YM2413 code is changed.

## 1. Purpose

Collect reproducible data from four independently developed emulator implementations using identical SUN-generated ROMs. Preserve the raw outputs and exact provenance so future SUN V2 PSG traces can be compared against them.

The corpus is a stimulus generator, not a hardware oracle. Emulator agreement is classified as cross-implementation OBSERVATION, never silently promoted to silicon FACT.

## 2. ROM corpus

The batch generator emits eight independent 32 KiB SMS images and JSON manifests. Each register has a fresh cold-start ROM; no case inherits state from a previous run.

| Register index | SN76489 register | Data values | Expected observable |
|---:|---|---:|---|
| 0 | Tone 0 period high bits | 0..63 | Tone 0 frequency response |
| 1 | Tone 0 attenuation | 0..15 | Tone 0 level response |
| 2 | Tone 1 period high bits | 0..63 | Tone 1 frequency response |
| 3 | Tone 1 attenuation | 0..15 | Tone 1 level response |
| 4 | Tone 2 period high bits | 0..63 | Tone 2 frequency response |
| 5 | Tone 2 attenuation | 0..15 | Tone 2 level response |
| 6 | Noise control | 0..7 | Noise mode/rate response |
| 7 | Noise attenuation | 0..15 | Noise level response |

Every data byte is followed by a bounded CPU delay loop of 0x2000 iterations (26*n+32 T-states), approximately 59.6 ms at the SMS1 NTSC-U CPU clock. The manifest records every OUT instruction's ROM offset and start/end T-states. The final observation interval is included in the capture-duration calculation.

The generated artifact is immutable input to every emulator job. The versioned `sms1_psg_register_sweep_sha256.json` file pins both ROM and manifest SHA-256 for each register; the runner verifies both before launching an emulator. The original Windows artifact used CRLF manifest line endings; its original per-manifest hashes are retained as `source_artifact_manifest_sha256`. The generator now writes explicit UTF-8 LF manifests so Linux and Windows produce identical canonical bytes.

## 3. Pinned emulator references

| Emulator | Source revision | Runtime capture boundary |
|---|---|---|
| ares | v148, `0aafd85789215e84e1e43415c07d4c88461b7899` | Native pre-resampler four-channel mono PSG mixer; supplementary write/post-write state trace (Tone 0, Tone 2 and noise internals; Tone 1 internals not included) |
| Gearsystem | 3.9.27, `7babc530c30b5bfd06f300a899e44074f8cadcbc` | Selected isolated channel's research-only Blip debug buffer at 110 kHz |
| Mesen2 | 2.1.1, `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1` | Native stereo PSG samples after Blip, averaged to mono at 96 kHz |
| Genesis Plus GX | `2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0` | Native stereo Blip samples before optional host filters, averaged to mono at 48 kHz; YM2413 disabled |

Instrumentation is applied only to disposable checkouts at these exact source commits. No patch is copied into upstream repositories or SUN production code. The capture workflow records its exact SUN HEAD and stores the raw PCM, per-run metadata and, for ares, the bounded write/post-write state trace.

MAME remains SOURCE-ONLY under the existing project decision; it is not part of this four-emulator runtime matrix.

## 4. Capture execution

Workflow: `.github/workflows/psg-register-sweep-capture.yml`.

Each emulator job:
1. checks out the same SUN commit;
2. regenerates and statically validates the eight ROM/manifest pairs;
3. checks out the pinned emulator source and applies exact-anchor disposable instrumentation;
4. builds the emulator with the documented SMS-capable configuration;
5. starts a fresh emulator process for each ROM, with BIOS disabled/absent where the harness supports that setting;
6. captures enough samples to cover the final scheduled data-value observation window;
7. verifies ROM SHA, sample count, non-empty signal, PCM SHA and any available digital trace;
8. uploads an emulator-specific artifact.

The audio capture length is derived from the final data-write T-state plus its manifest observation interval and a 250 ms frontend-buffer guard. That guard is host capture margin, not a claim about virtual hardware timing.

## 5. Required artifact contents

The ares write-state trace uses the versioned `SUNPSG1\0` container: an 8-byte magic followed by packed 37-byte records. With per-clock recording disabled, every PSG port write contributes exactly two records: kind 1 (address/data before the PSG write) and kind 2 (post-write latch/channel and exposed internal state). The runner verifies the record count equals twice the manifest PSG write count and closes the trace on the final write. This bounded trace avoids storing millions of per-clock records.


For each emulator and each register:
- original .sms image and matching .json manifest;
- raw PCM bytes without lossy encoding;
- capture metadata with emulator commit, profile, capture boundary, sample rate/format, sample count, duration, signal metrics and PCM SHA-256;
- any available digital write/state trace and its SHA-256;
- exact SUN source HEAD and workflow run identity.

The combined collator checks that all four emulators used byte-identical ROM and manifest files and that every raw PCM/digital-trace file matches its recorded hash. It does not perform sample-wise equality, phase alignment or amplitude ranking.

## 6. Interpretation rules

- PCM RMS, peak, zero crossings and transition counts are descriptive within a capture pipeline only.
- ares four-channel mono, Gearsystem isolated-channel debug PCM, Mesen2 mono downmix and Genesis Plus GX mono downmix have different signal topology, gain, resampling and capture boundaries.
- Do not compare raw sample indices across implementations without an independently verified time origin and resampler model.
- A missing/empty channel capture is FAIL for the capture job, not evidence that the physical PSG is silent.
- Build success is not runtime PASS. A runtime PASS proves that the pinned emulator executed the fixture and produced a valid captured artifact; it does not prove hardware accuracy.
- Emulator disagreements remain implementation-level observations until resolved with primary hardware evidence or additional independent references.


## 7. Historical short-probe baseline (before the eight-register corpus)

These are previously collected reference captures using the earlier short `tone-period` and `volume-data` ROMs. They are preserved as a historical starting point, not merged with the new eight-ROM register sweep. The two stimuli used the same ROM hashes across the four emulator runs.

**Tone-period ROM SHA-256:** `f1bd57f53489bcda646acee562ffcecfad5ed7564ae38f46fb3bafb08acb48ab`

| Emulator | Samples | Sample rate | Duration | AC RMS | Peak | Mean/DC | Transitions | Zero crossings | PCM SHA-256 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| ares v148 | 65,536 | 223,721.5909 Hz | 292.94 ms | 0.125000 | — | — | 267 | — | Not recorded |
| Gearsystem 3.9.27 | 32,000 | 110,000 Hz | 290.91 ms | 0.210848 | — | — | 31,857 | — | Not recorded |
| Mesen2 2.1.1 | 28,164 | 96,000 Hz | 293.375 ms | 4085.8663 | 8210 | 70.4374 | 28,123 | 263 | `bbd636234192008094dc578dc46c84e8c005bfc5746167bdb92168f1f7d807b3` |
| Genesis Plus GX | 14,418 | 48,000 Hz | 300.375 ms | 2041.4491 | 4157 | 74.7918 | 13,658 | 252 | `54a732801b2522001bf56bb2d4c00b21cb9ce0710072fb096a5a6b658fe3d380` |

**Volume-data ROM SHA-256:** `1ca63ea3f3d2e545a72a670c32ab3734591f1b09fa2f07f9500fa37383476c94`

| Emulator | Samples | Sample rate | Duration | AC RMS | Peak | Mean/DC | Transitions | Zero crossings | PCM SHA-256 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| ares v148 | 65,536 | 223,721.5909 Hz | ~292.94 ms | 0.0025836 | — | — | — | — | `a2e903ad4ad3942579bb25f98df9a3f77c56d3d4647c5d5bb0776bf355b91581` |
| Gearsystem 3.9.27 | 32,000 | 110,000 Hz | ~290.91 ms | 6891.8349 | — | — | — | 258 | `7beefc17b09b99ab9140e29cd2ad25c9045c6e9c0436a786b99181d14f17e1e7` |
| Mesen2 2.1.1 | 27,907 | 96,000 Hz | 290.6979 ms | 4070.4849 | 8151 | 68.6024 | 27,648 | 256 | `f813aa74e78de3a7d7b1f5e6d900bf3ba3bd7217fee4fd322a59d1cd2bd0f723` |
| Genesis Plus GX | 14,418 | 48,000 Hz | 300.375 ms | 2032.6308 | 4211 | 74.5383 | 13,569 | 257 | `e3992db859617a6213d8019a977ac90652061a19abdcec86a96c2c28ac7b722f` |

**Interpretation of this baseline:**
- The Ares `volume-data` output is near silent while Gearsystem, Mesen2 and Genesis Plus GX produce active output. The pinned Ares source audit found its volume-register update path only in the latch-byte branch; the ROM sends subsequent data bytes without another latch.
- This is a code-level implementation divergence consistent with the documented SN76489 latch/data protocol. It does not establish which emulator is globally more accurate or independently prove physical SMS1 behavior.
- The raw AC RMS values cannot be ranked across implementations: Ares captures its native high-rate stream, Gearsystem uses an isolated debug channel, Mesen2 and Genesis Plus GX capture different Blip output rates and downmix boundaries. Their numerical scales are not calibrated to a common analog or digital reference.
- The old short captures do not cover all eight registers, and the durations do not establish the full value-by-value response. The new corpus and runtime campaign in Sections 2–6 supersede them for coverage, while retaining these original files/hashes as historical evidence.

## 8. Final runtime capture — workflow 49058934185

<details>
<summary>Exact run identity and artifacts</summary>

- Workflow: https://github.com/leonardo201800478/SUN/actions/runs/49058934185
- Conclusion: **SUCCESS**; all five jobs completed successfully.
- SUN source HEAD: `b0c3c37a526e2f27f3eb52e4edda1029e513fda2`.
- Branch: `research/r4-n02-psg-register-sweep-20261213`; PR #1681; base `main`.
- ares artifact: `16653415378`, ZIP SHA-256 `99cf62a1e71d95971c8f57cfba65cb506746feaf4e1fcaa4fdad605bc08a96e9`.
- Gearsystem artifact: `16652658921`, ZIP SHA-256 `9d5398499eb7f5000fc9d873985cda1c51d403e1dc03aaca95c88a8c6c5afc42`.
- Mesen2 artifact: `16652758693`, ZIP SHA-256 `c91524dcfb81986c258fe214c8e2d71f6930d09f95000a87e715752173d3799e`.
- Genesis Plus GX artifact: `16652343496`, ZIP SHA-256 `25e6c0d553a978cb6ba55d3ff6b52c94ed122235a043981701ac3ca452facd6b`.
- Four-emulator collator artifact: `16653346441`, ZIP SHA-256 `2c0eb6c4a8316172c8dc43eeb05154959d46f41be4190748140969eb290eedbc`.

</details>

### 8.1 Job results

| Job | Result |
|---|---|
| ares v148 — eight-register PCM and write-state traces | PASS |
| Gearsystem 3.9.27 — eight isolated-channel PCM captures | PASS |
| Mesen2 2.1.1 — eight-register PCM captures | PASS |
| Genesis Plus GX — eight-register PCM captures | PASS |
| Verify identical ROMs and collate capture metadata | PASS |

All four emulator indexes report `status=PASS`, exactly eight register results and the same SUN source HEAD. The collator reports `status=PASS`, classification `CROSS-IMPLEMENTATION OBSERVATION`, and explicitly sets cross-pipeline amplitude ranking to `NOT VALID` and direct waveform comparison to `NOT PERFORMED`.

### 8.2 Build provenance

| Emulator | Source commit | Binary SHA-256 | Instrumentation patch SHA-256 | Build toolchain |
|---|---|---|---|---|
| ares v148 | `0aafd85789215e84e1e43415c07d4c88461b7899` | `66dab55a3f62c0de316b29c1fd1658afe1fa28901c9472b1369c3c0539034099` | `2376f16d8e3bc04f4abe2797fc7a1d16e44442307e4928300a2c3faa967dc039` | CMake 3.31.6; Ninja 1.13.2; g++ 13.3.0 |
| Gearsystem 3.9.27 | `7babc530c30b5bfd06f300a899e44074f8cadcbc` | `168018af8fabd720cec185171d7d2e32ceb2576bc0ad9aa37ac0eb634dbc28ad` | `71d7be932fb3a629085c44b81f894716abf1764bfe2a46d584504e0f3d63fcc7` | g++ 13.3.0; SDL3 3.4.22 |
| Mesen2 2.1.1 | `137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1` | `1289e8410f5a647fb12024e1ba35e9e13840cfec1bc3e15ad812940cfe236374` | `276e89cfeb6451e758949d19b18c76efdd6f56b324f8b1a5313b33d3b21f1d6e` | g++ 11.4.0; .NET 11.0.100 |
| Genesis Plus GX | `2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0` | `e23de05a0a3b540038119b90a36bce21c46723bdb47201db52203c50d469a5af` | `beafbbc2ea3a0197154e9a7b3a5212c0b616ede6f6b8c9968bcabb49c1bf1767` | GCC 11.4.0; SDL2 2.0.20 |

The four builds used disposable instrumented source checkouts. No third-party emulator source or production SUN source was modified by instrumentation.

### 8.3 Eight-register result matrix

Each cell is the per-register runtime result. All 32 captures passed.

| Register | ares | Gearsystem | Mesen2 | Genesis Plus GX |
|---:|---|---|---|---|
| 0 — Tone 0 period | PASS | PASS | PASS | PASS |
| 1 — Tone 0 attenuation | PASS | PASS | PASS | PASS |
| 2 — Tone 1 period | PASS | PASS | PASS | PASS |
| 3 — Tone 1 attenuation | PASS | PASS | PASS | PASS |
| 4 — Tone 2 period | PASS | PASS | PASS | PASS |
| 5 — Tone 2 attenuation | PASS | PASS | PASS | PASS |
| 6 — Noise control | PASS | PASS | PASS | PASS |
| 7 — Noise attenuation | PASS | PASS | PASS | PASS |

The four-way collator independently confirmed, for each of the eight register cases, one identical ROM SHA-256 and one identical canonical manifest SHA-256 across all four implementations. This is 8/8 byte-identical stimulus pairs and 32/32 successful capture records.

The Mesen2 per-run metadata also reports PASS for all eight cases. Its four volume-register cases (1, 3, 5, 7) have nonzero PCM RMS and sample transitions; this establishes successful non-empty capture in that pipeline, not a calibrated attenuation curve or a physical output-level measurement. The same caution applies to the other implementations.

### 8.4 Signal and capture-boundary observations

| Emulator | Capture boundary | Sample rate |
|---|---|---:|
| ares | Native PSG mono mixer before Node::Audio::Stream filters/resampler; supplementary write-state trace | 223,721.5909 Hz |
| Gearsystem | Selected isolated debug channel buffer | 110,000 Hz |
| Mesen2 | Native PSG output after Blip; arithmetic mono average of left/right | 96,000 Hz |
| Genesis Plus GX | Native stereo Blip output before optional filters; arithmetic mono average | 48,000 Hz |

The PCM hashes are intentionally different between implementations. Sample rates, gain, channel topology, downmix and resampling boundaries differ. Do not compare RMS, peak or raw PCM hashes as an accuracy ranking. The collator verifies provenance/completeness and stimulus identity only.

### 8.5 Evidence classification and remaining unknowns

- **FACT (campaign execution):** these exact pinned binaries, built from the recorded commits and instrumented with the recorded patches, executed all eight byte-identical ROM/manifest pairs and emitted the captured files whose hashes are stored in the artifacts.
- **OBSERVATION:** all four implementations completed all 32 register captures; all eight stimulus pairs were identical across implementations; their capture pipelines produce different PCM representations.
- **HYPOTHESIS/INFERENCE:** cross-implementation agreement may guide the next discriminating test, but cannot by itself identify physical SN76489 behavior.
- **UNKNOWN:** physical SMS1 silicon acceptance/commit timing, analog output levels, and any behavior not directly represented by these capture boundaries.
- **NOT PERFORMED:** sample-aligned direct waveform comparison, physical hardware capture, and a full digital register-state comparison across all four implementations. Only ares provides the bounded supplemental write/post-write trace, which does not expose complete Tone 1 internal state.

The capture campaign is complete. R4-N02 itself remains open: these results are evidence inputs, not a production-model approval or closure of the wider PSG research item.

## 8.6 Updated evidence ledger

| Evidence | Status |
|---|---|
| Eight ROMs generated | PASS |
| ROM/manifest SHA-256 validation | PASS |
| Static generator tests and bytecode/manifest agreement | PASS |
| ares 8-ROM runtime PCM/write-state capture | PASS — run 49058934185 |
| Gearsystem 8-ROM isolated-channel PCM capture | PASS — run 49058934185 |
| Mesen2 8-ROM PCM capture | PASS — run 49058934185 |
| Genesis Plus GX 8-ROM PCM capture | PASS — run 49058934185 |
| Four-emulator identical-stimulus collation | PASS — run 49058934185 |
| Direct PCM phase/waveform comparison | NOT PERFORMED |
| Physical SMS1 hardware verdict | UNKNOWN |
| Production PSG/CHRONOS changes | NOT AUTHORIZED |

## 10. Relation to SUN V2

The resulting corpus is intended as an external regression/evidence dataset for future SUN V2 work. When the SUN V2 PSG becomes eligible for runtime comparison, run the same eight ROMs against the exact SUN V2 commit and profile, then compare:
- register selected after each latch/data byte;
- tone periods and attenuation state;
- noise control, LFSR and output state where exposed;
- PSG tick/write ordering relative to the manifest;
- PCM only after explicitly documenting SUN's sample rate, gain, downmix and resampler boundary.

Keep emulator implementation traces, SUN V2 traces and any physical hardware recordings in separate evidence classes. Do not use the emulator majority vote as proof of silicon behavior.
