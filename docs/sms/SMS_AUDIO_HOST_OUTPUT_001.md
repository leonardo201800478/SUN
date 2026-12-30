> **Atualização de estado — 30/12/2026 (PR #2244):** o caminho host de áudio PSG-only foi integrado ao desktop: sessão, DSP/resampling e worker WASAPI, com controles DSP na GUI. O perfil `SMS1_NTSC_JAPAN` admite writes PSG na janela low-byte `$40-$7F` por registry separado de software-compatibility; o registry físico continua vazio. O pipeline host não certifica compatibilidade de todo o catálogo nem timing elétrico. A reprodução física e o teste de loopback continuam dependentes de validação local. YM2413 e mistura PSG+FM não estão integrados.

---

# SMS Audio Host Output — contract and implementation status

**Date:** 2026-12-24
**Scope:** host-side audio output contract for the SMS vertical slice. This document does not authorize unresolved PSG writes, clocks, phase, or hardware behavior.

## Current repository facts

- `sun-sms-psg` exposes logical digital channel states and attenuation registers. It does not emit PCM, choose output polarity, or select amplitude.
- `sun-sms-audio-dsp` contains caller-configured PSG transfer, linear PSG/FM mixing, rational FIR resampling, and an optional caller-configured analog conditioning stage. It now also exposes an Ares v148 Master System source-level PSG transfer preset; the Ares-matching filter/resampler profile is not yet implemented.
- `sun-sms-machine` and `sun-sms-runtime` expose a bounded digital capture path that records a PSG output snapshot only when the corresponding input clock is committed through the existing CHRONOS execution path. Capture uses caller-owned storage, stops before the next sample-producing T-state when full, and can resume without losing divider phase. Machine errors report any samples already written for committed edges.
- Each captured digital snapshot carries its CHRONOS virtual timestamp. The capture is not PCM; the runtime still does not publish a PCM stream or derive a sample rate/resampling ratio.
- `sun-host-wasapi` provides the native WASAPI render worker. `sun-sms-audio-host::WasapiPcmSink` adapts it to the host-independent runtime audio session; the desktop factory opens it only after SMS runtime admission and only when the global audio policy is Enabled.
- The desktop now composes the admitted SMS runtime with `sun-sms-audio-session`. Enabled connects the PSG producer to WASAPI; Disabled selects an inert sink and bypasses capture/DSP/endpoint creation.
- The mono-to-stereo helper is a pure buffer conversion primitive; the WASAPI worker independently enforces the same front-left/front-right equality at the endpoint boundary.

## Relative PSG attenuation reference

The SEGA Mark III software reference manual documents attenuation codes 0 through 14 in 2 dB steps, with code 15 as the hardware off state. The normalized linear amplitude is therefore `10^(-2a/20)` for attenuation codes `a = 0, ..., 14`, and zero for code 15.

The DSP crate keeps two distinct curves: the generic table uses exact decibel conversion `10^(-2a/20)`, while the Ares v148 preset reproduces Ares's source expression `2^(a * -2/6)`. The latter is deliberately separate because the curves differ slightly. The generic constructor still leaves low/high full-scale values to the caller.

Reference: [SMS Power — SMS Official Docs, PSG Attenuators](https://www.smspower.org/Development/SMSOfficialDocs).

## Ares v148 Master System source-level reference

The Ares v148 source at commit `0aafd85789215e84e1e43415c07d4c88461b7899` establishes a concrete pre-filter target:

- `ares/ms/psg/psg.cpp` configures Master System PSG output as mono, at `system.colorburst() / 16.0`, with a first-order 20 Hz high-pass filter.
- `PSG::main()` sums the four `volume[channels[i]]` values and submits `output / 4.0`.
- `PSG::power()` sets `volume[level] = pow(2, level * -2.0 / 6.0)` for levels 0–14 and `volume[15] = 0`.
- `ares/component/audio/sn76489/sn76489.cpp` returns attenuation code 15 when a channel's logic output is low; otherwise it returns that channel's attenuation register.

Therefore, each active channel contributes at most **0.25** before filtering, and four full-scale active channels sum to 1.0. The new `PsgOutputTransfer::ares_v148_master_system()` reproduces that source-level mapping, including Ares's attenuation curve. This is a source-code match for the mono PSG sample before the Ares filter/resampler, not a measurement of the physical console's output voltage.

The attached technical proposal's 0.225-per-channel starting scale is 10% below this Ares source-level target. It is not used by the Ares preset.

Ares then applies its first-order 20 Hz high-pass and its cubic stream resampler. When downsampling by at least 2:1, the Ares stream also adds a sixth-order Butterworth anti-alias low-pass (three biquad passes, cutoff `min(25 kHz, output_rate/2 - 2 kHz)`). SUN's current `SmsAnalogStage` high-pass coefficient formula and caller-configured `RationalFirResampler` are not coefficient/algorithm-identical to those Ares stages. Final PCM equivalence therefore remains open even though the pre-filter source amplitude is now matched.

## Stereo output invariant

For a mono PCM sequence `x[n]`, the host stereo frame must satisfy `L[n] = x[n]` and `R[n] = x[n]`.

The conversion is interleaved, bit-exact, and applies no gain, pan, normalization, clipping, or filtering. Validation occurs before destination mutation. The host output must request a two-channel endpoint format; if the selected endpoint exposes more than two channels, routing must be explicit rather than silently assuming a stereo layout.

This conversion does not create or advance virtual time.

## Windows output target

The selected direction for the Windows host is native WASAPI, with a dedicated audio worker and event-driven buffer servicing. Prefer shared-mode low-latency operation using `IAudioClient3` when the endpoint exposes a supported engine period. Select the smallest supported period that remains stable under measured load; do not hardcode a universal millisecond value.

The `wasapi` Rust crate 0.28.0 is selected for the direct Windows backend. The worker uses shared-mode event servicing, attempts `IAudioClient3` minimum period first, then the endpoint-reported default period, and finally standard shared-mode event initialization if `IAudioClient3` is unavailable. Keep COM/WASAPI objects on the dedicated worker thread; they must not be owned by the GUI or emulation timing path.

Host worker requirements:

- preallocated bounded mono PCM FIFO between producer and WASAPI worker;
- no allocation, blocking mutex, file I/O, or UI call in the render loop;
- deterministic silence fill on underrun, with bounded counters for underruns/overruns;
- bounded stop/error lifecycle; default-device hotplug/reinitialization remains a follow-up;
- measured endpoint format, actual buffer/period and reported stream latency;
- no WASAPI callback or wall clock may advance CHRONOS.

Shared mode is the initial default so the emulator coexists with system audio. Exclusive mode is not the default; it may prevent other applications from using the endpoint and is not uniformly supported.

## WASAPI worker implementation status

The new `sun-host-wasapi` crate implements the host sink boundary:

- a dedicated worker thread owns COM, the endpoint client, render client, and event handle;
- the current default render endpoint is opened in shared mode;
- the worker prefers the minimum `IAudioClient3` engine period, falls back to the endpoint-reported default period, then to standard shared-mode event initialization;
- the endpoint mix format and sample rate are discovered rather than hardcoded; Float32, Float64, and integer PCM containers are converted without a master gain;
- mono samples are written identically to front-left and front-right; additional channels are silent and multichannel endpoints require a speaker mask;
- a bounded `rtrb` SPSC queue carries mono f32 frames; writes are non-blocking and report overflow;
- the render loop uses preallocated buffers, fills underruns with silence, and records underrun/overflow/rendered/out-of-range counters;
- shutdown is bounded by the event wait timeout; no host clock or callback advances CHRONOS.

**Desktop activation remains admission-gated:** the runtime core intentionally exposes digital capture rather than owning PCM. The new `sun-sms-audio-session` composes that capture with DSP and the `WasapiPcmSink` adapter; `apps/desktop/src/audio_output.rs` exposes the factory. The desktop does not instantiate the worker until an SMS runtime session has passed boot/mapper/I/O admission. The global Disabled policy bypasses endpoint construction entirely; Enabled creates the WASAPI sink. The DSP resamples to the endpoint rate reported by `OutputInfo`. Default-device hotplug recovery and MMCSS thread scheduling are not yet implemented. Physical device playback and in-game A/B still require manual Windows validation; loopback capture remains deferred.

## Ares-equivalent level calibration

The Ares v148 source-level full-scale mapping is now accepted for the pre-filter PSG sample: 0.25 maximum contribution per channel, summed across four channels, with Ares's own attenuation table. This does not establish physical board voltage or final loudness after filtering, resampling, and host playback. The repository still has no paired Ares/SUN PCM capture for the same source and stimulus; the desktop PCM producer path exists, but final output equivalence and physical calibration remain unvalidated.

Calibration must use paired source captures from the same ROM/game sequence and input trace, with matched sample rate, channel layout, Windows endpoint, per-application/system volume, and disabled OS enhancement/normalization. Compare at least:

- integrated loudness (LUFS);
- RMS over matched active windows;
- sample peak and true peak;
- crest factor and spectrum, to detect clipping or a different transfer shape.

The source-level Ares mapping must remain at 0.25/channel; do not add an arbitrary master multiplier to compensate for a different filter or endpoint. Final loudness validation still requires paired captures with matched sample rate, filter/resampler, channel layout, Windows endpoint, per-application/system volume, and OS enhancement state. No AGC or dynamic normalization. Preserve PSG and FM source gains independently; do not calibrate FM until its own source path exists.

## Evidence and limitations

- **FACT:** current code separates the digital PSG state from caller-configured PCM/DSP and host output.
- **FACT:** the SEGA Mark III software reference manual specifies 2 dB per SN76489 attenuation code and code 15 as off.
- **FACT (Ares source behavior):** Ares v148 uses a 0.25 maximum contribution per channel, `2^(level * -2/6)` attenuation, mono PSG output at colorburst/16, and a first-order 20 Hz high-pass before its cubic resampler.
- **FACT:** a standalone WASAPI worker and desktop PSG-to-PCM session path exist; Enabled may open the endpoint after runtime admission, while Disabled avoids endpoint construction.
- **OBSERVATION:** the Ares source-level PSG path is now matched before filtering; its final resampled PCM still has not been captured against SUN.
- **HYPOTHESIS / NOT ACCEPTED:** physical board output voltage, board-specific analog transfer, and equivalence of SUN's current filter/resampler to Ares. The 0.225/channel proposal is superseded for Ares matching.
- **UNKNOWN:** physical board output voltage and final Ares-equivalent loudness after filter/resampling/host output until paired captures exist.

## Validation plan

1. Unit tests: CHRONOS-aligned PSG digital capture at the exact committed /16 divider edge, no sample before that edge, bounded-buffer stop/resume, and no extra T-state or divider advance beyond the buffer-full stop.
2. Unit tests: Ares v148 source-level transfer (0.25/channel, Ares attenuation table), exact mono-to-stereo duplication, equal left/right samples, buffer-size rejection, non-finite input rejection, and no partial output mutation.
3. Windows CI: format, Clippy with warnings denied, and package tests for `sun-sms-audio-dsp` and the SMS runtime/machine crates.
4. Windows CI: compile, Clippy, and unit-test the WASAPI worker and format conversion without requiring an audio device.
5. Hardware playback: loopback capture of deterministic PCM to verify endpoint startup, channel equality, continuity, and measured latency; not run in hosted CI.
6. In-game test: compare paired Ares v148 and SUN captures once the SMS runtime can execute the same game/input trace and publish PCM.

No audio fidelity, gameplay audio, calibrated volume, or low-latency host output is claimed by the stereo buffer helper alone.


## Transactional DSP block execution

The PSG PCM pipeline now separates public atomic buffer APIs from private staged kernels:

- The pipeline already owns preallocated source, resampled and analog scratch buffers and copies the resampler/filter state before processing. Its internal resampler checks output capacity at each emission rather than making a separate output-count traversal, then runs once into disposable scratch; the analog stage also runs once. State and caller output are committed only after all stages succeed.
- A failed staged operation may alter only the private state copy and scratch prefix. The committed pipeline state and caller-visible output remain unchanged.
- The public no-scratch `RationalFirResampler::process_into` and `SmsAnalogStage::process_into` retain their preflight behavior because their contract requires leaving an arbitrary caller buffer unchanged on failure.
- `mix_aligned_mono_into_with_scratch` is the single-arithmetic-pass mixer API for callers that own reusable staging storage. It computes measurements and samples in one pass, then copies the validated staged block to the visible output. The original `mix_aligned_mono_into` remains the no-scratch atomic convenience API and retains its preflight/write passes.
- The mixer is not yet called by the PSG-only pipeline. The scratch API establishes the efficient transaction boundary for the future aligned PSG+FM pipeline; it does not imply that YM2413 exists or is integrated.

This optimization changes neither digital PSG transitions nor selected transfer/filter coefficients, sample-rate policy, CHRONOS ownership, or host pacing. It is validated by parity tests between staged and public atomic kernels and by the existing pipeline state/output atomicity tests. Performance benchmarks remain suspended and are not a publication gate.

## PSG capture → PCM → WASAPI bridge status

The following composition bridge is now implemented in the current production branch:

- PsgPcmPipeline consumes the existing digital PsgDigitalOutput snapshots and composes the explicit PSG transfer, rational FIR resampler and optional post-resample analog conditioning stage.
- The caller supplies both rational rates, the transfer table, the complete FIR phase-coefficient bank, optional analog-stage configuration and bounded input/output capacities. The pipeline does not infer a source rate from MachineTime, choose a filter, or embed a board voltage model.
- Scratch buffers are allocated at construction. Block processing is allocation-free, lock-free and caller-buffered. Conversion errors preserve the resampler/filter state and leave the caller's output unchanged.
- SmsRuntime publicly re-exports the existing SmsPsgCaptureSample, report and error types so the desktop host adapter can consume committed captures without depending on private module paths.
- The `sun-sms-audio-host::SmsAudioOutput` adapter opens the standalone WASAPI worker, reads the endpoint's actual sample rate, constructs the PSG PCM pipeline with that destination rate, validates strictly increasing capture timestamps, and submits PCM through the worker's non-blocking mono queue. `apps/desktop/src/audio_output.rs` is currently only a public facade/re-export.
- Queue overflow is surfaced as accepted/dropped frame counts. A worker error after PCM conversion reports that the input block was consumed; callers must not replay it through an already-advanced resampler.
- **Current source scope:** `sun-sms-audio-host` consumes `SmsPsgCaptureSample` and the PSG-only `PsgPcmPipeline`; it does not yet accept `AudioBlock` for FM or call the PSG/FM mixer. No YM2413 core or hybrid PCM pipeline is present.
- Timestamp values are used only for monotonicity checks. They are not converted to seconds and do not pace or advance CHRONOS.

This bridge is a reusable host-side composition API. The desktop now constructs a policy-aware SMS session after admission; Enabled instantiates the adapter, while Disabled constructs neither the DSP pipeline nor the WASAPI worker. No default PSG source rate, FIR coefficients, analog filter, master gain or board calibration is selected. The source-level Ares v148 transfer preset remains a separately explicit option and does not establish final PCM equivalence.


## Runtime audio-session composition — implementation update

The host-independent composition now lives in `sun-sms-audio-session`, which
depends on `sun-sms-runtime` and `sun-sms-audio-dsp`, but has no dependency on
WASAPI or the desktop. Its `PcmSink` trait makes the PCM endpoint injectable;
headless tests use a fake sink. The session owns the preallocated capture,
digital-adapter and PCM buffers, plus the stateful DSP pipeline.

The session advances only through `SmsRuntime::run_sms_until_with_psg_capture`.
When capture storage fills, it drains the committed prefix and resumes with the
remaining T-state budget and the same CHRONOS constraints. It does not derive
time from capture timestamps. If a machine error follows committed captures,
the reported prefix is drained before the original machine error is returned.
A transactional DSP failure leaves the capture prefix pending for explicit
retry; a sink failure or partial queue acceptance is telemetry and is never
replayed through an already-advanced resampler.

The separate `sun-sms-audio-host::WasapiPcmSink` implements the sink trait.
It negotiates the endpoint's actual sample rate, preallocates its bounded
submission buffer, applies master volume/mute only on the host side, and
submits to the existing non-blocking SPSC queue. PSG sample counters, PCM
frame counters, host underruns and host worker status remain distinct.

The desktop facade exposes a policy-aware factory for creating this composed session. It is called only after an SMS runtime session passes the independent boot/mapper/I/O admission checks. Enabled creates the WASAPI sink; Disabled creates the inert sink and reports the explicit Disabled state without opening a device.

**Still UNKNOWN / not accepted:** final PCM equivalence with Ares v148,
physical board output voltage/electrical calibration, and board-specific
analog transfer. Source rate, FIR coefficients, transfer curve and optional
analog stage remain explicit caller configuration; no new defaults are
introduced. The Ares v148 source-level transfer remains an explicit option,
not a claim of final PCM equivalence.

**Validation scope:** fake-sink tests cover capture-buffer drain/resume, host queue drops without CHRONOS blocking, block partition determinism, underrun telemetry and worker shutdown. The Disabled policy additionally has tests for zero audio buffers/clocks and frame/CHRONOS/CPU parity. Physical endpoint playback, Windows GUI startup in both policies, and a representative Enabled/Disabled benchmark remain pending. Benchmarking is not yet signed off.
