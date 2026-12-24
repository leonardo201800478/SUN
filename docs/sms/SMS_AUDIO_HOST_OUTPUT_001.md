# SMS Audio Host Output — contract and implementation status

**Date:** 2026-12-24
**Scope:** host-side audio output contract for the SMS vertical slice. This document does not authorize unresolved PSG writes, clocks, phase, or hardware behavior.

## Current repository facts

- `sun-sms-psg` exposes logical digital channel states and attenuation registers. It does not emit PCM, choose output polarity, or select amplitude.
- `sun-sms-audio-dsp` contains caller-configured PSG transfer, linear PSG/FM mixing, rational FIR resampling, and an optional caller-configured analog conditioning stage. It has no approved default SMS transfer curve, gain, or filter coefficients.
- `sun-sms-runtime` does not yet publish a PCM stream.
- `sun-host-wasapi` now provides a standalone native WASAPI render worker, but it is not yet connected to the desktop or runtime.
- The desktop application still reports `audio_output = false`; it must remain disabled until a real PCM producer is connected.
- The mono-to-stereo helper is a pure buffer conversion primitive; the WASAPI worker independently enforces the same front-left/front-right equality at the endpoint boundary.

## Relative PSG attenuation reference

The SEGA Mark III software reference manual documents attenuation codes 0 through 14 in 2 dB steps, with code 15 as the hardware off state. The normalized linear amplitude is therefore `10^(-2a/20)` for attenuation codes `a = 0, ..., 14`, and zero for code 15.

The DSP crate exposes this as a precomputed relative table and a constructor for caller-supplied low/high full-scale values. This accepts the relative attenuation law only. It does **not** select polarity, absolute board output voltage, per-channel master gain, or analog filtering. The full-scale low/high values remain explicit caller inputs.

Reference: [SMS Power — SMS Official Docs, PSG Attenuators](https://www.smspower.org/Development/SMSOfficialDocs).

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

**Not yet integrated:** the SMS runtime still has no PCM producer, so the desktop does not instantiate this worker and no gameplay audio is emitted by this crate alone. The upstream DSP must resample to the endpoint sample rate reported by `OutputInfo`. Default-device hotplug recovery and MMCSS thread scheduling are not yet implemented. Hardware playback, loopback capture, and in-game A/B are intentionally deferred until the runtime PCM path is connected.

## Ares-equivalent level calibration

No absolute full-scale, per-channel, or host master gain is accepted yet. The relative 2 dB attenuation curve is accepted, but Ares v148 implementation/state probes are not an audio loudness corpus. The repository currently has no paired Ares/SUN PCM capture for the same source and stimulus, and the SUN desktop has no PCM sink.

Calibration must use paired source captures from the same ROM/game sequence and input trace, with matched sample rate, channel layout, Windows endpoint, per-application/system volume, and disabled OS enhancement/normalization. Compare at least:

- integrated loudness (LUFS);
- RMS over matched active windows;
- sample peak and true peak;
- crest factor and spectrum, to detect clipping or a different transfer shape.

Only after the captures are comparable may a fixed profile gain be selected from the measured loudness delta. No AGC, dynamic normalization, arbitrary multiplier, or gain inferred from peak alone. Preserve PSG and FM source gains independently; do not calibrate FM until its own source path exists.

## Evidence and limitations

- **FACT:** current code separates the digital PSG state from caller-configured PCM/DSP and host output.
- **FACT:** the SEGA Mark III software reference manual specifies 2 dB per SN76489 attenuation code and code 15 as off; the new table encodes only this relative law.
- **FACT:** a standalone WASAPI worker exists, but desktop integration remains disabled and runtime does not publish PCM.
- **OBSERVATION:** Ares v148 is the prioritized implementation reference for the already-executed PSG probes; those probes do not provide calibrated audio loudness.
- **HYPOTHESIS / NOT ACCEPTED:** absolute PSG transfer levels, 0.225 channel scale, HPF/LPF corners, soft clipping, and fixed master gains proposed in the attached audio specification.
- **UNKNOWN:** board-specific analog transfer, absolute PSG output level, and the Ares-equivalent SUN gain until paired captures exist.

## Validation plan

1. Unit tests: exact mono-to-stereo duplication, equal left/right samples, buffer-size rejection, non-finite input rejection, and no partial output mutation.
2. Windows CI: format, Clippy with warnings denied, and package tests for `sun-sms-audio-dsp`.
3. Windows CI: compile, Clippy, and unit-test the WASAPI worker and format conversion without requiring an audio device.
4. Hardware playback: loopback capture of deterministic PCM to verify endpoint startup, channel equality, continuity, and measured latency; not run in hosted CI.
5. In-game test: compare paired Ares v148 and SUN captures once the SMS runtime can execute the same game/input trace and publish PCM.

No audio fidelity, gameplay audio, calibrated volume, or low-latency host output is claimed by the stereo buffer helper alone.
