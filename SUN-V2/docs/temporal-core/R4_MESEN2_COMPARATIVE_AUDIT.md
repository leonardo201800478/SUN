# R4 — Mesen2 comparative audit of SMS bus and device effects

**Status:** completed static source inspection; comparative observations only.
**Gate:** R4 IN PROGRESS / BLOCKED — NOT APPROVED.
**Finding:** R4-N02 OPEN / HIGH.
**SUN base:** `bb667e3826e5874aefa320203716c067e0a8d40d`.
**Branch:** `research/r4-mesen2-sms-comparative-audit`.
**Date:** 2026-12-12.

## 1. Purpose and evidentiary boundary

This audit examines Mesen2's SMS implementation at file/function level to identify operation paths, state effects, useful differential-test targets and places where an emulator's call ordering could be mistaken for a physical bus boundary.

Mesen2 is a software implementation, not a hardware specification. Every statement about Mesen2 below is an **OBSERVATION** about source code at the pinned revision. It is not a FACT about SMS1 silicon, WR/RD edge timing, VDP/PSG acceptance timing, or INT acknowledge electrical behavior.

No Mesen2 build, ROM execution, trace capture, hardware measurement or differential runtime experiment was performed for this audit. No production code was changed.

## 2. Pinned reference and inspected source

- Repository: [SourMesen/Mesen2](https://github.com/SourMesen/Mesen2).
- Exact commit: [`b9fa69ddc6d0a331fb103fdb5eef6904305703c2`](https://github.com/SourMesen/Mesen2/commit/b9fa69ddc6d0a331fb103fdb5eef6904305703c2).
- Commit author timestamp: 2026-06-04 09:31:24 UTC.
- The pinned README identifies this repository as an archive of Mesen around v2.1.1 (mid-2025) and directs users to MesenCE for current development. The audit intentionally uses the requested Mesen2 archive, not an unpinned moving implementation.
- The commit itself changes README only; the source file blob SHAs are those present at this exact commit.

Inspected files:

- `Core/SMS/SmsCpu.cpp`
- `Core/SMS/SmsMemoryManager.cpp`, `SmsMemoryManager.h`
- `Core/SMS/SmsPsg.cpp`
- `Core/SMS/SmsVdp.cpp`
- `Core/SMS/SmsFmAudio.cpp`
- `Core/SMS/SmsTypes.h`
- `Core/SMS/SmsControlManager.cpp`
- `Core/SMS/SmsConsole.cpp`
- `Core/SMS/Carts/SmsCart.cpp`
- `Core/SMS/Carts/SmsSegaCart.h`
- `Core/SMS/Carts/SmsCodemasterCart.h`
- `Core/SMS/Carts/SmsKoreanCart.h`
- `Core/SMS/Carts/SmsMsxCart.h`
- `Core/SMS/Carts/SmsNemesisCart.h`

The line references below refer to this pinned commit, not to the current default branch if it later moves.

## 3. CPU and memory access path

### 3.1 Instruction and memory operations

**OBSERVATION — Mesen2 source:**

- `SmsCpu::ReadOpCode()` advances four CPU cycles before calling `ReadMemory<ExecOpCode>()` (SmsCpu.cpp, lines 835–842).
- `ReadCode()` advances three cycles before `ReadMemory<ExecOperand>()` (853–859).
- `Read()` advances three cycles before the memory-manager read (868–872).
- `Write()` advances three cycles before `SmsMemoryManager::Write()` (886–895).
- `ReadPort()` and `WritePort()` advance four cycles before their port operation (897–917).
- `ExecCycles()` adds to the CPU cycle count and advances the memory manager by `cycles * 3`; the memory manager advances the VDP using its master-clock target (SmsCpu.cpp 827–833; SmsMemoryManager.h 82–86).
- `SmsConsole::RunFrame()` repeatedly calls `_cpu->Exec()` until the VDP frame counter changes, then drains PSG audio (SmsConsole.cpp 155–166).

**Interpretation limit:** this is an instruction/call-oriented software execution path. It shows when Mesen2 invokes its memory/port handlers relative to its own cycle advancement. It does not expose a complete per-T-state Z80 bus-pin trace or prove the physical instant at which an SMS destination accepts a read/write. In particular, the position of a C++ call after `ExecCycles()` MUST NOT be adopted as a WR-deactivation or peripheral latch edge.

### 3.2 Memory reads, writes and open bus

- `SmsMemoryManager::Read()` resolves a mapped register, memory pointer or open-bus value; applies cheats; updates `OpenBus`; and calls `ProcessMemoryRead` (SmsMemoryManager.h 101–116).
- `SmsMemoryManager::Write()` calls `ProcessMemoryWrite`; when accepted by that hook, it invokes mapped cartridge/BIOS register handlers, writes through the mapped pointer when present, and updates `OpenBus` (SmsMemoryManager.cpp 276–291).
- `GetOpenBus()` returns the stored open-bus value for SMS1 and `0xFF` for other revisions in this implementation (SmsMemoryManager.cpp 261–264).
- Debug peek paths are separate from normal reads; `DebugReadPort()` uses the peek template path, while normal `ReadPort()` calls the non-peek path (SmsMemoryManager.cpp 303–327).

**N02 consequence:** the implementation provides useful observations about mapping, open-bus state and software-visible read/write side effects. It does not provide a destination-specific irreversibility ledger or a physical sample/commit boundary.

## 4. Mapper, RAM and cartridge-window writes

**OBSERVATION — mapped write dispatch:**

- Sega mapper registers are mapped at `$FFFC-$FFFF`; writes update RAM enable/bank state and refresh mappings (SmsSegaCart.h).
- Codemasters mapper writes are decoded across `$0000-$BFFF` by address region and refresh bank mappings (SmsCodemasterCart.h).
- The inspected Korean mapper uses `$A000`; MSX/Nemesis mapper implementations use `$0000-$0003` (their respective cart headers).
- Cartridge RAM is mapped as writable memory where enabled; normal memory writes use the same mapped write path.
- `SaveBattery()` is a separate persistence operation. The source path does not equate each emulated SRAM write with an immediate host-file write.

**Decision:** **ADAPT** these mapper families and address windows into SUN test fixtures and an explicit operation/device/profile inventory. **INSUFFICIENT EVIDENCE** for physical mapper acceptance/irreversibility edges. Do not generalize one mapper's register behavior to every cartridge or profile.

## 5. VDP ports and state effects

### 5.1 Data/control port writes

- `SmsVdp::WritePort()` distinguishes data and control ports by port bit 0 (1241–1290).
- Control writes toggle the two-byte latch. On the second byte, the implementation updates code/address; code 0 sets a pending read, and code 2 calls `WriteRegister()` immediately (1243–1260).
- Data writes reset the control-byte toggle, load the VRAM buffer and mark a pending palette or VRAM write (1261–1289).
- `SmsVdp::Exec()` processes CPU VRAM accesses only in available slots; the inspected path checks even VDP cycles and calls `ProcessVramAccess()` (167–252).
- `ProcessVramAccess()` applies a pending write or performs the pending read-buffer fill and address increment (322–345). A pending write reaches `ProcessVramWrite()`, which updates palette/VRAM state, increments the address and clears the pending marker.

**Interpretation limit:** Mesen2's pending-write/available-slot model is an implementation observation and a useful discriminator for SUN tests. It is not proof that the same software slot is the physical acceptance edge of SMS1 VRAM/CRAM.

### 5.2 Data/status reads

- Data-port read returns the prior buffer, fills the buffer from current VRAM, increments the address and resets the control-port toggle (SmsVdp.cpp 1304–1314).
- Control/status-port read composes the status value, clears VBlank/scanline IRQ pending flags, sprite overflow/collision, resets the control toggle and overflow index, then updates IRQ state (1316–1332).
- `PeekPort()` returns status/buffer values without applying those normal read side effects (1337–1354).

**N02 consequence:** the status read is a destructive state read in this implementation; the data read advances prefetch/address state. The exact hardware sample/clear or sample/prefetch edge remains **UNKNOWN** from this source inspection.

## 6. PSG, control I/O and controllers

### 6.1 PSG

`SmsPsg::Write()` first calls `Run()`, then updates the selected tone/noise register; a noise-control write also resets the LFSR (SmsPsg.cpp 125–158). `Run()` advances its internal state in 16-master-clock increments (60–107).

This establishes Mesen2's internal call ordering only. It does not establish the SN76489's external write-latch edge or a physical SMS1 bus timestamp.

### 6.2 Ports $3E/$3F

- Port $3E updates expansion/card/cartridge/WRAM/BIOS/I/O enable state and refreshes mappings (SmsMemoryManager.cpp 343–354).
- Port $3F calls `SmsControlManager::WriteControlPort()` (357–360).
- The control manager captures the prior TH levels, applies the new control value and requests a VDP horizontal-counter latch on a detected low-to-high TH transition (SmsControlManager.cpp 149–162).

This is an observable software behavior and a valuable regression target. The C++ call boundary is not proof of the physical edge at the 315-5216 or VDP.

### 6.3 Controller reads

`SmsControlManager::ReadPort()` sets the input-read flag, combines connected-device `ReadRam()` values and synthesizes TR/TH bits from control state (SmsControlManager.cpp 90–112). The inspected path does not establish a universal destructive-read boundary for every controller/peripheral. Device-specific latches, light-phaser behavior and region/model variations remain outside what this source alone proves.

## 7. IRQ, NMI and INT acknowledge

- `SmsVdp::UpdateIrqState()` asserts/clears the CPU VDP IRQ source based on pending VBlank/scanline state and enable bits (SmsVdp.cpp 102–119).
- `SmsCpu::SetNmiLevel()` latches `NmiPending` on a low-to-high NMI transition (SmsCpu.cpp 1756–1762).
- `SmsCpu::Exec()` services pending NMI after instruction execution; the IRQ path advances six cycles and then performs IM2 vector reads or an RST path. IM0 is explicitly marked not implemented (SmsCpu.cpp 33–79).
- The inspected SMS CPU/memory path does not expose a separate M1+IORQ INT-acknowledge bus transaction with per-device sample and commit markers.

**Decision:** **INSUFFICIENT EVIDENCE** for the physical acknowledge edge or any device-side acknowledge effect. Do not infer `ACK_DEVICE_COMMIT` from the Mesen2 interrupt service routine, vector read or six-cycle increment. Preserve the R1 rule separating vector sampling from device-effect commit and the R1 UnsupportedSnapshot behavior while acknowledge presence/boundary is UNKNOWN.

## 8. Optional Japanese SMS FM path

`SmsMemoryManager::WriteSmsPort()` routes the relevant `$F0/$F1/$F2` port classes to `SmsFmAudio::Write()` when FM audio is enabled (SmsMemoryManager.cpp 371–376). `SmsFmAudio::Write()` handles OPLL address/data ports and audio control; `Run()` advances OPLL samples in 72-master-clock increments (SmsFmAudio.cpp 29–70).

This is an optional software path. It does not establish the physical YM2413 latch edge, board routing or support for every SMS revision. Keep it outside the baseline operation set unless the Japanese SMS profile is explicitly enabled and independently evidenced.

## 9. Operation/device/profile crosswalk for R4-N02

| Operation | Mesen2 observation at pinned SHA | What it does **not** establish | R4-N02 disposition |
|---|---|---|---|
| M1 opcode fetch | Four CPU cycles are advanced before mapped read; operation tagged `ExecOpCode` | Z80 T3 sampling edge at the physical bus | OBSERVATION only; retain R1/Zilog boundary |
| Operand/RAM/ROM read | Three cycles before mapped read; open bus updated | Destination-specific destructive-read edge | OBSERVATION; ordinary reads have no universal irreversible boundary |
| RAM/WRAM write | Three cycles before memory-manager write; mapped memory updated in handler | Physical WR pulse/latch edge or rollback policy | UNKNOWN by destination/profile |
| Mapper register write | Mapper-specific register address dispatch and mapping refresh | ASIC-specific capture/irreversibility instant | UNKNOWN by mapper |
| SRAM/cart-RAM write | Writable cart RAM mapping uses mapped memory write path | Persistence-to-host timing or physical SRAM acceptance edge | Separate emulated write from battery-file persistence; UNKNOWN physical edge |
| VDP status read `$BF` | Returns status and clears pending flags/toggle/overflow state in `ReadPort` | Physical sample/clear coincidence or exact edge | Destructive effect OBSERVED in Mesen2; hardware boundary UNKNOWN |
| VDP data read `$BE` | Returns buffer, prefetches VRAM, increments address | Physical read sample/prefetch edge | OBSERVATION; operation-specific boundary UNKNOWN |
| VDP data write `$BE` | Sets pending write; later VDP free slot applies VRAM/CRAM effect | Silicon acceptance edge and whether commit is reversible | OBSERVATION; do not equate slot dispatch with physical irreversibility |
| VDP control write `$BF` | Two-byte latch; second byte may initiate read or register write | Peripheral capture edge relative to Z80 WR | OBSERVATION; hardware boundary UNKNOWN |
| PSG write `$40-$7F` | PSG is run to current master clock, then register/LFSR state is changed | SN76489 input-latch edge | OBSERVATION; hardware boundary UNKNOWN |
| I/O control `$3E` | Updates enable bits and refreshes mappings | 315-5216 acceptance edge | OBSERVATION; hardware boundary UNKNOWN |
| I/O control `$3F` | Updates control state; TH rising transition requests H-counter latch | Physical TH/VDP latch timing | OBSERVATION; hardware boundary UNKNOWN |
| Controller `$DC/$DD` | Reads connected devices and synthesizes TR/TH bits | All peripheral-specific read side effects | UNKNOWN by device/profile |
| Open bus | SMS1 uses stored open-bus value in this implementation | Electrical bus retention/contention rules | OBSERVATION; hardware profile evidence required |
| External input/pause | Controller state is updated at frame end; pause can set NMI through VDP/CPU path | Physical input sampling/latch phase | OBSERVATION; no universal external-event boundary |
| INT acknowledge | CPU-level IRQ service and vector handling; no separate per-device ack transaction in inspected path | Whether SMS devices observe M1+IORQ or alter pending state | UNKNOWN; retain separate vector SAMPLE and device COMMIT |
| YM2413 `$F0-$F2` | Optional OPLL path; 72-master-clock sample loop | Physical latch/route edge or universal board presence | Out of baseline unless Japanese SMS profile is enabled |

The matrix is a **software comparison crosswalk**, not a complete physical irreversibility map. It does not close N02.

## 10. R4 decisions: ADOPT / ADAPT / REJECT / INSUFFICIENT EVIDENCE

- **ADOPT:** none as hardware truth. No Mesen2-only behavior is promoted to a physical FACT.
- **ADAPT:** add focused software regression/differential fixtures for VDP status-read clearing, data-buffer prefetch/address increment, pending VDP write slot, control-port byte toggle, PSG write state transition, mapper register windows, `$3F` TH-triggered H-counter latch and open-bus revision behavior.
- **REJECT:** using the order of C++ method calls, `ExecCycles()` increments, VDP free-slot dispatch, or OPLL sample generation as proof of a silicon WR/RD/IO acceptance or irreversibility boundary.
- **INSUFFICIENT EVIDENCE:** all physical boundary classifications for VDP/PSG/mapper/315-5216/controller/INT acknowledge that are not established by independent primary documentation or controlled measurement.

## 11. A(E) remains a separate global admission rule

Mesen2's inspected SMS path does not implement the R1 global admission-frontier contract as a participant-complete causal input/cancellation admission service. It therefore provides no evidence for A(E).

R1 §16.1 and §16.12 remain normative: A(E) is calculated only after the complete declared participant set and all valid conversions are available; it includes W when present and every participant's converted progress. An incomplete set is **Blocked**; invalid conversion/comparability is **IndeterminateCausalOrder**; a partial maximum is forbidden; only after complete evaluation can C<=A(E) be classified as **LateInput**, before mutation.

The local operation boundary and global A(E) must be composed without conflation. The R2 independent tests remain authoritative for the abstract admission property. This Mesen2 audit neither changes nor substitutes those tests.

## 12. Required next evidence to resolve N02

1. Complete the SUN operation/device/profile inventory, including each supported SMS1 NTSC/PAL profile and each supported mapper/peripheral; leave unsupported or unproven entries explicitly UNKNOWN/BLOCKED.
2. For each destructive read/write, identify a primary hardware source or a discriminating experiment that records CPU bus phase, device callback/acceptance, state transition and first observable consequence on a common trace.
3. Prioritize VDP status/data/control, PSG write, mapper/SRAM write, `$3E/$3F`, controller reads and INT acknowledge; do not repeat existing PSG PCM/latch tests as if they measured the Z80-to-device commit edge.
4. Add tests composing global admission with local boundary: C<A(E), C=A(E), C>A(E), incomplete participants, invalid conversion, cancellation exactly at the local boundary, and snapshot/restore around each supported pending/applied state.
5. Keep the candidate Rust ledger unselected until it represents operation-specific irreversibility separately from COMMIT and validates the full global frontier before local cancellation.

## 13. Validation and limitations

- Source inspection: **PASS** for the named files/functions at the pinned commit.
- Mesen2 build/runtime execution: **NOT RUN**.
- SMS ROM differential execution in Mesen2: **NOT RUN**.
- Physical SMS1/315-5124/315-5216/SN76489 measurement: **NOT RUN**.
- Operation/device/profile physical irreversibility mapping: **PARTIAL / UNKNOWN**.
- Global A(E) integration: **NOT RUN** in Mesen2 and not established by this comparison.
- R4-N02: **OPEN / HIGH**.
- R4: **BLOCKED / NOT APPROVED**.
- R5: **BLOCKED**; no candidate selected and no production CHRONOS/V2 authorization.

## 14. Pinned source references

- [SmsCpu.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsCpu.cpp)
- [SmsMemoryManager.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsMemoryManager.cpp)
- [SmsMemoryManager.h](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsMemoryManager.h)
- [SmsVdp.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsVdp.cpp)
- [SmsPsg.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsPsg.cpp)
- [SmsControlManager.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsControlManager.cpp)
- [SmsFmAudio.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsFmAudio.cpp)
- [SmsConsole.cpp](https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/SmsConsole.cpp)
- [SMS cartridge implementations](https://github.com/SourMesen/Mesen2/tree/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/Core/SMS/Carts)


## 15. Hardware-source cross-check: discrete SN76489AN versus SMS PSG

This cross-check was added after locating the TI SN76489AN data sheet and the Sega Master System service-manual schematic. It narrows the PSG question but does not resolve the SMS1 write boundary.

### 15.1 FACT — standalone TI SN76489AN interface

The TI SN76489AN data sheet identifies active-low `CE` and `WE`, an open-collector `READY` output, and an 8-bit data bus. Its CPU interface section states that `CE` enables transfer, `WE` strobes the bus contents into a control register, and a transfer requires approximately 32 chip clock cycles; `READY` is pulled low after the leading edge of `CE` and released when the transfer completes (TI SN76489AN data sheet, pp. 4–5, lines corresponding to §§4/7 and Figure 1).

Source: [Texas Instruments SN76489AN data sheet](https://ftp.whtech.com/datasheets%20and%20manuals/Datasheets%20-%20TI/SN76489.pdf).

**Scope restriction:** this is a FACT for the documented SN76489AN interface. It is not automatically a FACT for the Sega custom PSG function inside the SMS VDP.

### 15.2 FACT — Sega service-manual board inventory

The Sega Master System Service Manual for the inspected PAL VA1 board identifies IC4 as gate array 315-5216 and IC5 as VDP 315-5124. The schematic and parts inventory do not list a separate SN76489AN package on that board. The manual also documents the IC5 clock test point at 3.579545 MHz (service manual, schematic sheet 1/2 and parts list).

Source: [Sega Master System Service Manual — schematic and parts list](https://gamesx.com/wiki/lib/exe/fetch.php?media=schematics%3Asega_master_system_service_manual.pdf).

This establishes the listed components and test point for that board revision. It does not disclose the internal PSG implementation, its CE/WE/READY equivalent, or the exact acceptance edge.

### 15.3 OBSERVATION / HYPOTHESIS — SMS-specific wait behavior remains unresolved

The SMS Power SN76489 development page documents SMS software writes through the $40-$7F I/O range, conventionally $7F. It does not establish the internal write latency of the Sega custom VDP/PSG path.

The SMS Power discussion “SN76489/Sega PSG and CPU waits” distinguishes a discrete SN76489A (for which READY-driven waits are discussed) from the later integrated Sega VDP/PSG path. Contributors explicitly leave open whether the Sega implementation uses the same 32-clock transfer, a shortened/asynchronous interface, or another internal mechanism. The discussion is not a primary measurement of SMS1.

Sources:
- [SMS Power — SN76489 software access](https://www.smspower.org/Development/SN76489)
- [SMS Power — SN76489/Sega PSG and CPU waits](https://www.smspower.org/forums/17233-SN76489SegaPSGAndCPUWaits)

### 15.4 N02 disposition

- **Do not** import the standalone SN76489AN 32-clock READY/WAIT behavior into SMS1.
- **Do not** infer that SMS1 has no wait or immediate acceptance because Mesen2 updates its software PSG state after `Run()`.
- Keep separate profile entries for discrete SN76489A-based systems and SMS VDP-integrated PSG.
- For SMS1 NTSC/PAL, PSG external WAIT behavior, write acceptance, internal buffering and exact state-update latency remain **UNKNOWN**.
- A discriminating experiment must capture Z80 `/WAIT`, `/IORQ`, `/WR`, address/data and the PSG-visible output/state under a controlled burst of writes on identified 315-5124/315-5246 and gate-array revisions. No such hardware capture was performed here.

**Decision:** standalone SN76489AN interface facts are not transferable to the SMS integrated PSG without board-specific evidence. N02 remains OPEN/HIGH.


## 16. Board-revision cross-check: 315-5216 versus 315-5237

The PAL/NTSC profile dimension cannot safely be represented by region alone.

### 16.1 FACT — Sega service manual, specific board

The Sega Master System Service Manual schematic sheet titled **IC BOARD P3 PAL VA1** identifies IC4 as gate array 315-5216 (with 315-5204 shown as an alternative in the parts listing) and IC5 as VDP 315-5124. This is a source-specific fact for the documented PAL VA1 board, not a universal statement about every PAL console.

Source: [Sega Master System Service Manual, schematic sheet 1/2 and parts list](https://gamesx.com/wiki/lib/exe/fetch.php?media=schematics%3Asega_master_system_service_manual.pdf), PDF page 13 / parts-list entry for IC4/IC5.

### 16.2 OBSERVATION — later PAL I/O ASIC report

The SMS Power reverse-engineering discussion “315-5216 Deep Dive” reports that later PAL Master Systems replaced the 315-5216 with a 315-5237 I/O chip, while NTSC systems continued using 315-5216. This is a forum/reverse-engineering report, not a complete manufacturer revision matrix and not independently verified by this audit.

Source: [SMS Power — 315-5216 Deep Dive](https://www.smspower.org/forums/20163-3155216DeepDive).

### 16.3 HYPOTHESIS / UNKNOWN — revision reconciliation

The service-manual PAL VA1 board and the later-PAL forum report can coexist if the gate-array population changed across board revisions. That explanation is plausible but remains an inference until the board/revision mapping is independently established.

Unknowns:
- exact board revisions/serial ranges using 315-5216 versus 315-5237;
- whether 315-5204 is pin/function-compatible in the relevant PAL board;
- which timing/control differences are introduced by 315-5237's reported clock integration;
- whether $3E/$3F, controller reads, /KILLGA, interrupt routing or other I/O acceptance boundaries differ between these ASIC revisions;
- whether the Mesen2 profile selection models these differences.

### 16.4 N02 disposition

- The matrix MUST identify **region + motherboard/PCB revision + gate-array part/revision + VDP part/revision** where the evidence supports those fields.
- Do not map every PAL SMS1 to 315-5237; the Sega PAL VA1 service-manual schematic is a counterexample to that broad claim.
- Do not map every PAL SMS1 to 315-5216; the SMS Power report identifies later PAL 315-5237 units.
- Keep the I/O device/profile boundary for $3E/$3F and controller signals **UNKNOWN by board revision** until the population is resolved.
- This finding affects profile identity and evidence coverage; it does not establish a specific electrical timing difference.

**Decision:** region-only profile classification is insufficient for the I/O ASIC boundary inventory. N02 remains OPEN/HIGH.


## 17. Static audit of the Rust bus ledger and adapters

**Baseline:** SUN main `bb667e3826e5874aefa320203716c067e0a8d40d` (the PR changes documentation only; these Rust files are unchanged).
**Files:** `crates/bus-core/src/lib.rs`, `crates/z80-bus-adapter/src/lib.rs`, `crates/z80-chronos-bridge/src/lib.rs`.
**Classification:** FACT about candidate source structure; no runtime or hardware claim.

### 17.1 TransactionDescriptor and marker plans

- `TransactionDescriptor` contains key, operation, address, optional write data, up to four sample plans, up to four commit plans, counts and one transaction-wide `cancellable_after_sample` boolean.
- It does **not** contain the active machine profile or a typed destination/device identity. `CommitPlan` contains only marker ID, boundary and caller-supplied evidence class.
- `BusBoundary::DeviceSpecific(u16)` is an opaque numeric token. The validator accepts any DeviceSpecific token whose evidence is not `Unknown`; there is no registry binding that token to an operation, port/address, device, profile, source revision or evidence record.
- `MAX_MARKERS=4` is a fixed capacity for each marker array. The inspected source does not demonstrate that four markers cover every supported operation/device/profile.
- One `cancellable_after_sample` value applies to every sample marker in the transaction; the descriptor cannot classify individual SAMPLE markers independently.

### 17.2 Commit, cancellation and irreversibility

- `PendingBusTransaction` stores sample and commit ledgers but no separate irreversibility-boundary ledger/state.
- `commit_with()` applies the caller closure and then records a commit. Identical marker/boundary/effect-ID retries return the prior receipt.
- `cancel()` rejects after **any** recorded commit, irrespective of whether that commit was declared reversible or whether a later boundary exists. After sampling, cancellation is controlled by the transaction-wide boolean.
- Therefore the Rust ledger does not currently represent the R1/R4-N02 cases of reversible COMMIT, a boundary coincident with COMMIT, or a boundary strictly after COMMIT. The disposable Python candidate's coincident-boundary extension does not imply that the Rust ledger has the same representation.

### 17.3 Interrupt acknowledge

`BusOperation::InterruptAcknowledge` requires at least one SAMPLE plan, but the generic descriptor validator does not require an explicit device-effect disposition or a COMMIT plan. The descriptor has no explicit `ACK_DEVICE_EFFECT = NONE | COMMIT(plan) | UNKNOWN` field tied to a profile/device. This is insufficient to demonstrate the R1 requirement that each profile declare whether a device observing M1+IORQ changes pending state.

The CPU vector SAMPLE and any device-side acknowledge COMMIT must remain separate. The absence of a COMMIT plan in a generic descriptor is not itself proof that the hardware effect is NONE.

### 17.4 Adapter and bridge boundary limits

- The Z80 bus adapter rejects an I/O write without a DeviceSpecific commit plan and rejects `Unknown` evidence.
- The bridge requires the supplied device-specific edge to be representable at the current T3 grant. Its own documentation explicitly leaves sub-T-state device edges unsupported rather than approximating them.
- This is a conservative BLOCKED boundary, not evidence that all supported SMS I/O devices accept writes at T3.

### 17.5 R4-N02 disposition

These are source-level facts about a candidate integration slice, not a production implementation and not evidence of SMS hardware. They add concrete gaps to the N02/R5 checklist:

1. bind transaction descriptors and device-specific boundary IDs to explicit profile, destination/device, operation and evidence provenance;
2. represent irreversibility per effect/SAMPLE marker independently from COMMIT;
3. represent coincident and later boundaries without an observable intermediate state;
4. represent explicit per-profile INT acknowledge device disposition (NONE, COMMIT with its own boundary, or UNKNOWN);
5. justify the four-marker capacity against the completed operation/device/profile inventory;
6. preserve the bridge's sub-T-state refusal until a supported device/profile edge is evidenced.

No Rust source was changed. Do not repair this candidate in production during R4; the findings inform R5 architecture selection. N02 remains OPEN/HIGH.


## 18. Mesen2 profile selection and board identity

**OBSERVATION — pinned source:**

- `SmsModel` distinguishes SMS, Game Gear, SG-1000 and ColecoVision (SmsTypes.h, lines 6–12).
- `SmsConsole::UpdateRegion()` selects SMS region from settings (or filename heuristics in Auto mode) and passes the region to VDP and PSG (SmsConsole.cpp, lines 174–201).
- `SmsConsole::GetRevision()` returns the configured `SmsRevision` for SMS; SG-1000/ColecoVision are mapped to Sms1 and Game Gear to Sms2 (224–232).
- `GetMasterClockRate()` selects 3,546,895 for PAL and 3,579,545 for non-PAL SMS models (254–257). These are Mesen2 constants, not a new hardware measurement.
- `SmsMemoryManager::GetOpenBus()` uses the Sms1/Sms2 revision distinction (SmsMemoryManager.cpp, lines 261–264).

The inspected Mesen2 model/region/revision path contains no explicit PCB revision or gate-array part selector for 315-5216 versus 315-5237. Therefore Mesen2's region/revision settings cannot resolve the PAL board-population discrepancy in §16. A source-level model choice is not a board inventory.

**N02 consequence:** keep separate hardware profile identities at least at the granularity supported by evidence: model, region, console revision, PCB revision, I/O gate-array part/revision and VDP part/revision. Do not claim Mesen2 validates the 315-5216/315-5237 distinction. The exact mapping remains UNKNOWN until board-specific evidence is available.


## 19. Publicação e validação no GitHub

- PR [#1669](https://github.com/leonardo201800478/SUN/pull/1669), branch `research/r4-mesen2-sms-comparative-audit`, PR HEAD `b082ba8a1c6de96d4388aec9f7113e0bdaae51df`.
- Squash merge: `10d24fa69c773079b6b892c2df28cdfb7ea91ccb`.
- PR CI [#48936216640](https://github.com/leonardo201800478/SUN/actions/runs/48936216640): SUCCESS no HEAD exato.
- Main push CI [#48936289371](https://github.com/leonardo201800478/SUN/actions/runs/48936289371): SUCCESS no merge SHA exato.
- Em ambos: change impact, documentation patch hygiene, R3 audit source package e quality/unit aggregation PASS. R2/R3 executáveis, Rust workspace, PSG generator, workflow validation, V1 isolation e PowerShell SKIPPED por escopo documental.
- Nenhum código Rust de produção ou arquivo normativo R1/R2 foi alterado.
- N02 OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED.
