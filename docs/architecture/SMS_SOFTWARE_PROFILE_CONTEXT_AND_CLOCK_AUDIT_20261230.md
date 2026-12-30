# SMS software-profile context and clock audit

**Date:** 30/12/2026  
**Code baseline:** main after PR #2244, with documentation-only PR #2245 merged; baseline SHA `08183570a31a9e1313272566b73561b952dc3096`.  
**Classification:** FACT / INFERENCE / UNKNOWN  
**Status:** BLOCKED FOR DISTINCT PROFILE I/O ISOLATION — code follow-up required.  
**Scope:** `SmsSoftwareProfile`, `SmsRuntimeSession`, `SmsMachineContext` and the SMS1 software-compatibility I/O registry.

## 1. Executive finding

The desktop exposes SMS1/SMS2 and regional software-profile choices, and the runtime uses profile fields for VDP part number, video region and display height. However, the current session/context construction does not preserve the selected profile identity. It hardcodes the SMS1 Japan/NTSC profile identity and device-model identity for every profile. Consequently, the SMS1 software-compatibility predicate can be satisfied by sessions selected as SMS2, Export, Brazil/PAL-M or Europe/PAL.

This is a profile-isolation risk. It means the existence of selectable SMS2/regional profiles must not be described as proof that each has an independently authorized I/O contract. The issue is not evidence that the physical hardware is SMS1; it is a software-context identity mismatch.

## 2. Direct code observations

### FACT — profile fields and identity conversion

File: `crates/sms-machine/src/software_profile.rs`

- `SmsSoftwareProfile` stores a distinct `id`, revision, contract revision, console model, market, VDP region and display height.
- `vdp_part_number()` selects 315-5124 for Master System 1 and 315-5246 for Master System 2.
- `profile_identity()` currently constructs `ProfileIdentity::new("sms1-ntsc-japan", self.revision, self.contract_revision)` rather than using `self.id`.

### FACT — session context identity

File: `crates/sms-runtime/src/session.rs`

- `SmsRuntimeSession::new` receives a `SmsSoftwareProfile`.
- It obtains `profile_identity` from the profile method above.
- It constructs `DeviceModelIdentity::new("sms1-ntsc-japan", ...)` unconditionally, rather than using the selected profile's ID.
- It does use `profile.video_region()` and `profile.display_height()` for raster cursor construction, and uses the profile's VDP part number in the machine setup.

### FACT — SMS1 compatibility predicate

File: `crates/sms-machine/src/lib.rs`

`compute_is_sms1_software_compatibility_context` checks the context profile against `SMS1_NTSC_JAPAN.profile_identity()`, the device-model contract identity against the SMS1 model, unresolved physical identity, and absence of an admitted physical SMS profile.

Because the session constructor supplies the SMS1 profile/model identifiers for every software profile, the predicate does not distinguish those selected profiles at this boundary.

### FACT — registry selectors

File: `crates/device-contracts/src/lib.rs`

The separate software-compatibility I/O registry selectors are explicitly bound to `SMS1_COMPATIBILITY_PROFILE` and `SMS1_COMPATIBILITY_MODEL`. The physical nine-field registry remains separate and empty.

### FACT — profile contract version versus evidence-record revision

- The runtime software profile and `SMS1_COMPATIBILITY_PROFILE` use profile contract version 1.
- The PSG I/O evidence record carries source revision `SMS1-PSG-IO-20261227-r2`.
- The PSG compatibility document's previous header called this “profile contract revision 2”; it has been clarified to “evidence-record revision r2” so it does not imply that the runtime `ProfileIdentity` contract version is 2.

## 3. Inference and risk

**INFERENCE — cross-profile authorization risk:** a session selected as SMS2 or another market/region may satisfy the SMS1 software-compatibility context predicate because its context identity is hardcoded to SMS1. That can make SMS1-only I/O records resolvable in a context that the UI/profile layer presents as another profile.

This is not an assertion that all SMS2 hardware behavior differs from SMS1. It is a finding that the current software identity boundary does not preserve the distinction required to prove which profile contract is active.

**UNKNOWN — clock equivalence:** `SmsRuntimeSession::new` currently constructs its `ClockDomain` using `SMS1_NTSC_TICKS_PER_TSTATE` for every software profile. `SmsSoftwareProfile` has no explicit clock-profile field. This is direct code observation; whether the same integer ratio is valid across NTSC, PAL and PAL-M must be established by the temporal contract. Do not infer physical frequencies or change ratios without accepted evidence.

## 4. Required code follow-up

1. Preserve the selected profile ID in both `ProfileIdentity` and `DeviceModelIdentity`; do not hardcode SMS1 identifiers for all profiles.
2. Keep the existing SMS1 I/O registry resolvable only for the exact `SMS1_NTSC_JAPAN` context.
3. Keep SMS2, Export, Brazil/PAL-M and Europe/PAL I/O fail-closed until each required operation is explicitly admitted by a separate contract or a reviewed common contract.
4. Add discriminating tests proving that non-SMS1 contexts cannot resolve SMS1-only PSG, VDP, mapper or controller authorization records.
5. Introduce an explicit clock-profile contract or document accepted proof that the same CHRONOS ratio applies across profiles. Tests must cover NTSC/PAL/PAL-M frame/raster progression and partition invariance without inventing physical timing.

## 5. Acceptance criteria

| Check | Required result |
|---|---|
| Profile identity round-trip | Each profile retains its own ID/revision |
| SMS1_NTSC_JAPAN I/O | Existing admitted operations continue to PASS |
| SMS2 I/O against SMS1 registry | BLOCKED |
| SMS1 Export / Brazil / Europe I/O against SMS1-only registry | BLOCKED unless separately authorized |
| Physical identity | Remains UNKNOWN unless nine-field evidence is accepted |
| Clock profile | Explicit, evidence-backed and deterministic; no unsupported ratio inference |
| Replay/partition | Identical state under equivalent CHRONOS partitioning for each admitted profile |

## 6. Scope boundary

This audit does not modify code or change any accepted ADR. It does not revoke the VDP 315-5246 software renderer, UI profile choices, firmware scan or BIOS-only boot path. It narrows what may be claimed about profile-specific I/O authorization and clock fidelity until the context identity is corrected and clock evidence is documented.

Related sources:
- `docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md`
- `docs/compatibility/SMS1_PSG_IO_COMPATIBILITY_20261227.md`
- `docs/sms/SMS_IO_DECODE_EVIDENCE.md`
- `docs/architecture/HARDWARE_PROFILE_AND_REVISION_MATRIX.md`
- `OPERATIONAL_STATE_20261230.md`
