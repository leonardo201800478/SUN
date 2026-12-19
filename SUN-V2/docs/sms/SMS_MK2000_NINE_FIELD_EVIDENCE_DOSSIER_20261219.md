# SMS MK-2000 — nine-field hardware identity evidence dossier

**Date:** 2026-12-19  
**Disposition:** DOCUMENTARY RESEARCH COMPLETE; PHYSICAL-UNIT ADMISSION BLOCKED  
**Target profile under investigation:** Japanese Master System MK-2000, PCB marking `SEGA IC BOARD M4J MAIN / 837-6418`, board number `171-5541`.  
**Decision authority:** `ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md`.  
**Purpose:** consolidate public revision-level evidence without representing it as inspection of a particular console.

## 1. Evidence rules

This dossier separates facts about a documented board revision from facts about a concrete physical unit. Public board catalogs, board scans, emulator source comments and chip datasheets can establish a revision-level candidate profile. They cannot prove that an uninspected unit has that exact board, that the silicon die revision is known, that its clock has been measured, or which BIOS is active in a specific boot session.

Evidence labels:
- **FACT (scoped):** directly stated by a source, only within the source's stated scope.
- **OBSERVATION:** catalog entry, board scan, source-code annotation or reported marking; useful for candidate identification, not automatically accepted for a physical unit.
- **HYPOTHESIS:** inference not supported by direct evidence.
- **UNKNOWN:** no admissible evidence found.

The current production identity gate requires all nine fields and accepted, attributable evidence for the exact physical unit. This dossier does not authorize a registry entry.

## 2. Nine-field matrix

| # | Required identity dimension | Revision-level candidate evidence | Class / scope | Concrete-unit admission |
|---:|---|---|---|---|
| 1 | Board part number | `171-5541` | OBSERVATION — SMS Power! Japanese M4J board entry; independently echoed by ConsoleMods and MAME source comment | BLOCKED — no photographs or inspection of the target unit |
| 2 | Board revision / assembly | `M4J MAIN / 837-6418` | OBSERVATION — board scan/catalog entry; MAME source comment identifies the PCB silkscreen | BLOCKED — no target-unit board marking or provenance |
| 3 | Internal silicon revision | No die/revision identifier attributable to the target unit found | UNKNOWN | BLOCKED |
| 4 | I/O ASIC | `Sega 315-5297` | OBSERVATION — SMS Power! board entry | BLOCKED — no target-unit chip marking/photo |
| 5 | VDP | `Sega 315-5124` | OBSERVATION — SMS Power! board entry; SMS Power! VDP reference distinguishes 315-5124 from 315-5246 variants | BLOCKED — no target-unit chip marking/photo |
| 6 | CPU | `Zilog Z0840004PSC` | OBSERVATION — SMS Power! board entry; part references describe this ordering code as a 4 MHz Z80A-grade part | BLOCKED — no target-unit chip marking/photo; component maximum rating is not the console's measured clock |
| 7 | Region / video standard | Japanese MK-2000 market profile; NTSC is the candidate video profile | OBSERVATION — model/revision catalog description; not a measurement of the target unit's output standard | BLOCKED — no target-unit region/board configuration and video measurement |
| 8 | Clock profile | No M4J/837-6418 unit-specific master-clock measurement or sufficiently scoped primary clock specification located | UNKNOWN | BLOCKED — do not substitute generic NTSC SMS nominal clocks or CPU maximum frequency |
| 9 | Active BIOS state | Board catalog associates `Sony MPR-11124`, Japanese BIOS v2.1, with this revision | OBSERVATION — revision-level BIOS association; SMS Power! BIOS reference documents the MPR-11124 program | BLOCKED — installed ROM marking, active selection/boot provenance and session state are unverified |

**Result:** 0/9 fields have been accepted for a concrete physical unit. This does not mean that all nine are unknown at the board-catalog level; it means no field has yet been reviewed against a uniquely identified target unit under the project's admission rules. Fields 3 and 8 are specifically UNKNOWN even at the available candidate-evidence level. Field 9 is only a catalog association, not proof of active state.

## 3. Sources and what they establish

1. SMS Power!, *Japanese Master System: IC BOARD M4J MAIN 837-6418*: lists board number 171-5541, CPU Zilog Z0840004PSC, I/O 315-5297, RAM NEC D4168C-20, VDP 315-5124, VRAM, CXA1145, BIOS Sony MPR-11124 and YM2413. This is a revision-level catalog/scan reference: https://www.smspower.org/Development/JapaneseMasterSystemICBOARDM4JMAIN837-6418
2. ConsoleMods Wiki, *Master System Model Differences*, MK-2000 section: identifies 837-6418 / 171-5541 for MK-2000 units and describes the Japanese model and its distinguishing features: https://consolemods.org/wiki/Master_System:Master_System_Model_Differences
3. SMS Power!, *SMS1/SMS2 VDPs*: documents the distinction between VDP 315-5124 and 315-5246; it does not establish the chip in a specific uninspected unit: https://www.smspower.org/Development/SMS1SMS2VDPs
4. SMS Power!, *BIOSes*, Japanese BIOS v2.1: associates MPR-11124 with the Japanese BIOS and documents its behavior: https://www.smspower.org/Development/BIOSes
5. MAME source, `sms.cpp`, `smsj` definition: comments identify the M4J MAIN / 837-6418 PCB, 171-5541 board number, YM2413 and Japanese BIOS MPR-11124. Emulator source corroborates the software's board profile; it is not a physical-unit inspection or a silicon measurement: https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp
6. Zilog Z0840004PSC part references describe a 4 MHz maximum-rated Z80 part. This is a component rating only, not proof of the actual board clock: https://www.findchips.com/detail/Z0840004PSC/Rochester-Electronics-LLC

## 4. Explicit non-inferences

- Do not infer silicon revision from the board revision, package marking, date code or other chip identifiers.
- Do not infer the actual CPU clock from the Z80 part's 4 MHz rating.
- Do not infer the board master clock, VDP/PSG phase, reset epoch, divider phase or inter-device alignment from generic NTSC SMS figures.
- Do not infer active BIOS state from the revision catalog, an available BIOS dump, filename, ROM metadata or emulator default.
- Do not infer the physical unit's identity from the target model name alone.
- Do not convert emulator agreement or source-code comments into FACT about silicon behavior.

## 5. Exact evidence still required

For a uniquely identified physical console, obtain a traceable evidence package:

1. Exterior/model label and serial/production markings, with provenance.
2. Clear, unedited photographs of the complete PCB, both sides, showing the board number and assembly/revision silkscreen.
3. Close-up photographs of the CPU, I/O ASIC and VDP top markings, including manufacturer/date codes where legible.
4. Directly attributable silicon revision evidence. If no public marking or primary documentation can identify it, retain UNKNOWN; do not destructively decap or infer.
5. Region/video evidence for that same unit, including board configuration and a measured output/profile where required.
6. Clock measurement on that same unit, with instrument, probe point, sample conditions, uncertainty/tolerance and raw capture. A measurement must not be represented as phase/epoch evidence unless those were separately measured.
7. Active BIOS evidence for the exact boot session: physical ROM marking and session boot/configuration provenance. Do not upload or commit BIOS binaries; metadata alone is insufficient.

Each artifact must be linked to the same unit identifier, source, capture date, evidence class, reviewer and Accepted/Pending/Rejected disposition. Sensitive serial identifiers should be redacted in public artifacts while retaining a stable private correlation token.

## 6. Gate disposition

- Hardware identity admission: **BLOCKED**.
- N02 production authorization: **BLOCKED**.
- `PRODUCTION_REGISTRY` and `PRODUCTION_READ_REGISTRY`: remain empty.
- Production `IoRead` and `IoWrite`: remain `BlockUnresolved`.
- Nine dimensions: all mandatory; no N02-specific seven-field mask.
- No runtime, clock, phase, edge, epoch or microtiming claim is authorized by this research.
- No gate promotion is claimed.

**Research stage conclusion:** revision-level documentary profile is sufficiently corroborated to name the MK-2000 / M4J MAIN / 837-6418 as the candidate target. The physical evidence-acquisition stage cannot be declared complete without the actual target unit and its traceable photographs/measurements. The correct engineering outcome is a closed documentary dossier with an explicit fail-closed BLOCKED disposition, not fabricated completion.
