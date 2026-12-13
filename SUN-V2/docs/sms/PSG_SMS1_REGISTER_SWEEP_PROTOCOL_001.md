# SMS1 PSG — eight-register data sweep and four-emulator capture protocol 001

**Status:** ROM corpus generated and static validation PASS; four-emulator runtime capture workflow prepared; runtime matrix pending.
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

The generated artifact is immutable input to every emulator job. The runner verifies the ROM SHA-256 against the manifest before launching the emulator.

## 3. Pinned emulator references

| Emulator | Source revision | Runtime capture boundary |
|---|---|---|
| ares | v148, `0aafd85789215e84e1e43415c07d4c88461b7899` | Native pre-resampler four-channel mono PSG mixer; supplementary write/post-write state trace |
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

## 7. Current evidence ledger

| Evidence | Status |
|---|---|
| Eight ROMs generated | PASS |
| ROM/manifest SHA-256 validation | PASS in generator CI |
| Static generator tests and bytecode/manifest agreement | PASS in generator CI |
| ares 8-ROM runtime PCM/write-state capture | PENDING |
| Gearsystem 8-ROM isolated-channel PCM capture | PENDING |
| Mesen2 8-ROM PCM capture | PENDING |
| Genesis Plus GX 8-ROM PCM capture | PENDING |
| Four-emulator identical-stimulus collation | PENDING |
| Direct PCM phase/waveform comparison | NOT PERFORMED |
| Physical SMS1 hardware verdict | UNKNOWN |
| Production PSG/CHRONOS changes | NOT AUTHORIZED |

## 8. Relation to SUN V2

The resulting corpus is intended as an external regression/evidence dataset for future SUN V2 work. When the SUN V2 PSG becomes eligible for runtime comparison, run the same eight ROMs against the exact SUN V2 commit and profile, then compare:
- register selected after each latch/data byte;
- tone periods and attenuation state;
- noise control, LFSR and output state where exposed;
- PSG tick/write ordering relative to the manifest;
- PCM only after explicitly documenting SUN's sample rate, gain, downmix and resampler boundary.

Keep emulator implementation traces, SUN V2 traces and any physical hardware recordings in separate evidence classes. Do not use the emulator majority vote as proof of silicon behavior.
