# BUS-A07 — operation-local hardware identity requirements for PSG N02

**Date:** 2026-12-17  
**Status:** PROPOSED MATRIX — NOT ACCEPTED FOR PRODUCTION  
**Scope:** only the SMS1 integrated PSG Tone-0 volume-latch/DATA behavior exercised by R4/N02.  
**Baseline:** `main` merge SHA `3119520f5a31c0fe47e6e2a498af004e8ed0e3bd`.

## 1. Decision boundary

This record evaluates which of the nine existing `SmsHardwareProfileIdentity` dimensions are semantically required by the narrow N02 operation. It does not approve the MK-2000 candidate, accept any pending hardware evidence, create a production registry entry, or authorize production I/O.

The accepted software-visible operation is limited to:

- Operations:
  - `sms1.psg.n02.tone0-volume-latch`: byte `0x9F`.
  - `sms1.psg.n02.tone0-volume-data`: bytes `0x00`, `0x05`, or `0x0A`, only while Tone-0 volume remains selected.
- Full Z80 I/O addresses exercised: `0x9F7E` and `0x9F7F`. This is not a general mirror/decode authorization.
- Diagnostic sequence: `9F,00,9F,05,9F,0A`; six writes with 12 CPU T-states between OUT starts.
- Accepted compatibility boundary: completion of the individual software-visible I/O write operation.
- CPU/bridge receipt rendezvous: `CpuBridgeCompletion`. This is not a physical PSG latch edge, `/WR` edge, T3 assertion, VDP slot, or sub-T-state timestamp.

The R4/N02 differential is bounded: Gearsystem 3.9.27 and Mesen2 2.1.1 produced 12/12 expected states; ares v148 produced 6/12 because its generic writer ignores DATA continuation after a volume latch. The source audit explains that implementation divergence. These results are software observations, not physical-hardware measurements or a vote on silicon timing.

## 2. Candidate hardware identity and evidence

The candidate remains the Japanese Master System MK-2000 / M4J MAIN assembly:

| Existing SUN field | Candidate value | Evidence classification | Admission state |
|---|---|---|---|
| Board part number | `171-5541` | OBSERVATION — board marking/inventory | Pending; not accepted |
| Board revision | `837-6418 / M4J MAIN` | OBSERVATION — PCB label/assembly identity | Pending; not accepted |
| Internal silicon revision | UNKNOWN | UNKNOWN | Blocking |
| I/O ASIC part number | `315-5297` | OBSERVATION — board inventory | Pending; not accepted |
| VDP part number | `315-5124` | OBSERVATION — board inventory | Pending; not accepted |
| CPU part number | `Zilog Z0840004PSC` | OBSERVATION — component marking/inventory | Pending; not accepted |
| Region/video standard | Japan / NTSC candidate | Japan: FACT for the MK-2000 model; NTSC: OBSERVATION from secondary hardware documentation | Pending; composite field must not be promoted to FACT |
| Clock profile | UNKNOWN for this board | UNKNOWN for admission; generic NTSC rates are not board measurements | Not required by this operation proposal; remains UNKNOWN |
| BIOS state | MPR-11124 v2.1 metadata; active state UNKNOWN | OBSERVATION for ROM metadata; UNKNOWN for session state | Not required by this operation proposal; active state remains UNKNOWN |

The identifiers `837-6418` and `171-5541` describe the PCB label/assembly and board marking reported by the inventory sources. They are not an internal silicon revision. Do not derive silicon revision from either marking.

The candidate document is an inventory, not a capture of a physical unit owned or measured for this project. Its OBSERVATION fields remain pending review. The current nine-field identity model is retained unchanged.

## 3. Proposed operation-local requirement matrix

The proposed mask is:

`[true, true, true, true, true, true, true, false, false]`

Field order is the stable order in `HardwareIdentityRequirements::new`: board part, board revision, silicon revision, I/O ASIC, VDP, CPU, region/video, clock profile, BIOS state.

| Field | Proposed requirement | Rationale for this operation | Consequence |
|---|---:|---|---|
| Board part number | Required | Binds the candidate to the exact M4J assembly inventory rather than an unspecified SMS1 board. | Candidate value is OBSERVATION and pending; no admission yet. |
| Board revision / PCB label | Required | Keeps the operation scoped to the identified 837-6418 / M4J MAIN assembly and prevents silently generalizing the component inventory to other board families. | Candidate value is OBSERVATION and pending; no admission yet. |
| Internal silicon revision | Required | No evidence establishes equivalence across internal revisions of the relevant I/O ASIC/VDP. The absence of a reported difference is not proof of equivalence. | UNKNOWN remains a hard blocker. |
| I/O ASIC part number | Required | The PSG write selection is reached through the SMS I/O decode path. The candidate's 315-5297 identity must not be substituted with the export SMS1 315-5216 or SMS2 315-5237. | Candidate value is OBSERVATION and pending; no admission yet. |
| VDP part number | Required | The scoped SMS1 PSG is integrated into the Sega 315-5124 VDP. SMS2/315-5246 and discrete SG-1000 PSG are outside this operation. | Candidate value is OBSERVATION and pending; no admission yet. |
| CPU part number | Required | The fixture is specifically a Z80 `OUT (C),r` instruction sequence. This binds the instruction/bus-operation provenance; it does not assert an electrical edge or physical timing. | Candidate value is OBSERVATION and pending; no admission yet. |
| Region/video standard | Required | Retains the Japanese SMS1 profile boundary and prevents implicit extension to PAL, PAL-M, SMS2, or other regional assemblies. Japan is documented for MK-2000; NTSC remains an OBSERVATION, not a board-specific measurement. | Composite value remains pending; use the weaker evidence class unless the model is split into independently evidenced fields. |
| Clock profile | Not required for this operation | The authorized effect is a digital register-state update at software-visible I/O-operation completion. This increment does not advance PSG clocks, render audio, convert T-states to elapsed time, or claim a physical acceptance edge. The 12T spacing is an instruction-count property of the test stimulus, not a measured device-clock interval. | Keep the value UNKNOWN. Any clocked PSG/audio operation or physical timing claim must define a separate requirement and evidence gate. |
| BIOS state | Not required for this operation | The operation is one post-initialization PSG register write with explicit machine/test state. It does not validate reset, boot, BIOS execution, BIOS bypass, or initial hardware state. | Keep active BIOS state UNKNOWN. Boot/reset compatibility must define its own operation/profile requirements. |

### Why this is not a production mask yet

The matrix proposes the semantic minimum for one narrow operation. It does not establish that the candidate MK-2000 values are true of a concrete physical unit, nor that the candidate evidence is accepted. Six of the required candidate fields are OBSERVATION and pending; silicon revision is UNKNOWN; the region/video composite contains a weaker OBSERVATION component. Therefore the candidate does not satisfy the proposed mask.

The production resolver and the test-only context guard currently require all nine dimensions. This PR does not change either implementation. In particular, it does not weaken the current fail-closed behavior while the matrix is awaiting review.

## 4. Evidence classes and limits

### FACT
- Sega identifies the Japanese model as MK-2000 and documents the product's integrated FM feature and nominal Z-80A specification.
- Sega's Mark III/SMS software documentation specifies the software-visible PSG write interface at port `$7F`.

### OBSERVATION
- The M4J MAIN inventory reports board number `171-5541`, PCB label `837-6418`, CPU `Z0840004PSC`, I/O controller `315-5297`, VDP `315-5124`, BIOS metadata `MPR-11124 v2.1`, and Yamaha `YM2413`.
- Pinned emulator sources and the R4/N02 runtime differential support only the specified Tone-0 volume-latch/DATA sequence and tested port variants.
- Secondary documentation describes NTSC clock rates generally; it does not measure this candidate board's clock distribution or phase.

### HYPOTHESIS
- No hardware equivalence claim is promoted in this matrix.
- It remains a hypothesis that the full M4J component inventory is sufficient to predict every PSG behavior across all units carrying the same board identifiers.

### UNKNOWN
- Internal silicon revisions and their possible behavioral differences.
- A physical capture tying this project's target unit to the M4J MAIN inventory.
- Board-specific clock frequency, tolerance, distribution and phase.
- Active BIOS state in a concrete session.
- BOM variations under the same assembly identifiers.
- Physical PSG latch edge, `/WR` setup/hold, pulse width and sub-T-state acceptance instant.
- PSG clock advancement, analog output, FM/YM2413 behavior, and any untested PSG register, alias or cadence.

## 5. Conditions that reopen excluded fields

The two proposed exclusions are local to the exact software-visible N02 register-write effect:

- Reintroduce clock profile if the operation is expanded to PSG counter advancement, tone/noise frequency, PCM/audio output, clock-domain mapping, or any physical-time/timing claim.
- Reintroduce BIOS state if the operation is expanded to boot/reset sequencing, BIOS-dependent initialization, or validation of a concrete session's active/bypassed BIOS.
- Reassess region/video requirements before admitting PAL/PAL-M or other regional variants.
- Reassess silicon revision only with evidence that identifies the revision and discriminates behavior; do not replace UNKNOWN with a guessed value.

No excluded dimension becomes a wildcard for other operations. The requirement mask is operation-local, not a general SMS hardware profile policy.

## 6. Implementation and gate disposition

No runtime code is changed by this record.

- Keep `SmsHardwareProfileIdentity` at nine independent fields.
- Keep the production resolver's current all-nine requirement until this proposal is reviewed and explicitly accepted.
- Keep the test-only guard's current all-nine equality requirement until its fixtures and matrix are reconciled in a separate reviewed code change.
- Keep `PRODUCTION_REGISTRY` empty.
- Keep production `IoRead` and `IoWrite` as `BlockUnresolved`.
- Do not add a production authorization record from this candidate.
- Do not add an FM identity field in this PSG-only increment; FM/YM2413 requires a separate operation and explicit identity contract.
- Do not add ROM/BIOS binaries, hashes, or fixtures.
- Do not infer physical edges, clock ratios, phases, epochs, WAIT behavior, reversibility, or microtiming.

Gates remain: G0 PASS; G1 DEFERRED until an executable SMS runtime; G2 PARTIAL/OPEN; G3 in progress; G4–G7 NOT RUN. SG-1000 remains deferred until SMS is stable.

## 7. Traceable sources

Project records:
- `docs/sms/SMS1_JAPANESE_MK2000_HARDWARE_PROFILE_EVIDENCE_20261217.md`
- `docs/sms/PSG_SMS1_001.md`
- `docs/sms/PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md`
- `docs/sms/SMS_IO_DECODE_EVIDENCE.md`
- `docs/sms/SMS_IO_PINNED_SOURCE_AUDIT_20261216.md`
- `docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md`

External source locators:
- Sega, Japanese Master System / MK-2000: https://www.sega.jp/history/hard/mastersystem/
- SMS Power, M4J MAIN 837-6418 inventory and component markings: https://www.smspower.org/Development/JapaneseMasterSystemICBOARDM4JMAIN837-6418
- SMS Power, I/O controller distinctions: https://www.smspower.org/Development/SMSIOControllerChips
- SMS Power, SMS1/SMS2 VDP distinctions: https://www.smspower.org/Development/SMS1SMS2VDPs
- SMS Power, SMS official software documentation: https://www.smspower.org/Development/SMSOfficialDocs
- MAME SMS driver (implementation metadata only, not a hardware oracle): https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp
- ConsoleMods, Master System model differences: https://consolemods.org/wiki/Master_System:Master_System_Model_Differences

**Disposition:** proposed operation-local matrix only. No evidence acceptance, no requirement-mask change in code, no production registry entry, and no production I/O authorization.
