# SUN V2 — SMS device-clock and MemoryWrite audit

**Date:** 2026-12-19  
**Status:** evidence audit plus adversarial system-RAM write regression; **not** an authorization for production VDP/PSG I/O or device-clock integration.  
**Code baseline:** PR #1863 merge SHA `532e44277b66a1603d4f1b9441f942b395567c01`.  
**Documentation sync:** PR #1865 merge SHA `7479d13ffbe24f058ce26dfcde56173f76f1a777`, post-merge CI #50446102425 SUCCESS.

## 1. Decision summary

The current evidence supports a narrow software clock-domain observation for the integrated PSG and a bounded, explicit system-RAM write contract. It does **not** authorize advancing PSG/VDP from the SMS machine stepper, enabling production I/O, selecting a physical write edge, or broadening the N02 operation mask.

The SMS stepper remains CPU/CHRONOS/memory-only for execution purposes. VDP and PSG objects are composed, but their device clocks are not advanced by `SmsMachine::step_tstate`.

## 2. PSG clock-domain evidence

### OBSERVATION — shared system-clock input

The repository's SMS-PSG-005 research records that SMS Power's [Clock Rate](https://www.smspower.org/Development/ClockRate) describes the system clock as shared by the Z80, PSG and other devices. The PSG core therefore accepts integer input-clock cycles and retains its internal divide-by-16 remainder; it does not create an independent clock.

The repository research records nominal NTSC input at 3.579545 MHz and PAL/SECAM candidates around 3.546893/3.546895 MHz. The exact regional rate and initial phase belong to the machine profile. PAL-M board frequency remains unresolved; do not reuse NTSC/PAL assumptions for a Brazilian board.

### LIMITATION — device-local review only

`PSG_SMS1_CORE_REVIEW_001.md` is PASS WITH LIMITATIONS for the device-local digital state machine. It explicitly does **not** approve CHRONOS/machine participation, Z80 I/O connection, whole-machine snapshot, PCM output or gameplay compatibility. It requires the machine owner to supply elapsed cycles from the shared domain and an evidenced, bounded compatibility commit event for writes.

The shared-domain observation is not itself permission to call `advance_input_clocks` from the production stepper. That integration requires a new machine-level review, explicit profile/initial-state handling and preservation of the safe-horizon contract.

### UNKNOWN

- SMS1 initial PSG divider phase/epoch at the selected reset path.
- Tone-2 noise clock phase and its interactions with tone-period writes.
- Physical PSG latch acceptance edge, pulse width and setup/hold.
- Whether any selected board variant changes the nominal clock or reset phase.

### Supplied audio specification — OBSERVATION, not primary evidence

The user-supplied `Especificação Técnica de Áudio do Master System (PSG e DSP em Rust).md` proposes a 10.738635 MHz master clock and a 3.579545 MHz CPU/PSG input clock for NTSC (ratio 3:1). This is consistent with the shared-domain research but is not a primary hardware source and does not establish phase or a commit edge.

That document has an internal unit inconsistency: one table labels `f_clock / 16 ≈ 223.721,56` as Hz, while its later code comment labels the same quantity as kHz. Arithmetic gives approximately 223.7215625 kHz. Do not promote the inconsistent unit label or its proposed analog constants to FACT.

## 3. PSG N02 write evidence

R4/N02 accepted a bounded **software-visible operation-completion event** only for the exact Tone-0 volume-latch/DATA 12T stimulus. The pinned differential reports Gearsystem 3.9.27 12/12, Mesen2 2.1.1 12/12 and ares v148 6/12; the ares DATA-continuation discrepancy was explained by pinned source inspection.

The 12 T-states are the cadence of that specific stimulus. They are not a universal minimum interval, a PSG clock divider, a physical latch edge or permission for arbitrary register writes.

PR #1788/#1789 provide the Z80 OUT subset and a `cfg(test)` six-write N02 replay using one-use fixture tokens. The production write registry remains empty. `CpuBridgeCompletion` is an internal software rendezvous, not a silicon edge.

PR #1802's PSG operation-local matrix remains PROPOSED / NOT ACCEPTED; its effective mask is unchanged. No production PSG write is authorized by this audit.

## 4. VDP evidence and clock boundary

R4/N02 accepted five exact VDP software-visible readback fixtures, with three cold starts per reference and 30/30 expected results across the pinned Mesen2/ares differential. This is limited fixture evidence, not a general VDP read contract or proof of physical scheduling.

- VDP data reads have buffered-return/read-ahead/address side effects in the inspected emulator sources; physical internal ordering relative to CPU sample remains UNKNOWN.
- VDP status reads have destructive status/IRQ effects; the exact physical SAMPLE/clear coincidence remains UNKNOWN.
- `IoReadT3Inference` remains INFERENCE. Production IoRead registry remains empty.
- VDP writes remain BLOCKED because the 315-5124 acceptance edge is UNKNOWN; do not map it to T3 or infer a /WR edge.
- The supplied audio specification's 3:1 master/CPU ratio is not a sufficient VDP clock/phase profile. VDP variant, reset epoch and dot/CPU phase alignment remain unresolved.

The separate user-supplied VDP comparison document is OBSERVATION about those two emulator builds and that test ROM. It must not be generalized into hardware FACT or used to widen the five-fixture N02 mask.

## 5. MemoryWrite effect contract — existing supported boundary

The current `SmsMachine::step_tstate` path accepts writes only when all of these hold:

- target address is in system RAM `C000–FFFB`;
- system RAM is enabled;
- the CPU write reaches `MemoryWritePhase::T3` with `commit_boundary=true`;
- the existing software transaction-completion receipt is produced.

The adapter commits through the existing `MemoryWriteWrDeassert` software boundary. The machine derives the non-zero effect ID as `transaction_id + 1`. The ledger records `EffectReversibility::Unknown`; there is no cancel, rollback, rewind or composite snapshot path. `step_read_only_tstate` continues to block all writes. Mapper/cartridge writes, disabled RAM and device I/O remain `BlockUnresolved`.

No physical WR edge or sub-T-state commit time is inferred by this contract.

### Adversarial partial-effect case in this change

The new CALL regression starts with `SP=C001`:

1. CALL's high return byte targets `C000`, which is enabled system RAM. Its T3 write commits.
2. SP then decrements to `BFFF`; the low return-byte write targets outside the supported RAM window.
3. The next step returns `BlockUnresolved(MemoryWriteTargetUnresolved)` before granting another T-state.
4. The prior `C000` write remains committed; the machine does not invent rollback for an effect whose reversibility is UNKNOWN.

Expected trace: 14 T-states elapsed through the first stack write; PC remains at the sequential return address; SP is `BFFF`; the high byte at `C000` remains visible; adapter terminal-through is transaction 3 with effect ID 4 and `EffectReversibility::Unknown`. The blocked low write does not advance time or create a second committed effect.

This is intentional fail-closed partial progress, not an atomic two-byte stack transaction.

## 6. FACT / OBSERVATION / HYPOTHESIS / UNKNOWN register

| Class | Statement |
|---|---|
| FACT | The current machine code limits production memory writes to enabled system RAM `C000–FFFB` and commits only at the existing T3/commit-boundary receipt. |
| FACT | The ledger marks commit reversibility UNKNOWN; no rollback or whole-machine restore is implemented. |
| OBSERVATION | SMS Power Clock Rate describes CPU and PSG as sharing the system-clock input domain; PSG internal state divides by 16. |
| OBSERVATION | The pinned N02 differential accepts only the exact five VDP fixtures and PSG Tone-0 volume-latch/DATA 12T stimulus. |
| HYPOTHESIS | The supplied audio specification's NTSC 3:1 master/CPU relation may be used as a profile candidate; it is not sufficient to establish VDP phase or reset epoch. |
| UNKNOWN | Physical VDP write acceptance edge, VDP read sample/clear edge, PSG write latch edge, PSG initial phase/epoch, Tone-2 noise phase, board-specific clock deviations. |

## 7. Next permitted device increment

Before any production VDP/PSG integration:

1. Resolve BUS-A07 authorization in the active machine context; do not add entries to production registries by inference.
2. Define one operation-specific device effect and its bounded software commit event, with adversarial tests for partial effects and restore behavior.
3. Keep the operation within the exact accepted N02 fixture/mask. Any mask expansion requires explicit owner decision; PR #1802 is not accepted.
4. Re-review PSG CHRONOS participation and machine snapshot composition. The old device-local review is not an integration approval.
5. Keep VDP/PSG clock ratios, phase, epoch and physical edges UNKNOWN until supported by profile-specific evidence.

**This audit does not close G3, G1 or any R4 hardware gate.** It does not claim an executable SMS runtime, gameplay compatibility, electrical accuracy or 60 FPS performance. SG-1000 remains deferred until SMS stabilization.
