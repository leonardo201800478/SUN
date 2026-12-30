> **Atualização de estado — 30/12/2026 (PR #2243):** o desktop agora integra seleção/scan de firmware, preferências de console/região e o caminho BIOS-only descrito na PR #2243. Isso não fecha automaticamente o contrato normativo de boot físico desta especificação: aceitação de identidade física, mapeamento/visibilidade por perfil, reset elétrico, handoff e execução de firmware interno continuam sujeitos às evidências e gates próprios. Diferenciar o caminho de compatibilidade por software `SMS1_NTSC_JAPAN` de boot de fidelidade física. Consulte [BOOT_PROFILE_001_SMS.md](BOOT_PROFILE_001_SMS.md) e [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md).

---

# FIRMWARE-001 / BOOT-001 — SMS firmware-first boot contract

**Status:** decision accepted; immutable firmware image identity/validation foundation is implemented in PR #1941; firmware-first machine boot integration remains pending
**Date:** 2026-12-21
**Scope:** SUN V2, Sega Master System (SMS)
**Branch baseline:** 75c8cf7d5a68ac27977feca57715d215d0dd8ab3
**Related requirements:** MEDIA-001, SMS-MEM-002, SMS-IO-001, SMS-IRQ-001, SMS-TIME-001, SMS-VS-01

## 1. Decision

For SMS hardware profiles whose physical board includes native system firmware (BIOS/OS-ROM), every console power-on/reset begins by executing that firmware. A cartridge, when physically present, is not an alternate reset vector and must not bypass the BIOS. The BIOS itself performs the hardware- and revision-specific startup, slot inspection, validation and handoff. Hardware profiles that genuinely have no BIOS ROM (for example, the Mark III) must reproduce their native hardware-controlled media-selection path; the emulator must not invent a BIOS for them. This distinction is part of machine identity, not a user-facing compatibility shortcut.

The two expected high-level paths are:

    Power-on / reset
           |
           v
    Native SMS BIOS executes
           |
           v
    BIOS performs its own startup and media detection
           |
           +-- cartridge detected and accepted --> BIOS handoff --> cartridge program
           |
           +-- no cartridge ---------------------> BIOS-defined no-media path
                                                      |
                                                      +--> built-in firmware game, if this BIOS contains one
                                                      +--> firmware screen / wait / other native behavior

The second path is not a synthetic fallback. The firmware's own code and the actual selected hardware profile determine what happens. Some BIOS revisions contain an internal game or demonstration; others do not. The emulator must not invent an internal game or assume that every BIOS contains one.

This decision supersedes any older V1-era or exploratory text that says an unidentified SMS ROM must boot directly without BIOS. Such text is not normative for SUN V2 fidelity mode.

## 2. Normative behavior

### 2.1 Fidelity boot

- The selected SMS machine profile identifies the console model, market/region, video standard, board/hardware revision and whether that exact hardware profile contains native BIOS/OS-ROM.
- Reset establishes only the reset state supported by accepted evidence for that exact profile. Unknown physical register values remain UNKNOWN; no convenient zeroing or guessed power-on values are introduced.
- If the selected hardware profile contains BIOS/OS-ROM, the firmware image is mapped as system firmware and the Z80 begins at the reset entry defined by the accepted hardware/firmware contract.
- If the selected hardware profile has no BIOS ROM, the Z80 and media-selection hardware follow the native BIOS-less reset path for that model/revision. Do not fabricate a firmware image or label this real hardware path as compatibility direct boot.
- When present, the BIOS executes through the normal Z80, CHRONOS, bus, memory, VDP, PSG and I/O paths. There is no BIOS HLE and no host-side shortcut that decides which game to launch.
- When a cartridge is present, the BIOS performs only the checks implemented by that exact revision (for example, slot presence, signature/header, checksum or region validation where applicable) and transfers control only according to its observed behavior.
- When no cartridge is present, the BIOS continues its own native no-media path. If that firmware contains an internal game, the game is reached by executing the firmware's own code and memory mapping. Otherwise, preserve its actual screen, wait, error or other behavior.
- Firmware and cartridge remain distinct assets and distinct address-space roles throughout the session.

### 2.2 Missing or invalid firmware

- In fidelity mode, missing, unidentified, corrupt or incompatible firmware is a boot error only when the selected physical hardware profile requires/contains that firmware. Do not silently switch a BIOS-equipped profile to direct cartridge boot.
- For a hardware profile that has no BIOS ROM, the native BIOS-less boot path is the fidelity behavior, not a compatibility mode.
- An optional emulator compatibility mode that bypasses a BIOS on a BIOS-equipped profile must be explicit and clearly identified in configuration and diagnostics. It is not the default and is not evidence of hardware fidelity.
- A firmware candidate must be identified by validated content (cryptographic digest and size) and compatible machine profile. Filename alone is never identity.
- A mismatch must be reported with expected/observed identity. Never silently substitute another region, revision or built-in-game variant.

### 2.3 Built-in firmware games

- An internal game is part of the selected firmware image and is not a CartridgeImage.
- Do not extract it, synthesize a cartridge, patch the BIOS, or jump directly to a presumed internal-game entry point.
- Its CPU instructions, memory reads/writes, video, sound, controls and any slot interactions must occur through the same emulated hardware paths as the rest of the BIOS.
- Tests may use user-supplied local firmware; proprietary BIOS bytes and ROMs must never be committed, uploaded as CI fixtures, or included in artifacts.

## 3. Separate domain objects

The implementation must keep these concepts separate. Names below are contract vocabulary, not a claim that these Rust types already exist.

| Concept | Responsibility | Must not be conflated with |
|---|---|---|
| FirmwareImage | Immutable bytes, validated digest, size and firmware identity | Cartridge, machine profile |
| FirmwareDescriptor | System, model, market/region, revision, variant, known hashes and provenance | Filename or ROM header |
| CartridgeImage | Immutable selected cartridge bytes and validated content identity | Firmware |
| BootProfile | Physical console/model/revision, region/video standard, BIOS presence, firmware selection and boot policy | Software release region |
| MemoryMap | Hardware-backed visibility and precedence of firmware, cartridge, RAM and I/O | Host file loading policy |
| BootOutcome | Observable firmware handoff, built-in path, wait/error or blocked state | GUI guess or ROM metadata heuristic |

The existing SmsSoftwareProfile identifies a software/market/video profile; it is not a physical console identity and cannot alone select a BIOS. A TMR SEGA header is read-only software metadata. It does not establish the board revision, BIOS revision, mapper or physical console region.

## 4. Firmware catalogue and selection

The catalogue must preserve firmware identity at least by SMS model, region/market, revision and built-in-content variant. The documented families to investigate and support include:

- Export/US-Europe v1.3;
- Europe v2.0;
- Japan v2.1;
- US/Europe v2.4 (Hang-On/Safari Hunt);
- US/Europe v3.4 (Hang-On);
- US/Europe v4.4 (Missile Defense 3-D);
- Alex Kidd in Miracle World integrated variants;
- Sonic integrated variant;
- Korea Alex Kidd variant;
- documented prototypes and store-display firmware as separately classified experimental/archive profiles, not silently treated as retail firmware.

This is a catalogue worklist, not a claim that all entries have already been dumped, hash-verified or tested in SUN. Each entry requires authoritative provenance, exact byte size, CRC/SHA-256 where available, behavior notes and compatibility constraints. Unknown hashes, board identities or behavior remain UNKNOWN.

Selection order:

1. Explicit physical machine profile selected by the user or established by accepted hardware evidence.
2. Firmware candidates whose validated content identity and compatibility match that profile.
3. Explicit user choice when multiple candidates remain valid and evidence does not select one.
4. Fail closed when identity is ambiguous or no compatible firmware exists for a BIOS-equipped profile. A BIOS-less profile must resolve to its documented native path, not to a fabricated firmware.

Do not infer a physical region or BIOS solely from a cartridge header. In particular, SMS Export header metadata does not distinguish USA, Europe and Brazil/PAL-M.

## 5. MEDIA-001 — host media lifecycle

Firmware and cartridge loading are host responsibilities; emulated execution is not.

- Read the selected firmware and cartridge fully into process-owned immutable buffers before machine reset/start.
- Validate size, digest and descriptor before constructing the active machine.
- Keep firmware and cartridge buffers alive for the entire emulated session; avoid repeated copies where ownership permits.
- No filesystem, ZIP, network or other storage I/O is allowed in the emulation hot path.
- The Windows file cache is an OS optimization, not a guarantee that bytes remain resident. It does not replace the process-owned buffers.
- If an active image cannot be retained or becomes invalid, stop the session deterministically with a diagnostic. Do not reload silently mid-session or continue with partially available media.
- Firmware and cartridge are loaded, unloaded, replaced and diagnosed independently.

## 6. Production sequence

The work must proceed in small reviewable PRs, preserving serial machine integration:

1. **FIRMWARE-001 catalogue and image validation:** descriptors, exact hash/size validation, provenance, immutable image ownership and negative tests. No firmware bytes in Git.
2. **BOOT-001 reset and address-space contract:** explicit fidelity/compatibility policy, reset entry, firmware mapping and ownership boundaries. Do not implement unknown reset values or physical mapping behavior without evidence.
3. **SMS-MEM-002 integration:** authorize firmware/cartridge visibility and mapper operations only after profile, mapper/revision, address, transaction boundary, effect and reversibility are accepted. Until then preserve BlockUnresolved.
4. **Firmware execution:** execute the actual firmware using the ordinary machine pipeline; no HLE and no direct game jump.
5. **SMS-IO-001 / SMS-IRQ-001 / SMS-TIME-001:** firmware-driven I/O, interrupts and temporal behavior are enabled only through accepted operation/profile evidence. Production I/O remains BlockUnresolved until its registry is approved.
6. **No-cartridge and built-in-game validation:** test real local BIOS variants and compare observable boot paths against pinned references.
7. **Cartridge handoff validation:** test BIOS detection and handoff with locally supplied cartridges, without treating successful header parsing as proof of hardware compatibility.

Do not implement phases 3–7 by relaxing existing gates or manufacturing evidence. The architecture may be prepared while the physical behavior remains blocked.

## 7. Required tests and acceptance

All firmware bytes and commercial ROMs are local test inputs and must be excluded from Git and CI artifacts. Tests must record exact local input hashes without publishing the images.

Minimum matrix:

| Case | Expected result |
|---|---|
| Compatible BIOS + valid inserted cartridge | BIOS executes first; firmware-controlled validation/handoff |
| Compatible BIOS + no cartridge + internal game variant | BIOS executes first; internal game reached through firmware execution |
| Compatible BIOS + no cartridge + no internal game | Exact firmware-specific no-media behavior; no invented game |
| Missing BIOS on a BIOS-equipped profile | Explicit boot failure; no direct-boot fallback |
| BIOS-less hardware profile (e.g. Mark III) | Native hardware media-selection path; do not fabricate BIOS or mislabel as compatibility mode |
| Corrupt or wrong-revision BIOS | Rejected before machine start with diagnostic |
| Ambiguous compatible firmware candidates | Explicit selection required; no filename/region guess |
| Explicit direct-boot compatibility mode | Clearly identified non-fidelity path; no claim of BIOS execution |
| Firmware replacement during active session | Rejected or controlled stop/restart; never silently remapped |

For each real-firmware run, record: firmware descriptor and SHA-256, machine profile identity, cartridge presence and hash (if present), reset contract revision, initial CPU state where evidenced, first BIOS instructions/PC trace, BIOS memory-map transitions, slot-detection outcome, handoff or no-media outcome, first observable frame and input path. A screenshot alone is not sufficient evidence of successful boot.

Acceptance requires:
- firmware-first ordering proven by trace, not inferred from the final screen;
- no-cart internal content reached by executing firmware code, not a host shortcut;
- cartridge path demonstrably begins in firmware;
- deterministic repeatability for identical images, profile, initial state and inputs;
- tests for invalid/missing firmware and ambiguous identity;
- cargo fmt, Clippy with -D warnings, relevant unit/integration tests, Release checks where applicable, git diff --check, and all required CI checks PASS on the exact PR HEAD. SKIPPED is not PASS.

## 8. Evidence classification and known limits

- **FACT:** the current SUN V2 SmsMachine composition root receives an already constructed SmsMemory; the inspected constructor has no firmware image, boot profile, firmware-first reset sequence or boot outcome.
- **FACT:** current project state keeps mapper/cartridge writes blocked in SmsMachine, production I/O blocked as BlockUnresolved, and VDP raster phase/epoch/reset unresolved.
- **FACT:** not every member of the SMS/Mark III hardware family has a BIOS ROM; the Mark III is documented as BIOS-less. BIOS-equipped Master System revisions differ, and some documented firmware variants contain built-in games/demonstrations while others do not.
- **OBSERVATION:** current synthetic SMS machine tests construct Cartridge and SmsMemory directly. They validate bounded CPU/memory behavior, not BIOS-first boot.
- **HYPOTHESIS:** the V1 failure to reproduce built-in BIOS games may be related to bypassed firmware boot, missing firmware mapping or incomplete no-cartridge behavior. The exact V1 cause is not established by this document.
- **UNKNOWN:** exact reset register values, firmware visibility/slot precedence for every BIOS-equipped board revision, BIOS-presence status for any unverified console profile, some firmware hashes, detailed internal-game entry paths and complete physical timing remain profile-specific research items.

No gate is promoted by this decision. G0/G1–G7 retain their currently recorded states. Z80 E8 must not begin before E7 closes. SMS remains ahead of SG-1000. Determinism, serial CHRONOS authority, BlockUnresolved and UNKNOWNs remain mandatory.

## 9. Technical references

- SMS Power — BIOS hardware presence and behavior: https://www.smspower.org/Development/BIOS
- Copetti — SMS/Mark III architecture and BIOS-less Mark III distinction: https://www.copetti.org/writings/consoles/master-system/
- Sega technical overview — Master System backward compatibility without OS-ROM: https://www.backoldgaming.com/data/medias/files/documents/Genesis_Technical_Overview.pdf
- SMS Power — System ROM catalogue: https://www.smspower.org/Development/SystemROM
- SMS Power — Sega mappers: https://www.smspower.org/Development/Mappers
- ares source / RetroBIOS firmware identities: https://github.com/ares-emulator/ares
- Gearsystem documentation: https://github.com/drhelius/Gearsystem
- MAME SMS software and machine definitions: https://github.com/mamedev/mame

These references are research entry points. Each implementation claim still requires a pinned source revision, exact profile and evidence classification.

## 10. Implemented host-side media foundation (PR #1941)

The following implementation is present in the PR branch; it is not yet wired into SmsMachine:

- sun-sms-firmware::SmsFirmwareCatalog::sms_default() carries thirteen exact SHA-256/size identities as metadata only: the twelve SMS boot-ROM SHA-256 variants in the pinned MesenCE allowlist, plus the separately documented M404 prototype. It distinguishes conventional BIOS, built-in-game firmware and dedicated Store Display Unit firmware. The historical v2.0 image is explicitly market = UNKNOWN; the Samsung built-in-game mapping and Store Display Unit hardware mapping remain Unresolved.
- SmsFirmwareCatalog::scan_directory() recursively scans local regular files, ignores names/extensions, sorts paths for deterministic output, skips unsupported sizes before reading, identifies by exact size+SHA-256, and reports duplicates, unknown content and read errors.
- SmsFirmwareCatalog::load_validated() rereads the selected file and returns FirmwareImage only after exact size+SHA-256 validation. The image owns an immutable process buffer; Debug exposes metadata/digest, never bytes.
- sun-sms-memory::CartridgeImage owns a complete immutable cartridge image and its SHA-256. read_file() performs explicit host-side loading; Cartridge::new_linear_from_file() and new_sega_from_file() build the existing memory primitives from that image. The ROM bytes remain resident in the process-owned cartridge backing for the cartridge lifetime. Cartridge diagnostics expose size and digest, not ROM contents.
- Existing SmsMemory still owns the 8 KiB system RAM and current bounded cartridge mapping primitives. This work does not infer power-on RAM values or mapper register state.


### Prototype BIOS research records (21/12/2026)

Two SMS Power prototype BIOS images are now represented as **identity-only catalogue records** for local research and later testing:

| Record | Size | CRC-32 | SHA-1 | SHA-256 | Classification |
|---|---:|---|---|---|---|
| M404 prototype | 8 KiB | `1A15DFCC` | `4a06c8e66261611dce0305217c42138b71331701` | `2a4371fadb9da65037ccd622adb77fc4c6e9a993ed2034e0e08bc320b4e9b41f` | Prototype / identity-only / mapping unresolved |
| v1.0 prototype (1986) | 8 KiB | `72BEC693` | `29091ff60ef4c22b1ee17aa21e0e75bac6b36474` | `cb01de3464797a77b52e82f5f9b05398540df8c1151d31128d49584028589062` | Prototype / identity-only / mapping unresolved |

The CRC-32 and SHA-1 values are cross-listed by SMS Power and MAME; the SHA-256 values are published in the RetroBIOS exact-file records. The bytes have **not** been downloaded or re-hashed by this PR, so these are externally sourced fingerprints, not a SUN execution-test result. The local scanner can identify the exact images when present; CI must continue using synthetic bytes and must not download, package, or upload BIOS files.

Behavioral notes are deliberately not promoted to machine facts:
- SMS Power describes M404's distinctive media checks at offset `$7FE0`, its check for `JP $00C8` at `$0038`, and its card/cartridge/expansion search. Its behavior differs from retail BIOS and only a small set of early software is documented as booting.
- SMS Power describes v1.0 as related to v1.3 but without the animated bumper, called sound engine, Snail Maze game, instruction screen, reset-button handler, or enabled frame interrupt; its ROM-detection delay varies with detected image size.
- These observations are useful to design discriminating traces, but they do not establish BIOS mapping, reset state, timing on a specific board, or production compatibility.

Sources:
- SMS Power BIOS behavior: https://www.smspower.org/Development/BIOSes
- SMS Power system ROM catalogue: https://www.smspower.org/Games/SegaMasterSystemRom-SMS
- SMS Power M404 release notes: https://www.smspower.org/forums/6480-ReleaseSMSPrototypeM404BIOSSMSStoreDisplayUnitBIOS
- RetroBIOS M404 record: https://abdess.github.io/retrobios/files/?sha1=4a06c8e66261611dce0305217c42138b71331701
- RetroBIOS v1.0 record: https://abdess.github.io/retrobios/files/?sha1=29091ff60ef4c22b1ee17aa21e0e75bac6b36474
- MAME SMS BIOS definitions: https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp


### Store Display Unit identity record (one of the 12 MesenCE allowlist variants)

| Record | Size | CRC-32 | SHA-1 | MD5 | SHA-256 | Classification |
|---|---:|---|---|---|---|---|
| USA Store Display Unit | 16 KiB | `EE2C29BA` | `fc465122134d95363112eb51b9ab71db3576cefd` | `b264bef9bda264ffe83afcebac21b81f` | `6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30` | Dedicated hardware firmware / identity-only / mapping unresolved |

**FACT:** SMS Power's dump notes identify this image as firmware for dedicated North American retail display units, not a normal Master System console BIOS. The notes describe a multi-cartridge/card selector and a separate front-panel control path. The dedicated unit is not emulated by SUN V2. The note's suggested dual-Z80 division is explicitly a **HYPOTHESIS**, not a hardware fact. Consequently, this entry uses `DedicatedHardwareFirmware`, `SmsFirmwareModel::StoreDisplayUnit`, `StoreDisplayUnit`, `BuiltInContent::Unknown`, `Mapping::Unresolved` and `IdentityOnly`. `BootProfile` accepts only `SmsFirmwareModel::MasterSystem`, and a synthetic policy test verifies that even an explicit Store Display hash allowlist is blocked for a standard SMS console profile.

**Fingerprint provenance:** No-Intro publishes size, CRC-32, MD5 and SHA-1; RetroBIOS publishes the matching SHA-256. The image has not been downloaded or re-hashed by SUN. These are external identity records, not a local binary validation or execution result.

Sources:
- SMS Power release notes: https://www.smspower.org/forums/6480-ReleaseSMSPrototypeM404BIOSSMSStoreDisplayUnitBIOS
- No-Intro Master System DAT: https://github.com/libretro-mirrors/nointro-db/blob/master/Sega%20-%20Master%20System%20-%20Mark%20III.dat
- RetroBIOS exact-file record: https://abdess.github.io/retrobios/files/?sha1=fc465122134d95363112eb51b9ab71db3576cefd

### Additional 128 KiB identity with unresolved metadata

| Record | Size | SHA-256 | Other fingerprints | Classification |
|---|---:|---|---|---|
| Unclassified 128 KiB SMS firmware variant | 128 KiB | `aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5` | CRC-32 / SHA-1 / MD5 not published in the consulted source | Unclassified / identity-only / mapping unresolved |

**FACT:** the pinned MesenCE `FirmwareTypeExtensions.cs` allowlist includes this SHA-256 among its six 128 KiB Master System firmware hashes. **UNKNOWN:** the source does not identify its product/revision, market, built-in game or mapping. SUN therefore stores only the evidenced size and SHA-256; `FirmwareMarket::Unknown`, `BuiltInContent::Unknown`, `UnclassifiedFirmware`, `Console::Unknown`, `Mapping::Unresolved` and `IdentityOnly` are intentional. Do not infer that this is one of the named Hang-On/Alex Kidd/Missile Defense/Samsung images.

Source: MesenCE 2.2.1 `UI/Interop/FirmwareTypeExtensions.cs`, pinned revision `b9fa69ddc6d0a331fb103fdb5eef6904305703c2`: https://github.com/SourMesen/Mesen2/blob/b9fa69ddc6d0a331fb103fdb5eef6904305703c2/UI/Interop/FirmwareTypeExtensions.cs

### Execution status and validation boundary

The thirteen catalogue records and scanner behavior are validated with synthetic test vectors only. **No real BIOS or firmware image has been loaded, booted or executed by SUN V2.** This is an intentional scope boundary, because the current SMS runtime cannot yet execute a complete ROM/game. No BIOS boot, built-in-game launch, cartridge handoff, frame output or differential firmware trace is claimed. Real-image tests are deferred until the runtime can execute ROMs and the profile/memory/IO/IRQ/timing prerequisites are accepted. Firmware binaries remain outside Git and CI.

### Boundaries that remain open

- The thirteen-entry catalog is a content-identification catalog, not proof that every firmware variant boots on a given physical board. The M404 and v1.0 prototype records are classified as `Prototype`, `IdentityOnly`, and `Mapping::Unresolved`; they do not create a production profile or firmware allowlist. Mapping metadata is not a runtime grant.
- sun-sms-memory::NoIntroDat parses the repository-pinned SMS No-Intro DAT (version 20261013-064924) and also accepts an externally supplied DAT string. It matches ROM entries by exact size + CRC-32 + SHA-1; ambiguous multi-entry matches are rejected rather than selecting the first DAT row. CartridgeImage retains SHA-256 as the primary session identity and SHA-1/CRC-32 only for No-Intro interoperability. The DAT is data-only and contains no ROM bytes.
- BootProfile, profile-compatible firmware selection, MemoryMap composition and BootOutcome are not integrated into SmsMachine.
- BIOS visibility, slot precedence, reset state and internal-ROM mapping remain profile-specific. No firmware bytes are mapped into address space by this PR.
- SmsMachine still receives preconstructed SmsMemory; mapper writes and production I/O remain blocked by the current gates. BlockUnresolved is preserved.
- No commercial ROM or BIOS bytes are committed or uploaded as CI fixtures.

The distinction is deliberate: media acquisition, immutable ownership and content validation are now implemented host-side; physical address-space behavior and firmware execution remain blocked until their evidence contracts are accepted.
