# SMS1 PSG — Tone-2 noise phase differential protocol 001

**Status:** ares v148 PRIMARY SOFTWARE REFERENCE; ares GEAR-004/005/006 RUNTIME PASS; Gearsystem historical diagnostics only; real-hardware recording optional
**Target:** SMS1 integrated PSG inside VDP 315-5124
**Related:** `PSG_SMS1_001.md`, `PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md`, issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Purpose

Discriminate the phase semantics of noise rate selection `NF1:NF0 = 11` (Tone Generator #3 / Tone 2 in zero-based naming). The experiment must distinguish:

1. A dedicated noise countdown whose reload period is sourced from the Tone-2 register, preserving its current countdown when Tone 2 is rewritten.
2. A dedicated noise countdown reloaded when the Tone-2 period register is written.
3. A noise LFSR clocked directly from the Tone-2 output transition.

These are candidate models, not established hardware facts. Use pinned ares v148 as the primary software compatibility reference for SUN. MAME source may provide secondary source-level corroboration; do not use Gearsystem or V1 to select a policy. No emulator alone establishes physical hardware behavior.

## 2. Evidence basis

- Sega SMS Official Docs names Tone Generator #3 as the selectable noise clock source.
- SMS Power's reverse-engineering page describes a noise counter reloaded with `0x10`, `0x20`, `0x40`, or the Tone-2 period; its output toggles at counter expiry, and the LFSR shifts on rising transitions of that output.
- The SMS Power model supports an independent noise-counter interpretation whose *period* is sourced from Tone 2. It does not specify whether a Tone-2 period write changes an active countdown or synchronizes its phase.
- V1's A1 audit also leaves the phase relationship across writes/divider boundaries unproven.

Sources: [SMS Official Docs — PSG noise control](https://www.smspower.org/Development/SMSOfficialDocs), [SMS Power — SN76489 noise channel](https://www.smspower.org/Development/SN76489).

## 3. Reference execution setup (no physical hardware required)

Run the deterministic test ROM against pinned ares v148 and the SUN implementation. ares is the primary software compatibility reference. MAME remains source-only secondary corroboration; do not rebuild it for this campaign. Gearsystem 3.9.27 is not considered a precision implementation and is excluded from acceptance, arbitration and policy selection.

- Select the same SMS1 region/video profile in every emulator; do not mix Mark III, Game Gear, PAL and NTSC results.
- Record BIOS presence, reset path, emulator options, test ROM SHA-256 and exact virtual-cycle spacing between writes.
- Disable unrelated expansion audio and keep the PSG test channel configuration identical.
- Capture emulator digital PCM if available. Otherwise use a lossless host audio capture and document sample rate, channels, output backend, resampler and host-latency limitations.
- Capture emulator bus/I/O traces where available. Keep each emulator's native timestamps and clock units; normalize only after documenting the clock conversion.
- Repeat from a deterministic reset point. Use the same write sequence and delay sweep for every reference.

A pre-existing real SMS1 recording may be used as an optional external golden reference. It is not necessary to obtain new hardware or equipment. Preserve source provenance, original artifact hash, recording/editing details and uncertainty. A compressed gameplay video may support only coarse audible-sequence comparison, not exact divider phase or bus-cycle timing.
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

Hold Tone 2 at `N1` and capture the digital PCM/output sequence for multiple complete LFSR sequences in periodic mode, then repeat in white-noise mode. Compare transition cadence, sequence periodicity and repeatability between ares and SUN. This establishes software compatibility observations, not silicon truth.

### Case B — Tone-2 period rewrite while noise is active

1. Start Tone-2-clocked noise mode with `N1`.
2. After a controlled virtual-cycle delay, write `N2` to Tone 2 without rewriting the noise-control register.
3. Sweep the delay across the full candidate noise-counter period and the candidate `/16` divider phase. Repeat every offset from deterministic reset.
4. Capture bus/I/O trace and PCM from each emulator.
5. Compare the next observable LFSR output transitions and subsequent sequence against all three candidate models from section 1.

The critical observation is whether the active countdown continues to its previous expiry, restarts on the Tone-2 period write, or follows Tone-2 output phase. Use the complete output sequence, not only the first analog transition, because the LFSR state can delay a visible output-bit change after a shift.

### Case C — noise-control rewrite while Tone-2 mode is active

Repeat the same noise-control value during an active sequence at several controlled virtual-cycle offsets. Compare separately whether the LFSR restarts, whether the divider countdown restarts or preserves phase, and whether the first post-write sequence is repeatable in ares and SUN.

### Case D — boundary periods

After the primary `N > 1` experiment, test Tone-2 periods `0`, `1` and `2` separately. Record each emulator's output; do not extrapolate the ordinary-period model to these boundary values.
### Case F — latched noise output versus current LFSR bit

1. Run the same fixed-noise ROM against pinned ares v148 and SUN from deterministic, matched post-write states.
2. Record, per ares PSG tick, `noise_lfsr`, `noise_flip` and the separate `noise_output` flag. In SUN, record `lfsr`, `noise_counter_output` and `channel_logic_levels()[3]`.
3. Compare internal counter/flip/LFSR state separately from the digital channel-output bit.
4. Preserve the update order: ares samples bit 0 before the LFSR shift; do not replace the latched output with a post-shift bit comparison.
5. Compare PCM only after aligning it to the same trace marker; PCM is corroboration of the output sequence, not proof of internal state.

The current source-derived replay identifies a possible one-LFSR-shift output-phase difference between ares and SUN. Treat it as an Ares-compatibility finding to validate with the compiled Rust crate; do not infer physical silicon behavior or change production code from this protocol alone.

## 6. Analysis and acceptance

Preserve each emulator's raw PCM and exact register-write/bus trace. Align outputs to the first controlled PSG write or another explicit synchronization marker. Compare predicted LFSR-shift/output-bit sequences against each independent implementation; do not align by host wall-clock start.

A candidate model may be selected as the **ares-compatibility target** when it explains all discriminating offsets, repeated runs, Tone-2 rewrites and noise-control rewrites in the pinned ares reference without per-case phase patches. This selects software compatibility with ares, not physical hardware truth. Any disagreement with primary hardware documentation remains explicitly classified and unresolved; Gearsystem is not used as a deciding reference.

Agreement between ares and SUN is a software-compatibility OBSERVATION, not direct proof of silicon behavior. A pre-existing real-hardware recording can strengthen external-output corroboration only within its temporal/audio resolution. If references disagree or cannot discriminate two models, keep the models separate and retain `BlockUnresolved` as the default.

Audio output is downstream of the LFSR and analog path. It does not expose internal LFSR state directly; a compressed recording cannot establish exact internal divider or bus phase.
## 7. Current status

- Steady-state Tone-2-derived noise period: **OBSERVATION — documented by SMS Power; ares-versus-SUN differential pending**.
- Independent noise counter versus direct Tone-2 output phase: **NOT DISCRIMINATED**.
- Tone-2 period write effect on active noise countdown: **Historical OBSERVATION — Gearsystem full offset sweep only; non-authoritative and excluded from policy selection**. GEAR-002 confirms rate-3 frequency follows a live Tone-2 period rewrite (64 → 128; 1747.8247 Hz → 873.9124 Hz). GEAR-003 completed a full 2048-offset sweep (18..2065 T-states) with two fresh-load repeats: 4096/4096 pairs PASS. Pre-mutation delay ranged 0..2047; 4094 pairs had nonzero discriminating remainder and 2 had zero remainder. This is a full Gearsystem implementation observation for the tested fixture; ares runtime and hardware behavior remain UNKNOWN.
- Noise-control write effect on divider phase: **UNKNOWN / NOT RUN**.
- Period 0/1 behavior under Tone-2 noise mode: **UNKNOWN / NOT RUN**.
- Real-hardware recordings: **OPTIONAL external corroboration; none currently registered as a golden capture**.
- Gearsystem 3.9.27 GEAR-001: **PASS, implementation-specific** — periodic N/512 LFSR changed from `0x4000` to `0x8000` during the audible interval and remained `0x8000` through the measured attenuation-15 interval; sampled before the unmute write. This specific GEAR-001 fixture is periodic-only; white-noise runtime is covered separately by GEAR-005.
- Gearsystem 3.9.27 GEAR-002: **PASS, implementation-specific** — rate-3 frequency followed Tone-2 period 64 → 128 with ratio 0.5.
- Gearsystem 3.9.27 GEAR-003: **PASS, full offset sweep, implementation-specific** — workflow 47262210737; 2048 offsets (18..2065 T-states) × 2 fresh-load repeats = 4096/4096 pairs PASS. The pre-mutation delay ranged 0..2047; 4094 pairs had nonzero discriminating remainder and 2 had zero non-discriminating remainder. Effective period checks, pre-mutation delay/period/LFSR/timestamp equality and post-mutation LFSR/timestamp equality passed. ares GEAR-003 runtime and cross-emulator phase comparison remain UNKNOWN; ares GEAR-004/005/006 runtime has separate evidence below.
- V2 default remains `Tone2NoiseClockPolicy::BlockUnresolved`; `IndependentCounterObservation` remains a non-default comparison model.
- No production behavior is changed by this protocol.


### Case E — noise-generator advancement while attenuated

1. Select fixed periodic noise and record the LFSR state after a synchronization marker.
2. Keep the debugger channel-mute flag disabled. Set PSG channel 3 attenuation to 15 (silent output).
3. Advance a deterministic, recorded interval using a ROM loop and debugger breakpoint.
4. Read the exposed LFSR state before unmuting, without rewriting the noise-control register.
5. Repeat from the same reset state with channel 3 audible for the same interval.
6. Compare the periodic-noise fixture in ares and Gearsystem. White-noise sequence behavior is covered separately by GEAR-005; white-noise mute advancement is not covered here. Private divider remainder requires compile-time-only instrumentation; it is not exposed by Gearsystem's public MCP status.

**Discriminating observation:** whether attenuation affects only output amplitude or also pauses the digital noise generator. The ares source calls the noise clock independently of channel volume. Gearsystem 3.9.27 source skips its LFSR stepping loop when `volume == 0`. **Runtime confirmation:** Gearsystem GEAR-001/006 observed no LFSR advancement in the measured periodic-noise muted windows. ares GEAR-006 observed five internal LFSR transitions during 161 PSG clock invocations at attenuation 15. This is an implementation-level differential; exact divider remainder, white-noise mute advancement and physical hardware remain untested.

**Runtime OBSERVATION — Gearsystem 3.9.27, GEAR-006:** the LFSR was `0x0800` at the mute write and remained unchanged through the muted interval. At the breakpoint immediately after the unmute OUT instruction it was `0x0400`, then `0x0200` after the next 512-T-state audible segment. This fixture observed the first shift at the unmute instruction/scheduler boundary and one further shift in the following 512 T-states. Workflow 47285881090. This is implementation-specific; see the ares differential below.

**GEAR-006 rerun:** workflow 47310979805 **PASS** on the same ROM SHA-256 `10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a`. The bytes `0xFF` and `0xF0` in this fixture are volume latch bytes (bit 7 set), not data bytes; this corrects the earlier source comments without changing the ROM. The observed states remain `0x0800` at mute and throughout the muted interval, `0x0400` after the unmute latch, and `0x0200` after the following 512-T-state segment. ares v148 runtime workflow 47310979634 **PASS**. Its trace recorded five LFSR transitions during the 161-clock muted window at attenuation 15, while Gearsystem held the exposed LFSR at `0x0800` for the same ROM interval. This is an implementation-level OBSERVATION only; PCM/output comparison remains NOT RUN and physical hardware remains UNKNOWN.

Do not treat ares/Gearsystem agreement or disagreement as physical silicon proof. The hardware behavior remains UNKNOWN until supported by primary documentation or external measurement.
