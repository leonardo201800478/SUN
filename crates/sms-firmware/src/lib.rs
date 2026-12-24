#![forbid(unsafe_code)]

//! Immutable SMS firmware image identity and content validation.
//!
//! This crate does not map firmware into a machine, select a physical console
//! profile, perform host I/O, or implement BIOS behavior. Those responsibilities
//! remain with later boot and machine-integration contracts.

use core::fmt;
use sha2::{Digest, Sha256};

/// SMS hardware family for which a firmware descriptor is catalogued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmsFirmwareModel {
    /// Sega Master System console hardware with a system firmware ROM.
    MasterSystem,
    /// Dedicated retail Store Display Unit hardware; not a standard SMS console.
    StoreDisplayUnit,
}

/// Market or provenance class associated with a firmware revision.
///
/// This is firmware metadata, not a physical console profile selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FirmwareMarket {
    /// Japanese firmware market.
    Japan,
    /// Export firmware shared by multiple non-Japanese markets.
    Export,
    /// European firmware market.
    Europe,
    /// Korean firmware market.
    Korea,
    /// Prototype firmware without retail-market classification.
    Prototype,
    /// Firmware used by a store display unit.
    StoreDisplay,
    /// The market classification is not established by accepted evidence.
    Unknown,
}

mod boot_profile;
pub use boot_profile::{
    AcceptedFirmwareIdentity, BootBlockReason, BootPlan, BootProfile, BootProfileError,
    FirmwarePresence, ProfileAcceptance, ProfileEvidence, SmsBootPolicy, SmsPhysicalModel,
    SmsVideoStandard, resolve_boot_plan,
};

mod catalog;
pub use catalog::{
    SmsFirmwareBootEvidence, SmsFirmwareCatalog, SmsFirmwareCatalogEntry,
    SmsFirmwareConsoleVariant, SmsFirmwareId, SmsFirmwareIdentifyError, SmsFirmwareKind,
    SmsFirmwareLoadError, SmsFirmwareMapping, SmsFirmwareScanEntry, SmsFirmwareScanStatus,
};

/// Known built-in content associated with a firmware image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltInContent {
    /// No built-in game is known for this firmware.
    None,
    /// Snail Maze is embedded in the firmware.
    SnailMaze,
    /// Hang-On is embedded in the firmware.
    HangOn,
    /// Safari Hunt is embedded in the firmware.
    SafariHunt,
    /// Hang-On and Safari Hunt are both embedded in the firmware.
    HangOnAndSafariHunt,
    /// Missile Defense 3-D is embedded in the firmware.
    MissileDefense3D,
    /// Alex Kidd in Miracle World is embedded in the firmware.
    AlexKiddInMiracleWorld,
    /// Sonic the Hedgehog is embedded in the firmware.
    Sonic,
    /// Content has not been established by accepted evidence.
    Unknown,
}

/// Errors in static firmware metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareDescriptorError {
    /// The catalog identifier is empty.
    EmptyId,
    /// The firmware revision label is empty.
    EmptyRevision,
    /// The provenance reference is empty.
    EmptyProvenance,
    /// The descriptor declares an empty image.
    ZeroExpectedSize,
}

impl fmt::Display for FirmwareDescriptorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for FirmwareDescriptorError {}

/// Immutable, content-addressed metadata for one exact firmware image.
///
/// A descriptor requires a known SHA-256 and expected size. Firmware revisions
/// whose digest is UNKNOWN must not be represented as validated catalog entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmwareDescriptor {
    id: &'static str,
    model: SmsFirmwareModel,
    market: FirmwareMarket,
    revision: &'static str,
    built_in_content: BuiltInContent,
    expected_size: usize,
    expected_sha256: [u8; 32],
    provenance: &'static str,
}

impl FirmwareDescriptor {
    /// Construct a descriptor for a firmware image with a verified digest.
    ///
    /// The caller must supply provenance for the exact bytes represented by
    /// expected_sha256. A filename or region guess is not sufficient evidence.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        id: &'static str,
        model: SmsFirmwareModel,
        market: FirmwareMarket,
        revision: &'static str,
        built_in_content: BuiltInContent,
        expected_size: usize,
        expected_sha256: [u8; 32],
        provenance: &'static str,
    ) -> Result<Self, FirmwareDescriptorError> {
        if id.is_empty() {
            return Err(FirmwareDescriptorError::EmptyId);
        }
        if revision.is_empty() {
            return Err(FirmwareDescriptorError::EmptyRevision);
        }
        if provenance.is_empty() {
            return Err(FirmwareDescriptorError::EmptyProvenance);
        }
        if expected_size == 0 {
            return Err(FirmwareDescriptorError::ZeroExpectedSize);
        }

        Ok(Self {
            id,
            model,
            market,
            revision,
            built_in_content,
            expected_size,
            expected_sha256,
            provenance,
        })
    }

    /// Return the stable catalog identifier.
    pub const fn id(&self) -> &'static str {
        self.id
    }

    /// Return the SMS model associated with this firmware.
    pub const fn model(&self) -> SmsFirmwareModel {
        self.model
    }

    /// Return the market/provenance classification.
    pub const fn market(&self) -> FirmwareMarket {
        self.market
    }

    /// Return the documented revision label.
    pub const fn revision(&self) -> &'static str {
        self.revision
    }

    /// Return the known built-in game classification.
    pub const fn built_in_content(&self) -> BuiltInContent {
        self.built_in_content
    }

    /// Return the exact expected image size in bytes.
    pub const fn expected_size(&self) -> usize {
        self.expected_size
    }

    /// Return the SHA-256 digest required by this descriptor.
    pub const fn expected_sha256(&self) -> &[u8; 32] {
        &self.expected_sha256
    }

    /// Return the provenance reference for the expected bytes.
    pub const fn provenance(&self) -> &'static str {
        self.provenance
    }
}

/// Errors validating bytes against a firmware descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareValidationError {
    /// The supplied image has no bytes.
    EmptyImage,
    /// The supplied image length differs from the descriptor.
    SizeMismatch {
        /// Exact byte length declared by the descriptor.
        expected: usize,
        /// Actual byte length supplied by the caller.
        actual: usize,
    },
    /// The computed content digest differs from the descriptor.
    Sha256Mismatch {
        /// Digest required by the descriptor.
        expected: [u8; 32],
        /// Digest computed from the supplied image.
        actual: [u8; 32],
    },
}

impl fmt::Display for FirmwareValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyImage => f.write_str("firmware image is empty"),
            Self::SizeMismatch { expected, actual } => {
                write!(
                    f,
                    "firmware size mismatch: expected {expected}, got {actual}"
                )
            }
            Self::Sha256Mismatch { .. } => {
                f.write_str("firmware SHA-256 does not match its descriptor")
            }
        }
    }
}

impl std::error::Error for FirmwareValidationError {}

/// Validated immutable firmware bytes owned by the SUN process.
///
/// The image does not expose mutable access to its backing bytes. It deliberately
/// has no filesystem loader and no machine-mapping behavior.
pub struct FirmwareImage {
    descriptor: FirmwareDescriptor,
    bytes: Box<[u8]>,
    sha256: [u8; 32],
}

impl FirmwareImage {
    /// Validate and take ownership of firmware bytes.
    ///
    /// Validation order is deterministic: empty input, exact byte length, then
    /// SHA-256. No partially validated image is returned on failure.
    pub fn from_bytes(
        bytes: Vec<u8>,
        descriptor: FirmwareDescriptor,
    ) -> Result<Self, FirmwareValidationError> {
        if bytes.is_empty() {
            return Err(FirmwareValidationError::EmptyImage);
        }

        if bytes.len() != descriptor.expected_size {
            return Err(FirmwareValidationError::SizeMismatch {
                expected: descriptor.expected_size,
                actual: bytes.len(),
            });
        }

        let digest = Sha256::digest(&bytes);
        let mut sha256 = [0_u8; 32];
        sha256.copy_from_slice(&digest);

        if sha256 != descriptor.expected_sha256 {
            return Err(FirmwareValidationError::Sha256Mismatch {
                expected: descriptor.expected_sha256,
                actual: sha256,
            });
        }

        Ok(Self {
            descriptor,
            bytes: bytes.into_boxed_slice(),
            sha256,
        })
    }

    /// Return the validated descriptor.
    pub const fn descriptor(&self) -> &FirmwareDescriptor {
        &self.descriptor
    }

    /// Borrow the immutable firmware bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Transfer the complete validated firmware image without splitting or copying it.
    pub fn into_bytes(self) -> Box<[u8]> {
        self.bytes
    }

    /// Return the SHA-256 computed from the owned bytes.
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Return the computed SHA-256 as 64 lowercase hexadecimal characters.
    pub fn sha256_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);

        for byte in self.sha256 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }

        output
    }
}

impl fmt::Debug for FirmwareImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FirmwareImage")
            .field("descriptor", &self.descriptor)
            .field("byte_len", &self.bytes.len())
            .field("sha256", &self.sha256_hex())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BuiltInContent, FirmwareDescriptor, FirmwareDescriptorError, FirmwareImage, FirmwareMarket,
        FirmwareValidationError, SmsFirmwareModel,
    };

    const SHA256_ABC: [u8; 32] = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];

    fn descriptor(expected_size: usize, expected_sha256: [u8; 32]) -> FirmwareDescriptor {
        FirmwareDescriptor::new(
            "test.sms-bios",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Export,
            "test-revision",
            BuiltInContent::Unknown,
            expected_size,
            expected_sha256,
            "synthetic unit-test vector",
        )
        .expect("test descriptor is valid")
    }

    #[test]
    fn accepts_exact_bytes_and_exposes_immutable_identity() {
        let image = FirmwareImage::from_bytes(b"abc".to_vec(), descriptor(3, SHA256_ABC))
            .expect("known SHA-256 vector must validate");

        assert_eq!(image.as_bytes(), b"abc");
        assert_eq!(image.sha256(), &SHA256_ABC);
        assert_eq!(
            image.sha256_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(image.descriptor().id(), "test.sms-bios");
        assert_eq!(image.descriptor().model(), SmsFirmwareModel::MasterSystem);
        assert_eq!(image.descriptor().market(), FirmwareMarket::Export);
    }

    #[test]
    fn rejects_empty_image_before_hash_validation() {
        assert_eq!(
            FirmwareImage::from_bytes(Vec::new(), descriptor(3, SHA256_ABC))
                .expect_err("empty firmware must be rejected"),
            FirmwareValidationError::EmptyImage
        );
    }

    #[test]
    fn rejects_wrong_size_before_hash_validation() {
        assert_eq!(
            FirmwareImage::from_bytes(b"ab".to_vec(), descriptor(3, SHA256_ABC))
                .expect_err("wrong size must be rejected"),
            FirmwareValidationError::SizeMismatch {
                expected: 3,
                actual: 2,
            }
        );
    }

    #[test]
    fn rejects_one_byte_mutation() {
        let mut bytes = b"abc".to_vec();
        bytes[2] = b'd';

        assert!(matches!(
            FirmwareImage::from_bytes(bytes, descriptor(3, SHA256_ABC)),
            Err(FirmwareValidationError::Sha256Mismatch { .. })
        ));
    }

    #[test]
    fn rejects_incomplete_descriptor_metadata() {
        assert_eq!(
            FirmwareDescriptor::new(
                "",
                SmsFirmwareModel::MasterSystem,
                FirmwareMarket::Japan,
                "v2.1",
                BuiltInContent::None,
                3,
                SHA256_ABC,
                "source",
            )
            .expect_err("empty id must be rejected"),
            FirmwareDescriptorError::EmptyId
        );
    }

    #[test]
    fn debug_output_does_not_expose_firmware_bytes() {
        let image = FirmwareImage::from_bytes(b"abc".to_vec(), descriptor(3, SHA256_ABC))
            .expect("known SHA-256 vector must validate");

        let debug = format!("{image:?}");
        assert!(!debug.contains("abc"));
        assert!(debug.contains("sha256"));
    }
}
