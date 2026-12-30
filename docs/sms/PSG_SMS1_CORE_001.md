> **Nota de escopo — 30/12/2026:** a autorização de write PSG é definida para SMS1_NTSC_JAPAN, mas o contexto runtime atualmente hardcodeia identidade SMS1 para todos os perfis. Portanto, não há evidência de isolamento contra sessões SMS2/Export/Brazil/PAL até correção do contexto. A admissão de software não é prova de identidade física. Ver [auditoria de identidade/clock](../architecture/SMS_SOFTWARE_PROFILE_CONTEXT_AND_CLOCK_AUDIT_20261230.md).

---

> **Atualização de estado — 30/12/2026 (PR #2244):** a sessão de áudio desktop, DSP/resampling e worker WASAPI estão conectados para o caminho de captura PSG já disponível. O perfil de software `SMS1_NTSC_JAPAN` admite writes PSG na janela low-byte `$40-$7F` por registry separado de software-compatibility. Essa autorização não é admissão de hardware físico nem prova de compatibilidade de todo o catálogo. Use [SMS_RUNTIME_AUDIO_SESSION_COMPOSITION_001.md](SMS_RUNTIME_AUDIO_SESSION_COMPOSITION_001.md) para o pipeline host e [PSG_SMS1_001.md](PSG_SMS1_001.md) para os limites de write admission.

---

# SMS1 PSG — digital state core 001

**Status:** deterministic device-local digital core; CHRONOS T-state advancement and bounded timestamped capture are integrated; SMS1 software-compatibility PSG writes on low-byte `$40-$7F` are admitted through the separate software registry; PSG-only DSP/session/WASAPI desktop path is integrated. This is not physical I/O admission or proof of universal gameplay compatibility.
**Profile:** SMS1 integrated PSG in Sega 315-5124 VDP
**Crate:** `sun-sms-psg`
**Related evidence:** [PSG_SMS1_001.md](../../docs/sms/PSG_SMS1_001.md), [PSG_SMS1_REFERENCE_VECTORS.md](../../docs/sms/PSG_SMS1_REFERENCE_VECTORS.md), issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Scope of this increment

Implemented:

- Eight-register latch/data protocol.
- Three 10-bit tone-period registers and four 4-bit attenuation registers.
- Immediate per-byte register visibility.
- Explicit /16 input-clock divider with integer remainder.
- Three tone counters and output flip-flops.
- SMS1 fixed-rate noise counter model (reloads 0x10/0x20/0x40).
- 16-bit LFSR with SMS white-noise taps 0x0009 and periodic feedback from bit 0.
- Explicit caller-supplied initial state and complete copyable snapshot.
- Explicit policies for ambiguous tone-counter writes, noise-divider phase on noise-register writes, and Tone-2-derived noise.
- Logical channel bits and attenuation values only.

Not implemented:

- Z80 I/O decoder or port $7F commit timing.
- CHRONOS participant/dispatcher integration.
- Mixer, amplitude table, PCM generation, resampler, filters, analog board response or host output **inside this device-local crate**; separate `sun-sms-audio-dsp` and `sun-sms-audio-host` crates now provide caller-configured PCM conversion and a standalone WASAPI adapter.
- Universal power-on/reset phase.
- Hardware-proven Tone-2/noise phase relation.

This crate does not own time. The caller supplies PSG input-clock cycles as an integer. It creates no host clock and allocates nothing in the advance/tick path.

## 2. Evidence and implementation classification

| Behavior | Evidence class | Implementation treatment |
|---|---|---|
| Latch/data byte format and eight register layout | FACT — Sega Mark III software reference and SMS software documentation | Implemented |
| Register latch remains selected after data bytes | OBSERVATION — SMS Power reverse-engineering documentation | Implemented |
| Tone period updates immediately per byte | OBSERVATION — SMS Power page and its 2002 history note | Implemented |
| PSG input clock shares the system/Z80 clock domain | OBSERVATION — SMS Power Clock Rate page | Caller may supply Z80 T-state clock cycles as PSG input cycles; region rate/phase remains profile-owned |
| Input divider /16 | OBSERVATION — SMS Power integrated PSG model | Implemented as explicit SMS1 model |
| Tone period 0/1 constant logic-high | OBSERVATION — SMS Power; V1 comparator agrees | Implemented |
| Fixed noise counter reloads 0x10/0x20/0x40 | OBSERVATION — SMS Power counter model | Implemented as `SmsPowerCounterObservation` |
| LFSR width 16, seed 0x8000, taps 0x0009, right shift, post-shift bit 0 | OBSERVATION — SMS Power; published algorithm-derived vectors | Implemented and tested against derived vectors |
| Tone counter reload behavior on period writes | OBSERVATION — Maxim's 2011 SMS Power timing reply says counters run down to zero and reload from the latest register value; author qualifies it as “from memory” | `PreserveCurrentCounter` is the best-supported SMS1 model; policy remains explicit and reload-on-write stays available for comparison |
| Noise divider phase on noise-register write | UNKNOWN | Explicit `NoiseDividerWritePolicy` required in snapshot |
| Tone-2-derived noise phase | UNKNOWN | Default policy `BlockUnresolved`; optional independent-counter observation is non-default and makes no phase-lock claim |
| Noise rate labels versus Mark III manual Clock/2,/4,/8 naming | UNKNOWN discrepancy | Crate explicitly selects the SMS Power counter model; no claim that the manual's clock node is reconciled |
| Absolute power-on/reset state | UNKNOWN | No implicit constructor defaults; caller supplies every register and phase |

The LFSR tests use the model-derived vectors in `PSG_SMS1_REFERENCE_VECTORS.md`. They prove implementation consistency with that published transition convention, not independent hardware equivalence.

## 3. State and construction

`SmsPsgSnapshotV1` contains:

- Tone periods, attenuation and noise-control registers.
- Latched register index.
- Input-divider remainder (0–15).
- Three tone counters and output flip-flops.
- Noise counter and its output flip-flop.
- Full 16-bit LFSR state.
- Noise clock model and all unresolved-behavior policies.

There is deliberately no `Default` implementation. The SMS integrated PSG is reported to have particular register defaults, but initial divider/counter/output phases are not fully established. A caller must supply a complete state and select the model policies explicitly.

`SmsPsg::new(snapshot)` validates every field before constructing the device. `snapshot()` returns a complete copy. `restore(snapshot)` validates before mutation, so invalid restore is atomic. This is a device-local state object, not yet a versioned whole-machine save state or persistent file format.

## 4. Register write semantics

The register index is encoded by bits 6–4 of a latch byte:

`index = (byte >> 4) & 0x07`

- Even indices 0/2/4 select Tone 0/1/2.
- Odd indices 1/3/5/7 select Volume 0/1/2/3.
- Index 6 selects Noise.

A latch byte immediately writes the low four bits of the selected register. For tone registers, a data byte writes the high six bits. For volume/noise registers, a data byte updates the low relevant bits. The selected register remains latched.

Tone-period register changes do not silently choose a counter policy. SMS Power's 2011 timing discussion has Maxim state (explicitly “from memory”) that the counter runs down to zero and then reloads from the last written value. This supports `PreserveCurrentCounter` as the best-supported SMS1 profile selection, but it is an OBSERVATION rather than a direct measurement. `ToneCounterWritePolicy` remains part of the explicit snapshot:

- `PreserveCurrentCounter`: update the period register and let the active countdown continue.
- `ReloadOnEveryTonePeriodByte`: reload the active countdown after every tone-period byte.

Likewise, `NoiseDividerWritePolicy` explicitly chooses whether a noise-control write preserves the current noise-divider counter/output phase or reloads the divider and clears its output phase. Both reset the LFSR to 0x8000, as described by the SMS Power model. Neither divider-phase policy is promoted to a universal SMS1 hardware fact.

## 5. Time advancement

`advance_input_clocks(u128)` converts input-clock cycles to internal PSG ticks using the exact /16 divider and retains the remainder in the snapshot. SMS Power's Clock Rate page says the system clock is used by both CPU and PSG; for the SMS profile, the machine may therefore pass Z80 T-state clock cycles directly as PSG input-clock cycles. The regional clock frequency and its rational phase remain owned by the machine/CHRONOS profile.

No floating point, host time, sample rate, callback, lock or heap allocation is used. The method reports input clocks consumed, internal ticks processed and the remaining divider phase.

Chunk invariance is tested: advancing the same total input-clock cycles in different chunk sizes produces identical complete snapshots.

The PSG does not schedule events or advance CHRONOS. The future SMS machine/CHRONOS owner must supply elapsed cycles from the shared system/Z80 clock domain, using the selected regional profile frequency. Do not add a second Z80-to-PSG ratio conversion; the PSG's /16 divider is internal to this device.

## 6. Noise and unresolved modes

Fixed-rate noise uses the SMS Power reverse-engineering counter model:

| Noise control low bits | Reload in internal /16 domain | Derived steady-state LFSR shift interval |
|---:|---:|---:|
| 00 | 0x10 | 512 PSG input clocks |
| 01 | 0x20 | 1024 PSG input clocks |
| 10 | 0x40 | 2048 PSG input clocks |
| 11 | Tone 2 period | unresolved phase relation |

The first shift after an explicitly low noise-counter output occurs after one counter period; subsequent shifts occur on each rising edge, so the first half-period and steady-state interval differ.

The Mark III manual labels the fixed sources Clock/2, Clock/4 and Clock/8. The named clock node is not reconciled with the counter model's derived input-clock divisors. The core therefore labels its chosen implementation model explicitly; it does not claim the manual discrepancy is resolved.

Tone-2-derived noise has two explicit policies:

- `BlockUnresolved`: default recommendation for the SMS profile; advancement returns `Tone2NoiseClockBlocked` before mutation.
- `IndependentCounterObservation`: optional comparison model using an independent noise counter reloaded from Tone 2's period. It does not claim phase lock to the Tone 2 output and is not the default SMS profile.

The second policy exists so traces can be compared and reviewed without baking the assumption into every caller. Do not select it for production SMS compatibility until the issue's phase/write evidence is accepted.

## 7. Output boundary

`channel_logic_levels()` returns four logical bits. `attenuation()` returns four 4-bit attenuation registers.

There is no analog polarity, absolute voltage, DAC transfer curve, channel summation, clipping, oversampling, PCM buffer or reconstruction filter in this crate. Those are separate future layers and must not advance virtual chip time.

## 8. Validation

Unit tests cover:

- Immediate latch/data writes and latch persistence.
- Volume/noise data-byte updates.
- Tone counter period-2 transition.
- Preserved active countdown across a tone-period write, with the new period used on reload.
- Period 0/1 constant-high observation.
- /16 divider phase and chunk invariance.
- Fixed noise-rate first and steady-state intervals.
- Periodic and white LFSR derived reference vectors.
- Atomic block of unresolved Tone-2 mode.
- Explicit independent-counter comparison mode.
- Both noise-divider write policies.
- Atomic snapshot restore validation.
- Snapshot round-trip with identical future trace and atomic arithmetic overflow.

These are software-model tests. No ROM, physical hardware, analog capture, PSG I/O timing or gameplay compatibility validation is claimed by this increment.

## 9. Adversarial review

The API review is recorded in [PSG_SMS1_CORE_REVIEW_001.md](PSG_SMS1_CORE_REVIEW_001.md). Result: PASS WITH LIMITATIONS for device-local digital state only. It does not approve CHRONOS/machine integration, Z80 I/O connection, whole-machine snapshot or gameplay validation. The review adds snapshot continuation, atomic overflow and Tone-2 period 0/1 rejection tests; the clock-domain follow-up adds a preserved-countdown tone-write test. The crate had 19 unit tests before the bulk-advance optimization; the current suite adds two fast-forward regressions and later discriminating cases (26 total as of 2026-12-24).

## 10. Integration gates and next work

1. The device-local API review against R1 v0.3.18 and R5 is recorded in `PSG_SMS1_CORE_REVIEW_001.md`; maintain its PASS WITH LIMITATIONS boundary.
2. Close or retain as explicit blockers the Tone-2 phase/write interactions and noise-divider reset semantics in issue #1509.
3. Integrate the PSG as a CHRONOS-owned participant using the shared Z80/PSG system-clock domain and selected regional clock profile; preserve the machine's rational phase and do not add an external Z80-to-PSG divider. No per-instruction host callback.
4. Connect port $7F only after the device-specific write-acceptance boundary is supported by the approved temporal contract and I/O evidence. The current discrepancy is recorded in [PSG_SMS1_WRITE_ACCEPTANCE_001.md](PSG_SMS1_WRITE_ACCEPTANCE_001.md).
5. Add the core to the integrated SMS machine and test deterministic trace/snapshot composition before claiming F2.
6. ~~Add PCM/mixer/host output~~ — the caller-configured DSP and standalone WASAPI adapter now exist in separate crates; gameplay/desktop integration remains pending and must follow accepted PSG I/O production admission.

This increment is a digital device-state core, not an integrated or gameplay-validated SMS machine. Regional clock selection/phase and the port $7F commit boundary remain required before machine integration.

## 11. Caller-owned digital output snapshots

The device-local core exposes `PsgDigitalOutput` and
`SmsPsg::advance_input_clocks_into` as a deterministic producer boundary for
future DSP work.

Each output record contains only:
- The four logical channel output bits after one completed internal /16 tick.
- The four current 4-bit attenuation register values.

The method consumes caller-supplied PSG input clocks using the existing
integer divider and writes one record for each internal tick, in chronological
order, into a caller-owned slice. It performs no allocation and does not
introduce a host clock, sample rate, PCM format, analog level, mixer, or filter.

The caller must provide capacity for all internal ticks implied by the input
clock count and the current divider remainder. If capacity is insufficient, or
the output count cannot be represented by `usize`, the method returns an
error before mutating the PSG state or the output slice. A zero-clock request
is a no-op. Any unused suffix of a sufficiently large output slice is left
untouched.

This is a digital observation stream, not an audio waveform. It does not
resolve the proposal's unverified attenuation transfer, unipolar amplitude,
DAC scale, board response, decimation rate, or final gameplay/desktop audio integration. Those remain
separate evidence and implementation gates. The default
`Tone2NoiseClockPolicy::BlockUnresolved` is unchanged.


## 12. Exact bulk advancement (device-local optimization)

`SmsPsg::advance_input_clocks` fast-forwards the three tone counters and the
noise divider arithmetically instead of visiting every internal /16 tick.
The LFSR transition is a linear 16-bit transform; large shift counts use binary
exponentiation over its basis vectors. No maximal-period assumption is used.
For horizons of eight internal ticks or fewer, the scalar transition remains
in use to avoid fixed setup cost on instruction/T-state-sized advances.

`advance_input_clocks_into` intentionally remains scalar because it must emit
one chronological `PsgDigitalOutput` after every internal tick. No output
samples are skipped or synthesized by the bulk path.

The implementation is checked against repeated calls to the existing scalar
`tick_internal` transition over 2,700 combinations spanning all three fixed
noise rates, periodic/white feedback, counter boundary values and advance
horizons. A separate `u128::MAX` horizon regression verifies bounded execution
without iterating each virtual tick. These tests establish equivalence to the
V2 scalar model, not hardware correctness.

The frozen V1 baseline (`207ccc4cebbc4f8c0aed45c68262eae963491689`) was
consulted to cross-check the conceptual separation of the /16 divider, tone
counters, noise counter/LFSR and output pipeline. No V1 implementation was
copied; V1 is not treated as an oracle for unresolved noise phase or write
semantics. The optimization is derived from the V2 transition function and
keeps every unresolved policy unchanged.


## 13. Post-core audio and host integration status — 2026-12-24

Subsequent increments added bounded CHRONOS-aligned PSG capture in
`sun-sms-machine`/`sun-sms-runtime`, caller-configured transfer and rational
FIR/analog DSP in `sun-sms-audio-dsp`, and a standalone native WASAPI adapter
in `sun-sms-audio-host`. These layers consume committed digital snapshots;
they do not move the PSG's clock or resolve its device-local UNKNOWNs.

The desktop session factory and WASAPI worker are integrated by PR #2244. The SMS1 software-compatibility profile admits PSG writes on low-byte `$40-$7F` through its separate software registry; the physical-hardware registry remains empty. Do not generalize this admission to other profiles or infer electrical write timing.

The current `sun-sms-psg` source contains 26 unit tests. Older references to
19 or 21 tests in this document are historical counts and are superseded by
this dated status. The reference-vector document remains a software-model
vector set, not a physical PCM golden capture.
