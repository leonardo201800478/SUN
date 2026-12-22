#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use sun_sms_memory::{
    CartridgeImage, CartridgeImageError, CartridgeImageLoadError, SmsRomHeader,
};

/// Immutable cartridge media loaded before a machine session is created.
///
/// This type validates file loading and records content identity. It does not
/// select a mapper, bank registers, hardware profile, BIOS path or reset state.
pub struct SmsRuntimeMedia {
    source: PathBuf,
    image: CartridgeImage,
    header: Option<SmsRomHeader>,
}

impl core::fmt::Debug for SmsRuntimeMedia {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SmsRuntimeMedia")
            .field("source", &self.source)
            .field("size_bytes", &self.size_bytes())
            .field("sha256", &self.image.sha256_hex())
            .field("header", &self.header)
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
        Self {
            source,
            image,
            header,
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
    use sun_sms_memory::SMS_HEADER_MAGIC;

    #[test]
    fn loads_immutable_media_and_records_content_identity_without_mapper_guessing() {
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
        // The TMR SEGA header is descriptive metadata only; no mapper is chosen.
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
