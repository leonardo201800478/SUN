# BOOT-PROFILE-001 — fail-closed SMS physical profile and firmware policy

**Status:** host-side policy contract implemented; no physical SMS profile is approved or registered by this change
**Date:** 2026-12-21
**Scope:** SUN V2, SMS firmware selection
**Related:** FIRMWARE-001, BOOT-001, MEDIA-001, SMS-MEM-002, SMS-IO-001, SMS-IRQ-001, SMS-TIME-001

## 1. Purpose and boundary

This contract separates an evidence-backed physical console identity from software metadata and firmware content identity. It defines how a validated firmware image may be selected for an explicitly accepted physical profile.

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
| accepted_firmware_ids | Explicit firmware descriptor IDs accepted for this profile |
| evidence_reference | Provenance reference supporting the profile record |

Unknown fields remain UNKNOWN. No field is inferred from filenames, cartridge headers, DAT names, software market labels, image size, or a neighboring console revision.

A profile with acceptance = Unresolved cannot produce a boot plan. This is true even if a candidate firmware hash is known.

The current change registers no real console profile. Unit tests construct synthetic profiles only.

## 3. Resolution policy

resolve_boot_plan accepts a profile, an optional already validated FirmwareImage, and an explicit policy.

| Profile state | Candidate | Policy | Result |
|---|---|---|---|
| Unresolved profile | Any | Any | Blocked: ProfileUnresolved |
| Unknown physical model | Any | Any | Blocked: PhysicalModelUnknown |
| Firmware presence UNKNOWN | Any | Any | Blocked: FirmwarePresenceUnknown |
| Firmware required | None | Fidelity | Blocked: RequiredFirmwareMissing |
| Firmware required, empty allowlist | Valid image | Fidelity | Blocked: RequiredFirmwareAllowlistEmpty |
| Firmware required, image not allowlisted | Valid image | Fidelity | Blocked: FirmwareIdentityNotAccepted |
| Firmware required, exact allowlisted Master System image | Valid image | Fidelity | FirmwareFirst plan |
| Firmware required | None or any image | Explicit compatibility bypass | ExplicitCompatibilityDirectBoot plan |
| Firmware absent | None | Fidelity or compatibility | NativeFirmwareless plan |
| Firmware absent | Any firmware image | Any | Blocked: FirmwareUnexpectedForFirmwarelessProfile |

The compatibility bypass is a deliberate non-fidelity policy. It is not selected automatically and does not claim BIOS execution.

A firmware-less profile cannot carry a firmware allowlist. Firmware presence is not inferred from the physical model name: a Mark III profile with no accepted board-specific evidence remains UNKNOWN and is blocked. A profile may declare firmware Absent or Required only when that exact profile's evidence supports the declaration. The current firmware descriptor model is Master System; no Mark III firmware compatibility is asserted by this contract.

## 4. Compatibility is explicit

The profile's accepted_firmware_ids list is the only compatibility grant used by this resolver. It must be populated only from accepted evidence for that exact physical profile.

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
- exact allowlisted firmware identity;
- unresolved profile;
- unknown physical model;
- unknown firmware presence;
- missing required firmware;
- empty allowlist;
- incompatible firmware identity;
- explicitly declared firmware-less profile native path (synthetic test only);
- Mark III profile with UNKNOWN firmware presence remains blocked;
- Mark III firmware is selectable only when an exact profile allowlist explicitly accepts the image;
- unexpected firmware on a firmware-less profile;
- explicit compatibility bypass;
- Mark III firmware presence UNKNOWN remains blocked unless the profile is explicitly evidence-backed;
- Mark III firmware selection requires an explicit exact firmware allowlist.

These tests validate host-side policy only. They do not validate a physical console, BIOS mapping, reset, memory arbitration, bus effects, timing, or gameplay.

## 7. Evidence classification and current limits

- FACT: PR #1941 integrated immutable firmware and cartridge host-side image acquisition and identity validation.
- FACT: current SmsMachine is not wired to BootProfile, FirmwareImage, BootPlan, or a BIOS-first reset path.
- FACT: no universal Mark III firmware-presence rule is asserted by this contract; profile-specific evidence is required.
- OBSERVATION: all profiles in this module's tests are synthetic and use synthetic firmware bytes.
- UNKNOWN: no exact physical SMS board profile, board revision, BIOS-presence matrix (including Mark III revisions), per-board firmware allowlist, reset state, BIOS slot precedence, or BIOS memory mapping is approved here.

No gate is promoted. BlockUnresolved, serial CHRONOS authority, and all UNKNOWNs remain mandatory. SMS-MEM-002 remains the blocker for firmware/cartridge visibility and mapper effects; SMS-IO-001, SMS-IRQ-001, and SMS-TIME-001 remain separate blockers for their respective behavior.
