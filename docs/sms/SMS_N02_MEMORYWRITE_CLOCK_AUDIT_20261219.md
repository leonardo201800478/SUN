> **AUDITORIA HISTÓRICA — 19/12/2026.** Este documento registra uma base anterior à admissão de mapper e I/O de software por perfil. As afirmações de que mapper/cartridge/I/O writes não são autorizados e que o registry de produção não possui entradas descrevem o baseline auditado, não o contrato atual de software-compatibility. O registry físico continua vazio; os registries de software são separados e delimitados. Consulte [SMS-MEM-002](SMS_MEM_002_ADMISSION_MATRIX_20261222.md) e [SMS_IO_DECODE_EVIDENCE.md](SMS_IO_DECODE_EVIDENCE.md).

---

# SUN V2 — N02, MemoryWrite and device-clock audit

**Date:** 2026-12-19
**Baseline:** main `087cff9c6f42f9a13ce212f868407ba30cff2da1`
**Scope:** SMS1 N02 acceptance boundary, Z80 MemoryWrite effects after CALL/RET and PUSH/POP integration, and current VDP/PSG clock evidence.
**Disposition:** evidence audit plus the test-only partial-effect regression integrated by PR #1869; no runtime behavior, registry entry, clock mapping, ROM or BIOS change.
**Follow-up implementation baseline:** PR #1869 HEAD `4ad7c16931d01b627f5df4e02bee41fbcc954879`, merge SHA `3ead7195daae08c4c99923a7840a1850dafb71bd`; PR CI #50479180839 and post-merge CI #50479388438 SUCCESS.

## 1. Executive disposition

1. **N02 is accepted only as one software-visible PSG operation:** the Tone-0 volume-latch/DATA sequence and its completed-I/O-write event. It does not establish the physical 315-5124 latch edge, a Z80 T-state, a /WR edge, a PSG clock phase or a general PSG decoder.
2. **MemoryWrite is integrated only for enabled system RAM:** the software ledger commits at the existing MemoryWriteWrDeassert contract boundary. The effect is exactly-once within the ledger, but reversibility/rollback remains UNKNOWN. Mapper, cartridge and I/O writes are not authorized.
3. **VDP/PSG clocks are not advanced by the SMS machine stepper.** Available NTSC nominal rates are useful profile evidence, but they do not determine phase, epoch, reset alignment or PAL-M hardware values.
4. **BUS-A07 context authority is already decided and implemented:** ADR #1793 selected sun-device-contracts as the single I/O-contract authority and sun-sms-machine as the active-context mediator; PR #1794 binds owner and generation. The production registry is still empty.
5. **PR #1802 remains a proposal.** Its operation-local identity mask is not accepted or implemented. The resolver still requires all nine hardware-identity dimensions; production IoRead/IoWrite remain BlockUnresolved.

No conclusion in this audit promotes G2/G3, authorizes production PSG I/O, or establishes gameplay compatibility.

## 2. N02 — exact accepted behavior and boundary

### 2.1 Accepted software-visible operation

**FACT — owner disposition and project contract:** R4/N02 accepted one bounded operation for the SMS1 integrated PSG 315-5124:

- Operation: Tone-0 volume-latch followed by DATA continuation.
- Full Z80 I/O addresses exercised: 0x9F7E and 0x9F7F.
- Exact payload sequence: 9F, 00, 9F, 05, 9F, 0A.
- Stimulus cadence: 12 Z80 T-states between successive OUT starts.
- Expected Tone-0 attenuation states: 15, 0, 15, 5, 15, 10.
- Accepted compatibility event: completion of the individual software-visible I/O write operation.

The 12-T interval describes this accepted test sequence. It is not a universal minimum spacing, a PSG divider ratio, or a measured hardware acceptance delay.

### 2.2 Runtime differential is OBSERVATION, not silicon proof

Pinned reference results recorded by the project:

| Reference | Result | Classification |
|---|---:|---|
| Gearsystem 3.9.27 | 12/12 expected transitions | OBSERVATION |
| Mesen2 2.1.1 | 12/12 expected transitions | OBSERVATION |
| ares v148 | 6/12; DATA continuation after volume latch differs | OBSERVATION |

The ares result is an implementation divergence in its generic SN76489 writer. It is not evidence of a different SMS1 silicon latch edge and is not resolved by majority voting.

### 2.3 Do not conflate three different boundaries

- CompletedIoWriteOperation: compatibility event accepted for the bounded N02 operation.
- IoWriteOperationCompletion: bus-ledger boundary used by the transaction contract.
- CpuBridgeCompletion: internal CPU/bridge rendezvous that transfers the commit receipt.

The rendezvous is not a physical edge. Do not rename it T3, /WR deassertion, latch edge, VDP slot or sub-T-state timestamp.

### 2.4 Address evidence and unresolved source discrepancy

**OBSERVATION:** SMS Power software documentation describes the PSG write range as low-byte ports $40-$7F, with $7F recommended and some software using $7E. Independent A7/A6/A0 address tables corroborate the provisional class A7=0, A6=1, A0=don't-care.

**Source discrepancy retained:** the SMS Power Bus Signals equation, interpreted under its own stated active-low/logical conventions and raw Z80 address bits, selects the opposite A7/A6 class ($BE, VDP data-port class). The equation is not silently corrected or used as a production decoder. The cross-corroborated address table remains an OBSERVATION, not a Sega-published internal logic specification or a physical latch capture.

### 2.5 Production admission remains blocked

**FACT — current code state at baseline SHA:**

- ADR #1793 accepted Option C: sun-device-contracts owns I/O operation contracts/admission; CHRONOS remains temporal authority; sun-sms-machine resolves against its active context.
- PR #1794 implemented exact profile/software-model/hardware selector binding and runtime owner_id + generation identity. Owner and generation are distinct; the context is move-only and consumed by one machine instance.
- SmsMachine::resolve_io_write_authorization currently requires all nine hardware identity dimensions.
- PRODUCTION_READ_REGISTRY and PRODUCTION_REGISTRY remain empty.
- Production IoRead and IoWrite remain BlockUnresolved.

PR #1802 (HEAD 5f1c829b2131962747a57a2922856d3ce2e53141) proposes, but does not implement or accept, the operation-local mask:

`[true, true, true, true, true, true, true, false, false]`

The proposed required fields are board part, board revision, silicon revision, I/O ASIC, VDP, CPU and region/video. Clock profile and active BIOS state are proposed exclusions only for this digital N02 register-write operation. The candidate M4J inventory still has pending OBSERVATION values and silicon revision UNKNOWN; it does not satisfy the proposed mask. The code continues requiring all nine dimensions. No production entry may be created from this proposal.

## 3. MemoryWrite — current software effect path

### 3.1 Contract and effect boundary

**FACT — code contract at baseline SHA:**

- TransactionDescriptor::memory_write uses the existing MemoryWriteWrDeassert commit boundary.
- The name identifies the software transaction boundary. It does not model a physical WR pin, electrical edge, setup/hold interval or internal memory-chip acceptance point.
- The SMS machine preflights the address and system-RAM enable state before requesting a grant.
- The deterministic effect ID is derived from the active Z80 transaction ID (transaction_id + 1).
- The effect is applied at the authorized T3/commit-boundary grant; the resulting receipt is returned to the CPU continuation.
- The ledger's committed transaction/receipt path prevents an identical terminal retry from applying the same effect again.
- The descriptor keeps EffectReversibility::Unknown. There is no cancel, rewind, rollback or persistent machine snapshot API for the RAM effect.

A successful receipt establishes completion in the software ledger. It does not establish reversibility or physical edge timing.

### 3.2 Authorized memory window

The SMS memory model declares:

- System RAM begins at 0xC000.
- The mirrored RAM write window ends at 0xFFFB.
- Mapper registers begin at 0xFFFC.

The writable path is limited to enabled system RAM addresses 0xC000–0xFFFB. Mapper/cartridge writes, ROM writes, disabled RAM and out-of-window writes remain blocked before grant. The read-only stepping API blocks writes.

### 3.3 Stack-write coverage after PR #1866

PR #1863 integrated CALL nn/RET. PR #1866 then integrated PUSH/POP BC/DE/HL/AF:

- PUSH: 11 T-states (5,3,3), high byte then low byte.
- POP: 10 T-states (4,3,3), low byte then high byte.
- PUSH BC → POP DE is exercised through SMS system RAM, the bus adapter and CHRONOS; the round-trip consumes 21 CPU T-state ticks without WAIT.
- Core tests cover all eight encodings, AF byte preservation/restoration, SP wraparound, snapshots, corrupted snapshots and WAIT/resume continuations.
- The SMS integration test uses stack addresses inside the enabled system-RAM window.

This strengthens evidence for the existing RAM MemoryWrite/MemoryRead path. It does not authorize mapper/cartridge writes, VDP/PSG I/O, arbitrary memory targets or full-game execution.

### 3.4 FACT — adversarial partial-effect regression (PR #1869)

PR #1869 added `call_keeps_committed_high_stack_write_when_low_target_is_unresolved` to `sun-sms-machine`. The test starts CALL `0x1234` with `SP=C001` under the explicit synthetic 1:1 test clock:

- After 14 granted T-states, the high return byte `0x01` is committed to enabled system RAM at `C000`.
- SP is now `BFFF`; the next low-byte write targets `BFFF`, outside the supported system-RAM window.
- The next machine step returns `BlockUnresolved(MemoryWriteTargetUnresolved)` before another T-state is granted.
- The committed `C000` value, PC, SP and machine time remain unchanged after the block.
- The adapter has no pending key, terminal-through remains 3, the committed effect ID remains 4, and reversibility remains `EffectReversibility::Unknown`.

The test is test-only and changes no production semantics. It establishes the current software-visible partial-progress behavior; it does not establish a physical RAM acceptance edge, rollback semantics, a two-byte atomic stack transaction, or gameplay compatibility. PR #1869 HEAD `4ad7c16931d01b627f5df4e02bee41fbcc954879` passed SUN V2 CI #50479180839; merge SHA `3ead7195daae08c4c99923a7840a1850dafb71bd` passed post-merge CI #50479388438.

### 3.5 Remaining MemoryWrite UNKNOWNs

- Physical RAM acceptance edge and electrical WR timing are not inferred from the software boundary.
- Reversibility/rollback remains UNKNOWN.
- Mapper/cartridge write semantics and device side effects remain outside the permitted window.
- Stack tests are synthetic/integration tests, not a physical bus capture or gameplay compatibility result.

## 4. Device-clock audit

### 4.1 Current machine behavior

**FACT — current SMS machine implementation:**

- CHRONOS advances the CPU's supplied ClockDomain through explicit grants.
- The SMS machine stepper does not call VDP or PSG clock/tick advancement.
- The current synthetic test harness uses a 1:1 clock relation for T-state counting; this is not a hardware oscillator profile.
- No composed VDP/PSG clock map, phase epoch, reset phase, divider phase or cross-device scheduling contract is installed.
- A hardware profile's clock_profile identity field is not itself a clock-domain implementation.

Therefore the machine's current_time is not evidence of an absolute SMS master-oscillator phase or a synchronized VDP/PSG timebase.

### 4.2 Clock evidence matrix

| Domain/profile | Available evidence | Classification and limit |
|---|---|---|
| NTSC SMS1 VDP | Service manual: 10.738635 MHz ±100 Hz at VDP pin 30 | FACT for the cited service-manual profile/revision; do not universalize to every board |
| NTSC SMS1 Z80 | Service manual: 3.579545 MHz ±30 Hz at Z80 pin 34 | FACT for the cited profile/revision |
| NTSC PSG input | SMS Power documents nominal input equal to Z80 clock and internal divider /16 | OBSERVATION/documented model; phase/reset alignment UNKNOWN |
| PAL Z80 | 3.546893 MHz and 3.546895 MHz candidates in the research record | Source discrepancy; tolerance and board-specific selection UNKNOWN |
| PAL-M TecToy | MAME models 3.575611 MHz CPU/PSG; community oscillator markings differ | Emulator/model OBSERVATION; physical target-board clock UNKNOWN |
| YM2413 Japanese SMS | Later-profile clock documentation exists | Out of initial PSG-only slice; physical phase and analog behavior not authorized |

A nominal frequency or divider does not determine epoch, reset phase, event ordering, or sub-T-state alignment.

### 4.3 User-supplied PSG design specification

The uploaded PSG/DSP specification is a **HYPOTHESIS/design proposal**, not a primary hardware source. Its arithmetic estimate of approximately 223.72 kHz follows from 3.579545 MHz / 16; that arithmetic does not prove a physical phase or exact device clock implementation.

The same document proposes a 111.86 kHz tone for period zero and analog filters/soft clipping. These claims are not accepted as hardware facts: the repository's R0/AUDIO_CLOCK_RESEARCH disposition records the SMS Power model as constant +1 for tone period 0 or 1 and notes that the cited service manual does not establish the proposed analog filter transfer function. Do not implement the period-zero ultrasonic claim, filters or clipping as hardware behavior without a discriminating source/test.

### 4.4 VDP test comparison is not a timing oracle

The uploaded Sega Emulator vs ares VDP comparison is an **OBSERVATION/test-scenario inventory**. The R0 closeout records that it lacks the exact executable SHA, ROM SHA-256, BIOS/configuration and environment needed to attribute the results to a reproducible build. Use it to design future discriminating tests, not to assert physical VDP timing or promote a boundary.

## 5. Consolidated evidence classification

| Claim | Class | Current disposition |
|---|---|---|
| N02 exact volume-latch/DATA software event accepted | FACT (owner disposition) | Accepted only in the documented narrow scope |
| Gearsystem/Mesen2/ares outcomes | OBSERVATION | Pinned implementation behavior, not silicon proof |
| PSG write alias range $40-$7F | OBSERVATION | Provisional compatibility model; source discrepancy retained |
| Internal PSG latch edge, pulse width, setup/hold | UNKNOWN | No T-state/edge inference |
| MemoryWriteWrDeassert and receipt lifecycle | FACT of the V2 software contract | Enabled system RAM only |
| Memory-write reversibility | UNKNOWN | No rollback or rewind |
| NTSC VDP/Z80 nominal clocks in cited service manual | FACT within cited manual/profile | Profile parameter evidence, not phase |
| PSG input /16 relationship | OBSERVATION | No clock stepping/phase integration |
| PAL/PAL-M physical clock selection and tolerance | UNKNOWN / source discrepancy | No fixed profile constant |
| Uploaded PSG/DSP timing and analog claims | HYPOTHESIS unless independently sourced | Not promoted to implementation facts |
| Uploaded VDP comparison outcomes | OBSERVATION | Test design only; not timing proof |

## 6. Next gate and production decision

1. **Do not change runtime clocks** until a target board/profile is selected and the required clock frequency, tolerance, phase/epoch and reset semantics have adequate evidence. CHRONOS remains the sole temporal authority.
2. **Do not populate the production I/O registry** until PR #1802's operation-local identity matrix is explicitly accepted/rejected and every required field has accepted evidence. In particular, silicon revision is currently UNKNOWN and blocks the proposed seven-field mask.
3. If the mask is accepted, implement it in a separate reviewed code PR, preserving the all-nine fail-closed behavior until that PR is merged. Acceptance of the mask alone does not create a production authorization record.
4. Any first production PSG path must remain exactly the N02 Tone-0 volume-latch/DATA operation, with the accepted software-visible boundary and CpuBridgeCompletion rendezvous kept distinct. No other register, alias, cadence or profile is implied.
5. Select the next Z80 family only from a documented workload/contract. G1 remains deferred until an executable SMS runtime; no Kenseiden/gameplay trace is currently being claimed.

**Gate state:** G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 not closed (no executable SMS runtime with VDP/PSG clocks); G4–G7 NOT RUN. SG-1000 remains deferred until SMS is stable.

## 7. Source traceability

- docs/sms/PSG_SMS1_WRITE_ACCEPTANCE_001.md
- docs/sms/PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md
- docs/sms/PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md
- docs/sms/SMS_BUS_COMPLETION_AND_MEMORY_WRITE_AUDIT_20261216.md
- docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md
- docs/temporal-core/R4_N02_BOUNDARY_SEMANTICS_20261212.md
- docs/temporal-core/ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md
- docs/temporal-core/BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md
- docs/temporal-core/R0_CLOSEOUT.md
- docs/temporal-core/CLOCK_DOMAIN_RESEARCH.md
- docs/temporal-core/AUDIO_CLOCK_RESEARCH.md
- crates/bus-core/src/lib.rs
- crates/z80-bus-adapter/src/lib.rs
- crates/z80-chronos-bridge/src/lib.rs
- crates/z80-core/src/lib.rs
- crates/sms-memory/src/lib.rs
- crates/sms-machine/src/lib.rs

**Audit SHA:** 087cff9c6f42f9a13ce212f868407ba30cff2da1. No runtime implementation is authorized by this report.


---

## 8. Addendum — clock-ratio reconciliation and current SMS code (20/12/2026)

This addendum supersedes the current-code statements in Section 1 item 3 and Section 4.1 lines concerning PSG advancement. The original 19/12/2026 audit baseline and its conclusions remain historical.

### 8.1 Clock domains must not be conflated

| Signal/domain | Value or relationship | Classification | Limit |
|---|---|---|---|
| NTSC VDP input clock | 10.738635 MHz ±100 Hz at VDP pin 30 | FACT | Only for the cited service-manual profile/revision |
| NTSC Z80 clock | 3.579545 MHz ±30 Hz at Z80 pin 34 | FACT | Only for the cited service-manual profile/revision |
| VDP input / Z80 | Nominal 3:1 | Derived FACT within the same cited manual profile | Does not define phase, epoch, reset or event ordering |
| VDP pixel clock | Approximately half the VDP input clock | OBSERVATION | SMS Power hardware-timing discussion; not a board-specific measurement of the MK-2000 candidate |
| VDP pixels / Z80 T-state | Approximately 3:2 | Derived OBSERVATION | Do not confuse the VDP chip input ratio (3:1) with the pixel ratio (3:2) |
| NTSC line timing | 684 VDP-input/master cycles, 342 pixels and 228 Z80 T-states per line; 262 lines/frame | OBSERVATION | Community hardware measurement; useful for discriminating tests, not an accepted physical profile |
| PSG external input | Nominally equal to Z80 clock; internal divider /16 | OBSERVATION/documented SN76489 model | Does not establish board-specific divider phase or reset alignment |
| PSG internal tick rate | Arithmetic result of input /16 (approximately 223.72 kHz) | Derived from the documented model | Not an independently measured oscillator or phase |
| PAL / PAL-M | Candidate emulator/source values disagree | UNKNOWN for the target board | No fixed production profile |

The service-manual VDP input clock and Z80 clock are separate from the VDP pixel clock. MAME's SMS1 NTSC configuration corroborates the model by configuring the Z80 at XTAL/3, the 315-5124 input at XTAL, and the screen pixel clock at XTAL/2; this is emulator configuration evidence, not independent silicon proof.

The SMS Power display-timing discussion reports a measured NTSC relationship of half-rate VDP pixels, one-third-rate Z80/PSG clocks, 684 master cycles per line, 342 pixels per line, 228 Z80 T-states per line and 262 lines per frame. Treat these as OBSERVATION, not FACT for the specific MK-2000 board.

### 8.2 Current code cross-check

- `SmsMachine::run_sms_until` and `step_sms_tstate` advance the PSG by one external input clock for each Z80 clock edge granted by CHRONOS. The caller supplies the complete initial PSG state, including `input_divider_phase`.
- `SmsPsg::advance_input_clocks` preserves the /16 remainder and advances internal PSG ticks. A Tone-2 noise mode classified `BlockUnresolved` stops before mutation.
- This is the current software integration model and remains an OBSERVATION, not a physical phase/reset claim. The diagnostic `step_tstate` path remains CPU-only.
- `SmsMachine` does not advance the VDP. `SmsVdp::on_scanline_boundary` remains a caller-owned logical transition; it does not establish a physical H-counter, dot phase, line-start epoch or sub-line ordering.
- The VDP core now exposes a pure VCounter sequence mapping from an explicit region, display height and display-line index. It is not a live port read and does not establish the current line index or sampling instant.
- The machine's supplied Z80 `ClockDomain` is not, by itself, a complete multi-device SMS clock profile. No VDP clock domain or cross-device phase/order contract is installed.

### 8.3 Profile-specific UNKNOWNs retained

For the Japanese MK-2000 candidate (M4J MAIN 837-6418), the following remain UNKNOWN or not accepted:

- Internal silicon revision of the VDP and I/O ASIC.
- Board-specific oscillator value/tolerance and distribution.
- VDP-to-Z80 phase, pixel phase, first line boundary and epoch.
- Reset alignment of VDP counters, PSG /16 divider and LFSR.
- Ordering of VDP line/pixel events against CPU bus completion at equal timestamps.
- H-counter sampling phase, VCounter read sampling instant, H/V latch timing, scroll latch timing and WAIT interaction. The documented per-line VCounter sequence is mapped as OBSERVATION, but current line/phase remains UNKNOWN.
- PAL/PAL-M target-board clock profile and YM2413 phase/clock profile.
- Whether the reported board inventory and software test fixtures correspond to one physical MK-2000 unit.

### 8.4 Production decision

1. The nominal NTSC ratios are now better documented, but they do not close the target profile's phase/epoch/reset requirements.
2. Do not add VDP raster stepping, H/V counters, a production VDP clock domain or a default phase based on the 3:1 VDP-input ratio or 3:2 pixel ratio.
3. Do not reinterpret the PSG input-clock integration as proof of a physical divider phase. Preserve the explicit caller-supplied initial divider state.
4. Keep the MK-2000 candidate ineligible for production admission while silicon revision and board-specific clock profile remain UNKNOWN. The production registry remains empty; production `IoRead`/`IoWrite` and unresolved temporal operations remain `BlockUnresolved`.
5. The next clock-related increment is profile-specific phase/epoch/reset evidence and a reviewed event-order contract. Only after that may a separate CHRONOS-owned VDP clock integration be proposed.

**Current gate state:** G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. This addendum promotes no gate and authorizes no runtime clock change.

### 8.5 Additional source traceability

- SMS Power, Clock Rate: https://www.smspower.org/Development/ClockRate
- SMS Power, SN76489 clock/divider model: https://www.smspower.org/Development/SN76489
- SMS Power, VCounter per-line sequence: https://www.smspower.org/Development/ScanlineCounter
- SMS Power, SMS Display Timing hardware discussion: https://www.smspower.org/forums/8161-SMSDisplayTiming
- MAME SMS1 NTSC configuration (secondary emulator corroboration): https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp
- Current code cross-check: `SUN-V2/crates/sms-machine/src/lib.rs`, `SUN-V2/crates/sms-psg/src/lib.rs`, `SUN-V2/crates/sms-vdp/src/lib.rs`.
