> **Precisão de escopo — 30/12/2026:** a sessão PSG/DSP/WASAPI está integrada e o perfil `SMS1_NTSC_JAPAN` admite writes PSG na janela `$40-$7F` por software-compatibility registry. Não generalizar essa admissão a outras identidades/perfis nem inferir edge física; a existência do pipeline não certifica compatibilidade de todo o catálogo. YM2413 V2 e composição híbrida PSG+FM seguem não integrados; calibração de ganho e modelo analógico por placa continuam pendentes.

---

> **Atualização de estado — 30/12/2026 (PR #2244 integrada):** este documento permanece contrato de pesquisa/calibração e não deve ser usado como descrição da implementação atual do desktop. O caminho PSG-only de captura digital, DSP/resampling, sessão e WASAPI está integrado, e os controles DSP foram expostos na GUI. Não há YM2413 V2 integrado nem pipeline híbrido PSG+FM. Os requisitos de calibração de ganho/placa, medição de saída analógica e equivalência de PCM permanecem pendentes; não selecionar ganhos arbitrários. A fonte operacional atual é [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md); a composição executável está em [SMS_RUNTIME_AUDIO_SESSION_COMPOSITION_001.md](../sms/SMS_RUNTIME_AUDIO_SESSION_COMPOSITION_001.md).

---

# SMS1 audio mixer — gain staging and acceptance contract

**Date:** 2026-12-03
**Status:** DESIGN CONTRACT / RESEARCH — partial V2 mixer/PCM and WASAPI host implementation exists; calibrated board model, YM2413 source and gameplay integration remain open
**Issue:** [#1523](https://github.com/leonardo201800478/SUN/issues/1523)
**Related PSG issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509)
**Scope:** future SMS1 PSG + Japanese FM (YM2413) composition; not an analog calibration for every SMS board revision.

## 1. Problem statement

The V1 listening report identifies two user-visible regressions:

- PSG is excessively loud and can sound clipped/overdriven.
- YM2413/FM is comparatively quiet.
- FM processing is also perceived as computationally expensive.

These are **OBSERVATIONS reported by the user**, not a proven root-cause analysis. The imbalance must not be “fixed” by blindly lowering PSG or multiplying FM by an arbitrary constant. The V1 path must be traced to distinguish chip-output scaling, per-source filtering, resampling, summation, output conversion and host/master volume.

The V2 objective is a deterministic, profile-aware audio path in which neither chip dominates because of an accidental numerical convention.

## 2. Architectural boundaries

The eventual graph is:

```text
CHRONOS / SMS machine time
  ├── SMS1 PSG digital state ──> PSG electrical/output adapter ──┐
  └── YM2413 digital state ────> FM electrical/output adapter ──┤
                                                                v
                                      common-time source alignment
                                                                |
                                                                v
                                      per-source fixed calibration
                                                                |
                                                                v
                                      PSG/FM routing and summation
                                                                |
                                                                v
                                      board-output model (when evidenced)
                                                                |
                                                                v
                                      reconstruction / anti-alias resampling
                                                                |
                                                                v
                                      host master volume / WASAPI sink
```

Responsibilities:

1. **Chip cores:** own only their digital hardware state and advance from machine-supplied clocks. They do not know the host audio API, host sample rate, mixer gain or master volume.
2. **Output adapters:** convert chip-specific digital/output state into a documented source representation. Electrical polarity, DAC transfer and source scale must not be guessed.
3. **Time alignment:** map both sources to one deterministic virtual timeline. Blocks with different origins, durations or timestamps must never be silently added by array index.
4. **Mixer:** own routing, fixed per-profile source gains, summation and explicit headroom policy. It is the only PSG/FM composition point.
5. **Board-output model:** model only supported board-specific circuitry. It is not interchangeable with anti-alias filtering.
6. **Reconstruction DSP:** convert to host rate without feeding host timing back into virtual hardware time.
7. **Host output:** master volume and device format are presentation controls, not chip state.

PSG and YM2413 remain independent generators. Muting either source must not stop its clocks or change its internal state evolution. “Absent”, “installed but muted” and “installed and audible” are distinct machine configurations.

## 3. Gain staging rules

### 3.1 No unsupported absolute amplitude

The current V2 PSG contract explicitly leaves digital output polarity, absolute gain and analog transfer UNKNOWN. The user-supplied audio proposal's per-channel peak of 0.225, FM gain of 1.0–1.25x, fixed headroom, and proposed filter/soft-clip constants are design hypotheses, not SMS1 electrical measurements.

Therefore:

- Do not import V1's amplitude scale as a hardware fact.
- Do not hard-code 0.225 per PSG channel or 1.0–1.25x FM as a universal board ratio.
- Do not infer analog gain from the nominal 2 dB attenuation steps alone.
- Keep chip register attenuation semantics separate from the output adapter's numerical scale.
- Store eventual gain calibration in an explicit SMS hardware/output profile, not in either chip core.

### 3.2 Fixed gain, not automatic gain control

After source scales and profile evidence are established, use deterministic fixed gains:

`y[n] = g_{PSG,p} \, x_{PSG}[n] + g_{FM,p} \, x_{FM}[n]`

where `p` identifies the supported SMS hardware/output profile.

The gains are intentionally **UNSELECTED** in this document. They must be selected from source-level measurements and available board/schematic evidence, with limitations recorded.

Do not use:
- per-block peak normalization;
- per-frame RMS normalization;
- dynamic AGC or compression that changes the musical balance as notes/channels change;
- a “divide by number of active chips” rule that changes level when FM is enabled;
- independent clipping of PSG and FM before summation.

A user-facing master-volume control may scale the final output, but must not modify the emulated PSG/FM balance or device state.

### 3.3 Headroom and clipping

The mixer must reserve sufficient fixed headroom for the worst supported simultaneous source combination. The required margin is a measured design result, not an assumed constant.

- Preserve source dynamics through linear fixed-gain summation.
- Record pre-limit peak, post-mix peak, RMS, crest factor and clipping count in tests/diagnostics.
- Do not silently clamp intermediate PSG or FM blocks.
- Do not introduce `tanh`, a compressor or a limiter as an alleged SMS transistor model without board-specific evidence.
- Final integer PCM conversion may saturate as a format-safety boundary, but every saturation event must be observable in tests/telemetry; routine clipping is a failure, not an accepted sound characteristic.

If evidence later supports a nonlinear board stage, implement it as a separate profile-specific stage after source summation, with its own tests and coefficients.

## 4. Source alignment and resampling

- Both sources must be associated with exact virtual-time intervals.
- If their native production rates differ, resample each source deterministically onto a common mixer timeline, or use an equivalent timestamped event representation.
- Preserve rational clock remainder and phase; do not use floating point as temporal truth.
- Resampler phase/history is state and must be included in the appropriate snapshot contract.
- Chunking must not change the resulting PCM sequence.
- WASAPI worker cadence, VSync, wall clock and host buffer occupancy must never advance PSG or YM2413.

The existing V1 worker's FM preparation path describes resampling FM onto a PSG-derived timeline. That is a useful audit target, not proof that this is the correct V2 boundary or the source of the V1 level imbalance.

## 5. Required operating modes

| Mode | PSG state advances | FM state advances | Mixer contribution |
|---|---:|---:|---|
| PSG only / no FM hardware | Yes | Not present | PSG |
| PSG + FM installed, FM muted | Yes | Yes | PSG |
| FM only routing | Yes | Yes | FM |
| Hybrid | Yes | Yes | PSG + FM |
| Total output mute | Yes | Yes | Silence |

Routing/mute changes must not reset either chip, resampler phase or synthesis state. A muted source must produce the same future internal state as the same source when audible, given identical machine time and writes.

The physical SMS1 $F2 routing behavior and its exact electrical implementation remain subject to the separate FM hardware evidence ledger. This contract does not assert a universal analog switch truth table.

## 6. V1 root-cause audit checklist

Before changing V1 or selecting V2 gains, trace the complete signal path at the exact baseline SHA:

1. PSG channel attenuation table and channel summation rule.
2. PSG output polarity, DC component and numerical peak range.
3. PSG FIR/resampler gain (including coefficient normalization and passband gain).
4. FM synthesis output scale, MO/RO combination and any FM-specific resampling.
5. FM-to-PSG timeline conversion and block alignment.
6. Mixer source gains, summation order, normalization and clipping behavior.
7. Final float-to-integer conversion and device format.
8. Host master volume and OS/device gain.

For each stage, record input/output peak, RMS, DC mean, crest factor and clipping count using repeatable source traces. Compare PSG-only, FM-only and hybrid runs. Do not attribute the V1 symptom to any single stage until this trace is complete.

## 6.1 V1 source-path findings — partial static trace

The current V1 source was inspected at repository HEAD `04a672c2e6bde67d07b37f1b82bce71d466a769c`:

- `native/sn76489/src/psg.rs`: the PSG combines four bipolar channel contributions using attenuation values and multiplies the sum by `0.25`. Its digital mix is therefore bounded by the channel model near `[-1, +1]` before the FIR; this is a V1 software convention, not a measured voltage range.
- `rust/runtime/sms-runtime/src/worker.rs`: the hybrid path creates two `MixSource` entries with `gain: 1.0` for both PSG and FM. The worker resamples FM to the PSG timeline and pairs equal-length source blocks.
- `native/audio_runtime/src/dsp.rs`: `AudioMixer::mix_mono_into` performs a linear sum of each source multiplied by its source gain and master gain. It does not normalize, limit or clip the floating-point sum. The documented final saturation boundary is downstream PCM quantization.
- The worker's FM diagnostics collect finite/nonzero sample counts, peak and RMS, but those metrics alone do not calibrate PSG/FM relative level.

**Interpretation:** the V1 mixer applies no explicit per-chip balancing gain at the source boundary. The two sources enter with unity gain, so any mismatch in their upstream numerical scales is preserved into the sum. This is a concrete architectural weakness for level calibration, but it does **not** yet prove which FM synthesis/output stage or PSG filter stage caused the reported quiet-FM/loud-PSG result. A controlled trace must capture both source streams before mixing and after resampling.

No code changes to V1 are proposed. These findings are static source observations and require runtime signal capture to quantify the actual imbalance.

## 7. Acceptance test matrix

| Test | Stimulus | Required result |
|---|---|---|
| PSG isolated | Each tone/noise channel individually; then all four channels | Stable level, attenuation monotonicity, no unexpected clipping |
| FM isolated | Representative melodic presets, user patch and rhythm voices | Stable source scale; no unexplained attenuation or clipping |
| Hybrid | PSG + FM active simultaneously | No source disappears; fixed gain relation; no routine clipping |
| Routing transition | PSG/FM mute and unmute while notes sustain | No chip reset, phase jump or state divergence |
| Muted-but-clocked | Same writes/time with source muted vs audible | Identical internal chip snapshots |
| Alignment | Different source production rates and irregular block sizes | Same common-time output with no drift or block-index misalignment |
| Chunk invariance | Same virtual interval partitioned into different chunks | Identical PCM sequence |
| Headroom | Worst supported concurrent source levels | No routine saturation at mixer/output boundary |
| Determinism | Repeat same ROM/profile/input trace | Identical digital states and PCM |
| Host isolation | Different WASAPI buffer periods/device rates | Identical virtual hardware state and source trace |

Minimum numerical metrics: per-source and post-mix peak, RMS, crest factor, DC mean, clipping/saturation count, resampler phase, underruns/overruns and CPU cost. Loudness measurements may supplement these metrics but do not replace peak and deterministic PCM checks.

## 8. Performance requirements

The earlier V1 FM cost report is an observation to investigate, not a reason to lower synthesis quality or skip chip clocks.

- Profile PSG core, YM2413 core, source adapters, resamplers and mixer separately.
- Distinguish chip advancement cost from output rendering and host submission.
- Avoid allocations and locks in per-tick/per-sample hot paths.
- Reuse bounded buffers at frame/batch boundaries.
- SIMD may be considered only for independent post-synthesis sample operations after scalar equivalence is established.
- Do not parallelize order-dependent PSG transitions or the serial YM2413 operator/slot pipeline.
- Report p50/p95/p99 and throughput with FM absent, installed-muted and active.

## 9. Evidence classification and current blockers

| Item | Classification / status |
|---|---|
| V1 PSG perceived too loud and FM perceived too quiet | USER OBSERVATION; root cause not established |
| V1 PSG core averages four channel contributions and applies FIR | V1 CODE OBSERVATION; not a hardware amplitude specification |
| SMS1 PSG absolute output polarity/gain | UNKNOWN in current V2 PSG contract |
| SMS1 board-specific PSG/FM relative gain | UNKNOWN; requires board/profile evidence |
| Proposal's 0.225 PSG channel peak and FM 1.0–1.25x | HYPOTHESIS / candidate implementation values only |
| Proposal's 35 Hz HPF, 7.5/12 kHz LPF and tanh | HYPOTHESIS; not measured transfer functions |
| V2 PSG device-local digital core | PASS WITH LIMITATIONS; separate PCM/DSP/mixer layers now exist, but hardware PCM equivalence is open |
| V2 YM2413 synthesis/output-to-PCM path | Not yet an integrated SMS audio source |
| V2 mixer and WASAPI host adapter | Implemented as caller-configured components; desktop gameplay integration remains absent |

The PSG core's own blockers (regional profile selection, unresolved noise/Tone-2 behavior, reset/phase policy and PSG write-acceptance boundary) remain tracked by issue #1509. This mixer contract does not bypass them.

## 10. Implementation order

1. Complete the remaining PSG device/profile/write-acceptance requirements under issue #1509.
2. Audit the V1 PSG/FM gain and DSP path, recording findings without copying its implementation.
3. Complete the independent YM2413 synthesis/output contract and its timing/profile evidence.
4. Define a common source-sample representation and exact timestamp alignment.
5. Implement the smallest deterministic mixer slice with PSG-only tests first.
6. Add FM-only tests, then hybrid tests and fixed profile gain calibration.
7. Add board-output modeling only where supported by board-specific evidence.
8. Complete reconstruction DSP and integrate the WASAPI host last; validate host isolation and real-time behavior.

**No calibrated gain constants, board-specific analog model or automatic host integration are authorized by this document alone.**

## 11. References

- SUN V2 [PSG SMS1 digital contract](../sms/PSG_SMS1_001.md).
- SUN V2 [PSG digital-core review](../sms/PSG_SMS1_CORE_REVIEW_001.md).
- SUN V2 [SMS I/O evidence](../sms/SMS_IO_DECODE_EVIDENCE.md).
- V1 [PSG A1 audit](../../../docs/audio/psg-sn76489-a1-audit.md).
- V1 [complete SMS audio architecture proposal](../../../docs/audio/sms-complete-audio-architecture.md).
- Issue [#1523 — PSG/FM gain staging and mixer acceptance](https://github.com/leonardo201800478/SUN/issues/1523).


## 12. Equal-loudness calibration — acceptance extension

The user-facing target is **PSG and FM perceived at an equivalent reference loudness**, not assigned identical numeric gains. Equal gain coefficients are not evidence of equal loudness because the two generators have different digital scales, spectra, crest factors and output paths.

### 10.1 Calibration method

1. Capture PSG and FM independently from the same deterministic machine-time intervals, with source state advancing in every run.
2. Use a fixed reference corpus containing controlled sustained tones, short transients, representative register/attenuation or instrument settings, and real-game excerpts where both sources are active.
3. Preserve raw source captures. Do not normalize the WAVs before analysis.
4. Measure each source at the same documented point in the signal path and at the same sample rate. Record sample peak, true peak, RMS, integrated loudness (LUFS), crest factor, DC offset and clipping/saturation count.
5. Estimate one fixed gain per source/profile from the corpus-level loudness difference. Do not derive a new gain per block, note, frame or game.
6. Re-run the complete corpus with the selected fixed gains and inspect the hybrid sum for headroom and clipping.
7. Perform an A/B listening check against a known reference capture from the same SMS profile/board when available. A numerical loudness match is not, by itself, proof of hardware fidelity.

**Provisional engineering acceptance target (not a hardware FACT):** median PSG-versus-FM integrated-loudness difference within 1 LU over the predeclared reference corpus, with no individual reference excerpt exceeding 2 LU without a documented timbral/content explanation. The gain pair must remain fixed for the entire profile. If the source corpus or board reference is inadequate, report the calibration as BLOCKED rather than choosing arbitrary coefficients.

The corpus, weighting standard, capture point, board/profile, source revision and gain calculation must be versioned. A change to either chip core, output adapter, resampler or profile invalidates the prior calibration result.

### 10.2 Hybrid headroom acceptance

- Record source-only and hybrid pre-quantization true peak.
- Hybrid output must have zero routine clipping/saturation in the reference corpus.
- No source may be attenuated dynamically as the other source becomes active.
- Enabling FM must not silently lower PSG level; enabling PSG must not silently lower FM level.
- User master volume is applied only after the calibrated source mix.
- Compare the same game excerpt in PSG-only, FM-only and hybrid routing to detect routing/fallback mistakes; do not infer that each source should have identical instantaneous waveforms or spectral energy.

## 13. Joint PSG + YM2413 CPU benchmark protocol

### 11.1 Current implementation boundary

At this repository state, V2 contains the device-local `sun-sms-psg` core, caller-configured `sun-sms-audio-dsp`, and standalone `sun-sms-audio-host`/WASAPI components. There is not yet a V2 YM2413 device core integrated with the V2 PSG. Therefore **a V2 combined-chip benchmark cannot honestly be reported yet**. V1 results may be collected as a comparison baseline only and must not be presented as V2 performance.

The existing [Windows real-game procedure](../../../docs/testing/ym2413-real-game-ab-2026-11-22.md) is an available V1 diagnostic. It records YM2413 advance time, total frame processing, audio preparation/submission and CPAL health, but it does not yet provide a matched V2 PSG-vs-FM per-chip benchmark.

### 11.2 Required benchmark matrix

Once both V2 device cores are available behind the same machine-time owner, run the same deterministic register-write/input trace and virtual duration in each mode:

| Mode | PSG advances | YM2413 advances | Audio routing |
|---|---:|---:|---|
| PSG baseline | Yes | Not installed | PSG |
| FM baseline | Not installed | Yes | FM |
| Hybrid | Yes | Yes | PSG + FM |
| Hybrid / PSG muted | Yes | Yes | FM only |
| Hybrid / FM muted | Yes | Yes | PSG only |
| Hybrid / total mute | Yes | Yes | Silence |

Muted modes are essential: they must retain identical chip state and CPU cost for state advancement, excluding only output conversion/mixing work that is legitimately bypassed. Compare final snapshots/traces to the audible run.

### 11.3 Measurement procedure

- Primary platform: Windows x64/MSVC, Release build, pinned Rust toolchain, exact commit SHA and CPU power plan recorded.
- Use the same machine clock count, source register writes, block sizes, profile, and number of warm-up/measured iterations for every mode.
- First run deterministic headless device benchmarks without CPAL, GUI, WGPU or VSync. Then run a separate integrated real-game test; do not conflate the two.
- Measure PSG advancement, YM2413 advancement, combined advancement, output conversion/resampling, mixer, and total SMS frame processing separately.
- Report p50/p95/p99, mean, standard deviation, maximum, throughput in emulated seconds per wall second, nanoseconds per PSG tick, nanoseconds per YM2413 slot/rotation, and total CPU utilization. Include allocations and bytes copied per measured interval where instrumentation permits.
- Use at least three independent process runs and ABBA ordering for code A/B comparisons. Keep thermal/power state stable and identify runner versus target hardware.
- Verify output/state equivalence before accepting a faster result. A faster benchmark that skips chip events, changes phase, or alters PCM is invalid.
- Publish raw measurements, scripts, environment, exact SHA, and summary. A hosted GitHub runner is useful for regression direction, not a substitute for the user's Windows target hardware.

### 11.4 Performance acceptance

No CPU percentage target is assigned before a valid baseline exists. The initial benchmark establishes the baseline for PSG-only, FM-only and hybrid. Subsequent optimizations must show a reproducible reduction in combined processing cost without changing chip state, temporal traces, source captures or final PCM beyond explicitly approved numerical tolerances.

The benchmark must not reuse or reopen the closed S0/OutRun baseline. Use the approved SMS audio fixtures and real-game corpus documented for the current audio phase.


## 14. Implementation status update — 2026-12-24

This section supersedes the implementation-status statements in the original
2026-12-03 research snapshot where they conflict with later V2 code. It does
not change the evidence requirements or select hardware gains.

- **FACT:** `sun-sms-psg` provides the deterministic SMS1 digital core; its
  current suite contains 26 unit tests. The device-local core still does not
  own PCM or host output.
- **FACT:** `sun-sms-machine`/`sun-sms-runtime` expose bounded, committed
  digital PSG capture with CHRONOS timestamps. PSG writes on low-byte `$40-$7F`
  are admitted only by the separate `SMS1_NTSC_JAPAN` software-compatibility
  registry; the physical-hardware registry remains empty.
- **FACT:** `sun-sms-audio-dsp` provides explicit digital transfer, rational
  FIR resampling, optional analog conditioning and linear source mixing.
  These are caller-configured software stages, not a measured board response.
- **FACT:** `sun-sms-audio-host` uses the standalone `sun-host-wasapi`
  worker on Windows. The desktop still has no active SMS gameplay session or
  automatically instantiated audio worker; `audio_output` remains disabled.
- **FACT:** the PSG-only PCM pipeline uses private staged kernels and
  preallocated scratch for single-pass resampling/filtering. A scratch-backed
  mixer API supports one-pass arithmetic with atomic output commit. The
  no-scratch public mixer remains an atomic convenience path.
- **UNKNOWN / NOT ACCEPTED:** calibrated PSG/FM relative gains, physical board
  output voltage, exact board analog transfer, Ares-equivalent final PCM,
  YM2413 V2 output scale, and $F2 routing/mute behavior.
- **NOT IMPLEMENTED:** V2 YM2413 core and the integrated PSG+FM audio pipeline.

The legacy CPAL references in the V1 source-path audit above describe V1
history only; they are not the current V2 Windows host implementation.
Benchmarks remain suspended by the current project instruction.
