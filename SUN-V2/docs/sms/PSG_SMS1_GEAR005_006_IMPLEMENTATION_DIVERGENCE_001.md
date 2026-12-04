# SMS1 PSG — GEAR-005/006 implementation divergence analysis 001

**Date:** 2026-12-04
**Status:** ARES PRIMARY SOFTWARE REFERENCE; DIGITAL TRACE RE-AUDIT COMPLETE; CORRECTED ARES PCM CAPTURE PASS; ARES-vs-SUN OUTPUT-PHASE DISCREPANCY IDENTIFIED (SOURCE-DERIVED)
**Target:** SMS1 NTSC-U, integrated PSG in VDP 315-5124
**Baseline main:** `7309dc2b170e0cb14da710d04a92eeec92dbb991`
**Related:** PR [#1547](https://github.com/leonardo201800478/SUN/pull/1547), [PSG differential plan](PSG_SMS1_DIFFERENTIAL_EXECUTION_PLAN_001.md), [noise phase protocol](PSG_SMS1_NOISE_PHASE_PROTOCOL_001.md)

## 1. Scope and result

This increment re-opened the merged GEAR-005/006 reports, recovered the original ares trace artifact, independently decoded its binary records, and inspected the exact pinned ares and Gearsystem source implementations.

It does **not** repeat GEAR-001–006, change production PSG code, select a physical hardware model, or promote a CHRONOS gate.

**Reference hierarchy (owner decision, 2026-12-04):** ares v148 is the sole primary software reference for the current PSG compatibility work. Gearsystem source/runtime observations are retained only as historical diagnostics; they must not select behavior, break ties, or be treated as an accuracy benchmark. This does not make ares physical-hardware proof.

The source audit identifies the direct implementation-level cause of the GEAR-006 muted-window divergence. The GEAR-005 white-noise state mismatch is narrower than a difference in the sampled LFSR output bit: the two implementations expose different internal state words at three consecutive sample points, while the sampled bit-0 sequence is equal over the 21-state fixture. Output polarity and resampler behavior differ, so this is not PCM equivalence.

## 2. Exact source identities

| Implementation | Revision | Commit | Role |
|---|---|---|---|
| ares | v148 | `0aafd85789215e84e1e43415c07d4c88461b7899` | Primary software behavior reference for SUN compatibility |
| Gearsystem | 3.9.27 | `7babc530c30b5bfd06f300a899e44074f8cadcbc` | Non-authoritative historical diagnostic only; not a precision reference |

Source anchors:

- [ares SN76489 implementation](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/component/audio/sn76489/sn76489.cpp)
- [ares PSG scheduler/output](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ms/psg/psg.cpp)
- [ares audio stream resampler/read path](https://github.com/ares-emulator/ares/blob/0aafd85789215e84e1e43415c07d4c88461b7899/ares/ares/node/audio/stream.cpp)
- [Gearsystem SMS APU](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/audio/Sms_Apu.cpp)
- [Gearsystem SMS oscillator declarations](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/audio/Sms_Oscs.h)
- [Gearsystem audio output path](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/src/Audio.cpp)
- [Gearsystem desktop audio/video recording bridge](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/platforms/shared/desktop/emu.cpp)
- [Gearsystem AVI PCM recorder](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/platforms/shared/desktop/video_recorder.cpp)
- [Gearsystem MCP video-recording tool](https://github.com/drhelius/Gearsystem/blob/7babc530c30b5bfd06f300a899e44074f8cadcbc/platforms/shared/desktop/mcp/mcp_server.cpp)
- [SUN reference pins](../../tools/psg-reference/reference-pins.json)

## 2.1 Runtime inputs, artifacts and environments

The profile pin is `SMS1 NTSC-U`; ares core pin is `ms`.

| Fixture | ROM SHA-256 | ares trace SHA-256 |
|---|---|---|
| GEAR-004, attenuation latch | `8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda` | `4de4fae49d6a41dc811349f2d07af22e44ceb063657337131af66c8424398025` |
| GEAR-005 periodic N/512 (`0xE0`) | `9346ca0f702ecec56ce5d5834063d083e6d5708582f25f0bbcac482e6561d9be` | `15e2db03bca09e4593aac709c7c40102916b175f4ee982c004910b3d0242788d` |
| GEAR-005 white (`0xE4`) | `9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3` | `38c0640a6b8bcdb6f7f95c531257104ff2b7a3ab91c988076a053d281d7ea26d` |
| GEAR-006 mute/unmute | `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a` | `004c4dff83d791e888eba2850a9f64817ede28620968efaf77886b5fb659aa23` |

Recovered artifact ZIPs and cross-checks:

| Fixture/artifact | Artifact ID | ZIP SHA-256 | Result |
|---|---:|---|---|
| GEAR-004 earlier trace | 15827438173 | `21980de5a0669b868739108306ca3f659d687454763abaf0a858f8f1e287c3fd` | Contains trace `4de4fae4...` |
| GEAR-004 later trace | 15829510426 | `d0eeb8030300e2664c68b7339e1d2c60c702a97be893d6c981cdd5982cd22737` | Contains the same byte-identical trace `4de4fae4...` |
| GEAR-005 periodic + white | 15828845625 | `35ee3f891df2431a05e4fe05be4252ca0e8db2af4937af61450a477d3542e009` | Both trace hashes match the later combined artifact |
| GEAR-005 periodic + white + GEAR-006 | 15829261719 | `05d6c25cb28f6ce8fb57001772e4cdd831cb80e3d8ef278b8755605b7ffe409d` | All three embedded trace hashes match workflow metadata |

The two GEAR-004 ZIPs package the same trace bytes. The GEAR-005-only artifact and the later combined artifact contain byte-identical periodic and white trace files. Gearsystem GEAR-004/005/006 runs retained their observations in workflow logs and uploaded no separate trace artifacts.

Runtime workflow/environment records:

- Gearsystem GEAR-004: workflow [#47285089190](https://github.com/leonardo201800478/SUN/actions/runs/47285089190), `ubuntu-latest`, `SDL_AUDIODRIVER=dummy`; logs only.
- Gearsystem GEAR-005: workflow [#47308913129](https://github.com/leonardo201800478/SUN/actions/runs/47308913129), `ubuntu-latest`, `SDL_AUDIODRIVER=dummy`; logs only.
- ares GEAR-005: workflow [#47308913203](https://github.com/leonardo201800478/SUN/actions/runs/47308913203), `ubuntu-24.04`, artifact 15828845625.
- ares GEAR-006: workflow [#47310979634](https://github.com/leonardo201800478/SUN/actions/runs/47310979634), `ubuntu-24.04`, artifact 15829261719.
- Gearsystem GEAR-006: workflow [#47311314451](https://github.com/leonardo201800478/SUN/actions/runs/47311314451), `ubuntu-latest`, `SDL_AUDIODRIVER=dummy`; logs only.

The Gearsystem release asset pinned in `reference-pins.json` is `Gearsystem-3.9.27-desktop-ubuntu24.04-x64.zip`, SHA-256 `ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7`. Its source commit is listed in Section 2.

The separate uninstrumented ares v148 reference build produced by workflow [#47314790123](https://github.com/leonardo201800478/SUN/actions/runs/47314790123), artifact 15831545207, has binary SHA-256 `3840e684dd3b983544000a1c8a281cbf0d8b85ce5bb87edc2ae01b2d2e947c21`. This is build identity metadata, not the SHA of the disposable instrumented runtime used for the traces.

The current internal-state probes did not capture PCM: the Gearsystem workflows use the SDL dummy driver, and the ares probe uses `Audio/Driver=None`.

These are source observations about the pinned implementations, not physical SMS1 hardware facts.

## 3. GEAR-006 — advancement during channel attenuation 15

### 3.1 Terminology boundary

The GEAR-006 ROM writes the PSG channel-3 attenuation register to 15. This is **channel attenuation mute**, not the emulator's global audio mute and not Gearsystem's per-oscillator debugger `Sms_Osc::mute` flag.

The relevant write sequence is:

`0xE0, 0xF0, 0xFF, 0xF0, 0xF0`

The shared ROM SHA-256 is:

`10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`

### 3.2 ares v148 source observation

In `SN76489::clock()`, ares calls `noise.clock()` unconditionally alongside the three tone clocks. The channel output is assembled afterward. In the SMS PSG mixer, attenuation level 15 maps to zero amplitude, but it does not gate the digital noise clock.

**OBSERVATION:** channel attenuation does not stop the ares internal noise generator.

### 3.3 Gearsystem 3.9.27 source observation

`Sms_Apu::write_data()` maps attenuation register 15 to `volumes[15] == 0`.

`Sms_Apu::run_until()` still calls `noise.run()` when the oscillator output is connected and its separate `osc.mute` flag is false. Inside `Sms_Noise::run()`, however, `if (!volume) time = end_time;` prevents entry into the LFSR stepping loop for that interval.

**OBSERVATION:** channel attenuation 15 stops Gearsystem's noise-shifter stepping loop. This is not caused by the debugger mute flag or the global output mute.

### 3.4 Independently decoded ares trace

Artifact: [ares GEAR-005/006 traces](https://github.com/leonardo201800478/SUN/actions/runs/47310979634/artifacts/15829261719)
Workflow: [#47310979634](https://github.com/leonardo201800478/SUN/actions/runs/47310979634)
Artifact ID: `15829261719`
Artifact ZIP SHA-256: `05d6c25cb28f6ce8fb57001772e4cdd831cb80e3d8ef278b8755605b7ffe409d`

The ZIP was downloaded and its SHA-256 recomputed. The three embedded trace hashes match the values emitted by the workflow.

The trace format is the 8-byte `SUNPSG1\0` header followed by packed 37-byte records (`<BQHBBBHHBBHHBBHHHBBBBB`).

| Trace | Records | Breakdown | Trace SHA-256 |
|---|---:|---|---|
| GEAR-005 periodic | 65,540 | 2 writes + 2 post-write states + 65,536 PSG clocks | `15e2db03bca09e4593aac709c7c40102916b175f4ee982c004910b3d0242788d` |
| GEAR-005 white | 65,540 | 2 writes + 2 post-write states + 65,536 PSG clocks | `38c0640a6b8bcdb6f7f95c531257104ff2b7a3ab91c988076a053d281d7ea26d` |
| GEAR-006 | 65,546 | 5 writes + 5 post-write states + 65,536 PSG clocks | `004c4dff83d791e888eba2850a9f64817ede28620968efaf77886b5fb659aa23` |

GEAR-006 window counts decoded from the original ares trace:

| Window | ares PSG clock records | LFSR transitions | State sequence |
|---|---:|---:|---|
| Audible before attenuation 15 | 97 | 3 | `0x8000 → 0x4000 → 0x2000 → 0x1000` |
| Attenuation 15 | 161 | 5 | `0x1000 → 0x0800 → 0x0400 → 0x0200 → 0x0100 → 0x0080` |
| Audible after unmute, 512 T-states | 33 | 1 | `0x0080 → 0x0040` |

The Gearsystem GEAR-006 run reports `0x0800` at the mute write and unchanged throughout its muted interval; `0x0400` immediately after the unmute OUT boundary; and `0x0200` after the following 512-T-state audible segment. See [workflow #47311314451](https://github.com/leonardo201800478/SUN/actions/runs/47311314451), job `144967095696`.

**OBSERVATION:** ares performs five internal LFSR transitions during its 161-clock attenuation-15 window; Gearsystem's exposed LFSR does not advance during its corresponding muted window.

**Important phase limitation:** the implementations already expose different LFSR values at the mute-entry boundary (`0x1000` in the ares trace versus `0x0800` in the Gearsystem probe). Their absolute phase was not normalized before this comparison. The within-ares transition count and within-Gearsystem unchanged state are valid implementation observations; subtracting the two raw state words as though they shared a common phase is invalid.

### 3.5 GEAR-006 disposition

- **FACT:** the pinned source revisions contain the control-flow differences described above.
- **OBSERVATION:** the ares trace records five LFSR transitions at attenuation 15; Gearsystem's exposed state remains unchanged in its muted interval.
- **UNKNOWN:** which policy matches the physical SMS1 integrated PSG.
- **NOT RUN:** PCM/output capture. No audible divergence is claimed from the internal-state trace alone.

## 4. GEAR-005 — white-noise state divergence versus output-bit sequence

The existing GEAR-005 Gearsystem probe records 21 states per mode (reset plus 20 shifts), spaced by 512 T-states. The ares trace provides the corresponding internal state sequence at its PSG clock boundary.

For periodic noise, the 21 sampled LFSR state words match.

For white noise, the sampled state words differ at indices 13–15 and converge at index 16:

| Sample index | Gearsystem 3.9.27 | ares v148 | LSB Gearsystem / ares |
|---:|---:|---:|---|
| 12 | `0x0008` | `0x0008` | 0 / 0 |
| 13 | `0x0004` | `0x8004` | 0 / 0 |
| 14 | `0x0002` | `0x4002` | 0 / 0 |
| 15 | `0x0001` | `0x2001` | 1 / 1 |
| 16 | `0x9000` | `0x9000` | 0 / 0 |

**OBSERVATION:** the internal state words are different for three sampled states. The sampled bit-0 sequence is equal across all 21 states in this fixture, and the state words converge at sample 16.

The source implements different recurrence representations:

- ares uses a right-shifting Fibonacci-style expression with bit 0 and bit 3 feedback, gated by the white-noise enable bit.
- Gearsystem converts the feedback polynomial to a Galois mask (`0x9000` for white noise; `0x8000` for periodic noise) and conditionally XORs that mask when the old low bit is set.

The output mapping also differs in polarity:

- ares assigns `noise.output = lfsr.bit(0)`; the channel emits its programmed volume when that output flag is set.
- Gearsystem derives noise amplitude from `(shifter & 1) ? 0 : volume`, i.e. nonzero amplitude corresponds to a clear low bit.

### 4.1 Exhaustive source-derived recurrence comparison

To distinguish a register-encoding difference from a true output-bit sequence difference, the two exact source recurrences were evaluated independently from the shared reset seed `0x8000` until the seed repeated.

For white noise, the pinned source expressions reduce to:

```python
def ares_step(s):
    return ((s >> 1) | (((s & 1) ^ ((s >> 3) & 1)) << 15)) & 0xFFFF

def gearsystem_step(s):
    return ((s >> 1) ^ (0x9000 if (s & 1) else 0)) & 0xFFFF
```

Results over one complete source-model cycle:

| Metric | Result |
|---|---:|
| Period of ares recurrence | 57,337 shifts |
| Period of Gearsystem recurrence | 57,337 shifts |
| LSB/bit-0 mismatches | **0 / 57,337** |
| Equal full 16-bit state words | 7,168 / 57,337 |
| Different full 16-bit state words | 50,169 / 57,337 |

The first state divergence remains index 13 (`0x8004` vs `0x0004`); the states converge at index 16 (`0x9000`). They diverge again later. Thus the initial 21-state result was not an isolated coincidence: the two source-defined recurrences produce the same bit-0 sequence for the entire 57,337-shift cycle while using different internal state words for most of that cycle.

**OBSERVATION — source-derived exhaustive model:** bit-0 sequence equality holds for one full recurrence period. The model is a deterministic evaluation of the pinned source expressions, not a 57,337-shift runtime capture and not physical hardware evidence.

### 4.2 Source-level output-state relation

The update ordering matters; comparing the static output mapping against the same LFSR state would be incorrect.

Let `s_n` be the LFSR state immediately before shift `n`, and `b_n = s_n.bit(0)`.

- ares assigns `noise.output = b_n` before shifting the LFSR. Its channel output state after shift `n` is therefore `A_n = b_n`.
- Gearsystem initializes its amplitude from `!s_0.bit(0)`. During each shift it updates amplitude only when the old bits 0 and 1 differ; after shifting, the new bit 0 is the old bit 1. The amplitude invariant after shift `n` is `G_n = !s_{n+1}.bit(0)`.
- Consequently, for the source-derived model, `G_n = !A_{n+1}`: Gearsystem's channel-level binary output is the inverse of the **next** ares output state. This is a one-LFSR-shift phase lead plus polarity inversion, not a same-time polarity-only mapping.
- In the N/512 fixture, one LFSR shift corresponds to 512 T-states. The model therefore predicts a one-shift (512-T-state) output phase offset between these source paths, subject to the runtime divider/commit alignment.

Across the 57,337-shift source-model period, both output sequences have 28,668 transitions; the Gearsystem transition indices lead the corresponding ares transitions by one LFSR shift. This is an **OBSERVATION of the source-derived output model**, not a PCM capture or physical hardware result.

The original ares GEAR-005 white trace also records the internal `noise_output` flag. With noise configuration at tick 1, its first two output-flag transitions occur at ticks 511 and 543 (shift indices 16 and 17; the trace's tick unit is not assumed to be a Z80 T-state). The Gearsystem GEAR-005 runtime log's source-derived `source_transition_condition` is true after samples 15 and 16. This is consistent with the model's one-shift lead: Gearsystem's source-derived transitions precede the corresponding ares runtime output-flag transitions by one LFSR shift. The Gearsystem side is still source-derived from sampled private state, not a directly captured runtime output flag or PCM.

The Gearsystem GEAR-005 workflow explicitly describes its transition events as source-derived, not as a direct PCM/output-buffer capture. The ares GEAR-005 trace is an internal digital-state trace. Neither artifact contains captured PCM.


### 4.3 Ares v148 versus SUN V2 — digital output phase (source-derived differential)

The ares trace can be replayed from its post-write state into the current SUN device-local transition rules without assuming a cold-power-on phase. The comparison uses the exact ares post-write snapshot at PSG tick 1 for each fixture:

- `noise_counter` → SUN `noise_counter`;
- ares `noise_flip` → SUN `noise_counter_output`;
- ares `noise_lfsr` → SUN `lfsr`;
- the fixture's noise-control value is retained.

Replaying the current SUN `tick_internal` / `shift_lfsr` rules from that exact state reproduces the ares `noise_counter`, `noise_flip` and `noise_lfsr` fields for all 8,191 subsequent trace records in both fixtures: **0 internal-state mismatches**. This is a source-derived replay of the Rust transition rules, not yet an execution of the compiled Rust crate against the trace.

The digital channel-output mapping does not match:

- ares `SN76489::Noise::clock()` assigns `output = lfsr.bit(0)` **before** shifting the LFSR, then shifts the register. The mixer consumes the latched `noise.output` field.
- SUN `SmsPsg::channel_logic_levels()[3]` returns the current `lfsr & 1`, i.e. the post-shift LFSR bit 0. The snapshot has no separate latched noise-channel output bit.

For both GEAR-005 white and GEAR-006 periodic N/512 traces, the first source-derived output mismatch is tick 479: SUN's current LFSR bit 0 is 1 while ares `noise_output` remains 0. At tick 511, ares samples the old bit 0 and changes `noise_output` to 1 while the post-shift LFSR bit 0 is 0. The separation is **32 ares PSG thread ticks**, one LFSR shift interval in these fixtures. The source-derived replay reports 3,520/8,191 output-bit mismatches for GEAR-005 white and 994/8,191 for GEAR-006 periodic; these counts describe the two different binary sequences over the captured windows, not physical hardware.

**Classification:**
- **OBSERVATION:** pinned ares v148 latches the noise output bit before its LFSR shift; current SUN exposes post-shift bit 0 as channel logic.
- **OBSERVATION — source-derived replay:** SUN's current internal LFSR/counter/flip transition rules match the seeded ares trace for 8,191 clocks in each fixture; the channel-output bit sequence does not.
- **HYPOTHESIS/INFERENCE:** Ares-compatible output may require explicit latched noise-output state in the SUN PSG snapshot/state machine. This is a compatibility candidate only; no production change is authorized here.
- **UNKNOWN:** whether the physical SMS1 integrated PSG uses the same pre-shift output latch behavior.

The corrected Ares PCM capture below independently corroborates the ares-side onset: its first nonzero sample is sample 110, matching the first ares `noise_output` transition at tick 511. SUN PCM has not been captured, so the predicted earlier SUN onset at tick 479 is not yet an observed PCM difference.

## 5. Internal state, channel output and PCM are separate observables

The following must not be conflated:

1. **Internal LFSR state:** implementation register value and its transitions.
2. **Digital channel output:** the noise output bit/amplitude after channel attenuation.
3. **Resampled PCM:** the sample sequence after each emulator's filtering/resampling path.
4. **Host output:** samples consumed by an audio backend/device.

For GEAR-006, attenuation 15 maps the channel contribution to zero in both implementations. ares can therefore advance internal LFSR state while the channel output remains silent. This is an implementation-level explanation, not evidence of physical chip behavior.

## 6. PCM capture feasibility and tap points

Ares-only software PCM capture has now been executed with a disposable tap on the SMS node named `PSG`; the corrected artifact and hashes are recorded in Section 4.3 and `PSG_SMS1_PCM_CAPTURE_001.md`.

### ares v148

- The SMS PSG stream is configured at `system.colorburst() / 16` and has a 20 Hz high-pass filter.
- `Node::Audio::Stream::read(f64 samples[])` reads from the cubic resampler and applies the stream-level mute flag.
- The existing ares probe sets `Audio/Driver=None`, so it does not currently exercise a consuming audio backend or produce PCM.
- A disposable capture can tap the post-resampler samples in `Stream::read()`, with a dummy/consuming audio backend enabled. Record actual resampler frequency, channel count, filter configuration and whether the stream-level mute flag was active.

### Gearsystem 3.9.27 — non-authoritative historical note

The source contains a Blip-resampled PSG path and per-channel debug buffers, but Gearsystem is not considered a precision emulator for this campaign. Its source/runtime observations do not select behavior, arbitrate differences, or satisfy PCM acceptance. No further Gearsystem capture is required; the workflow job is optional manual diagnostic only (default false).

### Comparison constraints

- Compare the pinned ares v148 PCM stream named `PSG` with the same ROM/register schedule in SUN when a SUN output path is available.
- Record the ares sample rate, channel layout, gain, filters, resampler, host driver and exact capture point.
- Preserve original PCM unchanged and hash every artifact.
- Align PCM to the ares digital `noise_output` transition tick; do not use host wall-clock start.
- Compare silence during attenuation 15, first audible output after unmute, transition timing and waveform/polarity as separate analyses.
- Resampling, polarity inversion, gain normalization or filtering may be applied only to derived copies and must be documented.
- PCM corroborates externally observable output. It cannot prove internal silicon LFSR state or physical divider phase.

## 7. Smallest next experiment

**Task: PSG-PCM-001 — Ares v148 primary-reference output capture for GEAR-005/006.**

1. Add disposable capture-only instrumentation to the exact pinned ares v148 source tree. No upstream commit or SUN production hot path is modified.
2. Reuse the existing GEAR-005 white-noise ROM and GEAR-006 mute/unmute ROM; do not rerun the internal-state probes merely to reproduce their PASS results.
3. Capture only the post-resampler `Node::Audio::Stream::read()` samples for the node named `PSG`; explicitly exclude the separate `YM2413` stream. Use a consuming ALSA null sink, not `Audio/Driver=None`.
4. Keep channel attenuation, global mute and host stream mute distinct. Capture a bounded window supported by the matching digital trace.
5. Align the first nonzero PCM sample to the first ares `noise_output` transition using the pinned source frequency and sample rate.
6. Compare Ares output state with the SUN digital output separately from LFSR internal state. Do not infer hardware behavior from emulator agreement.

Acceptance is a reproducible Ares PCM artifact with source/patch identity, ROM SHA, sample format/rate, stream identity, capture method, deterministic trace alignment and limitations. Gearsystem capture is not required and is not an acceptance reference. A successful capture is not a hardware verdict.

## 8. Architecture and production disposition

- No SUN production PSG, CHRONOS, mixer, CPAL, VDP or YM2413 source changed.
- `Tone2NoiseClockPolicy::BlockUnresolved` remains unchanged.
- No `Tone2NoiseClockPolicy` alternative is promoted.
- No physical mute/LFSR policy is selected.
- No R0–R5 gate is promoted by this report.
- The current repository copies of `PROJECT_INSTRUCTIONS.md`/`ROADMAP.md` assert R1/R2 approved, R3 closed as `NO CANDIDATE SELECTED`, and R4/R5 closed with accepted limitations. The owner-provided continuation context dated 2026-12-04 states R1 is still in elaboration and R2–R5 are not approved. This is an unresolved status discrepancy. This PSG report is informational and non-normative regarding gate authority: it does not amend either source, adjudicate the discrepancy, promote a gate or revoke an approval. The owner should reconcile the versioned authority documents before future work whose scope or authorization depends on the disputed gate status.
- MAME remains source-only; no MAME build or runtime is requested.

## 9. Validation record

| Item | Result |
|---|---|
| Remote main HEAD audit | PASS — `7309dc2b170e0cb14da710d04a92eeec92dbb991` |
| PR #1547/#1548/#1549 merge audit | PASS — all merged at their recorded SHAs |
| ares GEAR-005/006 artifact download | PASS — artifact 15829261719 |
| ZIP SHA-256 recomputation | PASS — `05d6c25cb28f6ce8fb57001772e4cdd831cb80e3d8ef278b8755605b7ffe409d` |
| Three embedded trace SHA-256 recomputations | PASS — match workflow metadata |
| Binary trace decoding | PASS — header, 37-byte records and record counts validated |
| ares/Gearsystem pinned source inspection | PASS — exact commits listed in Section 2 |
| New runtime tests | Ares PCM capture PASS; compiled Rust-versus-ares trace execution still NOT RUN |
| Corrected Ares PCM capture | PASS — workflow #47334445958, artifact 15840794599; 1,536 mono frames per fixture; onset alignment 0 samples |
| Physical SMS1 behavior | UNKNOWN |
| Production changes | NONE |


## 10. SMS sampled-noise sequence evidence

- [SMS Power 2002 forum reconstruction](https://www.smspower.org/forums/1764-SN76489NoiseThread): Maxim reports a sampled SMS noise model with seed 0x4000, taps 0/3 and period 57,337. Heliophobe's follow-up code emits current bit 0 before shifting and reports a match against the supplied sample bit data.
- [SUPER PSG User Manual 1.0 (2013–2014)](https://alyjameslab.com/wa_files/SPSG_SN76489_USER_MANUAL.pdf): secondary documentation reports the Sega integrated 16-bit configuration, taps B0/B3, period 57,337 and reset seed 0x8000.
- Mathematical recurrence: 0x8000 → 0x4000 after one shift; both seeds traverse the 57,337-state white recurrence. This makes the forum's 0x4000 starting state consistent with, but does not prove, a capture that began after the first shift.
- The 2004 forum estimate of 53,537 is tentative and conflicts with the exact recurrence and 2013 manual; retain it as unresolved historical data.
- The published algorithm samples bit 0 pre-shift. This is independent historical support for the Ares pre-shift sequence model, not proof of a physical latch component or write/reset behaviour.


## 10. SMS Power sampled-sequence provenance

The 57,337-state recurrence used in the source-derived comparison is not an arbitrary emulator convention. The SMS Power [2002 SN76489 noise thread](https://www.smspower.org/forums/1764-SN76489NoiseThread) reports a reconstruction derived from sampled SMS output with initial sequence state 0x4000, taps 0/3 and period 57,337. The follow-up code samples bit 0 before shifting and reports matching the supplied sample data.

The [2013–2014 SUPER PSG manual](https://alyjameslab.com/wa_files/SPSG_SN76489_USER_MANUAL.pdf) separately reports the Sega integrated 16-bit configuration, 0x8000 reset seed and 57,337 period. The recurrence maps 0x8000 to 0x4000 in one shift; this is a plausible, not proven, explanation for the different reported sequence start.

A 2004 SMS Power post tentatively mentions 53,537 states. Direct enumeration of the exact 2002 recurrence gives 57,337, consistent with the 2013 manual. Preserve the 2004 estimate as unresolved historical data.

**Assessment:** the sampled-sequence evidence supports pre-shift bit-0 output for the SMS noise sequence. It does not establish a physically separate latch or the physical response to noise-control writes/reset. No production decision follows from this report.
