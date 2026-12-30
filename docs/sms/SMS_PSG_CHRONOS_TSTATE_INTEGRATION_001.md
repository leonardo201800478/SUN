# SMS PSG / CHRONOS T-state integration 001

**Status:** IMPLEMENTED / MERGED — CHRONOS-owned PSG clock advancement and bounded timestamped capture; profile-specific PSG writes are admitted under `SMS1_NTSC_JAPAN` by the separate software-compatibility registry. Not complete hardware fidelity or universal gameplay acceptance.

## Scope

This increment adds an explicit machine execution path that advances the existing digital PSG state from completed Z80 T-states under CHRONOS:

- `SmsMachine::step_sms_tstate` advances the PSG by the number of Z80 clock cycles actually elapsed under CHRONOS.
- `SmsMachine::run_sms_until` applies the same rule to bounded, resumable execution, including a clock edge reached when CHRONOS withholds the CPU grant for an endpoint obligation.
- The existing `step_tstate`, `step_read_only_tstate`, and `run_cpu_until` remain CPU-only diagnostic paths and do not advance the PSG.
- The PSG's initial registers, counters and divider phase remain explicit constructor inputs. No power-on state or phase is inferred.

At the original increment baseline, this path did not add VDP clocking, production I/O, PCM generation, a mixer, frame publication, mapper behavior, interrupt delivery, machine-wide snapshots or gameplay support. Subsequent PRs integrated bounded software-profile I/O, memory/mapper paths, audio session/DSP/WASAPI and composite snapshots; these later capabilities are not implied by the original scope statement.

## Clock contract and evidence

**OBSERVATION:** the SMS Power clock-rate documentation describes the integrated SMS PSG input clock as sharing the system/Z80 clock domain. The existing PSG contract therefore permits the machine owner to supply one PSG input-clock cycle per completed Z80 T-state.

This is a digital clock-count relationship only. It does not select an absolute regional frequency, infer an initial divider phase, establish a physical edge, or claim a board-specific phase/reset relationship. The complete PSG snapshot supplies the initial divider phase.

**UNKNOWN:** physical alignment of the PSG divider/counters to Z80 reset, board-specific clock phase, exact physical write-capture edge, Tone-2-derived noise phase and analog output remain unresolved as recorded in [PSG_SMS1_001.md](PSG_SMS1_001.md).

## Advancement and failure semantics

1. The bridge first previews, without mutation, whether the next constrained CHRONOS grant will consume a local Z80 clock edge. The preview uses the same exact clock-edge and `AdvanceConstraints` planning rules as the subsequent grant.
2. If the preview reports zero elapsed local cycles (for example, the safe horizon or another boundary is before the next edge), the machine does not preflight or advance the PSG. A pending endpoint that already consumed its edge also reports zero additional cycles.
3. Only when the preview reports one elapsed local cycle does the machine prepare a candidate PSG state by copying the current device and advancing it by exactly one input clock.
4. If that required PSG advance reports unresolved Tone-2-derived noise (`Tone2NoiseClockBlocked` or `Tone2PeriodTooSmall`), the machine returns `BlockUnresolved(PsgClockUnresolved)` before the CHRONOS grant commits time. CPU state, PSG state and virtual time remain unchanged.
5. If CHRONOS reaches the next Z80 clock edge but withholds the CPU grant because an endpoint obligation remains, the PSG consumes that elapsed shared clock while the CPU continuation remains pending.
6. On the integrated SMS path, once CHRONOS commits the local edge, the candidate PSG digital state is committed against that elapsed cycle before later bus/CPU continuation processing. CPU-only diagnostic paths deliberately do not advance the PSG. This is a software state-accounting boundary only; it does not define physical sub-T-state ordering between the PSG and bus effects. If a terminal bridge error occurs after the edge was committed, the integrated path still keeps the PSG aligned before propagating the error.
7. The machine checks that the actual clock-domain cycle delta exactly matches the read-only preview; a mismatch is terminal and cannot silently drop or duplicate a PSG clock.
8. This statement describes the earlier N02-only integration baseline and is superseded for the admitted `SMS1_NTSC_JAPAN` software-compatibility path: PSG writes on low-byte `$40-$7F` now have a separate registry-backed authorization and complete through the operation-local CHRONOS/bridge boundary. Unadmitted I/O remains `BlockUnresolved`; physical edge timing is still UNKNOWN.
9. At this increment's historical baseline, the existing `cfg(test)` PSG I/O fixture was blocked by the integrated driver with `BlockUnresolved(PsgWriteOrderingUnresolved)` because write-versus-PSG-clock ordering had not been admitted. The later `SMS1_NTSC_JAPAN` software-compatibility registry admits the bounded `$40-$7F` write window at the completed-I/O-operation boundary; physical PSG latch/clock edge remains UNKNOWN.
10. WAIT-extended T-states clock the PSG only when those T-states actually complete. Missing or invalid WAIT observations continue to block before a grant.

The implementation uses the existing `SmsPsg::advance_input_clocks(1)` contract. It does not duplicate the /16 divider, use host time/sample rate, or introduce another clock domain.

## Validation added

- One completed Z80 T-state contributes one PSG input clock.
- Whole and partitioned CHRONOS execution produce identical CPU, adapter, PSG and virtual-time state.
- An unresolved Tone-2 noise mode blocks before a required CHRONOS edge and leaves CPU/PSG/time unchanged.
- An unresolved Tone-2 mode does not block when the active CHRONOS horizon ends before the next edge; no PSG clock is consumed.
- A WAIT-extended system-RAM write advances PSG exactly once per local clock edge, including the WAIT T-state, while the bus transaction commits once.
- A CHRONOS horizon that withholds a grant does not advance the PSG.
- Releasing an already-reached endpoint completes its pending CPU T-state without consuming a second PSG clock at the same timestamp.
- Existing CPU-only diagnostic drivers retain their previous behavior.
- At this increment's historical baseline, production I/O remained fail-closed; later software-profile-specific PSG/VDP I/O admissions are documented separately.

## Explicit limitations

- VDP remains device-local and does not advance under CHRONOS.
- This increment did not add the later SMS1 software-compatibility PSG write registry; at this increment's baseline, general production I/O remained blocked. The current software-profile admission is documented in `PSG_SMS1_WRITE_ACCEPTANCE_001.md` and `SMS_IO_DECODE_EVIDENCE.md`. The physical-hardware registry remains empty.
- The PSG core still exposes digital logic/attenuation state only; no samples, PCM, resampling, mixing or analog response are produced.
- Tone-2-derived noise remains blocked by the default policy.
- This is a partial CPU/PSG temporal integration slice. It does not close G3, G1 or any later gate, and does not demonstrate compatibility with Kenseiden or other commercial software.

## References

- [PSG_SMS1_001.md](PSG_SMS1_001.md) — evidence ledger and regional clock distinctions.
- [PSG_SMS1_CORE_001.md](PSG_SMS1_CORE_001.md) — caller-owned input clock, /16 divider and unresolved noise policy.
- [SMS Power — Clock Rate](https://www.smspower.org/Development/ClockRate).
- [SMS Power — SN76489](https://www.smspower.org/Development/SN76489).
