# SMS1 PSG core — adversarial API review 001

**Aviso de supersessão governamental — 14/12/2026:** R5 está IN PROGRESS — NOT APPROVED. As referências abaixo a R5 aprovado e à autorização da primeira fatia integrada são registros históricos, não aprovação nem autorização vigentes. O resultado deste review continua limitado à API/estado digital device-local; o crate existente permanece congelado/isolado, sem integração à máquina SMS, CHRONOS ou I/O. As limitações e UNKNOWNs registrados abaixo permanecem válidos.

**Date:** 2026-12-03
**Target:** `sun-sms-psg` / `SmsPsgSnapshotV1` / `SmsPsg::advance_input_clocks`
**Review result:** **PASS WITH LIMITATIONS — device-local digital-state core only**
**Related:** [R1 v0.3.18](../temporal-core/R1_TEMPORAL_CONTRACTS.md), [R5 architecture dossier](../temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md), [PSG_SMS1_CORE_001.md](PSG_SMS1_CORE_001.md), issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509)

## 1. Decision boundary

**Registro histórico (estado reportado em 2026-12-03):** R1 v0.3.18 was approved and defined the temporal obligations; R5 was then recorded as closed, APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS, on 2026-11-30, with authorization for the first integrated SMS vertical slice. This historical statement does not describe current governance or authorize integration; see the supersession notice above.

This review accepts the current PSG crate only as a device-local digital state machine. It does **not** approve its integration as a CHRONOS participant, connection to Z80 I/O, a whole-machine snapshot, analog audio output or gameplay compatibility.

## 2. R1 contract review

| Contract concern | Result | Evidence in current API |
|---|---|---|
| One time authority | PASS at device boundary | PSG creates no clock; caller supplies input-clock cycles |
| Exact integer phase | PASS | /16 divider remainder is retained in `input_divider_phase`; no floating point |
| PSG/Z80 clock-domain relation | OBSERVATION ACCEPTED | SMS Power Clock Rate page states the system clock drives CPU and PSG; region frequency/phase still belongs to the machine profile |
| Bounded advancement | PASS WITH CALLER OBLIGATION | Work is linear in internal ticks; caller must only pass elapsed cycles admitted by the R1 safe horizon |
| No host-time influence | PASS | No host clock, callback, CPAL, PCM queue or OS interaction |
| Device owns its internal state | PASS | Registers, counters, LFSR and output phases are private to the device instance and exposed through a complete snapshot |
| Atomic error behavior | PASS | Tone-2 blocked/unsupported advancement and arithmetic overflow return before state mutation |
| Snapshot/restore of device state | PASS | Snapshot includes divider remainder, counters, LFSR, latch and model policies; restore validates before mutation |
| Whole-machine snapshot | NOT IN SCOPE | CPU, bus transactions, CHRONOS deadlines and peripheral composition are not represented here |
| Physical silicon latch edge | UNKNOWN | Not required as a physical fact for compatibility integration; the caller must supply a bounded, evidence-backed compatibility commit event |

The crate does not schedule events, resolve simultaneous hardware events, or select the regional system-clock frequency/phase. SMS Power describes CPU and PSG as sharing the system clock domain, so no separate Z80-to-PSG ratio is required; the machine/CHRONOS owner still supplies elapsed cycles from that shared domain.

## 3. State and API findings

### 3.1 Positive findings

- `SmsPsgSnapshotV1` has fixed-size state and no heap-backed members.
- There is no implicit `Default`; initial register values, counter values, divider phase and output flip-flops are caller-supplied.
- The latch remains explicit and data bytes continue to target the selected register.
- The /16 remainder is part of the snapshot, so chunked advancement can be deterministic.
- `write_data` and `restore` operate on a candidate copy and commit only after validation.
- `advance_input_clocks` preflights unsupported noise modes and arithmetic before advancing.
- The default Tone-2 noise policy is `BlockUnresolved`; the independent-counter model is an opt-in comparison path and makes no phase-lock claim.
- No V1 path dependency or copied V1 implementation is present.

### 3.2 Explicit model choices — not hardware facts

The following policies are exposed in the snapshot because the evidence does not select one universal behavior:

1. `ToneCounterWritePolicy`: preserve the active countdown or reload it after each tone-period byte.
2. `NoiseDividerWritePolicy`: preserve divider/output phase or reload/clear it on a noise-control write.
3. `Tone2NoiseClockPolicy`: block rate 3 or opt into an independent-counter observation model.
4. `NoiseClockModel`: the current fixed-rate implementation uses the SMS Power counter model. The Mark III manual's Clock/2,/4,/8 naming remains unreconciled.

The SMS Power observation that periods 0/1 produce logic-high is implemented. While in this mode, the core holds the stored tone counter and forces the logical output high. The transition phase when software changes from period 0/1 back to a normal period is not claimed as a hardware fact.

These choices must be explicitly selected by any future machine profile. The crate does not provide a universal SMS1 power-on/reset state.

## 4. Added adversarial regression coverage

The follow-up tests add:

- Snapshot round-trip followed by identical future advancement.
- Atomic failure when input-clock accumulation overflows `u128`.
- Atomic rejection of Tone-2 noise when the selected independent-counter model receives Tone-2 period 0/1.

Together with the original tests and the new preserved-countdown test, the crate now has 19 unit tests. They validate the software model and API invariants, not physical silicon behavior.

## 5. Required before machine integration

1. Select `PreserveCurrentCounter` as the best-supported SMS1 tone-write model (Maxim's 2011 reply is explicitly “from memory”); retain the alternative only for differential testing unless new evidence contradicts it.
2. Decide and record noise-divider phase behavior on noise-control writes, or keep the profile blocked.
3. Keep Tone-2 noise blocked until its phase/write relationship is sufficiently characterized; do not enable the independent-counter observation as a silent default.
4. Use the shared Z80/PSG system-clock domain directly for input cycles; select the regional clock frequency and preserve its rational phase in the machine/CHRONOS snapshot. The PSG's /16 remainder remains in its device snapshot.
5. Define a bounded PSG I/O compatibility commit event for port $7F from pinned independent emulator source/traces and observable differential results before calling `write_data`. The exact physical silicon latch edge may remain UNKNOWN and is not a measurement prerequisite.
6. Compose PSG state into the SMS machine snapshot only after CPU, bus, CHRONOS and other peripheral pending state have a coherent snapshot contract.
7. Add deterministic trace tests across machine chunk boundaries and compare the integrated state against the independent reference model.

## 6. References

- SMS Power, [Clock Rate](https://www.smspower.org/Development/ClockRate): system clock shared by CPU and PSG.
- SMS Power, [SN76489 timing discussion](https://www.smspower.org/forums/13337-SN76489Timing): tone-counter reload explanation qualified by the author as “from memory”.

## 7. Explicit non-claims

- No physical SMS1 board measurement or analog capture.
- No independent hardware golden LFSR trace.
- No resolution of the Mark III noise-clock label discrepancy.
- No proven Tone-2 noise phase relation.
- No universal reset/power-on phase.
- No Z80 I/O decoder or selected compatibility commit event; the Bus Signals equation conflicts with the software-visible port/mirror descriptions. The exact physical silicon latch edge may remain UNKNOWN and is not a project gate.
- No CHRONOS integration, whole-machine snapshot, PCM, DSP, CPAL, frame pacing or gameplay validation.

**Final review status:** the device-local digital core is acceptable as an isolated first implementation slice under R5. Machine integration remains blocked on the listed profile/clock, unresolved noise policies and a bounded observable I/O compatibility commit event. It is not blocked on a new physical capture or proof of the internal silicon latch edge. Issue #1509 remains OPEN.
