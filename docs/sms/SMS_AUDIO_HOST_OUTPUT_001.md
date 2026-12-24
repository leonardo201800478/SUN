# SMS Audio Host Output — contract and implementation status

**Date:** 2026-12-24
**Scope:** host-side audio output contract for the SMS vertical slice. This document does not authorize unresolved PSG writes, clocks, phase, or hardware behavior.

## Current repository facts

- `sun-sms-psg` exposes logical digital channel states and attenuation registers. It does not emit PCM, choose output polarity, or select amplitude.
- `sun-sms-audio-dsp` contains caller-configured PSG transfer, linear PSG/FM mixing, rational FIR resampling, and an optional caller-configured analog conditioning stage. It has no approved default SMS transfer curve, gain, or filter coefficients.
- `sun-sms-runtime` does not yet publish a PCM stream.
- The desktop application currently reports `audio_output = false`; it has no audio endpoint or output worker.
- The mono-to-stereo helper added in this slice is a pure buffer conversion primitive, not a WASAPI device implementation.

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

The `wasapi` Rust crate is a candidate because its documented safe API supports shared/exclusive modes, event-driven and polled buffering, and exposes `IAudioClient3` shared-mode period discovery/initialization. Keep COM/WASAPI objects on the dedicated worker thread; they must not be owned by the GUI or emulation timing path.

Host worker requirements:

- preallocated bounded mono PCM FIFO between producer and WASAPI worker;
- no allocation, blocking mutex, file I/O, or UI call in the render loop;
- deterministic silence fill on underrun, with bounded counters for underruns/overruns;
- clean stop/device-change/error lifecycle;
- measured endpoint format, actual buffer/period and reported stream latency;
- no WASAPI callback or wall clock may advance CHRONOS.

Shared mode is the initial default so the emulator coexists with system audio. Exclusive mode is not the default; it may prevent other applications from using the endpoint and is not uniformly supported.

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
- **FACT:** current desktop has no audio output device/worker and runtime does not publish PCM.
- **OBSERVATION:** Ares v148 is the prioritized implementation reference for the already-executed PSG probes; those probes do not provide calibrated audio loudness.
- **HYPOTHESIS / NOT ACCEPTED:** absolute PSG transfer levels, 0.225 channel scale, HPF/LPF corners, soft clipping, and fixed master gains proposed in the attached audio specification.
- **UNKNOWN:** board-specific analog transfer, absolute PSG output level, and the Ares-equivalent SUN gain until paired captures exist.

## Validation plan

1. Unit tests: exact mono-to-stereo duplication, equal left/right samples, buffer-size rejection, non-finite input rejection, and no partial output mutation.
2. Windows CI: format, Clippy with warnings denied, and package tests for `sun-sms-audio-dsp`.
3. WASAPI integration: event-driven worker on Windows, supported format/period discovery, startup priming, stop/device-change behavior, and underrun accounting.
4. Host test: loopback capture of deterministic PCM test signal to verify channel equality, continuity, and measured latency.
5. In-game test: compare paired Ares v148 and SUN captures once the SMS runtime can execute the same game/input trace and publish PCM.

No audio fidelity, gameplay audio, calibrated volume, or low-latency host output is claimed by the stereo buffer helper alone.
