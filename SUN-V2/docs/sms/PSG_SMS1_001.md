# SMS1 PSG — digital-core contract and evidence ledger

**Date:** 2026-12-03  
**Status:** CONTRACT DEFINITION — no V2 PSG implementation or I/O integration in this increment  
**Related issue:** [#1509](https://github.com/leonardo201800478/SUN/issues/1509)  
**Scope:** SMS1 integrated PSG in the Sega 315-5124 VDP. SMS2/315-5246, SG-1000 discrete PSG and PAL-M board clocks are not implicitly covered.

## 1. Purpose and evidence policy

Define the boundary for a future V2 digital PSG core without importing the V1 implementation or treating a proposed analog model as measured hardware.

Classifications:

- **FACT:** directly documented software-visible behavior or a clock value in an identified primary service manual.
- **OBSERVATION:** reverse-engineering documentation, community hardware reports, or behavior implemented by V1. Useful for test design, not standalone proof of silicon behavior.
- **HYPOTHESIS:** a plausible model that has not been independently established.
- **UNKNOWN:** insufficient evidence. Production code must not silently choose a value or phase.

The user-supplied document *Especificação Técnica de Áudio do Master System (PSG e DSP em Rust)* is treated as a design proposal. It is not a primary hardware source. Its proposed DSP constants and some signal-level claims are not promoted to FACT.

## 2. FACT — software-visible PSG interface

Sega's SMS official software documentation describes four PSG channels: three tone generators and one noise generator. Software writes PSG data through I/O port `$7F`.

The documented register protocol is an eight-register interface:

- Three 10-bit tone-period registers.
- Four 4-bit attenuation registers.
- One 3-bit noise-control register.

The write stream uses latch/data bytes:

| Byte | Meaning |
|---|---|
| `1 CC T DDDD` | Select register using `CC:T`, write the low four data bits, and retain the selected register |
| `0 X DDDDDD` | Write the high six bits when the selected register is a tone period; otherwise update the selected 4-bit attenuation or 3-bit noise register |

The register selection is equivalent to register index `(channel << 1) | type`, where the low register bit selects attenuation versus tone/noise. The selected register remains latched across subsequent data bytes.

**Direction boundary:** the software manual identifies writes to `$7F`. The wider SMS I/O mirror model is recorded separately in [SMS_IO_DECODE_EVIDENCE.md](SMS_IO_DECODE_EVIDENCE.md) as OBSERVATION. This document does not authorize a production decoder or a PSG bus connection.

Sources: Sega SMS official documentation, PSG section; [SMS Power — SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs).

## 3. OBSERVATION — digital generator behavior

The following behavior is reported by SMS Power's SN76489 reverse-engineering documentation and is consistent with portions of the V1 reference implementation. It is not a Sega chip-level specification.

### 3.1 Input divider and tone channels

- The integrated SMS PSG input is described as divided by 16 before the internal tone/noise counter domain.
- Each tone channel has a 10-bit period and a countdown state. For ordinary periods greater than one, the output toggles when the counter expires and the counter reloads from the programmed period.
- SMS Power describes periods 0 and 1 as producing a constant logic-high output rather than the normal square-wave toggle.

**Period 0/1 conflict in the supplied proposal:** the proposal describes period 0 as either an approximately 111.86 kHz carrier or an effectively stuck-high output, and later sample code reloads the counter with 1 and toggles it. The ultrasonic-toggle interpretation conflicts with the current SMS Power description and with V1's `period <= 1` constant-high behavior. The current evidence ledger therefore retains constant-high as the working OBSERVATION; no ultrasonic carrier is implemented. Period 0 and period 1 still require separate discriminating vectors.

The formula for ordinary tone periods is commonly expressed as:

`f_tone = f_input / (32 × N)`

It does not apply to the special period-0/1 behavior.

### 3.2 Noise generator

SMS Power describes the Sega-integrated noise generator as using a 16-bit LFSR, unlike several discrete SN76489-family variants. The reverse-engineering notes describe:

- Periodic noise using feedback from bit 0.
- White noise using Sega-specific taps at bits 0 and 3 (equivalent to a feedback expression based on mask `0x0009`, subject to shift/output convention).
- A noise-control write reinitializing the LFSR.
- Three fixed noise-rate selections and a fourth selection driven by Tone channel 2.

V1's SMS profile uses seed `0x8000`, a 16-bit state, and taps 0/3 for white noise. These are useful comparison observations, not independent hardware proof.

**BLOCKED detail — Tone 2 coupling:** V1 uses a dedicated noise counter with a derived period and a separate phase toggle. Its own A1 audit identifies the phase relationship to the Tone 2 output as unproven, especially across writes and divider boundaries. Do not replace this with a direct Tone 2 edge connection or copy the V1 counter model into V2 until a discriminating reference sequence exists.

**UNKNOWN:** whether a noise-control write resets only the LFSR or also changes/reset the divider phase on every supported SMS1 board revision. Preserve these as separate state questions.

### 3.3 Attenuation and digital output

The software interface exposes four 4-bit attenuation controls. SMS Power describes nominal 2 dB steps and level 15 as silence.

**UNKNOWN:** the exact voltage transfer function, absolute gain, output polarity, and whether the integrated Sega PSG should be represented as a unipolar or bipolar digital mix at the V2 chip boundary. The supplied proposal specifies unipolar positive-only channel contributions; V1's mixer is bipolar. Neither is treated as a primary electrical measurement.

V2 must initially expose channel logic/attenuation state without committing to an unsupported voltage model.

## 4. FACT / OBSERVATION — clocks and regional profiles

The Sega service manual documents the NTSC VDP reference clock and Z80 clock. The PSG input clock is described by SMS Power as nominally matching the Z80 clock, with an internal divider of 16.

| Profile | PSG input clock | Classification | Boundary |
|---|---:|---|---|
| SMS1 NTSC | 3.579545 MHz | FACT for Z80 clock from service manual; PSG equality and /16 are OBSERVATION | Absolute reset phase remains UNKNOWN |
| European PAL | 3.546893 / 3.546895 MHz candidates | OBSERVATION / source discrepancy | Do not collapse the two values |
| Brazilian PAL-M | 3.575611 MHz candidate versus 3.579545 MHz V1 setting | UNKNOWN for the target TecToy board | Video subcarrier does not prove CPU/PSG clock |

The exact source distinctions and derivations are maintained in [AUDIO_CLOCK_RESEARCH.md](../temporal-core/AUDIO_CLOCK_RESEARCH.md) and [CLOCK_DOMAIN_RESEARCH.md](../temporal-core/CLOCK_DOMAIN_RESEARCH.md). A V2 profile must select an explicitly evidenced input clock and preserve integer divider remainder/phase. It must not derive PSG time from host sample rate.

## 5. UNKNOWN — reset, phase and write acceptance

The following are not closed by the available evidence:

1. Power-on state versus software reset state for every integrated VDP revision.
2. Initial phase of the /16 divider, tone counters, tone outputs and noise divider.
3. Whether writing a tone period reloads or preserves the active countdown in every relevant case.
4. Exact ordering when a Tone 2 or noise register write coincides with a divider expiry.
5. Tone 2-derived noise phase and LFSR shift edge.
6. Exact PSG register-latch acceptance edge within the Z80 I/O write cycle.
7. Whether SMS1 and SMS2 integrated PSG behavior is identical for every item above.

The Z80-IO-001 adapter requires a peripheral-owned `DeviceSpecific` commit plan. Do not connect PSG writes at T3 merely because the adapter currently supports that grant boundary. The software-visible port and byte protocol do not locate the physical latch edge.

## 6. Analog output and DSP are separate, deferred work

The service manual's audio troubleshooting/test information and board schematics establish that there is an external audio path and list service-level bandwidth/level checks. They do not, by themselves, establish a universal transfer function for every SMS board revision, cable and display input.

The supplied proposal suggests:

- a 35 Hz DC-block/high-pass corner;
- 12 kHz or 7.5 kHz low-pass profiles;
- a unipolar DAC amplitude table and fixed headroom;
- oversampling/decimation and `tanh` soft clipping.

These are **HYPOTHESES / implementation choices**, not measured SMS1 analog response. Component values, board revision, load impedance, cable and TV input must be identified before deriving filter coefficients. A service bandwidth test range is not a measured -3 dB corner or a transfer function.

V2 separation:

1. **Digital PSG core:** registers, counters, LFSR, divider phase and digital channel states.
2. **Electrical VDP output:** only after supported signal polarity/drive behavior is known.
3. **Board analog stage:** profile-specific circuit model, deferred until schematic/component evidence supports it.
4. **Reconstruction DSP:** host-rate conversion and anti-alias filtering; must not advance virtual chip time.
5. **Host sink:** CPAL and OS audio remain outside the emulated-time authority.

No FIR/IIR, PCM queue, sample rate, `f32`/ `f64` math, CPAL or analog filter belongs in the initial digital PSG device-state core.

## 7. V2 implementation contract — proposed, not yet implemented

A future `sun-sms-psg` increment should satisfy:

- Pure Rust and `#![forbid(unsafe_code)]`.
- Fixed-size state for all registers, counters, divider phase, LFSR, output bits and latch state.
- No heap allocation, locks, floating point, host clock or audio callback in the tick hot path.
- Explicit advancement in input-clock ticks or internal PSG ticks, with exact remainder/phase preservation.
- Deterministic chunk invariance: advancing `A+B` clocks in one call must equal advancing `A` then `B`.
- State export/restore must preserve every implemented phase and pending latch state; do not claim a machine snapshot until CPU, bus adapter and CHRONOS are composed.
- Digital output should initially expose four channel logic levels and attenuation values. Do not bake in unverified polarity, analog gain or board response.
- The machine/CHRONOS owner supplies elapsed time. The PSG must not create a second clock or schedule host-time callbacks.
- The I/O owner supplies an evidenced write-acceptance boundary; the PSG core itself does not choose T-state/M-cycle timing.

This proposed contract does not authorize production implementation until the issue's evidence questions and adversarial review are addressed.

## 8. Discriminating validation plan

1. Latch each of the eight registers, then send multiple data bytes to verify latch persistence.
2. Verify low/high tone-period writes and preservation of untouched bits.
3. Test period 0 and period 1 independently; assert the selected constant-high observation without claiming physical proof.
4. Test periods 2, 3 and 0x3FF for counter reload/toggle sequence.
5. Capture a full SMS LFSR sequence for periodic and white-noise modes; compare against an independently derived golden vector, not only V1.
6. Write noise control at multiple divider phases and verify exactly which phase components reset.
7. Sweep Tone 2 writes while noise rate 3 is active; record counter and LFSR edge traces to expose phase differences.
8. Advance the same input-clock total using varied chunk sizes, including boundaries around /16; compare the complete state byte-for-byte.
9. Snapshot/restore at every implemented phase and verify identical future traces.
10. Keep PCM/analog tests separate and deferred until a board-specific transfer model is evidenced.

## 9. References

### Software-visible and reverse-engineering references

- Sega, SMS Official Documentation — PSG section and port `$7F`: https://www.smspower.org/Development/SMSOfficialDocs
- SMS Power — SN76489: https://www.smspower.org/Development/SN76489
- Texas Instruments, SN76489AN datasheet: https://computers.baffa.tec.br/pages/datasheet/76489.pdf

### SUN project evidence

- [Audio clock research](../temporal-core/AUDIO_CLOCK_RESEARCH.md)
- [Clock-domain research](../temporal-core/CLOCK_DOMAIN_RESEARCH.md)
- [SMS I/O decode evidence](SMS_IO_DECODE_EVIDENCE.md)
- V1 comparison audit: `docs/audio/psg-sn76489-a1-audit.md` (audit baseline and SHA are recorded in that document)
- User-supplied proposal: *Especificação Técnica de Áudio do Master System (PSG e DSP em Rust)* (uploaded 2026-12-03)

## 10. Acceptance boundary

This document defines a provisional digital-core contract and evidence ledger only.

It does **not** implement a PSG core, prove the electrical output polarity, close Tone 2 noise phase, define a universal reset state, establish the PSG I/O write edge, calibrate an analog stage, integrate CPAL, or validate SMS gameplay. Issue #1509 remains OPEN until its acceptance criteria are met.
