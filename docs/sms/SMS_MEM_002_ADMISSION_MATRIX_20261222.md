# SMS-MEM-002 — Sega mapper write admission matrix

**Status:** OWNER SCOPE ACCEPTED; PR #2112 implements the bounded port `$3E` RAM-control extension; normative reconciliation and exact-SHA validation are in progress. PR #2111 (Z80 ED aliases) has been squash-merged independently.
**Historical baseline:** `main` `f0301eb7cb138b1c34c94b5037c1d7b541577e0a`.
**Current integration base:** post-PR1 `main` `24d40abccb5472dfc7f22bcf2afba5e3baf97f46`.
**Scope:** Sega mapper register writes `FFFC–FFFF`, canonical VDP I/O, bounded system-RAM enable control on low-byte port `$3E`, ROM bank selection, SRAM/RAM mapping, provenance, commit effects and replay.
**Disposition:** the mapper/VDP software-compatibility slice and bounded port `$3E` bit-4 operation are owner-authorized for `SMS1_NTSC_JAPAN`. PR #2112 carries the port `$3E` implementation and this matrix reconciliation; it remains open and unmerged pending exact-SHA validation. Physical identity and all operations outside the admitted software slice remain fail-closed. No ROM/BIOS is included.

> This document distinguishes a component model from an integrated machine capability. The fact that `SmsMemory` can apply a mapper write does not authorize `SmsMachine` to advance a Z80 write to that address.

## 1. Executive disposition

1. **FACT — component model:** `SmsMemory::write` models `FFFC–FFFF` mapper-register effects and the internal-RAM mirror when enabled.
2. **FACT — integrated machine at the historical baseline:** `SmsMachine::step_tstate_internal` admitted enabled system-RAM writes only in `C000–FFFB`; mapper-register writes `FFFC–FFFF` were blocked before the next grant/time advance. PR #2087 implements the owner-authorized exceptions in §6.
3. **FACT — model identity limitation:** `SegaMapperRevision::{Standard, BankShift512K}` is a caller-selected software-model enum. It is not a physical chip part number, mapper provenance record, or proof of a cartridge's installed silicon.
4. **OBSERVATION — public technical sources:** Sega mapper revisions differ in bank width and optional RAM/ROM-write features. The SMS Power chip inventory is explicitly work-in-progress; forum experiments contain unresolved bit interpretations.
5. **UNKNOWN/BLOCKED:** physical cartridge mapper identity/provenance, per-chip bank masks, FFFC control semantics outside the admitted zero value, SRAM, ROM write-protect, physical port `$3E` decode/electrical behavior/timing, snapshot/replay/reversibility, and all operations outside §6.

**Immediate decision:** Option C and the exact mapper/VDP software slice in §6/§9 are owner-authorized and already integrated; PR #2112 extends that profile with only the bounded port `$3E` bit-4 RAM-enable operation. Until PR #2112 merges, `main` retains the pre-extension behavior for port `$3E`. Every operation outside the exact contract remains `BlockUnresolved`.

## 2. FACT — current code boundary

### 2.1 Cartridge and mapper model

At the baseline SHA:

- `Cartridge` owns immutable ROM bytes plus SHA-256, SHA-1 and CRC32.
- `Cartridge::new_sega_with_revision` / `new_sega_image` require caller-supplied initial banks, initial control and `SegaMapperRevision`.
- `SegaMapperRevision` has only `Standard` and `BankShift512K`.
- `Cartridge::sega_revision()` exposes the selected enum, but no mapper chip part number, board evidence, source digest, review disposition or provenance.
- `SmsMachineContext::sms_hardware_profile` describes the console hardware profile. It is not a cartridge mapper identity and must not be reused as one.

The ROM hash identifies the loaded bytes. It does not identify which mapper chip or board revision is physically present. ROM size/header/title likewise do not prove mapper revision.

### 2.2 Component-level register behavior

- `SegaMapper::write_register(FFFC, value)` stores the full control byte.
- `SegaMapper::write_register(FFFD..FFFF, value)` stores `value + bank_shift(control, revision)` using wrapping addition.
- `Standard` has no bank shift in this model.
- `BankShift512K` applies `00→00`, `01→18`, `10→10`, `11→08` and is accepted by the constructor only for an exactly 512 KiB image.
- The current read path keeps `0000–03FF` fixed, maps the remainder of slot 0 and slots 1/2 from the selected ROM banks, mirrors power-of-two ROM sizes, and returns `Unmapped` for out-of-range non-power-of-two bank selections.
- When control bit 3 selects cartridge RAM in slot 2, the current component returns `Unmapped` because no cartridge SRAM device exists.
- The current model does not implement bit 4 external RAM mapping over `C000–FFFF`, bit 2 SRAM bank selection, or bit 7 ROM write-protect behavior. Bits 6–5 are stored but have no modeled effect.

### 2.3 Component write and RAM mirror

`SmsMemory::write`:
1. attempts a mapper-register write for `address >= FFFC` only when the cartridge slot is enabled;
2. writes the same byte into internal system RAM for addresses `C000–FFFF` when system RAM is enabled;
3. returns `WriteOutcome { system_ram_written, mapper_register_written }`.

The RAM mirror makes the last value written to a mapper register readable through the system-RAM mirror when enabled; the mapper register itself is modeled as write-only.

This is a synchronous component API result, not a bus-ledger receipt, an exactly-once proof, or a reversible effect contract.

### 2.4 Integrated machine preflight — historical pre-PR2 baseline

At the recorded baseline SHA, `SmsMachine::step_tstate_internal` checked a `MemoryWrite` before requesting/committing its grant:

- the system-RAM write path must be enabled;
- address must be within `C000–FFFB`;
- system RAM must be enabled;
- the existing T3 write requires the declared commit boundary.

At that baseline, addresses `FFFC–FFFF` exceeded `SYSTEM_RAM_MIRROR_END = FFFB` and returned `BlockUnresolved(MemoryWriteTargetUnresolved)` before time advanced. PR #2087 replaces this guard only for the exact authorized Standard mapper cases in §6; unsupported mapper models/controls still block before the grant.

The existing `MemoryWriteWrDeassert` / `commit_write_infallible` receipt path applies to the admitted system-RAM effect. It is not automatically a mapper-write contract.

### 2.5 Component integration test versus PR2 machine admission

`crates/sms-memory/tests/z80_memory_integration.rs::z80_commits_mapper_register_write_at_wr_deassertion` remains a component/bridge fixture; it is not the integrated machine admission test. PR #2087 adds discriminating `SmsMachine` execution tests for the selected Standard mapper, bank-latch update, one bus receipt, and fail-closed `FFFC` nonzero control writes. Keep component and machine claims separate.

## 3. OBSERVATION — mapper register and chip behavior

The following are source observations, not a complete Sega-published silicon specification for every cartridge.

### 3.1 FFFC control register

| Bit(s) | SMS Power “Mappers” description | Other source evidence | Current component model | Admission |
|---|---|---|---|---|
| D7 | ROM write enable / write protection; setting 0 protects ROM | Forum reproduction of official documentation calls it write-protect; a 315-5235 experiment author says its behavior was uncertain | Stored in control byte; no ROM-write path | BLOCKED |
| D6–D5 | Unused | 315-5235 experiment reports no effect; not generalized to every revision | Stored; no modeled effect | BLOCKED; do not silently assume electrical inertness |
| D4 | External RAM mapped to `C000–FFFF` / internal-vs-external RAM switch | SMS Power notes internal RAM should be disabled via port `3E` to avoid bus contention; official-document forum translation is partly unreadable | No external SRAM mapping; system RAM behavior remains controlled by port 3E | BLOCKED |
| D3 | External RAM mapped to slot 2, overriding slot-2 ROM | SMSReader describes SRAM selection via `FFFC` values `08/0C` | Slot-2 ROM read becomes `Unmapped`; no SRAM device | BLOCKED |
| D2 | External RAM bank select | SMSReader and forum notes associate this with SRAM bank selection | Stored in control byte; no SRAM bank state | BLOCKED |
| D1–D0 | ROM bank shift | SMS Power documents the shift table; 315-5235 experiment reports that current bank changes only when `FFFD–FFFF` is subsequently written | Implemented only for `BankShift512K` | Candidate only with accepted mapper identity/revision and exact scope |

### 3.2 FFFD–FFFF bank registers

| Address | Software-visible slot | Current model | Remaining uncertainty |
|---|---|---|---|
| `FFFD` | Slot 0: `0000–3FFF`, with `0000–03FF` fixed | Bank value plus current shift | Per-chip bank width/availability |
| `FFFE` | Slot 1: `4000–7FFF` | Bank value plus current shift | Some revisions may remove slot functionality |
| `FFFF` | Slot 2: `8000–BFFF` | Bank value plus current shift; bit 3 makes slot 2 unmapped in this SRAM-less model | SRAM substitution and per-chip bank width |

The documented bank register may have 3, 5 or 6 significant bits depending on revision. The largest documented Sega mapper reaches 1 MiB. The current model relies on ROM-size mirroring for power-of-two images; it does not encode a chip-specific significant-bit mask.

### 3.3 Chip-family observations (not a cartridge inventory)

| Mapper chip | Documented/observed ROM capability | SRAM capability | Reset/bank-shift evidence | Classification and limit |
|---|---|---|---|---|
| 315-5208 | SMSReader describes up to 8 × 16 KiB pages and slot-2 mapping | No SRAM capability established by that overview | Mappers page associates 315-5208/831001/832011 cases with undefined reset state | OBSERVATION; sightings do not prove every cartridge or a specific board population |
| 315-5365 | SMSReader describes up to 32 × 16 KiB pages and slot-1/slot-2 mapping | No SRAM capability established by that overview | Reset state not established by the cited material | OBSERVATION; do not infer bank-shift support |
| 315-5235 | SMSReader describes up to 32 × 16 KiB pages and slot-1/slot-2 mapping | Up to two 16 KiB SRAM banks are described; the chip inventory says this capability is believed/under investigation | Mappers page records power-up `FFFC=00, FFFD=00, FFFE=01, FFFF=02`; a forum experiment suggests bank shift may be specific to 315-5235 but explicitly expresses uncertainty | OBSERVATION; the chip inventory is WIP and forum experiment is not a complete silicon specification |

The code enum `BankShift512K` is not bound to any of these chip part numbers. A 512 KiB ROM image alone does not establish that the installed mapper is the chip/revision with bank-shift behavior. Keep the part-number-to-capability mapping UNKNOWN until the selected cartridge profile has reviewed provenance.

### 3.4 Reset/initial state

- SMS Power records undefined/reset-different states for some 831001/832011 ROMs and 315-5208 mapper configurations.
- The same Mappers page records a 315-5235 power-up state of `FFFC=00, FFFD=00, FFFE=01, FFFF=02`.
- “Getting Started” recommends mapper initialization from the first fixed 1 KiB because not every mapper has a reset.

These are **OBSERVATION** entries from community documentation. Do not generalize the 315-5235 values to 315-5208, 315-5365, integrated mapper ROMs or every board. The current constructor's caller-supplied state is a deterministic model input, not proof of physical reset state.

## 4. FACT — effect, boundary and replay gaps

| Requirement | Current state | Disposition |
|---|---|---|
| Preflight before grant | Pre-PR2 main blocked all `FFFC–FFFF`; PR #2087 admits only the exact selected Standard mapper cases | CI pending |
| Mapper write commit in component | `SmsMemory` has a single-use authorization and a typed commit receipt | Implemented on PR #2087 |
| Machine-level mapper commit receipt | `SmsMachine` routes the selected mapper effect through `commit_write` and stores the typed receipt | Implemented on PR #2087 |
| Exactly-once terminal retry | Single-use mapper generation token plus bus-adapter commit ledger; duplicate/stale token is rejected | Targeted tests pending |
| Mapper + RAM mirror atomicity | One `SmsMemory` operation applies mapper latch and optional mirror byte under one bus effect ID | Implemented on PR #2087 |
| Snapshot/replay | No mapper-specific snapshot/restore contract is exposed | UNKNOWN |
| Reversibility | Mapper effect is not yet included in a versioned reversible snapshot contract | UNKNOWN |
| Failure after partial side effect | Ambiguous bridge commit faults the bridge; automatic replay is not attempted | Implemented on PR #2087; rollback remains UNKNOWN |

The name `MemoryWriteWrDeassert` is an existing software transaction boundary for system RAM. It is not a physical /WR edge or a universal permission to commit a different device effect.

The owner-approved contract in §6 resolves the exact write/effect boundary and retry policy. Remaining UNKNOWNs include snapshot/replay serialization, reversal, physical /WR edges and out-of-scope mapper features.
- behavior if the component mutates but receipt publication fails;
- snapshot/replay identity and whether the mapper state is included;
- reversibility classification, without replacing `Unknown` by assumption.

## 5. Cartridge identity/provenance matrix

Console hardware identity and cartridge mapper identity are separate domains.

| Field | Current representation | Required evidence before machine admission |
|---|---|---|
| ROM content | SHA-256/SHA-1/CRC32 in `Cartridge` | FACT about bytes only; not mapper identity |
| Mapper family/model | `MapperKind::Sega` | Explicit selected software model and accepted mapping contract |
| Mapper revision capability | `SegaMapperRevision` enum | Provenance tying the selected capability to the cartridge/profile; enum selection alone is not evidence |
| Physical chip part number | Not represented | UNKNOWN unless a trustworthy cartridge/board source establishes it |
| Board/revision | Console profile may describe console board; not cartridge PCB | Separate cartridge-board evidence if physical claims require it |
| Bank width/slot capabilities | Inferred by current generic model + ROM length | Per-chip/per-profile capability contract; no size-only inference |
| Initial mapper registers | Caller-supplied banks/control | Explicit deterministic initialization policy; do not label as hardware reset unless sourced |
| Evidence source/review | Not attached to mapper selection | Immutable source locator/digest, evidence class, reviewer disposition and scope |

A No-Intro entry or ROM hash may identify software content. It does not, by itself, prove the physical mapper chip in a particular cartridge. A console's `SmsHardwareProfileIdentity` does not identify the cartridge mapper.

## 6. Accepted software-modeled slice — owner authorization 2026-12-24

Under ADR-0012 and the owner authorization in the project decision record, Option C is accepted for the exact software compatibility profile `SMS1_NTSC_JAPAN`. This does not accept or complete the nine-field physical identity and does not identify a physical mapper chip.

The admitted mapper slice is deliberately narrow:

- explicit caller-selected Sega mapper model, `SegaMapperRevision::Standard` only;
- expansion and BIOS slots disabled, card slot disabled, cartridge slot selected;
- explicit initial banks/control; active control must be zero;
- `FFFC` accepts only value zero; all nonzero control values remain blocked;
- `FFFD–FFFF` update the three Standard-model bank latches;
- no SRAM, external RAM, ROM write-protect, BIOS mapper or `BankShift512K`;
- mapper and optional system-RAM mirror are committed by one `SmsMemory` operation and one bus receipt/effect ID at the software `MemoryWriteWrDeassert` completion boundary;
- stale authorization blocks before CHRONOS advances; ambiguous commit failure faults the bridge and is not automatically replayed;
- mapper writes are not snapshot/replay serializable in this slice; reversibility remains UNKNOWN.

The admitted VDP I/O slice is:

- exact low-byte `$BE` data port read/write and `$BF` control port write; high-byte ignore is an explicit software decode choice, not a physical decode claim;
- `$BF` control writes that select unsupported register indices 11–15 remain blocked;
- `$BF` status reads remain blocked because the semantic known-bit mask is not an electrical bus-drive mask and lower bus behavior is UNKNOWN;
- read/write effects are staged/committed at the existing inferred software I/O boundaries, with one effect receipt per operation.

The admitted system-RAM control slice is:

- exact low-byte port `$3E` under the explicitly selected `SMS1_NTSC_JAPAN` software-compatibility profile; upper-byte ignore is a software decode choice, not a physical decode claim;
- only bit 4 may differ from the current `MemoryControl` value; all other bits must remain unchanged;
- bit 4 set disables system RAM and bit 4 clear enables system RAM (active-low software behavior);
- the state change is committed at `IoWriteOperationCompletion` with one bus receipt/effect ID;
- writes changing any other bit, other ports, other profiles, and all other port `$3E` effects remain `BlockUnresolved` before CHRONOS advances;
- this is an `OBSERVATION`/software-compatibility contract, not evidence of physical I/O decode, electrical behavior, `/WR` edge, sub-T-state timing, or console identity.

The normative operation list, evidence digest, identity boundary and required tests are in `docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md`.

## 7. Negative requirements outside the admitted slice

The owner authorization does not admit any behavior beyond the exact software-modeled operations above:

- do not claim a physical mapper chip, board revision or silicon identity from the selected software mapper model;
- do not infer mapper kind/revision from ROM length, header, title, region or file extension;
- do not treat the console's `SmsHardwareProfileIdentity` as cartridge mapper identity;
- do not enable nonzero FFFC control bits, SRAM, SRAM bank selection, external-RAM mapping, ROM write-protect or `BankShift512K` by approximation;
- do not admit port `$3E` bits other than the exact bit-4 transition relative to current `MemoryControl`, nor infer physical decode/electrical behavior or other port effects;
- do not promote `MemoryWriteWrDeassert` to a physical edge;
- do not claim snapshot/replay or reversibility for mapper effects in this slice;
- do not admit VDP mirror port families or status-port electrical bus drive;
- do not bypass opaque software-compatibility authorization for VDP I/O, CHRONOS ordering, staged reads or exactly-once transaction receipts;
- preserve `BlockUnresolved` for all unsupported operations;
- do not version ROM or BIOS files.

## 8. Source traceability and evidence classes

| Source | Classification | Limit |
|---|---|---|
| Repository code at baseline SHA | FACT | Software implementation only |
| SMS Power — Mappers | OBSERVATION | Community technical reference; revision differences and reset caveats remain |
| SMS Power — SMS Paging Chips | OBSERVATION | Explicitly work-in-progress inventory |
| SMSReader — Overview | OBSERVATION | Reader/writer compatibility description, not a full silicon spec |
| SMS Power forum — 315-5235 info | OBSERVATION | Experiment author explicitly notes uncertain bit interpretations |
| SMS Power forum — official FFFC documentation discussion | OBSERVATION | Reproduced official documentation is partly unreadable; interpretations differ |

References:
- https://www.smspower.org/Development/Mappers
- https://www.smspower.org/Development/SMSPagingChips
- https://www.smspower.org/Development/SMSReader-Overview
- https://www.smspower.org/Development/GettingStarted
- https://www.smspower.org/forums/1729-3155235Info
- https://www.smspower.org/forums/6807-OffficalSMSDocumentationOfMapperRegisterFffc

## 9. Owner decisions — accepted scope and preserved physical UNKNOWNs

The owner decision of 2026-12-24, recorded in ADR-0012, accepts Option C and authorizes the following software-modeled compatibility scope. This table does not alter the physical identity contract.

| Decision | Accepted software-model decision | Physical/hardware disposition |
|---|---|---|
| Mapper identity authority | C: separate software compatibility profile from optional physical identity | Nine physical identity fields remain unchanged and UNKNOWN where unevidenced |
| Mapper profile fields | Explicit `SegaMapperRevision::Standard`, slots 0–2, three bank latches; no shift/SRAM/external-RAM capability in this slice | No chip/part number or board revision claim |
| Slot selection | Expansion/BIOS/card slots disabled and cartridge slot selected | Software memory-control precondition, not a physical decode claim |
| Initial state | Caller-supplied deterministic banks and control; current control must be zero for admitted writes | Not a hardware reset claim |
| First write scope | `FFFC–FFFF` under the Standard software model | Only FFFC=0 and FFFD–FFFF bank-latch writes admitted |
| FFFC | Admit only value zero; nonzero values block | D7/D6/D5/D4/D3/D2 and optional shift behavior remain UNKNOWN/unsupported |
| Commit boundary | Reuse `MemoryWriteWrDeassert` strictly as software transaction completion boundary | Not a physical /WR edge |
| Effect receipt | One bus receipt/effect ID covers mapper state and optional RAM mirror in one `SmsMemory` operation | No physical atomicity claim |
| Replay/snapshot | Keep mapper effect non-replayable until versioned machine snapshot includes mapper state/provenance | No snapshot/replay guarantee |
| Reversibility | Retain UNKNOWN | No rollback claim |
| SRAM/ROM write | Defer | OUT OF SCOPE |
| System-RAM control port `$3E` | Admit only bit-4 change relative to current `MemoryControl` for `SMS1_NTSC_JAPAN`; set disables RAM, clear enables RAM; one receipt at `IoWriteOperationCompletion` | OBSERVATION/software compatibility only; physical decode, electrical behavior, other bits/effects and physical timing remain UNKNOWN/BLOCKED |

The PR2 VDP I/O admission is likewise software-modeled: canonical low-byte `$BE/$BF` only; `$BE` data read/write and `$BF` control write are admitted within the contract; `$BF` status read and mirrored ports remain blocked.

The PR #2112 system-RAM control extension is also software-modeled and limited to low-byte port `$3E`, bit 4 only, relative to current `MemoryControl`. Set disables system RAM; clear enables it. Other control-bit changes and all other port effects remain blocked. The operation commits once at `IoWriteOperationCompletion`; physical decode and cycle timing remain UNKNOWN.

The earlier “NOT ACCEPTED” candidate and “no implementation is authorized” statements in this document are superseded only for the exact scope above by ADR-0012 and the owner-authorized software compatibility record. All negative requirements outside that scope remain active.

## 10. Gate state

G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. This document promotes no gate and makes no gameplay, mapper hardware, reset, electrical-edge or microtiming claim.


## Addendum — owner-authorized `$3E` I/O enable and `$3F` controller control (2026-12-27)

This addendum extends the accepted software-compatibility scope for `SMS1_NTSC_JAPAN` only. It supersedes the earlier statement that `$3E` bit 2 and `$3F` writes remain outside the admitted operation set; it does not modify the nine-field physical device identity contract.

- **Owner authorization:** the 2026-12-27 sprint instruction explicitly admits the `$3E` RAM/I/O control operation and `$3F` controller-port control operation for the selected software profile. This is a software-compatibility contract, not a claim about every SMS1 board revision.
- **`$3E` decode:** even mirrors `$00–$3E`, address-line mask A7/A6/A0 (`0xC1`). The single authorized operation permits changing only bit 4 (System RAM enable) and bit 2 (controller/I/O visibility), relative to the current value. Both are active-low in the selected model. Slot, BIOS, expansion and other/reserved bit changes remain `BlockUnresolved`. `$3E` readback is not admitted.
- **`$3F` decode:** odd mirrors `$01–$3F`, same A7/A6/A0 decode. The complete byte is stored in the machine's controller-port output/direction latch at `IoWriteOperationCompletion`. No `$3F` read operation is added. The register is already represented in the machine snapshot.
- **TR/TH software mapping (OBSERVATION):** TR1 direction/output = bits 0/4; TH1 = 1/5; TR2 = 2/6; TH2 = 3/7. The machine tests exercise the mapping through Z80 `OUT ($3F),A` and `IN A,($DC/$DD)` instructions. The source basis is the SMS Power Peripheral Ports material and the cited 315-5216 logic recreation; the Sega Mark III manual's abbreviated latch/gun table is kept as a separate scope and is not silently generalized to SMS1 Japan.
- **Japanese TH readback (OBSERVATION/software compatibility):** for the admitted `SMS1_NTSC_JAPAN` profile, when either TH line is configured as output, the corresponding `$DD` read bit is low regardless of the programmed output level. This is not proof of a physical board/ASIC revision. Idle TH input values remain the controller model's software default; no external TH input/lightgun edge is claimed.
- **Effect of bit 2:** the current operation gates visibility of `$DC/$DD` controller reads. VDP Data/Control mirrors and VCounter are a separate, narrow software-profile admission recorded in the 2026-12-27 VDP addendum/PR #2187 candidate; this does not admit Status or HCounter reads.
- **Fail-closed boundaries:** SRAM, external RAM, ROM write-enable, other mapper bits, `$BF` Status-read electrical drive mask and mirrors, `$7F` HCounter read and mirrors, and external TH/lightgun edges remain unresolved. `$7E` VCounter is admitted only as a line-level NTSC-192 software-profile read; VDP Data/Control A7/A6/A0 mirrors are separately admitted by PR #2187 candidate.
- **Current implementation:** PR #2186 MERGED as `11722b870cd5c721c870297c59213e13783cdaed`; PR CI #52187961632 SUCCESS; post-merge CI #52188301759 SUCCESS on the exact main SHA. The earlier operation-ID fixture failure and rustfmt-only failure remain in PR history; the admitted scope remains limited to the named `$3E/$3F` operations.

The new `$3E/$3F` authorization does not close G1–G7 globally and does not establish SRAM, cartridge-RAM, writable-ROM, physical timing, or gameplay acceptance.
