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
- **Snapshot/replay:** preserve the RAM image or affected byte, pending transaction and effect ledger at one consistent cut. No full SMS machine snapshot is currently proven.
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

### 3.11 Z80 INT acknowledge — vector SAMPLE and device effec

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


## 5. R4-N02 PSG address-matrix runtime observation — 2026-12-12

**Disposition:** PASS for the bounded address-class/register-state subtest; internal PSG acceptance boundary remains UNKNOWN.

### Runtime references and provenance

- ares v148 SMS core `ms`, commit `0aafd85789215e84e1e43415c07d4c88461b7899`. Runtime workflow [#48981759690](https://github.com/leonardo201800478/SUN/actions/runs/48981759690) SUCCESS on harness commit `a99d6fee0d8f8429a4ef56b3909282726a09e21b`. Artifact `16620221631`, ZIP SHA-256 `e908609286aea07b516b2e51e63e71145edbf6e30fd7fa09cdc0331928017777`; raw PSG trace SHA-256 `09d9fe82d3f86e313cdc09d3fd1a92c98286b9710ddc36cbf8d302625f93d779`.
- Gearsystem 3.9.27, commit `7babc530c30b5bfd06f300a899e44074f8cadcbc`. Headless MCP runtime job in workflow [#48981759740](https://github.com/leonardo201800478/SUN/actions/runs/48981759740) SUCCESS on PR HEAD `a99d6fee0d8f8429a4ef56b3909282726a09e21b`. Artifact `16620275453`, ZIP SHA-256 `f960c8a187c5d43592c165fe4ff63c02369f0477b13e8574dc040ecd5dc11374`.
- Both generated ROMs have SHA-256 `f8debe4555f2dfd4f99536dd63753054d157affc738a27d40a49681ef2fb4f99`.

### Observations

- ares recorded 154 PSG-dispatched writes matching the generated manifest; 152 channel-0 volume-state assertions PASS, zero FAIL. Two initial tone-period writes were sequence-checked but not used as volume-state assertions.
- Gearsystem returned the expected state in 104/104 debugger samples: 96 positive toggles and eight negative controls.
- Independent comparison found 96/96 common positive toggle stages matching on low-byte port value, data and post-write channel-0 volume state. ares records the full 16-bit address; Gearsystem passes only BC low byte to the SMS handler, so its high-byte variants are not runtime-observed. No low-byte/state mismatch was found.
- Gearsystem runtime media info confirmed Sega Master System / Export SMS / NTSC; its version-10 portable config disabled SMS boot ROM. It does not expose a separate SMS1/SMS2 ASIC identity.
- ares used `Master System` with `Boot/Prefer=NTSC-U`, resolving through the pinned source to `Model::MasterSystemI` / `Region::NTSCU`. No external BIOS was supplied and HOME was isolated; running-core BIOS state was not independently queried.

### Evidence classification and limits

**OBSERVATION:** the two pinned software implementations agree on the post-instruction channel-0 register effect for the 96 common positive address/toggle cases; Gearsystem also preserves state for the eight negative controls.

This does not establish the physical 315-5124 latch edge, bus write-select pulse, device acceptance time, irreversibility boundary, analog/PCM equivalence or setup/hold interval. The fixture initializes tone state through canonical port `$7F` before candidate-address toggles; it does not implement the full candidate-specific setup or the protocol's separate back-to-back pass. MAME remains source-only.

**N02 disposition:** PSG software-visible address/register-state evidence is strengthened, but the PSG SAMPLE/COMMIT/internal-acceptance/irreversibility mapping remains UNKNOWN. N02 stays OPEN/HIGH; R4 stays IN PROGRESS / NOT APPROVED; R5 stays BLOCKED. No production CHRONOS/V2 or R1/R2 change is authorized.


## 10. R4-N02 — SMS1 PSG candidate-specific setup/back-to-back runtime observation — 2026-12-12

**Validated PR HEAD:** `39151544adab52e52c3fac4a78ea2c7eefd77605`; Actions merge commit `128306912ced5ed87f3a2689ec2ebcb1f35ad9fe`; base main `e5642d974e989d44ca19da3abefcb23f09d2c569`.

- Same generated ROM in both pinned runtimes: SHA-256 `387bfb57868d81d49b916e3cd5ecb74d4d2e90cb372062616576838b5997f528`.
- 24 positive candidates; complete seven-byte setup and four back-to-back volume writes per candidate; 264 writes total.
- ares v148 workflow [#49003985447](https://github.com/leonardo201800478/SUN/actions/runs/49003985447): SUCCESS; artifact #16629631971, ZIP SHA-256 `bb36ab34c666c4291b24e2fab2b9d796ca0ae6ed2db3a8df219553880f48c3b0`; 216/216 channel-0 state assertions PASS.
- Gearsystem 3.9.27 headless job in workflow [#49003985445](https://github.com/leonardo201800478/SUN/actions/runs/49003985445): SUCCESS; artifact #16629103738, ZIP SHA-256 `1ca19746157adacaa963f015c41b7fdc25bc88d5726c81f0af71470dc8b331e3`; 216/216 channel-0 state assertions PASS.
- Independent comparison: 264/264 fixture stages and low-byte/data sequence aligned; 216/216 compared post-instruction channel-0 states matched; zero state mismatches. ares records the full 16-bit address; Gearsystem discards B before SMS decode.

**Classification:** OBSERVATION — pinned emulator software behavior only. The 7-T-state spacing is a property of generated Z80 stimulus, not a physical minimum or acceptance interval. No PCM, analog output, physical bus/latch capture, or silicon SAMPLE/COMMIT boundary was measured. Gearsystem does not expose an SMS1-vs-SMS2 ASIC identity; MAME remains source-only.

**Disposition:** PSG candidate-specific software-visible response is corroborated for this bounded fixture. PSG physical acceptance/irreversibility remains UNKNOWN; N02 OPEN/HIGH; R4 IN PROGRESS / NOT APPROVED; R5 BLOCKED. No production CHRONOS/V2 or R1/R2 change is authorized.


## 11. R4-N02 — source-level PSG dispatch and timestamp crosswalk — 2026-12-12

Pinned source inspection adds a software implementation crosswalk, not physical evidence.

- **Gearsystem 3.9.27** (`7babc530c30b5bfd06f300a899e44074f8cadcbc`): `Processor::OPCodes_OUT_C` passes `BC.GetLow()` to an 8-bit `SmsIOPorts::DoOutput` API; B is discarded before SMS decode. The PSG write flows through `Audio::WriteAudioRegister(m_ElapsedCycles,...)` to `Sms_Apu::write_data`, which calls `run_until(time)` before mutating state. The ED79 handler invokes this path before `m_iTStates += 12`; the subsequent `GearsystemCore::RunCycle` calls `Audio::Tick(clock_cycles)`, which advances `m_ElapsedCycles`.
- **ares v148** (`0aafd85789215e84e1e43415c07d4c88461b7899`): `instructionOUT_ic_r` calls `out(BC,x)`; `Z80::out` advances four T-states and calls the bus. The Master System CPU `step` synchronizes its thread before `CPU::out` decodes `(address & 0xc0) == 0x40` and calls `psg.write(data)`.
- **Resulting limitation:** ares receives the full 16-bit address; Gearsystem receives only the low byte. Gearsystem's high-byte variants in the test artifact are manifest metadata, not runtime-observed address bits. The cross-emulator comparison supports low-byte/data/state agreement only.
- **Timing distinction:** the Gearsystem PSG state mutation occurs inside the ED79 opcode handler before the instruction's 12 T-states are added to elapsed audio time; ares dispatch occurs after its final four-T-state step/synchronization. These are different software scheduling points. Neither is promoted to a physical latch edge.

**Classification:** OBSERVATION of pinned source implementation. Physical PSG acceptance/irreversibility remains UNKNOWN; N02 OPEN/HIGH; R4 IN PROGRESS / NOT APPROVED; R5 BLOCKED.
