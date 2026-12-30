> **Atualização de estado — 30/12/2026:** o gate-status “R4 IN PROGRESS / R5 BLOCKED” é o estado histórico do baseline de 12/12 e foi supersedido pelo closeout R5 aprovado. A distinção de evidência física continua válida: os registries de hardware físico permanecem vazios e os edges/drive masks continuam UNKNOWN. Posteriormente, registries separados de software-compatibility passaram a admitir operações SMS1 delimitadas (VDP, PSG, memória e controladores) no perfil SMS1_NTSC_JAPAN. Não transportar “nenhum I/O de software autorizado” para o estado atual. Consulte SMS_IO_DECODE_EVIDENCE.md e OPERATIONAL_STATE_20261230.md.

---

# R4-N02 — SMS1 operation/device/profile boundary evidence matrix

**Date:** 2026-12-12
**Status:** PARTIAL INVENTORY — physical device boundaries unresolved
**Gate:** R4 IN PROGRESS / BLOCKED / NOT APPROVED; R5 BLOCKED
**Main baseline:** 4b147f429cffc8648cfb3f65f5e2bf96548f2a79
**Working branch:** docs/r4-crosswalk-after-n02
**Scope:** SMS1 only. SG-1000, SMS2, Game Gear, Mega Drive and YM2413 integration are not silently included.

> This matrix records what the available evidence supports. It does not infer silicon edges from Z80 cycle boundaries, emulator method-call order, or the N02 abstract model. No physical SMS1 bus capture or oscilloscope/logic-analyzer measurement was performed for this increment.

## 1. Purpose and interpretation

R4-N02 requires two different questions to remain separate:

1. **Global admission:** whether a cancellation/input is admissible relative to the complete causal frontier A(E).
2. **Local operation boundary:** whether a particular device operation has already applied an effect that the operation contract classifies as irreversible.

The N02 disposable model demonstrates that these rules can be represented independently and composed atomically for its abstract fixtures. This matrix addresses the still-open mapping from SMS1 operation/device/profile to SAMPLE, COMMIT and irreversibility boundaries.

A Z80 signal transition is not automatically the internal acceptance edge of the selected peripheral. Likewise, an emulator callback or scheduler slot is evidence of that implementation, not of the physical chip.

### Evidence classes

- **FACT:** directly established by a primary source, for the exact scope stated.
- **OBSERVATION:** reported reverse-engineering result, board tracing, pinned emulator source, or repeatable software behavior; not standalone physical proof.
- **HYPOTHESIS/INFERENCE:** bounded interpretation derived from stated evidence; not promoted to FACT.
- **UNKNOWN:** evidence does not establish the required behavior or boundary.

A FACT about the Z80 bus does not automatically become a FACT about the receiving SMS device.

## 2. Profile identity inventory

“SMS1” and region alone are insufficient profile keys. The profile record must include, where known: region/video standard, motherboard/PCB number and revision, I/O/gate-array part, VDP part, CPU part, clock source/configuration, BIOS state and relevant cartridge/peripheral.

| Profile candidate | Board and devices | Classification | Limitation |
|---|---|---|---|
| Export PAL VA1 | Board 171-5534; Z80A; IC4 315-5216 (315-5204 is listed as an alternative in the parts inventory); IC5 VDP 315-5124 | **FACT** for the specific Sega service-manual schematic | The manual is for PAL VA1. It does not define the internal acceptance edge of IC4 or IC5. Do not generalize to every PAL SMS1. |
| Export PAL initial revision | Board 171-5385; reported 315-5216 and 315-5124 | **OBSERVATION** from SMS Power board inventory | Not a Sega manufacturer revision matrix; exact population and timing differences remain unverified. |
| Export PAL VA3 | Board 171-5535-10; reported 315-5237 and 315-5246 | **OBSERVATION** from SMS Power board inventory | Later PAL SMS1; do not merge its I/O/VDP behavior into PAL VA1. |
| Japanese SMS1 | Board 171-5541; reported 315-5297, 315-5124 and YM2413 | **OBSERVATION** from SMS Power board inventory | Separate I/O ASIC and FM-equipped profile. YM2413 remains outside the current baseline. |
| Export NTSC SMS1 | 315-5216/315-5124 are reported for the common export configuration | **OBSERVATION / PARTIAL** | The sources inspected here do not establish one exact PCB/serial-range population for all NTSC-U units. |

**Profile decision:** use Export PAL VA1 / 171-5534 / 315-5216 / 315-5124 (315-5204 is an alternative in the parts inventory; actual population unresolved) as the first board-specific documentary anchor because a Sega service schematic exists. Keep the other rows separate. This is an evidence anchor, not a decision that PAL VA1 is the only supported SMS1 profile.

## 3. Operation × device × profile matrix

### 3.1 Z80 M1 opcode fetch — ROM/BIOS

- **Device/profile:** Z80 plus selected ROM/BIOS mapping; board/profile identity must be recorded.
- **Operation:** opcode fetch (M1).
- **SAMPLE:** rising clock edge at T3 of the M1 fetch — **FACT**, Zilog UM008011-0816, printed p. 9.
- **COMMIT:** none identified for an ordinary ROM read.
- **Cancellation / irreversibility:** no device-side irreversible effect is established for an ordinary ROM fetch. Sampling the opcode records a result; it does not by itself prove a local irreversibility boundary.
- **Effects already applied:** opcode value has been sampled into the CPU/bus transaction. Mapper-specific read side effects, if any, require a separate operation contract.
- **Snapshot/replay:** preserve the sampled opcode, CPU microsequence, request identity and next boundary. Do not re-read on restore/retry. This is not evidence of a composite machine snapshot implementation.
- **Evidence:** Zilog UM008011-0816; Sega PAL VA1 schematic for the named board's external Z80/ROM connections.
- **Limit:** Zilog establishes CPU sampling, not ROM output-enable timing for every cartridge/BIOS or an SMS mapper's behavior.

### 3.2 Standard non-M1 memory read — RAM/ROM

- **Device/profile:** onboard RAM/ROM or cartridge memory; exact destination and board/mapper revision required.
- **Operation:** ordinary memory read, excluding special mapped registers and side-effectful device reads.
- **SAMPLE:** T3 is a bounded **HYPOTHESIS/INFERENCE** from Zilog Figure 6 and its statement that MREQ/RD operate as in the fetch cycle. WAITs, if present, precede the sample.
- **COMMIT:** none for a side-effect-free read.
- **Cancellation / irreversibility:** no universal destructive-read boundary is established. A mapped status/data register is not covered by this generic row.
- **Effects already applied:** returned byte captured; any destination-specific state change remains unclassified.
- **Snapshot/replay:** preserve the returned byte and destination identity. A device read that changes state must couple the read result and device state at the same composite cut.
- **Evidence:** Zilog UM008011-0816, Figure 6; destination-specific documentation required.
- **Limit:** do not generalize T3 to special memory cycles or side-effectful mapped devices.

### 3.3 Memory write — onboard RAM

- **Device/profile:** PAL VA1 schematic identifies RAM IC3 and VDP-side RAM IC6/IC7 with control connections; exact RAM part and board revision must be retained.
- **Operation:** Z80 memory write to onboard RAM.
- **SAMPLE:** no read sample marker.
- **COMMIT envelope:** Zilog documents WR active while data is stable and inactive one-half T-state before address/data change — **FACT** for the CPU bus waveform, printed p. 9. R1 names WR deactivation as the bus commit boundary.
- **Device acceptance / irreversibility:** **UNKNOWN** at the RAM-chip latch boundary in the evidence set inspected. The Sega schematic shows WE/CE/control connectivity but not the RAM's internal acceptance timing. Do not equate the external WR envelope with a proven irreversible RAM edge.
- **Cancellation:** before the first supported destination effect, subject to A(E). After the destination effect may have occurred but its edge is unresolved, do not speculate that cancellation is safe.
- **Effects already applied:** RAM byte may have changed; old/new value and exact destination must be represented if a supported transaction is resumed.
- **Snapshot/replay:** preserve the RAM image or affected byte, pending transaction and effect ledger at one consistent cut. At this 12/12 baseline no full SMS machine snapshot was proven. PR #2152 later integrated a process-local SmsMachineSnapshotV1; a global CHRONOS coordinator/event-source snapshot remains outside that contract.
- **Evidence:** Zilog UM008011-0816; Sega PAL VA1 schematic sheet 13.
- **Limit:** no RAM datasheet/timing trace tied to every supported SMS1 board was established here.

### 3.4 Memory write — cartridge window, mapper register or cartridge SRAM

- **Device/profile:** cartridge memory and mapper; each mapper family/revision is a separate destination. Do not substitute one mapper's behavior for all cartridges.
- **Operation:** bank-register write, SRAM enable/write or other mapped cartridge write.
- **SAMPLE:** none for a write.
- **COMMIT envelope:** WR deactivation closes the Z80 memory-write pulse — **FACT** for the CPU bus.
- **Device acceptance / irreversibility:** **UNKNOWN per mapper/chip/profile** until its acceptance behavior is supported. A Mesen2 mapper callback is software evidence only.
- **Cancellation:** destination-specific. A(E) is still evaluated globally before local cancellation. No cancellation-after-effect rule can be selected from a generic mapper row.
- **Effects already applied:** bank mapping, enable bits or SRAM contents may have changed; identify each effect separately.
- **Snapshot/replay:** preserve mapper registers, SRAM contents, transaction identity/generation and exact applied/pending effects. A host battery-file flush is not the hardware write boundary.
- **Evidence:** pinned Mesen2 cartridge source is implementation observation; no universal Sega mapper timing specification was found in this audit.
- **Limit:** the supported mapper/game inventory must be enumerated before this row can be narrowed.

### 3.5 VDP status read — port $BF, VDP 315-5124

- **Device/profile:** VDP 315-5124; the PAL VA1 schematic establishes this part only for board 171-5534.
- **Operation:** status/control-port read.
- **SAMPLE:** I/O read T3 after the mandatory automatic Z80 TW is a bounded **HYPOTHESIS/INFERENCE** under R1 §7.5; it is not a proven 315-5124 internal edge.
- **COMMIT/effect:** Sega Mark III Software Reference Manual Rev. 1 documents that reading status clears the VDP interrupt request — **FACT** for the documented software-visible interface. The reverse-engineering VDP notes report clearing of frame/line and sprite status flags — **OBSERVATION**.
- **Irreversibility:** the precise point at which status is sampled and pending state is cleared is **UNKNOWN**. Do not assume the clear is physically coincident with the inferred T3 sample.
- **Cancellation:** after the status read may have cleared pending state, cancellation cannot be classified without the device boundary. Keep the operation blocked for any unsupported cancellation/snapshot cut.
- **Effects already applied:** pending VDP interrupt request is cleared; additional status-flag clearing is observation-backed and must remain separately labelled.
- **Snapshot/replay:** preserve the returned status byte and the exact pre/post pending flags. If the sample/effect cut cannot be classified, R1 requires UnsupportedSnapshot for that interval.
- **Evidence:** Sega Mark III Software Reference Manual Rev. 1, Appendix B; EmulationResources VDP notes revision 04/14, pinned repository commit b7615f379f6685788a42100d71ba9474e82f783e.
- **Limit:** no synchronized physical bus/VDP capture was inspected.

### 3.6 VDP data read — port $BE, VDP 315-5124

- **Device/profile:** VDP 315-5124; board revision must be explicit.
- **Operation:** buffered VRAM data read.
- **SAMPLE:** I/O read T3 after automatic TW is an **INFERENCE** from the Z80 I/O cycle, not a VDP-specific physical capture edge.
- **COMMIT/effect:** reverse-engineering documentation reports that the read returns the prior buffer, fetches VRAM at the current address and increments the address — **OBSERVATION**. The operation therefore changes VDP read-buffer/address state in addition to returning a byte.
- **Irreversibility:** the ordering and internal edge of buffer refill/address increment relative to CPU sampling remain **UNKNOWN**.
- **Cancellation:** cannot be declared safe after a possible prefetch/address update without a defined operation boundary.
- **Effects already applied:** returned buffer value, next buffer value and address increment must be treated as distinct observable state.
- **Snapshot/replay:** preserve both the returned value and the resulting VDP buffer/address state. No component-only snapshot may be represented as a composite SMS snapshot.
- **Evidence:** EmulationResources VDP notes revision 04/14, pinned commit above; Zilog UM008011-0816 for the CPU I/O envelope.
- **Limit:** the source is reverse-engineering documentation, not a Sega VDP datasheet or physical trace.

### 3.7 VDP data/control writes — ports $BE/$BF

- **Device/profile:** VDP 315-5124; separate rows are required for data writes and control-command bytes.
- **Operation:** VRAM/CRAM data write, two-byte command/address write or register write.
- **SAMPLE:** not applicable to the write payload.
- **COMMIT envelope:** Zilog states WR is used as the I/O-port clock — **FACT** about the Z80 interface.
- **Device acceptance / irreversibility:** exact 315-5124 write-capture edge is **UNKNOWN**. The Mark III manual's 16/29 T-state access intervals constrain access throughput, not the byte-latch edge. Mesen2's pending-write/free-slot dispatch is software **OBSERVATION**, not physical proof.
- **Cancellation:** before a device write effect, subject to A(E); after a pending/accepted write, the result depends on the unresolved VDP boundary. Do not map to T3 or generic WR deactivation.
- **Effects already applied:** control-byte toggle, address/code update, register selection, VRAM/CRAM write or queued write must be distinguished. A two-byte command cannot be treated as one undifferentiated effect.
- **Snapshot/replay:** preserve pending first control byte, command state, queued writes, accepted data and resulting VRAM/CRAM/register state. Ambiguous acceptance windows require UnsupportedSnapshot.
- **Evidence:** Sega Mark III Software Reference Manual Rev. 1 for software-visible commands/access limits; EmulationResources VDP notes; pinned Mesen2 source for implementation comparison.
- **Limit:** VDP I/O write integration remains BLOCKED until a bounded compatibility event is supported by pinned independent references. Even then, the physical silicon edge may remain UNKNOWN.

### 3.8 Integrated PSG write — SMS1 VDP 315-5124

- **Device/profile:** integrated PSG function of VDP 315-5124; do not import discrete SN76489AN timing.
- **Operation:** PSG write through canonical software-visible port $7F and reported aliases $40-$7F.
- **SAMPLE:** no CPU read sample.
- **Address selection:** Sega Mark III manual documents $7F; the wider $40-$7F class is **OBSERVATION** supported by multiple SMS Power reverse-engineering sources and pinned ares/MAME source. SMS Power Bus Signals contains an unresolved equation/address discrepancy; preserve it.
- **COMMIT / internal latch edge:** **UNKNOWN**. Neither the Z80 I/O envelope nor the emulator's call order proves the internal 315-5124 latch edge.
- **Cancellation:** must be chosen from a bounded observable compatibility event after the existing pinned differential. Do not infer T3, WR rising/falling, immediate latch or a 32-clock wait.
- **Effects already applied:** selected register, tone/attenuation/noise state and resulting PSG output may change; source implementations differ in some register behaviors.
- **Snapshot/replay:** preserve the exact PSG register/latch/divider state and whether the write effect has been applied. The physical edge remains UNKNOWN even if a compatibility event is selected.
- **Evidence:** Sega Mark III manual for $7F; SMS Power address-map observations; ares v148 commit 0aafd85789215e84e1e43415c07d4c88461b7899; MAME source commit 20d278a27f121c8ef0ca561622267775fa9cab9d; Mesen2 audit commit b9fa69ddc6d0a331fb103fdb5eef6904305703c2.
- **Limit:** the existing reference protocol has NOT RUN status for controlled runtime differential and output comparison. The TI SN76489AN's separate CE/WE/READY and ~32-clock transfer are not SMS1 evidence.

### 3.9 I/O control writes — ports $3E/$3F, gate array

- **Device/profile:** gate array 315-5216 per the PAL VA1 schematic (315-5204 is an alternative in the parts inventory; actual population unresolved); other board revisions may use 315-5237 or Japanese 315-5297.
- **Operation:** memory/I/O enable control ($3E), controller direction/strobe control ($3F).
- **SAMPLE:** no read sample for writes.
- **COMMIT envelope:** Zilog identifies WR as the I/O-port clock — **FACT** at the CPU interface.
- **Device acceptance / irreversibility:** internal gate-array acceptance edge is **UNKNOWN** per ASIC and board revision.
- **Cancellation:** cannot be classified after a possible gate-array state change until the acceptance boundary is known.
- **Effects already applied:** enable bits, controller direction, TH/TR output state and possible H-counter latch request must be separate effects; readback and regional differences are profile-specific.
- **Snapshot/replay:** preserve gate-array register state, external line levels/transitions, pending latch requests and transaction ledger. No physical line-latch timing is established here.
- **Evidence:** Sega Mark III manual for software-visible $3E/$3F behavior; Sega PAL VA1 schematic for the specific 315-5216/315-5124 board; SMS Power 315-5216 discussions as OBSERVATION.
- **Limit:** do not generalize 315-5216 timing to 315-5237 or 315-5297.

### 3.10 Controller and counter reads — $DC/$DD and $7E/$7F

- **Device/profile:** gate array plus controller/peripheral; standard pad, Sports Pad and Light Phaser are separate device profiles.
- **Operation:** controller input read or H/V counter read.
- **SAMPLE:** I/O read T3 after automatic TW is a bounded **INFERENCE** for the CPU bus, not a universal peripheral sample point.
- **COMMIT/effect:** ordinary input reads have no destructive effect established by this audit. TH/strobe/latch behavior is driven by profile-specific control signals and may have side effects; exact latch phase is **UNKNOWN**.
- **Cancellation:** side-effect-free reads may retain their sample without a local irreversible boundary; peripherals with latch/strobe effects require their own mapping.
- **Effects already applied:** sampled input value, TH/TR line state, counter latch and any peripheral-specific state must not be conflated.
- **Snapshot/replay:** preserve input sample, external line state and pending latch state; host input acquisition is not permitted to change virtual time.
- **Evidence:** Sega Mark III manual for documented port functions; SMS Power/Charles MacDonald notes for mirror and peripheral observations.
- **Limit:** no common boundary can be assigned across pad, Sports Pad and Light Phaser.

### 3.11 Z80 INT acknowledge — vector SAMPLE and device effect

- **Device/profile:** Z80 plus each device capable of observing M1+IORQ; profile/device disposition required.
- **Operation:** interrupt acknowledge.
- **SAMPLE:** Zilog documents the special M1/IORQ cycle and two automatic TWs — **FACT**. Exact vector capture edge remains **UNKNOWN** in the evidence set.
- **COMMIT:** device-side acknowledge effect must be separately declared as NONE, COMMIT with its own boundary, or UNKNOWN. Current SMS1 VDP/device evidence does not establish whether M1+IORQ consumes or alters pending device state.
- **Cancellation / irreversibility:** vector SAMPLE does not prove device COMMIT. Do not infer a device boundary from M1 start, vector capture or completion of the automatic TWs.
- **Effects already applied:** vector capture and each device-side effect have independent ledgers.
- **Snapshot/replay:** if presence or boundary of a device effect is UNKNOWN during the acknowledge window, R1 requires UnsupportedSnapshot without artifact or mutation. Never retry/suppress speculatively.
- **Evidence:** Zilog UM008011-0816 pp. 12–13; Sega service schematic shows VDP INT connectivity on the specific PAL VA1 board but does not define acknowledge-side effects.
- **Limit:** per-device/per-profile NONE requires evidence; absence of a known effect is not proof of NONE.

### 3.12 External WAIT source

- **Device/profile:** external cartridge/peripheral WAIT source, if present; source must be identified by profile.
- **Operation:** wait sampling during a suspended Z80 bus cycle.
- **SAMPLE:** Zilog documents active-low WAIT sampling at the falling edge during T2 and each subsequent TW — **FACT** for the CPU.
- **COMMIT:** none; WAIT is a control condition, not a device data commit.
- **Cancellation:** transaction cancellation remains subject to A(E) and its local effect ledger; WAIT does not itself establish irreversibility.
- **Effects already applied:** elapsed automatic/external TWs and sampled WAIT provenance must be recorded separately.
- **Snapshot/replay:** preserve WAIT source, last sample, automatic TW count, external TW count and next sampling point. UNKNOWN WAIT level/source blocks progress; it is not treated as inactive.
- **Evidence:** Zilog UM008011-0816; R1 §8 and Z80 bus adapter contract.
- **Limit:** the physical presence/source of external WAIT on supported SMS1 cartridge/peripheral combinations remains UNKNOWN. Do not insert WAIT into VDP/PSG without evidence.

## 4. Cross-check of the Mesen2 audit

The existing comparative audit pins Mesen2 at commit b9fa69ddc6d0a331fb103fdb5eef6904305703c2 and inspects CPU, memory manager, VDP, PSG, control manager, FM and cartridge sources.

Its result is a **software implementation crosswalk**:

- source inspection: PASS for the named files/functions at the pinned commit;
- Mesen2 build/runtime: NOT RUN;
- SMS ROM differential in Mesen2: NOT RUN;
- physical SMS1/315-5124/315-5216 measurement: NOT RUN;
- physical operation/device/profile irreversibility mapping: PARTIAL / UNKNOWN.

Do not promote C++ call order, Run()/ExecCycles(), free-slot dispatch, open-bus code or OPLL sample generation into a silicon boundary. Do not use Mesen2 as a sole hardware authority.

The audit's ADAPT list remains useful as a set of differential fixtures: status-read clearing, data-buffer prefetch/address increment, pending VDP write, control-byte toggle, PSG write state, mapper windows, TH-triggered H-counter latch and open-bus behavior.

## 5. Existing evidence that must not be duplicated or overclaimed

- N02 abstract A(E)/local-boundary model: 27/27 Windows and 27/27 Ubuntu; **model evidence only**.
- R4-011 and R4-012: closed with accepted limitations for disposable candidate-local TransactionBook/W09 behavior; not full SMS snapshots.
- W05/FUP-01: PARTIAL globally; direct comparisons apply only to named fixtures/operations.
- W06: UNKNOWN physical phase.
- W07: UNKNOWN/BLOCKED physical relation.
- W08/FUP-03: PARTIAL; ResourceLedger/TransactionBook recovery composition and broader integration invariants remain open.
- W09: candidate-local snapshot/replay; not full CPU/bus/device machine snapshot.
- The historical V1-vs-ares VDP test comparison is a user-provided software observation, not a physical measurement.
- No production CHRONOS/V2 code, R1 change, R2 oracle change or architecture selection is authorized by this matrix.

## 6. N02 closure blockers

N02 cannot close on the current evidence because:

1. The complete supported operation × device × profile inventory is not yet fixed, including mapper/peripheral coverage required by the target SMS1 gameplay set.
2. Device acceptance/irreversibility is UNKNOWN for VDP writes, integrated PSG writes, gate-array writes, mapper/SRAM writes, peripheral latch operations and device-side INT acknowledge.
3. For destructive reads, the observable effect is known in some cases, but the exact relationship between CPU SAMPLE and device-state mutation is not established.
4. The PAL VA1 schematic, later PAL VA3 reports and Japanese SMS1 inventory show that region-only profile keys are insufficient.
5. A(E) has been validated in the abstract model, but there is no physical SMS1 participant inventory or runtime composition with device-local boundaries.
6. The Rust ledger candidate does not yet represent profile/device-bound irreversibility independently from COMMIT and SAMPLE.
7. Full-machine snapshot/replay across CPU, bus, WAIT, IRQ/NMI, VDP, PSG, mapper and pending device effects has not been validated.

UNKNOWN may remain explicit for an unsupported profile/operation, but it cannot be silently converted into support or used to close N02 while required gameplay operations depend on it.

## 7. Smallest next increment — use the existing PSG differential protocol

Do not create another reference model. The repository already contains a discriminating protocol in:

- PSG_SMS1_WRITE_CAPTURE_PROTOCOL_001.md
- PSG_SMS1_REFERENCE_IMPLEMENTATION_AUDIT_001.md
- PSG_SMS1_WRITE_ACCEPTANCE_001.md

The smallest next experimental increment is to execute the existing controlled software differential for SMS1 NTSC-U / VDP 315-5124 using the already pinned independent implementations:

- ares v148: 0aafd85789215e84e1e43415c07d4c88461b7899;
- MAME master: 20d278a27f121c8ef0ca561622267775fa9cab9d.

Required outputs: exact ROM SHA-256, profile/BIOS/reset path, write sequence and virtual-cycle spacing, address/high-byte matrix, raw bus/I/O traces where exposed, lossless PCM, repeated-run equivalence and source commit-point comparison.

Acceptance is limited to **cross-emulator OBSERVATION** and a bounded software compatibility event. Agreement does not prove the physical 315-5124 latch edge. Disagreement leaves PSG I/O integration BLOCKED. Do not import the TI SN76489AN's discrete CE/WE/READY timing.

After this increment, apply the same evidence discipline to the VDP write path; do not infer a VDP edge from the PSG result. Physical measurement is required only if the project intends to claim a physical silicon boundary that the primary sources and discriminating references cannot establish.

## 8. Sources and exact scope

### Primary documentation

1. Zilog, *Z80 CPU User Manual*, UM008011-0816, revision 11 (2016), printed pp. 5, 8–13, Figures 5–10: https://www.zilog.com/docs/z80/um0080.pdf
2. Sega, *Software Reference Manual for the SEGA Mark III Console*, Rev. 1, printed pp. 12–14, 19, 22–25, 27–30: https://segaretro.org/images/d/d6/SoftwareReferenceManualForSegaMarkIIIEU.pdf
3. Sega, *Master System Service Manual*, IC BOARD P3 PAL VA1, drawing 171-5534, sheet 13: https://markfixesstuff.com/wp-content/uploads/2026/11/Sega-Master-System-Service-Manual.pdf
4. Texas Instruments, *SN76489AN Data Sheet*, pp. 4–5 — discrete chip only: https://map.grauw.nl/resources/sound/texas_instruments_sn76489an.pdf

### Reverse-engineering and board observations

5. Charles MacDonald, *Sega Master System VDP documentation*, revision 04/14, pinned repository commit b7615f379f6685788a42100d71ba9474e82f783e: https://github.com/franckverrot/EmulationResources/blob/b7615f379f6685788a42100d71ba9474e82f783e/consoles/sms-gg/Sega%20Master%20System%20VDP%20documentation.txt
6. SMS Power, *SMS I/O Controller Chips*: https://www.smspower.org/Development/SMSIOControllerChips
7. SMS Power, *PAL Master System: POWER BASE PAL VA3*: https://www.smspower.org/Development/PALMasterSystemPOWERBASEPALVA3
8. SMS Power, *PAL Master System: M4 POWER BASE/PAL 837-6097*: https://www.smspower.org/Development/PALMasterSystemM4POWERBASEPAL837-6097
9. SMS Power, *Japanese Master System: IC BOARD M4J MAIN 837-6418*: https://www.smspower.org/Development/JapaneseMasterSystemICBOARDM4JMAIN837-6418

### Software implementation evidence

10. Mesen2, pinned commit b9fa69ddc6d0a331fb103fdb5eef6904305703c2.
11. ares v148, pinned commit 0aafd85789215e84e1e43415c07d4c88461b7899.
12. MAME, pinned master commit 20d278a27f121c8ef0ca561622267775fa9cab9d.

## 9. Decision

**R4-N02 remains OPEN / HIGH.** This matrix improves operation/device/profile traceability and identifies which boundaries are supported by primary CPU/interface documentation versus software observation or UNKNOWN. It does not prove physical SMS1 irreversibility, does not close N02, does not promote R4 or R5 and does not authorize production CHRONOS/V2 code.

All unsupported or unresolved operation/profile boundaries remain explicit. No generic T3, WR edge, internal WAIT, phase, device precedence or silicon timing is invented.

## 3.12 VDP operation-boundary source differential — 13/12/2026

The source-level audit is recorded in [R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md](R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md), based on main baseline `d24acfd58a46ec0da2d0b437ce9660526dd29ec6`.

Pinned implementations:
- Mesen2 `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`, `Core/SMS/SmsVdp.cpp`.
- MAME `20d278a27f121c8ef0ca561622267775fa9cab9d`, `src/devices/video/315_5124.cpp`.
- ares v148 `0aafd85789215e84e1e43415c07d4c88461b7899`, `ares/ms/cpu/memory.cpp` and `ares/ms/vdp/io.cpp`.

**OBSERVATION:** all three implement the two-byte control command, buffered data read and destructive status read. Their data-write paths differ materially: Mesen2 loads the VDP buffer and queues VRAM/CRAM mutation for a modeled available slot; MAME applies VRAM/CRAM mutation synchronously in `data_write()`; ares dispatches to `VDP::data()`, which loads the buffer, immediately mutates VRAM/CRAM and increments the address. Mesen2 explicitly retains a TODO about a second write arriving while a previous write is pending.

**UNKNOWN:** none of the three implementations establishes the physical 315-5124 write-capture edge, whether the Mesen2 available-slot model corresponds to silicon acceptance, or the physical irreversibility boundary. MAME/ares source agreement on synchronous mutation is not a vote and does not disprove a physical queued or clock-qualified implementation. Source call order is not a silicon timing measurement and does not select a production COMMIT event.

Mesen2 serializes `_readPending`/`_writePending`; the inspected MAME SMS path applies writes synchronously; ares also mutates state synchronously in its VDP method. These are emulator-state representations, not proof of physical pending state.

**Next discriminants:** prioritize VDP-W03/W04/W05 (back-to-back writes; write followed by status/control/data access) because they separate queued from synchronous software models. Then run W01/W02/R01/C01/S01. Add disposable ares v148 runtime traces alongside Mesen2, pin exact profile/build/ROM SHA, and record buffer update, memory mutation, address increment and status effects separately. Active-display phase sweep requires a separate fixture only after callback traces identify useful intervals. Snapshot/restore remains unimplemented in the fixture harness. Runtime differential, ROM re-execution and hardware capture remain NOT RUN.

**Disposition:** VDP data/control write remains BLOCKED; status/data read internal ordering remains UNKNOWN; R4-N02 OPEN/HIGH; R4 NOT APPROVED; R5 BLOCKED. No production CHRONOS/V2 change or R1/R2 edit.


### VDP access-rate evidence addendum — 13/12/2026

The Sega Mark III Software Reference Manual Rev. 1 specifies host-visible VDP access intervals of 16 Z80 T-states during VBlank and 29 T-states during active video. SMS Power's 2016 discussion reports a 26T corruption threshold from a 2014 test, with incomplete board/profile provenance. Treat this as OBSERVATION, not a universal SMS1 requirement. These values constrain safe software access cadence only; they do not identify a 315-5124 internal write-capture/irreversibility edge.

The existing VDP diagnostic builder's `vram-back-to-back` fixture uses `LD BC,nn` (10T) + `LD A,n` (7T) + `OUT (C),A` (12T) per event. Adjacent OUT starts are 29T apart. The ROM does not establish a controlled display-enabled state or active-display phase, so this fixture is not a phase sweep and does not validate the 16T/29T hardware cadence. It is a repeatable 29T CPU-stimulus sequence only.

**Next fixture refinement:** retain the existing ROM unchanged; add separately labelled 16T/29T cadence variants and a below-limit stress variant only with controlled display state and phase. Report OUT start-to-start and end-to-start separately. A corruption threshold is a throughput observation, not the internal COMMIT edge.


### PSG integrated-interface distinction addendum — 14/12/2026

The TI SN76489AN discrete-chip 32-clock READY handshake is not evidence for SMS1 integrated PSG WAIT behavior. SMS Power's 2016 discussion states that discrete SN76489 busy output is wired to Z80 `/WAIT` on SC-3000/SG-1000, while Sega VDP PSG versions do not expose that busy output. A 2018 discussion records that the available SMS schematic appears to connect `/WAIT` only to the cartridge port; Charles MacDonald's explanation of a faster/asynchronous integrated interface remains HYPOTHESIS. Classify these as community OBSERVATION / HYPOTHESIS, not Sega primary specification.

**R1/R4 consequence:** do not import the discrete 32-clock READY/WAIT handshake or invent automatic TW for SMS1 PSG writes. This does not establish the internal PSG latch edge. Add a fastest-CPU stimulus with consecutive `OUT (C),r` instructions at 12T OUT-start spacing, while preserving the existing 19T fixture unchanged; compare 7E/7F and capture software state/PCM. This remains emulator OBSERVATION until hardware evidence exists.


### PSG volume DATA-byte semantics addendum — 14/12/2026

Maxim's SMS Power 2002 experimentation note reports a physical SMS test in which a bit-7-clear DATA byte updates the currently latched register regardless of type; for a 4-bit volume register, the upper two data bits are discarded and the low four bits update attenuation. This is **OBSERVATION**; board/ASIC revision is unspecified. The TI SN76489AN datasheet describes attenuator updates as a single-byte transfer, but that is the discrete-chip protocol and does not settle the Sega integrated VDP PSG behavior; keep the two device profiles separate. [Source](https://www.smspower.org/forums/1867-SN76489ExperimentationResultsDoc).

Pinned emulator sources diverge: Mesen2 `b9fa69ddc6d0a331fb103fdb5eef6904305703c2` updates volume from `value & 0x0F` for either byte form; ares v148 `0aafd85789215e84e1e43415c07d4c88461b7899` applies non-latch DATA bytes only when the latched type is not volume. Gearsystem 3.9.27 source also updates the low four bits for either byte form.

The corrected 12T burst uses distinct continuation values 0x00, 0x05 and 0x0A, with correct preloaded H/A values. Gearsystem 3.9.27 completed 12/12 state checks on ports 7E/7F, workflow #49196280138; ROM SHA-256 `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`. Root CI #49196280200 passed the static instruction-subset tests and generated the ROM outside the worktree.

ares v148 workflow #49196280195 completed the fast-burst job with **6/12 state matches**, while all 12 writes were dispatched. All six latch bytes matched; all six continuation DATA bytes left the prior volume at 15. The pinned source is `0aafd85789215e84e1e43415c07d4c88461b7899`, resolved profile `[Sega] Master System (NTSC-U)` with `Model::MasterSystemI` preference. The workflow job's FAIL is the observed implementation divergence, not a build/capture failure. Its trace is software-level and does not expose a physical latch edge.

This favors the physical SMS observation over ares's current behavior but does not prove the exact board revision. It is an emulator differential and does not establish the physical PSG latch edge or write COMMIT boundary.


## 5. Runtime differential addendum — 14/12/2026

This addendum updates the software-visible evidence inventory; it does not establish physical device acceptance edges.

### PSG volume latch/DATA continuation

- ROM SHA-256: `6c7d2c6facd0bce9c0c777caabd58857f7d3ad7f64c30ffb904131f9c7a39d66`; six consecutive `OUT (C),r` writes per `0x7E` and `0x7F`, 12 T-states between OUT starts.
- Gearsystem 3.9.27 run #49196280138: 12/12; ares v148 run #49196280195: 6/12; Mesen2 2.1.1 run #49210458053: 12/12.
- SMS Power's SN76489 development notes describe DATA-byte updates to the selected volume register while the volume latch remains selected. This is an OBSERVATION from reverse-engineering documentation, corroborated by Gearsystem/Mesen2 runtime and pinned source inspection. ares v148's generic path is an implementation divergence for this specific behavior, not a hardware verdict.
- Physical PSG latch acceptance edge remains UNKNOWN. Do not generalize to all PSG registers or address aliases.

### VDP selected read/write/control sequences

- Workflow #49217162916, exact SUN HEAD `e559ebd6256c50fac93be93773ad786cc9e717c3`, PASS for five ROMs in Mesen2 2.1.1 (`b9fa69ddc6d0a331fb103fdb5eef6904305703c2`) and ares v148 (`0aafd85789215e84e1e43415c07d4c88461b7899`), three cold starts each.
- Fixtures: `vram-back-to-back-readback`, `write-status-write-readback`, `one-byte-control-read-address`, `one-byte-control-write-address`, `write-then-read`. Exact ROM hashes and artifact digests are recorded in [R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).
- The VDP fixture writes begin 29 T-states apart; this is not an adjacent-OUT or minimum-spacing stress case. Status-read interleave does not raise active VDP flags; it does not validate destructive flag clearing. Readback is selected coverage, not exhaustive multi-byte read-ahead.
- Source scheduling differs (Mesen2 pending slot; ares synchronous handler), but the selected software-visible outputs match. Physical 315-5124 acceptance edge remains UNKNOWN.

### Operation-boundary policy

For the tested PSG/VDP operations, use a deterministic operation-local compatibility event in the R5 model, without naming a physical pin edge or inventing a sub-cycle phase. A(E) remains the separate global admission frontier. Mapper-specific writes, advanced peripherals, external WAIT and device-side INT acknowledge remain `BlockUnresolved` until a selected game/profile and discriminating evidence exist. A destructive VDP status read must remain one deterministic read operation with returned pre-clear status and documented post-read clear; the exact internal SAMPLE/clear edge remains UNKNOWN.

**Updated inventory status:** PARTIAL — selected PSG/VDP software-visible subset characterized; internal device edges and untested operation/profile combinations remain UNKNOWN. N02 candidate PASS WITH ACCEPTED LIMITATION is pending owner acceptance; R4 is not approved and R5 remains blocked.


## 6. Final portable VDP differential — 14/12/2026

The provisional runner-local VDP result #49217162916 is superseded by [run #49218763768](https://github.com/leonardo201800478/SUN/actions/runs/49218763768), exact SUN HEAD `fef5cba24c9a46bf74f112b06fde2bfaa7463931`. Five selected fixtures PASS in Mesen2 2.1.1 and ares v148, three cold starts per scenario. The ares executable is the portable x86-64-v2 build from #49218216596 (artifact #16719726694, binary SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`). Final run #492187 validated its manifest/hash, skipped compilation and migrated the cache to `cmake331-ninja113`; Mesen2 was also reused from cache.

The earlier ares `-march=native` cache is runner-specific and is not accepted for reuse. The portable run confirms the same five software-visible readback results; it still does not establish physical VDP acceptance edges or untested status/read-ahead behavior. See [R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md) for ROM hashes, artifact digests and limits.
