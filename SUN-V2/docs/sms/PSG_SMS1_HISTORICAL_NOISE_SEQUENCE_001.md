# SMS1 PSG — historical noise sequence evidence 001

**Date:** 2026-12-04
**Target:** Sega Master System 1, integrated 16-bit Sega PSG
**Status:** historical reverse-engineering evidence reconciled; physical latch/reset semantics remain open
**Classification:** FACT documentary / OBSERVATION historical measurement-derived model / FACT mathematical recurrence / HYPOTHESIS-INFERENCE / UNKNOWN

## 1. Executive finding

The SMS Power forum contains a 2002 reverse-engineering report explicitly based on analysis of sampled real SMS noise output. It describes a 16-bit-style recurrence with taps at bits 0 and 3, an initial sequence state of `0x4000`, a 57,337-shift white-noise period, and an output sample taken from bit 0 **before** shifting.

The posted algorithm is mathematically equivalent to the white-noise recurrence in pinned ares v148. A 2013 secondary manual independently reports the Sega 16-bit configuration, 57,337 period, and reset seed `0x8000`.

This materially strengthens the evidence for the **pre-shift output-bit sequence** used by ares. It does not prove that the physical VDP contains a separately clocked output latch, nor does it settle whether a noise-control write or host reset immediately changes the physical output signal.

## 2. SMS Power forum — 2002 sampled-sequence reconstruction

Primary source: [SMS Power — SN76489 noise thread](https://www.smspower.org/forums/1764-SN76489NoiseThread), posts dated 22–25 March 2002.

### 2.1 Maxim's reported SMS result

In the post “SMS PSG noise output sequence solved” (23 March 2002), Maxim reports that he analysed SMS output data and obtained a result he described as a 100% match. The reported parameters are:

- initial sequence state: `0x4000`;
- taps: bits 0 and 3;
- white-noise sequence length: 57,337;
- zero-state protection was unnecessary for the observed sequence because it did not reach zero.

**OBSERVATION — historical reverse-engineering report:** these are the parameters reported for a model derived from sampled SMS output. The forum post does not provide a modern event-level trace with reset, write and output-latch boundaries.

### 2.2 Published output and update ordering

In the follow-up code posted by Heliophobe (25 March 2002), the relevant operations are ordered as follows:

1. Read the current `noiseshift & 1` and add the noise-channel volume to the output.
2. Advance the noise carrier.
3. When the carrier reaches its terminal condition, determine feedback from taps 0 and 3.
4. Insert the feedback bit at bit 16 and shift the register right.

For white noise, the feedback condition is true when exactly one of bits 0 and 3 is set:
`((noiseshift & 9) == 8) || ((noiseshift & 9) == 1)`.

The output is therefore read from the current bit 0 **before** the right shift in this published model. The author states that the implementation was tested against the supplied `bitascii.txt` sample data and matched it.

**Classification:** FACT about the published code ordering; OBSERVATION about the author's reported match to sampled SMS data. It is not a direct capture of internal silicon nodes.

## 3. Recurrence equivalence with ares v148

Ignoring the temporary 17th carry bit used by the forum code, the white-noise update is:

```text
feedback = bit0(state) XOR bit3(state)
next     = (state >> 1) | (feedback << 15)
output   = bit0(state)                 // sampled before update
```

Pinned ares v148 uses the equivalent expression in `ares/component/audio/sn76489/sn76489.cpp`:

```cpp
output = lfsr.bit(0);
lfsr = (lfsr.bit(0) ^ (lfsr.bit(3) & enable)) << 15 | lfsr >> 1;
```

For white noise, `enable=1`, so feedback is bit0 XOR bit3. For periodic noise, `enable=0`, so feedback is bit0 alone.

The forum's periodic branch similarly feeds bit 0 back into bit 15. Starting from the one-hot seed, this yields the 16-state, 1/16-duty periodic sequence described in SMS Power's development page.

**FACT — source equivalence:** the white-noise recurrence and pre-shift output sampling in the 2002 forum code match the corresponding ares v148 source expression. This establishes software-model equivalence, not physical circuit topology.

## 4. Period and initial-state reconciliation

Direct enumeration of the exact 16-bit recurrence above gives:

| Initial state | White-noise recurrence period | First output bit 1 |
|---|---:|---:|
| `0x4000` | 57,337 shifts | output index 14 |
| `0x8000` | 57,337 shifts | output index 15 |

One recurrence step from `0x8000` produces `0x4000`. Thus, the forum's `0x4000` sequence start is exactly one shift after the `0x8000` seed documented in the later manual and used by the pinned ares reset/noise-write paths.

**HYPOTHESIS/INFERENCE:** the 2002 `0x4000` may be the first observed state after the hardware has already taken one noise shift from a `0x8000` reset seed. This is a plausible phase alignment, not a proven explanation: the forum report does not include the capture's exact reset/write synchronization marker.

### 4.1 Conflicting 2004 estimate

In the SMS Power “PSG emulation” discussion (23 February 2004), Maxim tentatively states that the SMS sequence may contain 53,537 states out of a theoretical 65,535. The wording is explicitly uncertain (“I think”) and conflicts with:

- the 57,337 value in the 2002 SMS-specific reconstruction;
- direct enumeration of the recurrence published in 2002, which yields 57,337;
- the 2013 SUPER PSG manual, which also reports 57,337.

Do not silently replace the 2002 value with 53,537. Keep the 2004 statement as a conflicting, unverified estimate unless its underlying data or algorithm is recovered.

## 5. Secondary corroboration — SUPER PSG manual (2013–2014)

Source: [Aly James Lab — SUPER PSG SN76489 User Manual 1.0](https://alyjameslab.com/wa_files/SPSG_SN76489_USER_MANUAL.pdf), ©2013–2014; “The SN76489 PSG” and “Noise LFSR Channel”.

The manual describes the Sega VDP-integrated configuration as 16-bit, with taps B0 and B3 fed back into B15. It also reports:

- white-noise period: 57,337;
- periodic-noise period: 16;
- initial/reset state: `0x8000`;
- rewriting the noise register resets the LFSR.

It explicitly distinguishes the Sega custom 16-bit configuration from the discrete 15-bit SN76489.

**Classification:** secondary technical corroboration only. The manual is a VST product manual, not a Sega or TI hardware specification. Its credits include SMS.org, Maxim and TmEE, so it should not be counted as an independent measurement from the SMS Power research.

## 6. Relation to the ambiguous SMS Power development-page pseudocode

The current [SMS Power SN76489 development page](https://www.smspower.org/Development/SN76489) describes the bit shifted off the end as the mixer output, but its illustrative pseudocode shifts right and then reads bit 0. Under ordinary bit numbering (0=LSB), those operations select different bits.

The 2002 forum algorithm supplies a more explicit ordering: it reads bit 0 before shifting. This supports the pre-shift interpretation for the published SMS sampled-output model. The development-page pseudocode should therefore remain recorded as an ordering/indexing ambiguity, not as a reason to discard the forum's explicit sequence algorithm.

## 7. New compiled Ares-compatible output-state model

The research-only Rust comparator now models the Ares output state independently of SUN's current channel output:

- on each `power_after`, initialize the candidate output state to 0;
- on each `lfsr_before_shift`, set the candidate output to the pre-shift LFSR bit 0;
- preserve the candidate state across ordinary PSG writes and mute/unmute writes;
- compare it at every `noise_clock_exit`.

The compiled comparator ran against both captured event traces:

| Ares fixture | Clock exits | Pre-shift latch assignments | Post-shift matches | Candidate model mismatches | SUN output mismatches |
|---|---:|---:|---:|---:|---:|
| OUTPUT-LATCH-001 | 8,192 | 256/256 | 152/256 | **0** | 3,328 |
| RESET-LATCH-002 | 8,192 | 257/257 | 172/257 | **0** | 2,720 |

Workflow: [#47402061795](https://github.com/leonardo201800478/SUN/actions/runs/47402061795). Artifact: [15877516452](https://github.com/leonardo201800478/SUN/actions/runs/47402061795/artifacts/15877516452).

**OBSERVATION — pinned ares software:** the candidate state machine reproduces the Ares output at all captured noise-clock exits in both fixtures, including noise-control rewrite, mute/unmute and host reset. The existing SUN channel output remains different, as quantified above.

This model is a software abstraction for the sampled output sequence. It does **not** prove a physically separate latch element inside the 315-5124, and it does not arbitrate the Ares/MAME implementation difference in favour of silicon.

## 8. Evidence classification and remaining unknowns

| Claim | Classification | Disposition |
|---|---|---|
| SMS Power 2002 code reads bit 0 before shifting | FACT documentary | Confirmed |
| Maxim reports a 57,337-shift model derived from sampled SMS output | OBSERVATION documentary | Confirmed |
| The published recurrence mathematically has period 57,337 | FACT mathematical | Confirmed by enumeration |
| `0x4000` is one recurrence step after `0x8000` | FACT mathematical | Confirmed |
| Forum's `0x4000` is the first post-reset shift from `0x8000` | HYPOTHESIS/INFERENCE | Plausible; synchronization marker absent |
| Physical SMS1 output sequence uses the same pre-shift bit convention | OBSERVATION-supported hypothesis | Strong historical support; no new physical capture |
| Physical PSG contains a separate output latch | UNKNOWN | Not established |
| Physical output immediately changes on noise-control write | UNKNOWN | Not established |
| Physical output and divider state after host/warm reset | UNKNOWN | Not established |

## 9. Boundaries

- Ares v148 remains the primary software compatibility reference; it is not physical silicon proof.
- MAME remains source-only secondary audit material in this campaign.
- Gearsystem remains non-authoritative and cannot arbitrate the physical model.
- V1 remains source-only.
- No production V2 PSG code changed.
- `Tone2NoiseClockPolicy::BlockUnresolved` remains the default.
- No CHRONOS R2/R3 gate promotion.
