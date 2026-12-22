# SMS-MEM-002 — Sega mapper write admission matrix

**Status:** OPEN / BLOCKED — no integrated mapper write is admitted.
**Baseline:** `main` `f0301eb7cb138b1c34c94b5037c1d7b541577e0a`.
**Scope:** Sega mapper register writes `FFFC–FFFF`, ROM bank selection, SRAM/RAM mapping, provenance, commit effects and replay.
**Disposition:** evidence and admission matrix only. No runtime behavior, mapper registry, ROM/BIOS, or gate change.

> This document distinguishes a component model from an integrated machine capability. The fact that `SmsMemory` can apply a mapper write does not authorize `SmsMachine` to advance a Z80 write to that address.

## 1. Executive disposition

1. **FACT — component model:** `SmsMemory::write` models `FFFC–FFFF` mapper-register effects and the internal-RAM mirror when enabled.
2. **FACT — integrated machine:** `SmsMachine::step_tstate_internal` admits enabled system-RAM writes only in `C000–FFFB`. Mapper-register writes `FFFC–FFFF` remain `BlockUnresolved(MemoryWriteTargetUnresolved)` before the next grant/time advance.
3. **FACT — model identity limitation:** `SegaMapperRevision::{Standard, BankShift512K}` is a caller-selected software-model enum. It is not a physical chip part number, mapper provenance record, or proof of a cartridge's installed silicon.
4. **OBSERVATION — public technical sources:** Sega mapper revisions differ in bank width and optional RAM/ROM-write features. The SMS Power chip inventory is explicitly work-in-progress; forum experiments contain unresolved bit interpretations.
5. **UNKNOWN/BLOCKED:** cartridge mapper identity/provenance, per-chip bank masks, FFFC control semantics outside the currently modeled bank shift, SRAM, ROM write-protect, mapper-specific receipt/replay/reversibility, and admission into `SmsMachine`.

**Immediate decision:** preserve `BlockUnresolved`. Do not alter `SmsMachine` or populate a mapper-write registry until the owner accepts the required contract decisions in §9.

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

### 2.4 Integrated machine preflight

`SmsMachine::step_tstate_internal` checks a `MemoryWrite` before requesting/committing its grant:

- the system-RAM write path must be enabled;
- address must be within `C000–FFFB`;
- system RAM must be enabled;
- the existing T3 write requires the declared commit boundary.

Addresses `FFFC–FFFF` exceed `SYSTEM_RAM_MIRROR_END = FFFB` and return `BlockUnresolved(MemoryWriteTargetUnresolved)` before time advances. Test `mapper_register_write_is_blocked_before_time_advance` exercises `FFFC`; the range predicate covers all four addresses.

The existing `MemoryWriteWrDeassert` / `commit_write_infallible` receipt path applies to the admitted system-RAM effect. It is not automatically a mapper-write contract.

### 2.5 Component integration test is not machine admission

`crates/sms-memory/tests/z80_memory_integration.rs::z80_commits_mapper_register_write_at_wr_deassertion` runs a bridge/adapter + `SmsMemory` fixture and verifies a bank-register effect and RAM mirror.

It does **not** call the integrated `SmsMachine` path and does not override the machine's explicit `BlockUnresolved` guard. Keep these two claims separate.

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
| Preflight before grant | Integrated machine rejects `FFFC–FFFF` before time advance | PASS for fail-closed behavior |
| Mapper write commit in component | `SmsMemory::write` mutates mapper and optionally RAM mirror synchronously | Component only |
| Machine-level mapper commit receipt | No admitted path; machine blocks before commit | MISSING |
| Exactly-once terminal retry | Existing ledger receipt path is used for enabled system RAM; no mapper effect is committed by `SmsMachine` | NOT ESTABLISHED for mapper |
| Mapper + RAM mirror atomicity | One component call updates both sequentially; no accepted transaction-level mapper receipt/atomicity contract | UNKNOWN |
| Snapshot/replay | No mapper-specific snapshot/restore contract is exposed by the current `SmsMemory` API | UNKNOWN |
| Reversibility | Existing RAM effect records `EffectReversibility::Unknown`; no mapper-specific disposition | UNKNOWN |
| Failure after partial side effect | No accepted mapper effect/rollback protocol in the integrated machine | UNKNOWN |

The name `MemoryWriteWrDeassert` is an existing software transaction boundary for system RAM. It is not a physical /WR edge or a universal permission to commit a different device effect.

Before mapper admission, the contract must define:
- whether the mapper state change and RAM-mirror byte are one atomic effect with one receipt;
- deterministic effect identity and exact retry/conflict semantics;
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

## 6. Candidate first slice — NOT ACCEPTED

A possible future first increment, only after explicit contract acceptance, is:

**ROM-only bank selection at `FFFD–FFFF` for one explicit cartridge mapper profile**, with:
- accepted profile/provenance and exact slot/bank-width capability;
- explicit initial control/banks, with no inferred reset;
- no SRAM, no external RAM mapping, no ROM write path;
- fixed first 1 KiB behavior and RAM-mirror semantics tested;
- a machine-level preflight and typed effect receipt;
- exactly-once/retry and snapshot/replay behavior specified;
- unsupported mapper/control features remaining blocked.

`FFFC` is excluded from this candidate until its control-bit semantics and supported profile are accepted. If the selected software workload requires FFFC writes, this narrow slice is insufficient; do not claim gameplay compatibility.

A separate candidate could later admit only the D1–D0 bank-shift function for a verified 512 KiB-capable mapper profile, but this requires explicit acceptance of the physical/software profile relationship and must reject unsupported FFFC bits. No such authorization is implied here.

## 7. Negative requirements

Until the matrix is accepted and implemented under a separate reviewed PR:

- keep `SmsMachine` mapper writes `BlockUnresolved`;
- do not enable `FFFC–FFFF` writes by changing only the address range check;
- do not infer mapper revision from ROM length, header, title, region or console model;
- do not equate `SmsHardwareProfileIdentity` with cartridge mapper identity;
- do not assume FFFC bits D7/D6/D5/D4/D3/D2 are inert or fully modeled;
- do not implement SRAM, SRAM bank selection, external-RAM mapping or ROM write-protect by approximation;
- do not treat a bridge component fixture as machine-level admission;
- do not promote `MemoryWriteWrDeassert` to a physical edge;
- do not claim mapper exactly-once, atomicity, reversibility or replay without a receipt/state contract;
- preserve `EffectReversibility::Unknown`, determinism and `BlockUnresolved`;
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

## 9. Owner decisions required before implementation

| Decision | Alternatives | Current status |
|---|---|---|
| Mapper identity authority | A: software-selected mapper profile bound to ROM metadata; B: require physical chip/board provenance; C: separate software compatibility profile from optional physical identity | OPEN |
| Mapper profile fields | chip/part number, supported slots, significant bank bits, SRAM capability, bank-shift capability, reset policy | OPEN |
| Initial state | caller-supplied deterministic state vs source-backed per-chip reset state; never universalize | Caller-supplied in code; hardware policy OPEN |
| First write scope | FFFD–FFFF ROM-only; or no mapper writes until FFFC fully modeled | OPEN |
| FFFC | keep wholly blocked; or separately admit a strict D1–D0-only operation with all other bits rejected and a proven profile | OPEN |
| Commit boundary | reuse `MemoryWriteWrDeassert` strictly as a software transaction completion boundary, or define a mapper-specific boundary | OPEN |
| Effect receipt | one receipt for mapper state + RAM mirror, with deterministic effect ID and conflict semantics | OPEN |
| Replay/snapshot | include mapper state, RAM mirror and provenance in a versioned snapshot, or keep effect non-replayable | OPEN |
| Reversibility | retain UNKNOWN until an actual rollback contract exists | REQUIRED |
| SRAM/ROM write | defer entirely or define separate future contracts | OUT OF SCOPE for candidate first slice |

**No implementation is authorized by this matrix.** The owner must explicitly accept or reject the identity model, first write scope, commit/effect contract and replay disposition. Until then, SMS-MEM-002 remains OPEN/BLOCKED and `SmsMachine` stays fail-closed.

## 10. Gate state

G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. This document promotes no gate and makes no gameplay, mapper hardware, reset, electrical-edge or microtiming claim.
