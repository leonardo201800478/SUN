//! Curated SMS firmware identities migrated as metadata, not as V1 runtime code.
//!
//! Hashes identify exact byte images. Catalog construction is data-driven and does not
//! prove boot behavior or authorize a hardware mapping. In particular, the market for the historical v2.0 image
//! remains UNKNOWN because the available primary-source classification conflicts.

use crate::{
    BuiltInContent, FirmwareDescriptor, FirmwareImage, FirmwareMarket, FirmwareValidationError,
    SmsFirmwareModel,
};
use core::fmt;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const BIOS_8K: usize = 8 * 1024;
const BIOS_16K: usize = 16 * 1024;
const FIRMWARE_128K: usize = 128 * 1024;
const FIRMWARE_256K: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmsFirmwareId {
    JapanV21,
    ExportUsEuV13,
    PrototypeM404,
    PrototypeV10,
    EuropeV20RegionUnknown,
    AlexKiddUsEuBrazil1990,
    HangOnUsEuV34,
    HangOnSafariHuntUsEuBrazilV24,
    MissileDefense3dUsEuV44,
    SamsungGamBoyIiKoreaAlexKidd,
    SonicEurope,
    StoreDisplayUnitUsa,
    Unclassified128KiBFirmwareVariant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsFirmwareKind {
    ConventionalBios,
    BuiltInGameFirmware,
    DedicatedHardwareFirmware,
    UnclassifiedFirmware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsFirmwareConsoleVariant {
    Sms1,
    Sms2,
    Sms1AndSms2,
    SamsungGamBoyIi,
    Prototype,
    StoreDisplayUnit,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsFirmwareMapping {
    ConventionalBios8KiB,
    InternalRomSlot2,
    InternalRomSlots1And2,
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsFirmwareBootEvidence {
    IdentityOnly,
    MappingDocumentedBootUnverified,
    MappingUnresolvedBootUnverified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsFirmwareCatalogEntry {
    pub id: SmsFirmwareId,
    pub name: &'static str,
    pub descriptor: FirmwareDescriptor,
    pub crc32: Option<u32>,
    pub sha1: Option<&'static str>,
    pub md5: Option<&'static str>,
    pub kind: SmsFirmwareKind,
    pub console: SmsFirmwareConsoleVariant,
    pub mapping: SmsFirmwareMapping,
    pub boot_evidence: SmsFirmwareBootEvidence,
    pub evidence: &'static [&'static str],
}

#[derive(Debug, Clone, Default)]
pub struct SmsFirmwareCatalog {
    entries: Vec<SmsFirmwareCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsFirmwareIdentifyError {
    UnknownContent { size_bytes: usize, sha256: [u8; 32] },
    AmbiguousIdentity,
}

impl fmt::Display for SmsFirmwareIdentifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownContent { size_bytes, .. } => {
                write!(f, "unknown SMS firmware content ({size_bytes} bytes)")
            }
            Self::AmbiguousIdentity => f.write_str("ambiguous SMS firmware catalog identity"),
        }
    }
}
impl std::error::Error for SmsFirmwareIdentifyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsFirmwareScanStatus {
    Identified,
    DuplicateHash,
    UnknownContent,
    UnsupportedSize,
    ReadError(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsFirmwareScanEntry {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub sha256: Option<[u8; 32]>,
    pub firmware_id: Option<SmsFirmwareId>,
    pub status: SmsFirmwareScanStatus,
}

#[derive(Debug)]
pub enum SmsFirmwareLoadError {
    Io(io::Error),
    SizeMismatch { expected: usize, actual: u64 },
    Validation(FirmwareValidationError),
    UnknownDescriptor(SmsFirmwareId),
}
impl fmt::Display for SmsFirmwareLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "could not read SMS firmware: {error}"),
            Self::SizeMismatch { expected, actual } => write!(
                f,
                "SMS firmware size mismatch: expected {expected} bytes, got {actual}"
            ),
            Self::Validation(error) => write!(f, "SMS firmware validation failed: {error}"),
            Self::UnknownDescriptor(id) => write!(f, "unknown SMS firmware descriptor: {id:?}"),
        }
    }
}
impl std::error::Error for SmsFirmwareLoadError {}

struct SmsFirmwareEntrySpec {
    model: SmsFirmwareModel,
    id: SmsFirmwareId,
    descriptor_id: &'static str,
    name: &'static str,
    market: FirmwareMarket,
    revision: &'static str,
    content: BuiltInContent,
    size: usize,
    hash: &'static str,
    fingerprints: Option<(u32, &'static str, &'static str)>,
    kind: SmsFirmwareKind,
    console: SmsFirmwareConsoleVariant,
    mapping: SmsFirmwareMapping,
    boot_evidence: SmsFirmwareBootEvidence,
    evidence: &'static [&'static str],
}

macro_rules! entry_with_model {
    (
        $model:expr, $id:expr, $descriptor_id:expr, $name:expr, $market:expr,
        $revision:expr, $content:expr, $size:expr, $hash:expr, $fingerprints:expr,
        $kind:expr, $console:expr, $mapping:expr, $boot_evidence:expr, $evidence:expr $(,)?
    ) => {
        build_entry(SmsFirmwareEntrySpec {
            model: $model,
            id: $id,
            descriptor_id: $descriptor_id,
            name: $name,
            market: $market,
            revision: $revision,
            content: $content,
            size: $size,
            hash: $hash,
            fingerprints: $fingerprints,
            kind: $kind,
            console: $console,
            mapping: $mapping,
            boot_evidence: $boot_evidence,
            evidence: $evidence,
        })
    };
}

macro_rules! entry {
    ($($arguments:tt)*) => {
        entry_with_model!(SmsFirmwareModel::MasterSystem, $($arguments)*)
    };
}

impl SmsFirmwareCatalog {
    /// Return the catalog derived from the previously audited project fingerprints.
    /// These thirteen records are identification records, not boot-compatibility claims.
    pub fn sms_default() -> Self {
        use BuiltInContent as Game;
        use FirmwareMarket as Market;
        use SmsFirmwareBootEvidence as Boot;
        use SmsFirmwareConsoleVariant as Console;
        use SmsFirmwareId as Id;
        use SmsFirmwareKind as Kind;
        use SmsFirmwareMapping as Mapping;

        let entries = vec![
            entry!(
                Id::JapanV21,
                "sms-japan-v2.1",
                "Master System Japan v2.1",
                Market::Japan,
                "2.1",
                Game::None,
                BIOS_8K,
                "67846e26764bd862f19179294347f7353a4166b62ac4198a5ec32933b7da486e",
                Some((
                    0x48D4_4A13,
                    "a8c1b39a2e41137835eda6a5de6d46dd9fadbaf2",
                    "24a519c53f67b00640d0048ef7089105",
                )),
                Kind::ConventionalBios,
                Console::Sms1,
                Mapping::ConventionalBios8KiB,
                Boot::IdentityOnly,
                &[
                    "Existing SUN V1 catalog; RetroBIOS fingerprint catalog",
                    "No-Intro SMS DAT 20261013-064924 auxiliary fingerprints",
                ],
            ),
            entry!(
                Id::ExportUsEuV13,
                "sms-export-v1.3",
                "Master System USA/Europe v1.3",
                Market::Export,
                "1.3",
                Game::None,
                BIOS_8K,
                "477617917a12a30f9f43844909dc2de6e6a617430f5c9a36306c86414a670d50",
                Some((
                    0x0072_ED54,
                    "c315672807d8ddb8d91443729405c766dd95cae7",
                    "840481177270d5642a14ca71ee72844c",
                )),
                Kind::ConventionalBios,
                Console::Sms1,
                Mapping::ConventionalBios8KiB,
                Boot::IdentityOnly,
                &[
                    "Existing SUN V1 catalog; RetroBIOS fingerprint catalog",
                    "No-Intro SMS DAT 20261013-064924 auxiliary fingerprints",
                ],
            ),
            entry!(
                Id::EuropeV20RegionUnknown,
                "sms-v2.0-region-unknown",
                "Master System v2.0 (market UNKNOWN)",
                Market::Unknown,
                "2.0",
                Game::None,
                BIOS_8K,
                "1eb16fc06ceaf05651d7cfd69d1713e6ddccc4349a511f6fd17e037d71f9d85b",
                Some((
                    0xB3D8_54F8,
                    "fc7eb9141f38c92bf98d9134816f64b45e811112",
                    "bdb34f2c471e5d0c358eeec621f9d029",
                )),
                Kind::ConventionalBios,
                Console::Sms1,
                Mapping::ConventionalBios8KiB,
                Boot::IdentityOnly,
                &[
                    "Existing SUN V1 catalog fingerprint",
                    "No-Intro SMS DAT 20261013-064924 auxiliary fingerprints",
                    "SMS Power system ROM catalog: market classification unresolved",
                ],
            ),
            entry!(
                Id::AlexKiddUsEuBrazil1990,
                "sms-alex-kidd-us-eu-br-1990",
                "Master System USA/Europe/Brazil Alex Kidd (1990)",
                Market::Export,
                "1990",
                Game::AlexKiddInMiracleWorld,
                FIRMWARE_128K,
                "0c08e17b0ecc3967e1094f12841fdc97fdcbbf986e3bf9a06b35b69e7d95e4cd",
                Some((
                    0xCF4A_09EA,
                    "3af7b66248d34eb26da40c92bf2fa4c73a46a051",
                    "e8b26871629b938887757a64798df6dc",
                )),
                Kind::BuiltInGameFirmware,
                Console::Sms1AndSms2,
                Mapping::InternalRomSlot2,
                Boot::MappingDocumentedBootUnverified,
                &[
                    "User-supplied dump fingerprint recorded by existing SUN catalog",
                    "SMS Power documents MPR-12808 and slot 2 mapping",
                ],
            ),
            entry!(
                Id::HangOnUsEuV34,
                "sms-hang-on-v3.4",
                "Hang-On USA/Europe v3.4",
                Market::Export,
                "3.4",
                Game::HangOn,
                FIRMWARE_128K,
                "1a73bc6e1a9973b98432774a1480b3ac1259027a97590d5e67d52745159abbbc",
                Some((
                    0x8EDF_7AC6,
                    "51fd6d7990f62cd9d18c9ecfc62ed7936169107e",
                    "5cd8f62cd8786af0226e6d2248279338",
                )),
                Kind::BuiltInGameFirmware,
                Console::Sms1,
                Mapping::InternalRomSlot2,
                Boot::MappingDocumentedBootUnverified,
                &[
                    "User-supplied dump fingerprint recorded by existing SUN catalog",
                    "SMS Power documents 128 KiB and slot 2 mapping",
                ],
            ),
            entry!(
                Id::HangOnSafariHuntUsEuBrazilV24,
                "sms-hang-on-safari-hunt-v2.4",
                "Hang-On & Safari Hunt USA/Europe/Brazil v2.4",
                Market::Export,
                "2.4",
                Game::HangOnAndSafariHunt,
                FIRMWARE_128K,
                "e9eb04ec80ded8658f765c4eca75cdbe23cbc7d8fed73f9c3db7a868dbf649ff",
                Some((
                    0x91E9_3385,
                    "9e179392cd416af14024d8f31c981d9ee9a64517",
                    "02cbb2e348945c9ac41e37502a58ca76",
                )),
                Kind::BuiltInGameFirmware,
                Console::Sms1,
                Mapping::InternalRomSlot2,
                Boot::MappingDocumentedBootUnverified,
                &[
                    "User-supplied dump fingerprint recorded by existing SUN catalog",
                    "SMS Power documents 128 KiB and slot 2 mapping",
                ],
            ),
            entry!(
                Id::MissileDefense3dUsEuV44,
                "sms-missile-defense-3d-v4.4",
                "Missile Defense 3-D USA/Europe v4.4",
                Market::Export,
                "4.4",
                Game::MissileDefense3D,
                FIRMWARE_128K,
                "13c0639cc037167f53e6151dbdea013758c3d09a76b064a894bf15c39c0a3897",
                Some((
                    0xE79B_B689,
                    "aa92ae576ca670b00855e278378d89e9f85e0351",
                    "08b81aa6be18b92daef1b875deecf824",
                )),
                Kind::BuiltInGameFirmware,
                Console::Sms1,
                Mapping::InternalRomSlot2,
                Boot::MappingDocumentedBootUnverified,
                &[
                    "User-supplied dump fingerprint recorded by existing SUN catalog",
                    "SMS Power documents 128 KiB and slot 2 mapping",
                ],
            ),
            entry!(
                Id::SamsungGamBoyIiKoreaAlexKidd,
                "samsung-gamboy-ii-korea-alex-kidd",
                "Samsung Gam*Boy II Korea Alex Kidd",
                Market::Korea,
                "UNKNOWN",
                Game::AlexKiddInMiracleWorld,
                FIRMWARE_128K,
                "57abf3c00c82a8e042ebeb2bfe412adac9ba005e9009845236390de3ee645248",
                Some((
                    0x9C5B_AD91,
                    "2feafd8f1c40fdf1bd5668f8c5c02e5560945b17",
                    "e49e63328c78fe3d24ae32bf903583e0",
                )),
                Kind::BuiltInGameFirmware,
                Console::SamsungGamBoyIi,
                Mapping::Unresolved,
                Boot::MappingUnresolvedBootUnverified,
                &[
                    "User-supplied dump fingerprint recorded by existing SUN catalog",
                    "SMS Power documents Samsung SMS2-variant slot detection; internal-game mapping unresolved",
                ],
            ),
            entry!(
                Id::SonicEurope,
                "sms2-sonic-europe",
                "Sonic the Hedgehog Europe (SMS2)",
                Market::Europe,
                "UNKNOWN",
                Game::Sonic,
                FIRMWARE_256K,
                "c51ec80b7a609c5ee3d203ceee2b602ae4dfb4479caf15dc1d030c40c0364e93",
                Some((
                    0x81C3_476B,
                    "6aca0e3dffe461ba1cb11a86cd4caf5b97e1b8df",
                    "4187d96beaf36385e681a3cf3bd1663d",
                )),
                Kind::BuiltInGameFirmware,
                Console::Sms2,
                Mapping::InternalRomSlots1And2,
                Boot::MappingDocumentedBootUnverified,
                &[
                    "User-supplied dump fingerprint recorded by existing SUN catalog",
                    "SMS Power documents 256 KiB and slot 1+2 mapping",
                ],
            ),
            entry!(
                Id::PrototypeM404,
                "sms-prototype-m404",
                "Master System M404 prototype BIOS",
                Market::Prototype,
                "M404 prototype",
                Game::None,
                BIOS_8K,
                "2a4371fadb9da65037ccd622adb77fc4c6e9a993ed2034e0e08bc320b4e9b41f",
                Some((
                    0x1A15_DFCC,
                    "4a06c8e66261611dce0305217c42138b71331701",
                    "3153447d155fb8bfc66a4d1c41e399b9",
                )),
                Kind::ConventionalBios,
                Console::Prototype,
                Mapping::Unresolved,
                Boot::IdentityOnly,
                &[
                    "SMS Power BIOSes and system ROM catalogue: M404 prototype, 8 KiB, CRC-32 1A15DFCC",
                    "RetroBIOS exact-file record: SHA-1, MD5, CRC-32 and SHA-256 fingerprints (SHA-256 2a4371fadb9da65037ccd622adb77fc4c6e9a993ed2034e0e08bc320b4e9b41f)",
                    "MAME SMS machine definition: matching CRC-32 and SHA-1",
                ],
            ),
            entry!(
                Id::PrototypeV10,
                "sms-prototype-v1.0",
                "Master System v1.0 (1986) prototype BIOS",
                Market::Prototype,
                "1.0 prototype (1986)",
                Game::None,
                BIOS_8K,
                "cb01de3464797a77b52e82f5f9b05398540df8c1151d31128d49584028589062",
                Some((
                    0x72BE_C693,
                    "29091ff60ef4c22b1ee17aa21e0e75bac6b36474",
                    "626b3453613e43d5a47908a8944ba583",
                )),
                Kind::ConventionalBios,
                Console::Prototype,
                Mapping::Unresolved,
                Boot::IdentityOnly,
                &[
                    "SMS Power BIOSes and system ROM catalogue: v1.0 prototype, 8 KiB, CRC-32 72BEC693",
                    "RetroBIOS exact-file record: SHA-1, MD5, CRC-32 and SHA-256 fingerprints (SHA-256 cb01de3464797a77b52e82f5f9b05398540df8c1151d31128d49584028589062)",
                    "MAME SMS machine definition: matching CRC-32 and SHA-1",
                ],
            ),
            entry_with_model!(
                SmsFirmwareModel::StoreDisplayUnit,
                Id::StoreDisplayUnitUsa,
                "sms-store-display-unit-usa",
                "Master System USA Store Display Unit firmware",
                Market::StoreDisplay,
                "Store Display Unit",
                Game::Unknown,
                BIOS_16K,
                "6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30",
                Some((
                    0xEE2C_29BA,
                    "fc465122134d95363112eb51b9ab71db3576cefd",
                    "b264bef9bda264ffe83afcebac21b81f",
                )),
                Kind::DedicatedHardwareFirmware,
                Console::StoreDisplayUnit,
                Mapping::Unresolved,
                Boot::IdentityOnly,
                &[
                    "SMS Power release record: 16 KiB USA Store Display Unit BIOS",
                    "SMS Power dump notes: dedicated retail display hardware, not a standard SMS console BIOS",
                    "No accepted evidence for mapping this firmware to the standard SMS memory model",
                ],
            ),
            entry!(
                Id::Unclassified128KiBFirmwareVariant,
                "sms-128k-firmware-variant-unclassified",
                "Master System 128 KiB firmware variant (identity unresolved)",
                Market::Unknown,
                "UNKNOWN",
                Game::Unknown,
                FIRMWARE_128K,
                "aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5",
                None,
                Kind::UnclassifiedFirmware,
                Console::Unknown,
                Mapping::Unresolved,
                Boot::IdentityOnly,
                &[
                    "MesenCE FirmwareTypeExtensions.cs at pinned revision b9fa69ddc6d0: 128 KiB SMS boot-ROM hash allowlist",
                    "Source provides size and SHA-256 only; firmware name, built-in content, market and hardware mapping remain UNKNOWN",
                ],
            ),
        ];
        Self { entries }
    }

    pub fn entries(&self) -> &[SmsFirmwareCatalogEntry] {
        &self.entries
    }

    pub fn descriptor(&self, id: SmsFirmwareId) -> Option<&SmsFirmwareCatalogEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn identify(
        &self,
        bytes: &[u8],
    ) -> Result<(&SmsFirmwareCatalogEntry, [u8; 32]), SmsFirmwareIdentifyError> {
        use sha2::{Digest, Sha256};
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        let mut matches = self.entries.iter().filter(|entry| {
            entry.descriptor.expected_size() == bytes.len()
                && entry.descriptor.expected_sha256() == &digest
        });
        let Some(found) = matches.next() else {
            return Err(SmsFirmwareIdentifyError::UnknownContent {
                size_bytes: bytes.len(),
                sha256: digest,
            });
        };
        if matches.next().is_some() {
            return Err(SmsFirmwareIdentifyError::AmbiguousIdentity);
        }
        Ok((found, digest))
    }

    /// Scan local files recursively. Names/extensions are ignored; symlinks are not followed.
    /// Unsupported sizes are not read. Paths and duplicate resolution are deterministic.
    pub fn scan_directory(
        &self,
        directory: impl AsRef<Path>,
    ) -> io::Result<Vec<SmsFirmwareScanEntry>> {
        let mut paths = Vec::new();
        collect_files(directory.as_ref(), &mut paths)?;
        paths.sort();
        let supported_sizes: HashSet<usize> = self
            .entries
            .iter()
            .map(|entry| entry.descriptor.expected_size())
            .collect();
        let mut seen = HashSet::new();
        let mut results = Vec::with_capacity(paths.len());
        for path in paths {
            let metadata = match fs::metadata(&path) {
                Ok(value) => value,
                Err(error) => {
                    results.push(scan_error(path, 0, error));
                    continue;
                }
            };
            let size = metadata.len();
            let Ok(size_usize) = usize::try_from(size) else {
                results.push(unsupported(path, size));
                continue;
            };
            if !supported_sizes.contains(&size_usize) {
                results.push(unsupported(path, size));
                continue;
            }
            let bytes = match read_exact_file(&path, size_usize) {
                Ok(value) => value,
                Err(error) => {
                    results.push(scan_error(path, size, error));
                    continue;
                }
            };
            match self.identify(&bytes) {
                Ok((entry, digest)) => {
                    let status = if seen.insert(digest) {
                        SmsFirmwareScanStatus::Identified
                    } else {
                        SmsFirmwareScanStatus::DuplicateHash
                    };
                    results.push(SmsFirmwareScanEntry {
                        path,
                        size_bytes: size,
                        sha256: Some(digest),
                        firmware_id: Some(entry.id),
                        status,
                    });
                }
                Err(SmsFirmwareIdentifyError::UnknownContent { sha256, .. }) => {
                    results.push(SmsFirmwareScanEntry {
                        path,
                        size_bytes: size,
                        sha256: Some(sha256),
                        firmware_id: None,
                        status: SmsFirmwareScanStatus::UnknownContent,
                    })
                }
                Err(SmsFirmwareIdentifyError::AmbiguousIdentity) => {
                    results.push(SmsFirmwareScanEntry {
                        path,
                        size_bytes: size,
                        sha256: None,
                        firmware_id: None,
                        status: SmsFirmwareScanStatus::ReadError(
                            "ambiguous catalog identity".into(),
                        ),
                    })
                }
            }
        }
        Ok(results)
    }

    /// Re-read and validate the selected image immediately before session creation.
    pub fn load_validated(
        &self,
        path: impl AsRef<Path>,
        id: SmsFirmwareId,
    ) -> Result<FirmwareImage, SmsFirmwareLoadError> {
        let entry = self
            .descriptor(id)
            .ok_or(SmsFirmwareLoadError::UnknownDescriptor(id))?;
        let path = path.as_ref();
        let expected = entry.descriptor.expected_size();
        let actual = fs::metadata(path).map_err(SmsFirmwareLoadError::Io)?.len();
        if actual != expected as u64 {
            return Err(SmsFirmwareLoadError::SizeMismatch { expected, actual });
        }
        let bytes = read_exact_file(path, expected).map_err(SmsFirmwareLoadError::Io)?;
        FirmwareImage::from_bytes(bytes, entry.descriptor).map_err(SmsFirmwareLoadError::Validation)
    }
}

fn build_entry(spec: SmsFirmwareEntrySpec) -> SmsFirmwareCatalogEntry {
    let digest = decode_sha256(spec.hash);
    let descriptor = FirmwareDescriptor::new(
        spec.descriptor_id,
        SmsFirmwareModel::MasterSystem,
        spec.market,
        spec.revision,
        spec.content,
        spec.size,
        digest,
        "Migrated exact fingerprint from audited SUN catalog; sources listed per entry",
    )
    .expect("static firmware catalog descriptor is valid");
    let (crc32, sha1, md5) = spec
        .fingerprints
        .map_or((None, None, None), |(crc32, sha1, md5)| {
            (Some(crc32), Some(sha1), Some(md5))
        });
    SmsFirmwareCatalogEntry {
        id: spec.id,
        name: spec.name,
        descriptor,
        crc32,
        sha1,
        md5,
        kind: spec.kind,
        console: spec.console,
        mapping: spec.mapping,
        boot_evidence: spec.boot_evidence,
        evidence: spec.evidence,
    }
}

fn decode_sha256(hex: &str) -> [u8; 32] {
    let bytes = hex.as_bytes();
    assert_eq!(
        bytes.len(),
        64,
        "SHA-256 catalog entries must contain 64 hex digits"
    );
    let mut output = [0_u8; 32];
    for index in 0..32 {
        output[index] = (hex_nibble(bytes[index * 2]) << 4) | hex_nibble(bytes[index * 2 + 1]);
    }
    output
}
fn hex_nibble(value: u8) -> u8 {
    match value {
        b'0'..=b'9' => value - b'0',
        b'a'..=b'f' => value - b'a' + 10,
        b'A'..=b'F' => value - b'A' + 10,
        _ => panic!("invalid hexadecimal catalog digest"),
    }
}
fn collect_files(directory: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_file() {
            output.push(path);
        } else if kind.is_dir() {
            collect_files(&path, output)?;
        }
    }
    Ok(())
}

fn read_exact_file(path: &Path, expected_size: usize) -> io::Result<Vec<u8>> {
    let mut file = fs::File::open(path)?;
    let actual_size = file.metadata()?.len();
    if actual_size != expected_size as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file size changed before read",
        ));
    }
    let mut bytes = vec![0; expected_size];
    file.read_exact(&mut bytes)?;
    let mut extra = [0_u8; 1];
    if file.read(&mut extra)? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file grew during read",
        ));
    }
    Ok(bytes)
}

fn unsupported(path: PathBuf, size_bytes: u64) -> SmsFirmwareScanEntry {
    SmsFirmwareScanEntry {
        path,
        size_bytes,
        sha256: None,
        firmware_id: None,
        status: SmsFirmwareScanStatus::UnsupportedSize,
    }
}
fn scan_error(path: PathBuf, size_bytes: u64, error: io::Error) -> SmsFirmwareScanEntry {
    SmsFirmwareScanEntry {
        path,
        size_bytes,
        sha256: None,
        firmware_id: None,
        status: SmsFirmwareScanStatus::ReadError(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("sun-sms-firmware-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn catalog_preserves_exact_identities_without_claiming_boot_support() {
        let catalog = SmsFirmwareCatalog::sms_default();
        assert_eq!(catalog.entries().len(), 13);

        let reference_hashes = [
            (
                SmsFirmwareId::ExportUsEuV13,
                "477617917a12a30f9f43844909dc2de6e6a617430f5c9a36306c86414a670d50",
            ),
            (
                SmsFirmwareId::EuropeV20RegionUnknown,
                "1eb16fc06ceaf05651d7cfd69d1713e6ddccc4349a511f6fd17e037d71f9d85b",
            ),
            (
                SmsFirmwareId::JapanV21,
                "67846e26764bd862f19179294347f7353a4166b62ac4198a5ec32933b7da486e",
            ),
            (
                SmsFirmwareId::PrototypeV10,
                "cb01de3464797a77b52e82f5f9b05398540df8c1151d31128d49584028589062",
            ),
            (
                SmsFirmwareId::StoreDisplayUnitUsa,
                "6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30",
            ),
            (
                SmsFirmwareId::AlexKiddUsEuBrazil1990,
                "0c08e17b0ecc3967e1094f12841fdc97fdcbbf986e3bf9a06b35b69e7d95e4cd",
            ),
            (
                SmsFirmwareId::HangOnUsEuV34,
                "1a73bc6e1a9973b98432774a1480b3ac1259027a97590d5e67d52745159abbbc",
            ),
            (
                SmsFirmwareId::HangOnSafariHuntUsEuBrazilV24,
                "e9eb04ec80ded8658f765c4eca75cdbe23cbc7d8fed73f9c3db7a868dbf649ff",
            ),
            (
                SmsFirmwareId::MissileDefense3dUsEuV44,
                "13c0639cc037167f53e6151dbdea013758c3d09a76b064a894bf15c39c0a3897",
            ),
            (
                SmsFirmwareId::Unclassified128KiBFirmwareVariant,
                "aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5",
            ),
            (
                SmsFirmwareId::SamsungGamBoyIiKoreaAlexKidd,
                "57abf3c00c82a8e042ebeb2bfe412adac9ba005e9009845236390de3ee645248",
            ),
            (
                SmsFirmwareId::SonicEurope,
                "c51ec80b7a609c5ee3d203ceee2b602ae4dfb4479caf15dc1d030c40c0364e93",
            ),
        ];
        for (id, expected_sha256) in reference_hashes {
            assert_eq!(
                catalog
                    .descriptor(id)
                    .unwrap()
                    .descriptor
                    .expected_sha256(),
                &decode_sha256(expected_sha256)
            );
        }
        assert!(catalog.entries().iter().all(|entry| {
            entry.boot_evidence != SmsFirmwareBootEvidence::IdentityOnly
                || entry.kind != SmsFirmwareKind::BuiltInGameFirmware
        }));
        let v20 = catalog
            .descriptor(SmsFirmwareId::EuropeV20RegionUnknown)
            .unwrap();
        assert_eq!(v20.descriptor.market(), FirmwareMarket::Unknown);
        assert_eq!(v20.boot_evidence, SmsFirmwareBootEvidence::IdentityOnly);
        assert_eq!(
            catalog
                .descriptor(SmsFirmwareId::SamsungGamBoyIiKoreaAlexKidd)
                .unwrap()
                .mapping,
            SmsFirmwareMapping::Unresolved
        );
        assert_eq!(
            catalog.descriptor(SmsFirmwareId::JapanV21).unwrap().sha1,
            Some("a8c1b39a2e41137835eda6a5de6d46dd9fadbaf2")
        );
        assert_eq!(
            catalog
                .descriptor(SmsFirmwareId::EuropeV20RegionUnknown)
                .unwrap()
                .crc32,
            Some(0xB3D8_54F8)
        );
        assert_eq!(
            catalog
                .descriptor(SmsFirmwareId::AlexKiddUsEuBrazil1990)
                .unwrap()
                .crc32,
            Some(0xCF4A_09EA)
        );
        assert_eq!(
            catalog.descriptor(SmsFirmwareId::SonicEurope).unwrap().sha1,
            Some("6aca0e3dffe461ba1cb11a86cd4caf5b97e1b8df")
        );

        let store_display = catalog
            .descriptor(SmsFirmwareId::StoreDisplayUnitUsa)
            .unwrap();
        assert_eq!(store_display.descriptor.expected_size(), BIOS_16K);
        assert_eq!(
            store_display.descriptor.model(),
            SmsFirmwareModel::StoreDisplayUnit
        );
        assert_eq!(
            store_display.descriptor.market(),
            FirmwareMarket::StoreDisplay
        );
        assert_eq!(
            store_display.descriptor.expected_sha256(),
            &decode_sha256("6f4e6de10f1d07bda695c629c67457bb0248eeb8ffa0c61a2742b8529274de30")
        );
        assert_eq!(store_display.crc32, Some(0xEE2C_29BA));
        assert_eq!(
            store_display.sha1,
            Some("fc465122134d95363112eb51b9ab71db3576cefd")
        );
        assert_eq!(store_display.md5, Some("b264bef9bda264ffe83afcebac21b81f"));
        assert_eq!(
            store_display.kind,
            SmsFirmwareKind::DedicatedHardwareFirmware
        );
        assert_eq!(
            store_display.console,
            SmsFirmwareConsoleVariant::StoreDisplayUnit
        );
        assert_eq!(store_display.mapping, SmsFirmwareMapping::Unresolved);
        assert_eq!(
            store_display.boot_evidence,
            SmsFirmwareBootEvidence::IdentityOnly
        );
        assert!(catalog
            .entries()
            .iter()
            .all(|entry| entry.descriptor.expected_sha256().len() == 32));
        assert!(catalog.entries().iter().all(|entry| {
            entry.id == SmsFirmwareId::Unclassified128KiBFirmwareVariant
                || (entry.crc32.is_some() && entry.sha1.is_some() && entry.md5.is_some())
        }));
        let unclassified = catalog
            .descriptor(SmsFirmwareId::Unclassified128KiBFirmwareVariant)
            .unwrap();
        assert_eq!(unclassified.descriptor.expected_size(), FIRMWARE_128K);
        assert_eq!(
            unclassified.descriptor.expected_sha256(),
            &decode_sha256("aaf39841be10f9cd6908a95a7451c3a0c8ac77125eb412b7a41cad260c888ab5")
        );
        assert_eq!(unclassified.descriptor.market(), FirmwareMarket::Unknown);
        assert_eq!(unclassified.descriptor.built_in_content(), BuiltInContent::Unknown);
        assert_eq!(unclassified.crc32, None);
        assert_eq!(unclassified.sha1, None);
        assert_eq!(unclassified.md5, None);
        assert_eq!(unclassified.kind, SmsFirmwareKind::UnclassifiedFirmware);
        assert_eq!(unclassified.console, SmsFirmwareConsoleVariant::Unknown);
        assert_eq!(unclassified.mapping, SmsFirmwareMapping::Unresolved);
        assert_eq!(
            unclassified.boot_evidence,
            SmsFirmwareBootEvidence::IdentityOnly
        );
    }

    #[test]
    fn prototype_bios_entries_are_identity_only_and_do_not_authorize_mapping() {
        let catalog = SmsFirmwareCatalog::sms_default();

        let m404 = catalog.descriptor(SmsFirmwareId::PrototypeM404).unwrap();
        assert_eq!(m404.descriptor.expected_size(), BIOS_8K);
        assert_eq!(m404.descriptor.market(), FirmwareMarket::Prototype);
        assert_eq!(
            m404.descriptor.expected_sha256(),
            &decode_sha256("2a4371fadb9da65037ccd622adb77fc4c6e9a993ed2034e0e08bc320b4e9b41f")
        );
        assert_eq!(m404.crc32, Some(0x1A15_DFCC));
        assert_eq!(m404.sha1, Some("4a06c8e66261611dce0305217c42138b71331701"));
        assert_eq!(m404.console, SmsFirmwareConsoleVariant::Prototype);
        assert_eq!(m404.mapping, SmsFirmwareMapping::Unresolved);
        assert_eq!(m404.boot_evidence, SmsFirmwareBootEvidence::IdentityOnly);

        let v10 = catalog.descriptor(SmsFirmwareId::PrototypeV10).unwrap();
        assert_eq!(v10.descriptor.expected_size(), BIOS_8K);
        assert_eq!(v10.descriptor.market(), FirmwareMarket::Prototype);
        assert_eq!(
            v10.descriptor.expected_sha256(),
            &decode_sha256("cb01de3464797a77b52e82f5f9b05398540df8c1151d31128d49584028589062")
        );
        assert_eq!(v10.crc32, Some(0x72BE_C693));
        assert_eq!(v10.sha1, Some("29091ff60ef4c22b1ee17aa21e0e75bac6b36474"));
        assert_eq!(v10.console, SmsFirmwareConsoleVariant::Prototype);
        assert_eq!(v10.mapping, SmsFirmwareMapping::Unresolved);
        assert_eq!(v10.boot_evidence, SmsFirmwareBootEvidence::IdentityOnly);
    }

    #[test]
    fn scanner_ignores_names_and_extensions_and_reports_duplicates() {
        let dir = TempDir::new();
        let bytes = b"abc".to_vec();
        let digest: [u8; 32] = sha2::Sha256::digest(&bytes).into();
        let desc = FirmwareDescriptor::new(
            "test",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Unknown,
            "test",
            BuiltInContent::Unknown,
            3,
            digest,
            "synthetic",
        )
        .unwrap();
        let catalog = SmsFirmwareCatalog {
            entries: vec![SmsFirmwareCatalogEntry {
                id: SmsFirmwareId::JapanV21,
                name: "synthetic",
                descriptor: desc,
                crc32: None,
                sha1: None,
                md5: None,
                kind: SmsFirmwareKind::ConventionalBios,
                console: SmsFirmwareConsoleVariant::Sms1,
                mapping: SmsFirmwareMapping::Unresolved,
                boot_evidence: SmsFirmwareBootEvidence::IdentityOnly,
                evidence: &["synthetic"],
            }],
        };
        fs::write(dir.0.join("renamed-no-extension"), &bytes).unwrap();
        fs::write(dir.0.join("anything.bin"), &bytes).unwrap();
        let result = catalog.scan_directory(&dir.0).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].status, SmsFirmwareScanStatus::Identified);
        assert_eq!(result[1].status, SmsFirmwareScanStatus::DuplicateHash);
    }

    #[test]
    fn unsupported_size_is_not_hashed_and_unknown_content_is_reported() {
        let dir = TempDir::new();
        fs::write(dir.0.join("00-small"), [0_u8; 12]).unwrap();
        fs::write(
            dir.0.join("10-renamed-without-extension"),
            [0xA5_u8; BIOS_8K],
        )
        .unwrap();
        fs::write(dir.0.join("20-arbitrary-name.data"), [0x5A_u8; BIOS_16K]).unwrap();
        fs::write(
            dir.0.join("30-unidentified-firmware.rom"),
            [0x3C_u8; FIRMWARE_128K],
        )
        .unwrap();
        let result = SmsFirmwareCatalog::sms_default()
            .scan_directory(&dir.0)
            .unwrap();
        assert_eq!(result[0].status, SmsFirmwareScanStatus::UnsupportedSize);
        assert_eq!(result[0].sha256, None);
        assert_eq!(result[1].status, SmsFirmwareScanStatus::UnknownContent);
        assert!(result[1].sha256.is_some());
        assert_eq!(result[2].size_bytes, BIOS_16K as u64);
        assert_eq!(result[2].status, SmsFirmwareScanStatus::UnknownContent);
        assert!(result[2].sha256.is_some());
        assert_eq!(result[3].size_bytes, FIRMWARE_128K as u64);
        assert_eq!(result[3].status, SmsFirmwareScanStatus::UnknownContent);
        assert!(result[3].sha256.is_some());
    }

    #[test]
    fn selected_firmware_is_revalidated_on_load() {
        let dir = TempDir::new();
        let bytes = b"abc".to_vec();
        let digest: [u8; 32] = sha2::Sha256::digest(&bytes).into();
        let desc = FirmwareDescriptor::new(
            "test",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Unknown,
            "test",
            BuiltInContent::Unknown,
            3,
            digest,
            "synthetic",
        )
        .unwrap();
        let catalog = SmsFirmwareCatalog {
            entries: vec![SmsFirmwareCatalogEntry {
                id: SmsFirmwareId::JapanV21,
                name: "synthetic",
                descriptor: desc,
                crc32: None,
                sha1: None,
                md5: None,
                kind: SmsFirmwareKind::ConventionalBios,
                console: SmsFirmwareConsoleVariant::Sms1,
                mapping: SmsFirmwareMapping::Unresolved,
                boot_evidence: SmsFirmwareBootEvidence::IdentityOnly,
                evidence: &["synthetic"],
            }],
        };
        let path = dir.0.join("bios");
        fs::write(&path, &bytes).unwrap();
        let image = catalog
            .load_validated(&path, SmsFirmwareId::JapanV21)
            .unwrap();
        assert_eq!(image.as_bytes(), b"abc");
        fs::write(&path, b"abd").unwrap();
        assert!(matches!(
            catalog.load_validated(&path, SmsFirmwareId::JapanV21),
            Err(SmsFirmwareLoadError::Validation(
                FirmwareValidationError::Sha256Mismatch { .. }
            ))
        ));
    }
}
