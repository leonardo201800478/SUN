//! Host-side immutable cartridge image loading.
//!
//! File access occurs only through explicit load calls before machine start.
//! The emulation read path consumes the owned bytes and never touches storage.
//! Host file reads are size-bounded and use a single open handle.

use core::fmt;
use crc32fast::hash as crc32_hash;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CartridgeImageError {
    EmptyImage,
}
impl fmt::Display for CartridgeImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for CartridgeImageError {}

#[derive(Debug)]
pub enum CartridgeImageLoadError {
    Io(io::Error),
    Invalid(CartridgeImageError),
    TooLarge { maximum: u64, actual: u64 },
    SizeChanged { expected: u64, actual: usize },
}
impl fmt::Display for CartridgeImageLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "could not load cartridge image: {error}"),
            Self::Invalid(error) => write!(f, "invalid cartridge image: {error}"),
            Self::TooLarge { maximum, actual } => write!(
                f,
                "cartridge image is too large: maximum {maximum} bytes, got {actual}"
            ),
            Self::SizeChanged { expected, actual } => write!(
                f,
                "cartridge file changed while loading: expected {expected} bytes, got {actual}"
            ),
        }
    }
}
impl std::error::Error for CartridgeImageLoadError {}

/// A complete cartridge file owned by the SUN process and immutable after load.
pub struct CartridgeImage {
    bytes: Box<[u8]>,
    sha256: [u8; 32],
    sha1: [u8; 20],
    crc32: u32,
}
impl core::fmt::Debug for CartridgeImage {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CartridgeImage")
            .field("byte_len", &self.bytes.len())
            .field("sha256", &self.sha256_hex())
            .field("sha1", &self.sha1_hex())
            .field("crc32", &format_args!("{:08x}", self.crc32))
            .finish()
    }
}

impl CartridgeImage {
    /// Take ownership of bytes and calculate their SHA-256 identity.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, CartridgeImageError> {
        if bytes.is_empty() {
            return Err(CartridgeImageError::EmptyImage);
        }
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        let sha1: [u8; 20] = Sha1::digest(&bytes).into();
        let crc32 = crc32_hash(&bytes);
        Ok(Self {
            bytes: bytes.into_boxed_slice(),
            sha256,
            sha1,
            crc32,
        })
    }

    /// Read a complete file into process-owned memory. This is a host lifecycle
    /// operation and must be called before emulated execution begins.
    pub fn read_file(path: impl AsRef<Path>) -> Result<Self, CartridgeImageLoadError> {
        const MAX_SMS_CARTRIDGE_BYTES: u64 = 0x10_0000;
        let path = path.as_ref();
        let mut file = fs::File::open(path).map_err(CartridgeImageLoadError::Io)?;
        let expected = file.metadata().map_err(CartridgeImageLoadError::Io)?.len();
        if expected > MAX_SMS_CARTRIDGE_BYTES {
            return Err(CartridgeImageLoadError::TooLarge {
                maximum: MAX_SMS_CARTRIDGE_BYTES,
                actual: expected,
            });
        }
        let expected_len =
            usize::try_from(expected).map_err(|_| CartridgeImageLoadError::TooLarge {
                maximum: MAX_SMS_CARTRIDGE_BYTES,
                actual: expected,
            })?;
        let mut bytes = vec![0; expected_len];
        file.read_exact(&mut bytes)
            .map_err(CartridgeImageLoadError::Io)?;
        let mut extra = [0_u8; 1];
        if file.read(&mut extra).map_err(CartridgeImageLoadError::Io)? != 0 {
            return Err(CartridgeImageLoadError::SizeChanged {
                expected,
                actual: expected_len.saturating_add(1),
            });
        }
        Self::from_bytes(bytes).map_err(CartridgeImageLoadError::Invalid)
    }

    /// Borrow the immutable bytes without copying.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Return the content identity calculated from the owned bytes.
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Return the No-Intro interoperability SHA-1 fingerprint.
    pub const fn sha1(&self) -> &[u8; 20] {
        &self.sha1
    }

    /// Return the No-Intro interoperability SHA-1 fingerprint as lowercase hexadecimal.
    pub fn sha1_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(40);
        for byte in self.sha1 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }

    /// Return the CRC-32 used by legacy ROM catalog formats.
    pub const fn crc32(&self) -> u32 {
        self.crc32
    }

    /// Return the SHA-256 as lowercase hexadecimal.
    pub fn sha256_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);
        for byte in self.sha256 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }

    pub(crate) fn into_parts(self) -> (Box<[u8]>, [u8; 32], [u8; 20], u32) {
        (self.bytes, self.sha256, self.sha1, self.crc32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owns_exact_bytes_and_known_sha256() {
        let image = CartridgeImage::from_bytes(b"abc".to_vec()).unwrap();
        assert_eq!(image.as_bytes(), b"abc");
        assert_eq!(
            image.sha256_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn rejects_empty_images() {
        assert_eq!(
            CartridgeImage::from_bytes(Vec::new()).err(),
            Some(CartridgeImageError::EmptyImage)
        );
    }
}
