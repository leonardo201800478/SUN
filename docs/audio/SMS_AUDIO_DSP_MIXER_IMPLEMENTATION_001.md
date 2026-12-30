> **Precisão de escopo — 30/12/2026:** a sessão PSG/DSP/WASAPI está integrada, mas a escrita de produção na porta PSG `$7F` permanece bloqueada por `PsgWriteOrderingUnresolved`. Portanto, “pipeline de áudio integrado” descreve a composição/captura/entrega host, não comprova que uma ROM comercial consiga escrever no PSG e gerar áudio de gameplay. YM2413 V2 e composição PSG+FM também permanecem não integrados.

---

> **Atualização de estado — 30/12/2026 (PR #2244 integrada):** o cabeçalho “first implementation slice; source calibration and resampling remain blocked” é histórico e não descreve mais a integração atual. O caminho PSG digital capture → DSP/resampling → sessão de áudio → host WASAPI está integrado no desktop, com controles host-side de transferência, canais, filtros, soft clip, volume e mute. O DSP permanece downstream dos snapshots PSG confirmados por CHRONOS. Calibração analógica por placa, equivalência PCM com referência externa e YM2413/PSG+FM continuam fora do suporte integrado. Para a composição atual, consulte [SMS_RUNTIME_AUDIO_SESSION_COMPOSITION_001.md](../sms/SMS_RUNTIME_AUDIO_SESSION_COMPOSITION_001.md) e [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md).

---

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

- PsgDigitalFrame is a public alias of `sun-sms-psg::PsgDigitalOutput`, so the DSP consumes the exact digital snapshot type emitted by the PSG core without copying or redefining its contract. It carries four logical channel levels and four attenuation indices.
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

## Rational FIR resampling primitive

- `RationalRate` represents a positive rate as an exact numerator/denominator pair and reduces it without converting timing to floating point.
- `RationalFirResampler<TAPS, PHASES>` accepts a caller-supplied finite coefficient bank indexed by fractional delay and tap. Tap zero addresses the newest input sample; phase 0 is aligned to that sample, and increasing phases represent a progressively older fractional position.
- The persistent state includes the rational output phase, FIR history and history length. It is copyable so a caller can include it in a deterministic snapshot.
- Output capacity, input finiteness and calculated output finiteness are preflighted before committing state or writing the destination.
- No coefficients, cutoff, passband gain, stopband attenuation, window, board response or output rate are selected by the crate.
- Startup history is zero-padded. The caller must provide a coefficient bank designed and reviewed for the exact source/destination ratio and desired response; the primitive alone does not prove anti-alias performance.
- Tests cover fractional phase, chunk invariance, short-buffer rejection, non-finite input atomicity and invalid coefficient rejection.


## Configurable post-chip analog conditioning

The crate now includes `AnalogStageConfig` and `SmsAnalogStage`:

- Optional first-order high-pass and low-pass stages use caller-selected cutoff frequencies and a declared sample rate.
- Optional rational soft saturation uses the bounded transfer `x / (1 + |x| / knee)`; it is a generic deterministic curve, not a transistor model.
- Filter state is copyable and can be reset explicitly.
- `process_into` performs a preflight pass and commits neither state nor output if an input/output is non-finite or the output length is wrong.
- No allocation, lock, host callback, or virtual-clock access is performed.

The proposed 35 Hz high-pass, 7.5/14 kHz low-pass, unipolar PSG table and transistor behavior remain unverified hypotheses. The implementation deliberately provides no built-in board profile or default coefficients. It does not claim to model a measured SMS1/SMS2 motherboard.

Tests now cover parameter validation, DC rejection of a constant input, low-pass impulse decay, bounded soft saturation, chunk invariance, and atomic failure behavior.

## Current production boundary

The resampler is now a reusable deterministic primitive, not yet a configured SMS PCM path. The following remain open:

1. Evidence-backed PSG source transfer and sampling boundary from the PSG's logical snapshots.
2. Evidence-backed coefficient generation/verification for each supported rational clock and host rate.
3. A corresponding FM source adapter when the YM2413 V2 core is available.
4. Snapshot/restore integration for the resampler state at the audio-runtime owner.
5. Profile-specific output calibration and any board analog stage, only after measurements or schematics justify them.
6. A bounded host ring-buffer/CPAL consumer that never advances virtual hardware time.
7. End-to-end deterministic tests for source alignment, irregular chunk sizes, mute/routing invariance, and host-buffer independence.

The proposed numeric transfer table, fixed PSG channel peak, analog cutoffs, soft-clipping curve and FM gain ratio in the supplied technical proposal remain unverified hypotheses and are not adopted.
