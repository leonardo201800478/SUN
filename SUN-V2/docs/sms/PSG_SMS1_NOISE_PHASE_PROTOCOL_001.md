# SMS1 PSG — Tone-2 noise phase capture protocol 001

**Status:** TEST PLAN PREPARED — NOT RUN; requires identified SMS1 hardware and analog capture
**Target:** SMS1 integrated PSG inside VDP 315-5124
**Related:** `PSG_SMS1_001.md`, `PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md`, issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Purpose

Discriminate the phase semantics of noise rate selection `NF1:NF0 = 11` (Tone Generator #3 / Tone 2 in zero-based naming). The experiment must distinguish:

1. A dedicated noise countdown whose reload period is sourced from the Tone-2 register, preserving its current countdown when Tone 2 is rewritten.
2. A dedicated noise countdown reloaded when the Tone-2 period register is written.
3. A noise LFSR clocked directly from the Tone-2 output transition.

These are candidate models, not established hardware facts. Do not select one from MAME or V1 alone.

## 2. Evidence basis

- Sega SMS Official Docs names Tone Generator #3 as the selectable noise clock source.
- SMS Power's reverse-engineering page describes a noise counter reloaded with `0x10`, `0x20`, `0x40`, or the Tone-2 period; its output toggles at counter expiry, and the LFSR shifts on rising transitions of that output.
- The SMS Power model supports an independent noise-counter interpretation whose *period* is sourced from Tone 2. It does not specify whether a Tone-2 period write changes an active countdown or synchronizes its phase.
- V1's A1 audit also leaves the phase relationship across writes/divider boundaries unproven.

Sources: [SMS Official Docs — PSG noise control](https://www.smspower.org/Development/SMSOfficialDocs), [SMS Power — SN76489 noise channel](https://www.smspower.org/Development/SN76489).

## 3. Hardware and signal setup

Reuse the board identification, probes, signal capture and IC5 pin-10 audio test point from `PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md`.

- Use the canonical PSG write address `$7F` only after the board's `$40-$7F` write-select behavior is verified.
- Capture `/IORQ`, `/WR`, `A0-A7`, `D0-D7`, system clock and IC5 pin-10 audio on a common time base.
- Record IC5 pin 30 and pin 34 frequencies and the board crystal marking, especially on TecToy PAL-M.
- Disable interrupts and other audio sources. Mute Tone 2's audible channel output while leaving its period register active.
- Use only the PSG noise channel for the measured output. Do not enable YM2413 or external audio peripherals.

## 4. Register sequence

Use Tone 2 period values greater than one for the primary phase experiment, for example `N1 = 0x40` and `N2 = 0x20`.

- Tone 2 latch byte: `0xC0 | (N & 0x0F)`.
- Tone 2 data byte: `(N >> 4) & 0x3F`.
- Tone 2 attenuation mute: `0xDF`.
- Noise channel attenuation: `0xF0` for the measurement pass; `0xFF` to mute between captures.
- Periodic noise, Tone-2 clock: `0xE3`.
- White noise, Tone-2 clock: `0xE7`.

First establish a baseline by programming Tone 2, muting its tone output, writing the noise-control byte and enabling noise output. Preserve the exact order and instruction-cycle spacing in the test log.

## 5. Discriminating cases

### Case A — steady-state baseline

Hold Tone 2 at `N1` and capture the noise output for multiple complete LFSR sequences in periodic mode, then repeat in white-noise mode. This establishes the observed steady-state shift cadence and output pattern for the tested board. It does not resolve phase coupling by itself.

### Case B — Tone-2 period rewrite while noise is active

1. Start the Tone-2-clocked noise mode with `N1`.
2. After a controlled delay, write `N2` to Tone 2 without rewriting the noise-control register.
3. Sweep the delay across the full candidate noise-counter period and across the `/16` input-divider phase; repeat each offset from reset.
4. Capture the next observable LFSR output transitions and subsequent sequence.
5. Compare against the three candidate models in section 1.

The critical observation is whether the active noise countdown continues to its previous expiry, is restarted by the Tone-2 period write, or follows the Tone-2 output phase. Use the entire output sequence, not only the first analog transition, because the LFSR state can delay a visible output-bit change after a shift.

### Case C — noise-control rewrite while Tone-2 mode is active

Repeat the same noise-control value during an active sequence at several controlled offsets. Determine separately:

- whether the LFSR restarts (expected by the SMS Power observation);
- whether the noise divider countdown restarts or preserves phase;
- whether the first post-write output sequence is repeatable.

### Case D — boundary periods

After the primary `N > 1` experiment, test Tone-2 periods `0`, `1` and `2` separately. Record actual output behavior; do not extrapolate the ordinary-period model to these boundary values.

## 6. Analysis and acceptance

Preserve raw waveforms and the exact register-write trace. Align every candidate model to the captured bus writes and system clock, and compare the predicted sequence of LFSR shifts and output-bit changes.

A model is accepted for the tested board only if one candidate explains all phase-sweep offsets, repeated runs, Tone-2 rewrites and noise-control rewrites without per-case phase patches.

Audio output is downstream of the LFSR and analog path. It can identify repeatable phase patterns, but it does not expose the internal LFSR state directly. If the capture cannot distinguish two candidate models, report them as non-discriminated and keep the V2 policy blocked.

## 7. Current status

- Steady-state Tone-2-derived noise period: **OBSERVATION — documented by SMS Power; hardware capture pending**.
- Independent noise counter versus direct Tone-2 output phase: **NOT DISCRIMINATED**.
- Tone-2 period write effect on active noise countdown: **UNKNOWN / NOT RUN**.
- Noise-control write effect on divider phase: **UNKNOWN / NOT RUN**.
- Period 0/1 behavior under Tone-2 noise mode: **UNKNOWN / NOT RUN**.
- V2 default remains `Tone2NoiseClockPolicy::BlockUnresolved`; `IndependentCounterObservation` remains a non-default comparison model.
- No production behavior is changed by this protocol.
