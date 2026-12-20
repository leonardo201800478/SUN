//! Read-only inspection of the optional Sega 8-bit cartridge header.
//!
//! Header metadata is descriptive only. It does not select a mapper, infer a
//! physical board revision, or establish a video clock standard.

/// Sega header signature present at the beginning of a standard SMS/GG header.
pub const SMS_HEADER_MAGIC: &[u8; 8] = b"TMR SEGA";

/// Known locations probed by Sega 8-bit software/BIOS tooling.
pub const SMS_HEADER_OFFSETS: [usize; 3] = [0x1FF0, 0x3FF0, 0x7FF0];

/// System/market encoded in the high nibble of header byte 15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsHeaderRegion {
    SmsJapan,
    SmsExport,
    GameGearJapan,
    GameGearExport,
    GameGearInternational,
    Unknown(u8),
}

impl SmsHeaderRegion {
    const fn from_nibble(value: u8) -> Self {
        match value {
            0x3 => Self::SmsJapan,
            0x4 => Self::SmsExport,
            0x5 => Self::GameGearJapan,
            0x6 => Self::GameGearExport,
            0x7 => Self::GameGearInternational,
            other => Self::Unknown(other),
        }
    }
}

/// ROM-size code in the low nibble of header byte 15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsHeaderRomSize {
    KiB8,
    KiB16,
    KiB32,
    KiB48,
    KiB64,
    KiB128,
    KiB256,
    KiB512,
    MiB1,
    Unknown(u8),
}

impl SmsHeaderRomSize {
    const fn from_nibble(value: u8) -> Self {
        match value {
            0xA => Self::KiB8,
            0xB => Self::KiB16,
            0xC => Self::KiB32,
            0xD => Self::KiB48,
            0xE => Self::KiB64,
            0xF => Self::KiB128,
            0x0 => Self::KiB256,
            0x1 => Self::KiB512,
            0x2 => Self::MiB1,
            other => Self::Unknown(other),
        }
    }

    /// Return the nominal header size, if the code is recognized.
    ///
    /// This value is metadata, not a replacement for the actual image length.
    pub const fn nominal_bytes(self) -> Option<usize> {
        match self {
            Self::KiB8 => Some(8 * 1024),
            Self::KiB16 => Some(16 * 1024),
            Self::KiB32 => Some(32 * 1024),
            Self::KiB48 => Some(48 * 1024),
            Self::KiB64 => Some(64 * 1024),
            Self::KiB128 => Some(128 * 1024),
            Self::KiB256 => Some(256 * 1024),
            Self::KiB512 => Some(512 * 1024),
            Self::MiB1 => Some(1024 * 1024),
            Self::Unknown(_) => None,
        }
    }
}

/// Parsed fields that can be read without changing the ROM image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsRomHeader {
    offset: usize,
    region: SmsHeaderRegion,
    rom_size: SmsHeaderRomSize,
    version: u8,
}

impl SmsRomHeader {
    /// Find the first recognized header at a documented candidate offset.
    ///
    /// Japanese commercial cartridges may omit or repurpose this header area;
    /// therefore absence is not an invalid-ROM verdict.
    pub fn inspect(image: &[u8]) -> Option<Self> {
        SMS_HEADER_OFFSETS.iter().find_map(|&offset| {
            let header = image.get(offset..offset.checked_add(16)?)?;
            if header.get(..SMS_HEADER_MAGIC.len())? != SMS_HEADER_MAGIC {
                return None;
            }

            let version_and_region = *header.get(14)?;
            let region_and_size = *header.get(15)?;

            Some(Self {
                offset,
                region: SmsHeaderRegion::from_nibble(region_and_size >> 4),
                rom_size: SmsHeaderRomSize::from_nibble(region_and_size & 0x0F),
                version: version_and_region & 0x0F,
            })
        })
    }

    pub const fn offset(self) -> usize {
        self.offset
    }

    pub const fn region(self) -> SmsHeaderRegion {
        self.region
    }

    pub const fn rom_size(self) -> SmsHeaderRomSize {
        self.rom_size
    }

    pub const fn version(self) -> u8 {
        self.version
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SmsHeaderRegion, SmsHeaderRomSize, SmsRomHeader, SMS_HEADER_MAGIC,
    };

    fn image_with_header(offset: usize, region_and_size: u8) -> Vec<u8> {
        let mut image = vec![0; offset + 16];
        image[offset..offset + 8].copy_from_slice(SMS_HEADER_MAGIC);
        image[offset + 14] = 0xA3;
        image[offset + 15] = region_and_size;
        image
    }

    #[test]
    fn japanese_sms_region_is_three_and_export_is_four() {
        let japan = image_with_header(0x7FF0, 0x30);
        let export = image_with_header(0x7FF0, 0x40);

        assert_eq!(
            SmsRomHeader::inspect(&japan).unwrap().region(),
            SmsHeaderRegion::SmsJapan
        );
        assert_eq!(
            SmsRomHeader::inspect(&export).unwrap().region(),
            SmsHeaderRegion::SmsExport
        );
    }

    #[test]
    fn recognizes_each_documented_header_location() {
        for offset in [0x1FF0, 0x3FF0, 0x7FF0] {
            let image = image_with_header(offset, 0x30);
            assert_eq!(SmsRomHeader::inspect(&image).unwrap().offset(), offset);
        }
    }

    #[test]
    fn reports_version_and_nominal_rom_size_without_rewriting_image() {
        let image = image_with_header(0x7FF0, 0x30);
        let original = image.clone();
        let header = SmsRomHeader::inspect(&image).unwrap();

        assert_eq!(header.version(), 3);
        assert_eq!(header.rom_size(), SmsHeaderRomSize::KiB256);
        assert_eq!(header.rom_size().nominal_bytes(), Some(256 * 1024));
        assert_eq!(image, original);
    }

    #[test]
    fn missing_or_unknown_header_data_is_not_fabricated() {
        let no_header = vec![0; 0x8000];
        assert_eq!(SmsRomHeader::inspect(&no_header), None);

        let unknown = image_with_header(0x7FF0, 0xA9);
        let header = SmsRomHeader::inspect(&unknown).unwrap();
        assert_eq!(header.region(), SmsHeaderRegion::Unknown(0xA));
        assert_eq!(header.rom_size(), SmsHeaderRomSize::Unknown(0x9));
        assert_eq!(header.rom_size().nominal_bytes(), None);
    }

    #[test]
    fn game_gear_region_codes_remain_distinct_from_sms() {
        let image = image_with_header(0x7FF0, 0x50);
        assert_eq!(
            SmsRomHeader::inspect(&image).unwrap().region(),
            SmsHeaderRegion::GameGearJapan
        );
    }
}
