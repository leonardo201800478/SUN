#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use sun_sms_memory::{
    CartridgeImage, CartridgeImageError, CartridgeImageLoadError, SmsMapperDetection, SmsRomHeader,
    detect_sms_mapper,
};

/// Immutable cartridge media loaded before a machine session is created.
///
/// This type validates file loading, records content identity, and classifies
/// software-visible mapper behavior with the frozen V1 algorithm. Classification
/// does not identify physical hardware or authorize mapper variants unsupported by V2.
pub struct SmsRuntimeMedia {
    source: PathBuf,
    image: CartridgeImage,
    header: Option<SmsRomHeader>,
    mapper_detection: SmsMapperDetection,
}

impl core::fmt::Debug for SmsRuntimeMedia {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SmsRuntimeMedia")
            .field("source", &self.source)
            .field("size_bytes", &self.size_bytes())
            .field("sha256", &self.image.sha256_hex())
            .field("header", &self.header)
            .field("mapper_detection", &self.mapper_detection)
            .finish()
    }
}

/// Failure while loading or constructing immutable SMS cartridge media.
#[derive(Debug)]
pub enum SmsRuntimeMediaError {
    Load(CartridgeImageLoadError),
    InvalidImage(CartridgeImageError),
}

impl core::fmt::Display for SmsRuntimeMediaError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Load(error) => write!(f, "{error}"),
            Self::InvalidImage(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SmsRuntimeMediaError {}

impl SmsRuntimeMedia {
    /// Load a complete cartridge file into process-owned immutable memory.
    ///
    /// File I/O is completed here, before execution. The runtime read path never
    /// accesses the filesystem. This operation does not authorize execution.
    pub fn read_file(path: impl AsRef<Path>) -> Result<Self, SmsRuntimeMediaError> {
        let source = path.as_ref().to_path_buf();
        let image = CartridgeImage::read_file(&source).map_err(SmsRuntimeMediaError::Load)?;
        Ok(Self::from_image(source, image))
    }

    /// Take ownership of already loaded bytes and calculate immutable identity.
    pub fn from_bytes(
        source: impl Into<PathBuf>,
        bytes: Vec<u8>,
    ) -> Result<Self, SmsRuntimeMediaError> {
        let image =
            CartridgeImage::from_bytes(bytes).map_err(SmsRuntimeMediaError::InvalidImage)?;
        Ok(Self::from_image(source.into(), image))
    }

    fn from_image(source: PathBuf, image: CartridgeImage) -> Self {
        let header = SmsRomHeader::inspect(image.as_bytes());
        let mapper_detection = detect_sms_mapper(&image);
        Self {
            source,
            image,
            header,
            mapper_detection,
        }
    }

    /// Original host path, retained as metadata only.
    pub fn source(&self) -> &Path {
        &self.source
    }

    /// Exact number of bytes loaded into process-owned memory.
    pub fn size_bytes(&self) -> usize {
        self.image.as_bytes().len()
    }

    /// Raw immutable ROM bytes loaded into process-owned memory.
    pub fn rom_bytes(&self) -> &[u8] {
        self.image.as_bytes()
    }

    /// Content identity, independent of filename and extension.
    pub fn sha256_hex(&self) -> String {
        self.image.sha256_hex()
    }

    /// No-Intro interoperability fingerprint.
    pub fn sha1_hex(&self) -> String {
        self.image.sha1_hex()
    }

    /// CRC-32 interoperability fingerprint.
    pub const fn crc32(&self) -> u32 {
        self.image.crc32()
    }

    /// Optional read-only header metadata. Absence is not a rejection.
    pub const fn header(&self) -> Option<SmsRomHeader> {
        self.header
    }

    /// V1-compatible software mapper classification for this immutable image.
    ///
    /// This is ROM metadata classification only; it is not physical mapper identity.
    pub const fn mapper_detection(&self) -> SmsMapperDetection {
        self.mapper_detection
    }

    /// Borrow immutable bytes for an explicitly authorized mapping stage.
    pub fn image(&self) -> &CartridgeImage {
        &self.image
    }

    /// Transfer the immutable image to the mapping/boot stage.
    pub fn into_image(self) -> CartridgeImage {
        self.image
    }
}

#[cfg(test)]
mod tests {
    use super::{SmsRuntimeMedia, SmsRuntimeMediaError};
    use sun_sms_memory::{SMS_HEADER_MAGIC, SmsSoftwareMapper};

    #[test]
    fn loads_immutable_media_and_records_v1_default_sega_mapper_classification() {
        let mut bytes = vec![0xFF; 0x8000];
        bytes[0x7FF0..0x7FF8].copy_from_slice(SMS_HEADER_MAGIC);
        bytes[0x7FFE] = 0xA3;
        bytes[0x7FFF] = 0x30;

        let media = SmsRuntimeMedia::from_bytes("synthetic.sms", bytes.clone()).unwrap();

        assert_eq!(media.source().to_string_lossy(), "synthetic.sms");
        assert_eq!(media.size_bytes(), 0x8000);
        assert_eq!(
            media.sha256_hex(),
            sun_sms_memory::CartridgeImage::from_bytes(bytes)
                .unwrap()
                .sha256_hex()
        );
        assert_eq!(media.header().unwrap().offset(), 0x7FF0);
        assert_eq!(media.header().unwrap().version(), 3);
        assert_eq!(
            media.mapper_detection().mapper(),
            SmsSoftwareMapper::SegaStandard
        );
        assert_eq!(media.image().as_bytes().len(), 0x8000);
    }

    #[test]
    fn header_absence_does_not_reject_a_nonempty_cartridge_image() {
        let media = SmsRuntimeMedia::from_bytes("japanese.sms", vec![0x00; 0x4000]).unwrap();
        assert!(media.header().is_none());
        assert_eq!(media.size_bytes(), 0x4000);
    }

    #[test]
    fn empty_cartridge_media_is_rejected() {
        assert!(matches!(
            SmsRuntimeMedia::from_bytes("empty.sms", Vec::new()),
            Err(SmsRuntimeMediaError::InvalidImage(_))
        ));
    }
}
