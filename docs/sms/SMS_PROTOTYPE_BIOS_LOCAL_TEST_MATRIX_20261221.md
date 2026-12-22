# SMS prototype BIOS local test matrix — 2026-12-21

**Status:** test inputs identified; emulator execution NOT RUN
**Scope:** SUN V2 / Master System BIOS research
**Normative constraints:** FIRMWARE-001 / BOOT-001; SMS-MEM-002 remains blocked

## 1. Purpose

Use the SMS Power M404 and v1.0 prototype BIOS dumps as external, local-only inputs to exercise the real firmware acquisition and (when the machine is ready) firmware-first execution path.

The images are not repository fixtures. Never commit them, upload them to CI, attach them to PR artifacts, or include them in release packages. CI uses synthetic byte vectors only. Local test reports may record descriptor ID, byte length, SHA-256, test outcome and trace summaries; do not copy firmware bytes into logs.

## 2. External input identities

| Descriptor | Expected size | CRC-32 | SHA-1 | SHA-256 |
|---|---:|---|---|---|
| `PrototypeM404` | 8192 | `1A15DFCC` | `4a06c8e66261611dce0305217c42138b71331701` | `2a4371fadb9da65037ccd622adb77fc4c6e9a993ed2034e0e08bc320b4e9b41f` |
| `PrototypeV10` | 8192 | `72BEC693` | `29091ff60ef4c22b1ee17aa21e0e75bac6b36474` | `cb01de3464797a77b52e82f5f9b05398540df8c1151d31128d49584028589062` |

Fingerprint provenance:
- SMS Power system ROM catalogue publishes the size and CRC-32.
- MAME's SMS BIOS definitions cross-list the same CRC-32 and SHA-1.
- RetroBIOS exact-file records publish SHA-256 for the matching SHA-1 records.

The hashes above are source-derived and have not yet been recomputed from downloaded bytes in the SUN runtime environment. A local run must recompute SHA-256 from the actual file; the catalog loader then validates exact size and SHA-256 before constructing `FirmwareImage`.

## 3. Current code-level coverage

| Test | M404 | v1.0 | State |
|---|---|---|---|
| Catalog descriptor exists | yes | yes | Implemented in this PR |
| Exact size + SHA-256 identity | yes | yes | Descriptor-backed; actual bytes not yet exercised |
| Local recursive scan by content, not filename | pending | pending | Requires local dump |
| Re-read and validate selected file | pending | pending | Requires local dump |
| Boot profile allowlist | no | no | No physical profile is accepted; prototypes are not production allowlist entries |
| BIOS memory visibility and reset | blocked | blocked | SMS-MEM-002 / BOOT-001 evidence gate |
| Real Z80 execution from BIOS reset entry | not run | not run | SMS runtime is not yet BIOS-executable |
| No-cartridge path | not run | not run | Requires real firmware execution and mapped BIOS |
| Cartridge detection and handoff | not run | not run | Requires memory mapping and BIOS execution |
| Differential trace against pinned reference | not run | not run | Requires executable runtime and pinned tool/reference |

## 4. Discriminating behavioral observations

These are SMS Power documentation observations, not universal hardware facts:

### M404 prototype

- The documented prototype checks media on card, cartridge and expansion slots.
- Its checks include strings `COPYRIGHT SEGA` and `COPYRIGHTSEGA` at offset `$7FE0`, and bytes `C3 C8 00 01` at offset `$0038` (a `JP $00C8` vector followed by `$01`).
- It does not perform the region check described for retail BIOS.
- SMS Power notes that only a small number of early titles are known to boot with it; most retail games do not satisfy its checks.

### v1.0 prototype (1986)

- It is described as similar to v1.3, but lacks the animated bumper, invoked sound engine, Snail Maze game, instruction screen, reset-button handler and enabled frame interrupt.
- Its media-detection delay varies with detected image size.
- Its ROM-detection I/O differs from v1.3: it does not read port `$DC` and does not distinguish no-ROM from invalid-region-ROM outcomes.
- These details must not be generalized to v1.3 or other BIOS revisions.

## 5. Execution protocol once SMS-MEM-002 and runtime prerequisites are accepted

1. Acquire the prototype dump from the cited SMS Power record outside the repository.
2. Recompute file size, CRC-32, SHA-1 and SHA-256 locally. Reject any mismatch; do not rename or patch the image to force identification.
3. Run `SmsFirmwareCatalog::scan_directory` against a local-only directory and retain the metadata-only report.
4. Run `load_validated` and verify that the process-owned immutable image has the expected descriptor and digest.
5. Select only an explicitly accepted physical test profile. A prototype BIOS identity alone does not prove a physical board identity or create an allowlist.
6. Capture the first BIOS instruction/PC trace, bus reads/writes, memory-control transitions, slot probes, VDP/PSG/I/O operations and final handoff/no-media state. Record unsupported opcodes and unresolved operations as blockers; never skip or emulate them with HLE.
7. Repeat from the same accepted initial state and inputs; compare deterministic traces.
8. Compare only equivalent observations against a pinned reference build and version. Keep disagreements classified as FACT, OBSERVATION, HYPOTHESIS or UNKNOWN.

## 6. Current blockers and explicit non-goals

- Do not map the BIOS into `SmsMachine` yet. Firmware visibility, reset and slot precedence remain gated by SMS-MEM-002 and accepted profile evidence.
- Do not add M404 or v1.0 to any production `BootProfile` allowlist. The catalog records identify bytes only.
- Do not infer that an M404 prototype unit is interchangeable with a retail SMS1 board.
- Do not treat the v1.0 variable delay as a general timing contract without a pinned profile and trace.
- Do not patch firmware bytes, disable checks, synthesize a boot result or claim a game handoff from static header inspection.
- Do not count the external prototype images as CI tests or claim that they have already been executed by SUN.

### Additional catalogue identity: USA Store Display Unit

| Descriptor | Size | CRC-32 | SHA-1 | MD5 | SHA-256 |
|---|---:|---|---|---|---|
| `StoreDisplayUnitUsa` | 16384 | `EE2C29BA` | `fc465122134d95363112eb51b9ab71db3576cefd` | `b264bef9bda264ffe83afcebac21b81f` | `6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30` |

- **FACT:** SMS Power identifies this as firmware dumped from dedicated North American retail Store Display Units, not a normal Master System console BIOS. The dump notes describe a front-panel game selector and multi-slot hardware.
- **HYPOTHESIS (source author's own qualification):** the proposed division of work between two onboard Z80 CPUs is explicitly uncertain and is not implemented as a SUN hardware fact.
- **UNKNOWN:** the complete dedicated-unit memory map, device protocol, CPU ownership and firmware execution path are not sufficiently characterized for emulation. The record is classified `DedicatedHardwareFirmware`, `StoreDisplayUnit`, `BuiltInContent::Unknown`, `Mapping::Unresolved`, `IdentityOnly`; it is not a standard SMS boot candidate.
- **No real test:** the 16 KiB external image was not downloaded, loaded or executed. Synthetic coverage verifies that 16 KiB is an accepted catalogue size and is content-hashed even under an arbitrary filename/extension; it does not prove identity of the proprietary dump.

### Additional 128 KiB identity with unresolved name

| Descriptor | Size | SHA-256 | CRC-32 / SHA-1 / MD5 |
|---|---:|---|---|
| `Unclassified128KiBFirmwareVariant` | 131072 | `aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5` | UNKNOWN in the consulted source |

MesenCE 2.2.1's pinned `FirmwareTypeExtensions.cs` includes this hash in its six 128 KiB SMS boot-ROM candidates. The source gives no exact product name, revision, market, built-in game or other fingerprints. SUN records only the verified size/hash and keeps the remaining metadata UNKNOWN. This identity is part of the twelve-hash MesenCE reference set; M404 remains an additional prototype record in SUN's catalogue.

### Catalogue session completion boundary

The catalogue now contains thirteen identity records: the twelve MesenCE SMS boot-ROM SHA-256 variants plus the separately documented M404 prototype. Unit tests cover catalogue metadata and the scanner using synthetic byte vectors only. The scanner is filename/extension-independent and identifies exact records by size + SHA-256; CRC-32, SHA-1 and MD5 are retained as published cross-catalogue fingerprints. No BIOS bytes are committed or attached to CI. Real-image identification, firmware-first execution, built-in-game launch and cartridge handoff remain NOT RUN until SUN V2 can execute a complete ROM/game. This is a deliberate deferral, not a failed test and not a claim of boot compatibility.

## 7. References

- SMS Power BIOS behavior: https://www.smspower.org/Development/BIOSes
- SMS Power system ROM catalogue: https://www.smspower.org/Games/SegaMasterSystemRom-SMS
- SMS Power M404 release notes: https://www.smspower.org/forums/6480-ReleaseSMSPrototypeM404BIOSSMSStoreDisplayUnitBIOS
- RetroBIOS M404 identity: https://abdess.github.io/retrobios/files/?sha1=4a06c8e66261611dce0305217c42138b71331701
- RetroBIOS v1.0 identity: https://abdess.github.io/retrobios/files/?sha1=29091ff60ef4c22b1ee17aa21e0e75bac6b36474
- MAME SMS BIOS definitions: https://github.com/mamedev/mame/blob/master/src/mame/sega/sms.cpp
