# SMS1 PSG — reference vectors and evidence conflicts

**Date:** 2026-12-03  
**Status:** derived software-reference vectors; not a physical capture  
**Scope:** SMS1 integrated Sega VDP PSG, 16-bit LFSR convention described by SMS Power  
**Related:** [PSG_SMS1_001.md](PSG_SMS1_001.md), issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Purpose and limits

This file freezes a reproducible interpretation of the published SMS Power LFSR pseudocode so future tests can detect convention drift. The vectors are **derived from that published algorithm**. They are not independent hardware golden vectors and do not close the request for raw SMS1 captures.

The source page's history reports that Charles MacDonald sampled SMS1 noise and found the same bit pattern as SMS2, Game Gear and Genesis (history entry dated 21 April 2003). The page does not publish the raw capture, acquisition setup, exact alignment to reset, or Tone-2 phase. This is an OBSERVATION supporting the SMS-specific pattern, not a complete timing oracle.

## 2. Published transition convention

SMS Power gives the following right-shift model:

```text
feedback = parity(state & taps)  // white noise
feedback = state & 1             // periodic mode
state = (state >> 1) | (feedback << 15)
output = state & 1
```

For the SMS VDP example, `taps = 0x0009` (bits 0 and 3). The periodic mode taps bit 0 only. The shift register is 16 bits; a noise-register write is reported to initialize it with only the highest bit set.

For the vectors below:

- Initial state: `0x8000`.
- Transition occurs before output sampling, exactly as in the pseudocode.
- Output is the post-transition bit 0.
- One vector row corresponds to one LFSR shift, **not** one Z80 T-state, PSG input clock or noise-counter expiration.
- The table does not specify the first shift's absolute time after reset/write.

## 3. Periodic-mode vector

The first 16 post-transition states and output bits are:

| Shift | State | Output |
|---:|---:|---:|
| 1 | `4000` | 0 |
| 2 | `2000` | 0 |
| 3 | `1000` | 0 |
| 4 | `0800` | 0 |
| 5 | `0400` | 0 |
| 6 | `0200` | 0 |
| 7 | `0100` | 0 |
| 8 | `0080` | 0 |
| 9 | `0040` | 0 |
| 10 | `0020` | 0 |
| 11 | `0010` | 0 |
| 12 | `0008` | 0 |
| 13 | `0004` | 0 |
| 14 | `0002` | 0 |
| 15 | `0001` | 1 |
| 16 | `8000` | 0 |

Expected output bits, shifts 1–16: `0000000000000010`.

The 16-state loop follows directly from the 16-bit right shift with bit 0 fed back into bit 15. It is consistent with the SMS Power description of a 1/16 duty pattern for the Sega 16-bit periodic mode.

## 4. White-noise vector

With the same seed and SMS taps `0x0009`, the first 32 post-transition states are:

| Shift | State | Output |
|---:|---:|---:|
| 1 | `4000` | 0 |
| 2 | `2000` | 0 |
| 3 | `1000` | 0 |
| 4 | `0800` | 0 |
| 5 | `0400` | 0 |
| 6 | `0200` | 0 |
| 7 | `0100` | 0 |
| 8 | `0080` | 0 |
| 9 | `0040` | 0 |
| 10 | `0020` | 0 |
| 11 | `0010` | 0 |
| 12 | `0008` | 0 |
| 13 | `8004` | 0 |
| 14 | `4002` | 0 |
| 15 | `2001` | 1 |
| 16 | `9000` | 0 |
| 17 | `4800` | 0 |
| 18 | `2400` | 0 |
| 19 | `1200` | 0 |
| 20 | `0900` | 0 |
| 21 | `0480` | 0 |
| 22 | `0240` | 0 |
| 23 | `0120` | 0 |
| 24 | `0090` | 0 |
| 25 | `0048` | 0 |
| 26 | `8024` | 0 |
| 27 | `4012` | 0 |
| 28 | `2009` | 1 |
| 29 | `1004` | 0 |
| 30 | `0802` | 0 |
| 31 | `0401` | 1 |
| 32 | `8200` | 0 |

Expected output bits, shifts 1–32: `00000000000010010000000000010010`.

These values are a convention-sensitive test fixture. Reversing shift direction, sampling before transition, inverting output, changing the seed or using a different tap convention changes the sequence. A future implementation should document and test its exact convention rather than merely asserting “16-bit LFSR”.

## 5. Noise-rate derivation and manual discrepancy

### 5.1 Reverse-engineering model

SMS Power describes:

- PSG input clock divided by 16 for the internal counter domain.
- Noise counter reload selections `0x10`, `0x20`, `0x40`, or Tone 2.
- Noise-counter output toggling on counter expiry.
- LFSR shifting on a low-to-high transition of that output, once for every two counter expiries.

Under those stated assumptions, the fixed LFSR shift rates derive as:

| Reload | Derived shift rate |
|---:|---:|
| `0x10` | input clock / 512 |
| `0x20` | input clock / 1024 |
| `0x40` | input clock / 2048 |

These are arithmetic consequences of the described counter model, not independent measurements of the Sega VDP.

### 5.2 Sega Mark III Software Reference Manual wording

The official Mark III software reference manual describes the selectable noise clock source as “Clock/2”, “Clock/4”, “Clock/8”, or Tone Generator #3. It calls Clock a fixed-frequency crystal-controlled oscillator signal connected to the PSG.

That wording does not directly match the divisors above if “Clock” is interpreted as the PSG input clock. The manual does not define in that passage whether its named “Clock” is already divided or how its clock-source labels map onto the internal counter and LFSR shift events.

**Classification:**
- The manual's wording is FACT about what the software reference document states.
- The SMS Power counter model and reported Sega-specific behavior are OBSERVATION.
- A direct equivalence between the manual's Clock/2,/4,/8 labels and the derived input-clock/512,/1024,/2048 rates is UNKNOWN until the clock node/measurement convention is established.

Do not turn either table into a hard-coded V2 rate table without resolving this naming/clock-domain discrepancy.

## 6. Register-write timing facts and observations

SMS Power states that tone registers update immediately on each byte write. A tone latch byte immediately replaces the low four period bits while retaining the previous high six bits; a following data byte replaces the high six bits. The temporary mixed 10-bit value is therefore observable in the documented model. The source's history says this immediate-update clarification was added on 6 June 2002.

SMS Power also states that data bytes update the currently latched attenuation or noise register using the low relevant bits, and that the latch remains selected after data bytes. This is relevant to games that send repeated data bytes for volume/noise updates.

These are software-visible behavior statements and reverse-engineering documentation, not evidence of the physical sub-cycle acceptance edge of the integrated PSG. They do not identify a Z80 T-state, M-cycle phase, setup/hold window or ASIC latch edge. Keep the adapter's device-specific write-acceptance plan unresolved.

## 7. Initial register state and reset

SMS Power says the Sega integrated versions *appear* to initialize tone/noise registers to zero and volume registers to ones (silence), contrasting with reports of random initial state on discrete chips.

Classification: OBSERVATION. The page does not identify a specific SMS1 VDP revision, measurement protocol or distinguish power-on from software reset. It also says the initial tone output bit may be arbitrary.

Do not promote this to a universal reset contract. Keep register defaults, generator phase, divider phase and output flip-flop state as separate questions.

## 8. Discriminating physical/reference tests still required

1. Obtain or produce a raw SMS1 capture of the first several hundred white-noise bits after a known noise-register write, including sample rate, analog path and alignment method.
2. Repeat on a second SMS1 board/315-5124 revision where available; record board and VDP markings.
3. Capture periodic mode to verify seed/output polarity and the 16-state loop.
4. Capture fixed rates and compare measured shift periods against input/512, input/1024 and input/2048.
5. Sweep Tone 2 period while noise rate 3 is active; capture both Tone 2 output and noise transitions to determine phase and edge relation.
6. Write Tone 2 period at multiple phases while rate 3 is active; determine whether the noise divider tracks, reloads, or maintains an independent phase.
7. Write the noise control register at multiple phases; separate LFSR reset from divider reset/phase behavior.
8. Capture tone period updates between latch and data bytes to verify immediate mixed-register behavior on the target integrated VDP.
9. Distinguish power-on from console reset and software initialization.

No raw hardware capture is included in this PR. All derived vectors remain software-reference fixtures.

## 9. References

- SMS Power, [SN76489](https://www.smspower.org/Development/SN76489): clock divider, tone counters, noise counter, Sega 16-bit LFSR, taps, seed behavior, bit-pattern discussion and source history. The page credits Maxim's research and reports SMS1 noise sampling by Charles MacDonald.
- Sega, [SMS Official Docs](https://www.smspower.org/Development/SMSOfficialDocs): Software Reference Manual for the Sega Mark III, PSG section; tone/noise register protocol and Clock/2, Clock/4, Clock/8, Tone Generator #3 table.
- Texas Instruments, [SN76489AN datasheet](https://whycan.com/files/members/3746/SN76489AN_-_Manual.pdf): discrete SN76489AN comparator only. Do not assume its electrical interface or LFSR details are identical to the Sega-integrated VDP PSG.
- SUN V2 [PSG SMS1 contract](PSG_SMS1_001.md).

## 10. Acceptance boundary

This file adds reproducible model-derived vectors and records a source discrepancy. It does not supply an independent hardware golden sequence, close Tone-2 phase, identify the physical PSG clock node, define the reset phase, establish the I/O write-acceptance edge, or authorize production implementation/integration.
