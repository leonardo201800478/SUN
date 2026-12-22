# SUN V2 — SMS audio DSP mixer implementation 001

**Status:** first implementation slice; source calibration and resampling remain blocked
**Crate:** sun-sms-audio-dsp
**Scope:** timestamped block alignment and linear mono source summation

## Implemented contract

- AudioBlock carries an integer start-frame index, declared sample rate and borrowed mono samples.
- PSG and FM blocks are accepted only when their start frame, sample rate and frame count match exactly.
- Source and master gains are explicit caller inputs. No gain calibration is selected in this crate.
- A zero source gain mutes its contribution only; it does not stop or reset the source chip.
- The mixer performs linear summation. It does not clamp, normalize, compress, filter or resample.
- Inputs and computed results are preflighted before output mutation. Invalid input leaves the destination unchanged.
- The hot path uses borrowed slices and caller-owned output storage; no allocation or lock is performed.

## PSG digital output adapter

- PsgDigitalFrame carries the four logical channel levels and four attenuation indices captured by the PSG core.
- PsgChannelTransfer provides caller-owned low/high values for each of the 16 attenuation codes.
- The adapter sums four channel transfer values into a caller-owned mono buffer, with preflight and no partial writes.
- Both logical low and high transfer values are explicit; the adapter does not impose unipolarity or an absolute scale.

## Evidence and limitations

- **FACT:** SMS PSG and YM2413 output calibration is not selected by the current audio mixer contract. This implementation therefore requires explicit gains and does not encode the proposed values from the supplied technical proposal.
- **FACT:** source blocks with different time origins or sample rates cannot be added by array index. The API rejects those combinations.
- **OBSERVATION:** this crate's mixer has no dependency on CHRONOS, Z80, VDP, PSG internals, YM2413 internals or host audio APIs.
- **UNKNOWN:** chip-to-sample reconstruction, PSG electrical polarity/transfer, YM2413 output scale, board-specific analog response, common-timeline resampling coefficients, and host callback integration remain unresolved.

## Deliberately not implemented

The supplied audio proposal suggests a unipolar PSG amplitude table, fixed absolute channel peak, specific DC/high-pass and low-pass cutoffs, and soft clipping. Those are hypotheses, not established SMS1 board measurements. They are not adopted here.

The mixer is not yet a PCM production path. It requires upstream source adapters and deterministic reconstruction/resampling before it can receive real PSG/FM samples. CPAL remains a separate host sink and must never control virtual hardware time.

## Validation

Unit tests cover exact timeline alignment, mismatched rates/origins/lengths, explicit gain application, mute invariance, non-finite rejection, no-partial-write behavior and empty blocks. The crate's dedicated CI must run format, check, tests and Clippy on Windows x64 before acceptance.
