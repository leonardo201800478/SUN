# SMS PSG / CHRONOS T-state integration 001

**Status:** IMPLEMENTED ON PR BRANCH — partial CPU/PSG runtime path; not a complete SMS runtime or gameplay acceptance.

## Scope

This increment adds an explicit machine execution path that advances the existing digital PSG state from completed Z80 T-states under CHRONOS:

- `SmsMachine::step_sms_tstate` advances the PSG by the number of Z80 clock cycles actually elapsed under CHRONOS.
- `SmsMachine::run_sms_until` applies the same rule to bounded, resumable execution, including a clock edge reached when CHRONOS withholds the CPU grant for an endpoint obligation.
- The existing `step_tstate`, `step_read_only_tstate`, and `run_cpu_until` remain CPU-only diagnostic paths and do not advance the PSG.
- The PSG's initial registers, counters and divider phase remain explicit constructor inputs. No power-on state or phase is inferred.

The increment does not add VDP clocking, Z80 production I/O, PCM generation, a mixer, frame publication, mapper behavior, interrupt delivery, machine-wide snapshots or gameplay support.

## Clock contract and evidence

**OBSERVATION:** the SMS Power clock-rate documentation describes the integrated SMS PSG input clock as sharing the system/Z80 clock domain. The existing PSG contract therefore permits the machine owner to supply one PSG input-clock cycle per completed Z80 T-state.

This is a digital clock-count relationship only. It does not select an absolute regional frequency, infer an initial divider phase, establish a physical edge, or claim a board-specific phase/reset relationship. The complete PSG snapshot supplies the initial divider phase.

**UNKNOWN:** physical alignment of the PSG divider/counters to Z80 reset, board-specific clock phase, exact physical write-capture edge, Tone-2-derived noise phase and analog output remain unresolved as recorded in [PSG_SMS1_001.md](PSG_SMS1_001.md).

## Advancement and failure semantics

1. The machine prepares the next PSG state by copying the current device state and advancing that candidate by exactly one input clock.
2. If the PSG reports unresolved Tone-2-derived noise (`Tone2NoiseClockBlocked` or `Tone2PeriodTooSmall`), the machine returns `BlockUnresolved(PsgClockUnresolved)` before requesting a CHRONOS grant. CPU state, PSG state and virtual time remain unchanged.
3. If CHRONOS stops before the next Z80 clock edge (for example, at a safe horizon), the candidate PSG state is discarded and no PSG clock is consumed.
4. If CHRONOS reaches the next Z80 clock edge but withholds the CPU grant because an endpoint obligation remains, the PSG consumes that elapsed shared clock while the CPU continuation remains pending.
5. After a successful grant and CPU T-state completion, the candidate PSG state becomes current.
6. A production I/O action still returns its existing `BlockUnresolved` result before a grant. Therefore the blocked T-state does not clock the PSG; earlier completed T-states remain committed.
7. The existing `cfg(test)` PSG I/O fixture is also blocked by the integrated driver with `BlockUnresolved(PsgWriteOrderingUnresolved)` because the write-versus-PSG-clock ordering is UNKNOWN. The legacy CPU-only test path remains available for the bounded N02 fixture.
8. WAIT-extended T-states clock the PSG only when those T-states actually complete. Missing or invalid WAIT observations continue to block before a grant.

The implementation uses the existing `SmsPsg::advance_input_clocks(1)` contract. It does not duplicate the /16 divider, use host time/sample rate, or introduce another clock domain.

## Validation added

- One completed Z80 T-state contributes one PSG input clock.
- Whole and partitioned CHRONOS execution produce identical CPU, adapter, PSG and virtual-time state.
- An unresolved Tone-2 noise mode blocks before the first CHRONOS grant and leaves CPU/PSG/time unchanged.
- A CHRONOS horizon that withholds a grant does not advance the PSG.
- Existing CPU-only diagnostic drivers retain their previous behavior.
- Existing production I/O remains fail-closed.

## Explicit limitations

- VDP remains device-local and does not advance under CHRONOS.
- No production PSG I/O decoder or write authorization is added; BUS-A07 registries and production `IoRead`/`IoWrite` remain blocked.
- The PSG core still exposes digital logic/attenuation state only; no samples, PCM, resampling, mixing or analog response are produced.
- Tone-2-derived noise remains blocked by the default policy.
- This is a partial CPU/PSG temporal integration slice. It does not close G3, G1 or any later gate, and does not demonstrate compatibility with Kenseiden or other commercial software.

## References

- [PSG_SMS1_001.md](PSG_SMS1_001.md) — evidence ledger and regional clock distinctions.
- [PSG_SMS1_CORE_001.md](PSG_SMS1_CORE_001.md) — caller-owned input clock, /16 divider and unresolved noise policy.
- [SMS Power — Clock Rate](https://www.smspower.org/Development/ClockRate).
- [SMS Power — SN76489](https://www.smspower.org/Development/SN76489).
