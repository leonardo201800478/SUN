> **Atualização de estado — 30/12/2026 (PR #2243):** o desktop integrou scan/persistência de firmware, seleção de console/região e boot BIOS-only. A integração é host/software-level; não significa que um perfil físico SMS foi aprovado/registrado nem que todos os BIOS tenham mapping/boot verificados. O caminho `WithCatalogBios` de compatibilidade e o contrato `BootPlan::FirmwareFirst` de fidelidade física permanecem conceitos distintos. Ver [FIRMWARE_BOOT_001_SMS.md](FIRMWARE_BOOT_001_SMS.md) e [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md).

---

# BOOT-PROFILE-001 — fail-closed SMS physical profile and firmware policy

**Status:** host-side policy contract implemented; no physical SMS profile is approved or registered by this change
**Date:** 2026-12-21
**Scope:** SUN V2, SMS firmware selection
**Related:** FIRMWARE-001, BOOT-001, MEDIA-001, SMS-MEM-002, SMS-IO-001, SMS-IRQ-001, SMS-TIME-001

## 1. Purpose and boundary

This contract separates an evidence-backed physical console identity from software metadata and firmware content identity. It defines how a validated firmware image may be selected for an explicitly accepted physical profile.

The desktop `SmsRuntimeBootMode::WithCatalogBios` path is a separate **software-compatibility boot contract** under `SMS1_NTSC_JAPAN`, as authorized by ADR-0012. It uses the catalog's explicit mapping only when that mapping is not `Unresolved`, but does not produce `BootPlan::FirmwareFirst`, register/accept a physical profile, or promote `IdentityOnly` / `MappingDocumentedBootUnverified` to boot-verified evidence. The explicit compatibility bypass is a separate user-selected option and is never an automatic fallback. This software path must not be described as physical fidelity boot.

It is a host-side decision contract only. It does not implement or authorize:
- BIOS visibility, slot arbitration, cartridge mapping, or memory-map precedence;
- reset register values, reset vector behavior, or power-on RAM state;
- mapper writes, production I/O, IRQ behavior, VDP raster timing, or PSG timing;
- CPU execution, BIOS handoff, firmware game execution, or gameplay.

BootPlan::FirmwareFirst means only that the validated image identity is permitted by the selected profile's explicit allowlist. It is not proof that the firmware can be mapped or executed by SmsMachine.

## 2. Evidence-bearing profile

BootProfile keeps these dimensions separate:

| Field | Meaning |
|---|---|
| profile_id | Stable identity for one physical hardware profile; not a game or ROM header |
| acceptance | Whether the profile identity has been accepted or remains unresolved |
| model | Physical model (MasterSystem or MarkIII), or explicit UNKNOWN |
| board_revision | Exact board revision, or UNKNOWN |
| market | Physical market classification, or UNKNOWN |
| video_standard | NTSC, PAL, PAL-M, or UNKNOWN |
| firmware_presence | Required, Absent, or UNKNOWN for this exact profile |
| accepted_firmware | Exact accepted firmware descriptor ID + size + SHA-256 identities |
| evidence_reference | Provenance reference supporting the profile record |

Unknown fields remain UNKNOWN. A fidelity plan requires known physical model, board revision, market, video standard and firmware-presence status; `FirmwareMarket::Unknown` is also blocking. An accepted label does not override missing profile dimensions. No field is inferred from filenames, cartridge headers, DAT names, software market labels, image size, or a neighboring console revision.

A profile with acceptance = Unresolved cannot produce a boot plan. This is true even if a candidate firmware hash is known.

The current change registers no real console profile. Unit tests construct synthetic profiles only.

## 3. Resolution policy

resolve_boot_plan accepts a profile, an optional already validated FirmwareImage, and an explicit policy.

| Profile state | Candidate | Policy | Result |
|---|---|---|---|
| Unresolved profile | Any | Any | Blocked: ProfileUnresolved |
| Unknown physical model | Any | Any | Blocked: PhysicalModelUnknown |
| Unknown board revision | Any | Any | Blocked: BoardRevisionUnknown |
| Unknown or UNKNOWN market | Any | Any | Blocked: MarketUnknown |
| Unknown video standard | Any | Any | Blocked: VideoStandardUnknown |
| Firmware presence UNKNOWN | Any | Any | Blocked: FirmwarePresenceUnknown |
| Firmware required | None | Fidelity | Blocked: RequiredFirmwareMissing |
| Firmware required, empty allowlist | Valid image | Fidelity | Blocked: RequiredFirmwareAllowlistEmpty |
| Firmware required, image not allowlisted | Valid image | Fidelity | Blocked: FirmwareIdentityNotAccepted |
| Firmware required, exact allowlisted Master System image | Valid image | Fidelity | FirmwareFirst plan |
| Firmware required | None or any image | Explicit compatibility bypass | ExplicitCompatibilityFirmwareBypass plan |
| Firmware absent | None | Fidelity or compatibility | NativeFirmwareless plan |
| Firmware absent | Any firmware image | Any | Blocked: FirmwareUnexpectedForFirmwarelessProfile |

The compatibility bypass is a deliberate non-fidelity policy. It is not selected automatically and means only that native firmware is bypassed; this resolver has no cartridge argument and does not select a game or claim that a direct game boot is executable.

A firmware-less profile cannot carry a firmware allowlist. Per the accepted FIRMWARE-001 / BOOT-001 decision, Mark III is a BIOS-less physical model and cannot declare native firmware as Required. A profile with unknown physical model or unknown firmware presence remains blocked. Other model/profile declarations must follow the accepted physical evidence; no BIOS presence is inferred from software headers or market labels.

## 4. Compatibility is explicit

The profile's `accepted_firmware` list is the only compatibility grant used by this resolver. Each entry binds the firmware descriptor ID, exact expected size and exact SHA-256. All three must match the already validated `FirmwareImage` descriptor. A matching ID with a different size or digest is rejected. Entries must be populated only from accepted evidence for that exact physical profile.

The following are not compatibility evidence:
- a matching region string;
- a matching cartridge header;
- a matching filename or extension;
- a matching size without exact validated content identity;
- a mapping note in the firmware catalogue that is marked boot-unverified;
- a result from another board revision without an accepted equivalence decision.

No current catalog entry is automatically added to any profile allowlist. In particular, firmware catalogue mapping metadata remains descriptive and does not authorize runtime mapping.

## 5. Deterministic fail-closed outcomes

The resolver returns a pure BootPlan with explicit block reasons. It does not mutate the profile or image, access storage, inspect the filesystem, infer missing values, or touch emulated state.

The caller must construct FirmwareImage through the existing size + SHA-256 validation path before resolution. A filename or unvalidated byte vector is not accepted by the resolver.

## 6. Tests and acceptance

Synthetic tests cover:
- exact allowlisted firmware ID + size + SHA-256 identity;
- same descriptor ID with a different SHA-256 or expected size is rejected;
- unresolved profile;
- unknown physical model;
- unknown firmware presence;
- missing required firmware;
- empty allowlist;
- incompatible firmware identity;
- Mark III native firmware-less path;
- Mark III cannot declare native firmware as Required;
- accepted profile with unknown board revision, market, or video standard remains blocked;
- unexpected firmware on a firmware-less profile;
- explicit compatibility bypass;
- empty board revision, empty firmware IDs and zero-sized firmware identities are rejected as malformed profile metadata.

These tests validate host-side policy only. They do not validate a physical console, BIOS mapping, reset, memory arbitration, bus effects, timing, or gameplay.

## 7. Evidence classification and current limits

- FACT: PR #1941 integrated immutable firmware and cartridge host-side image acquisition and identity validation.
- FACT: current SmsMachine is not wired to BootProfile, FirmwareImage, BootPlan, or a BIOS-first reset path.
- FACT: the accepted FIRMWARE-001 / BOOT-001 decision identifies Mark III as BIOS-less; the contract rejects a Mark III profile that requires native firmware.
- OBSERVATION: all profiles in this module's tests are synthetic and use synthetic firmware bytes. The Japanese MK-2000 / M4J MAIN 837-6418 is documented as a revision-level candidate (board 171-5541, I/O 315-5297, VDP 315-5124, BIOS association MPR-11124 v2.1), but its dossier reports 0/9 fields admitted for a concrete physical unit; it is not a production profile.
- UNKNOWN: concrete-unit identity/admission for the MK-2000 candidate, internal silicon revision, board-specific clock profile, active BIOS state in a concrete session, BIOS-presence matrix for other BIOS-equipped SMS board revisions, per-board firmware allowlists, reset state, BIOS slot precedence, and BIOS memory mapping remain unapproved.

No gate is promoted. BlockUnresolved, serial CHRONOS authority, and all UNKNOWNs remain mandatory. SMS-MEM-002 remains the blocker for firmware/cartridge visibility and mapper effects; SMS-IO-001, SMS-IRQ-001, and SMS-TIME-001 remain separate blockers for their respective behavior.
