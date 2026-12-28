//! V1-compatible software mapper classification for SMS cartridge images.
//!
//! This classifier describes software-visible mapper behavior only. It does not
//! identify a physical mapper chip, board revision, or ASIC. The initial V2
//! runtime admits Sega Standard; recognized variants without a V2 implementation
//! must be rejected rather than silently treated as Sega Standard.

use crate::CartridgeImage;

/// Mapper behavior selected by the frozen V1 cartridge classifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsSoftwareMapper {
    /// V1 fallback mapper when no recognized special signature is present.
    SegaStandard,
    /// V1 extended Sega bank-latch path for large homebrew images.
    SegaExtended,
    /// V1 Codemasters mapper identified by its narrow ROM signature.
    Codemasters,
}

/// Reason used by the V1-compatible software classifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsMapperDetectionBasis {
    /// Valid Codemasters signature at $7FE0 with the TMR SEGA marker.
    CodemastersHeaderSignature,
    /// TMR SEGA marker plus a bank-aligned image larger than 1 MiB.
    SegaExtendedHeaderAndCapacity,
    /// No special V1 signature matched; V1 defaults to the Sega mapper.
    V1DefaultSegaFallback,
}

/// Result of software mapper classification. This is not physical hardware identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsMapperDetection {
    mapper: SmsSoftwareMapper,
    basis: SmsMapperDetectionBasis,
}

impl SmsMapperDetection {
    /// Classified software-visible mapper behavior.
    pub const fn mapper(self) -> SmsSoftwareMapper {
        self.mapper
    }

    /// V1 classification branch that selected the mapper behavior.
    pub const fn basis(self) -> SmsMapperDetectionBasis {
        self.basis
    }
}

/// Classify a cartridge using the frozen V1 decision order:
/// Codemasters signature, then large TMR SEGA image, then Sega Standard fallback.
///
/// The fallback is deliberate V1 behavior; absence of a header does not reject
/// a cartridge. A returned mapper variant still requires an implementation and
/// profile admission before a runtime may execute it.
pub fn detect_sms_mapper(image: &CartridgeImage) -> SmsMapperDetection {
    let bytes = image.as_bytes();
    if has_codemasters_header(bytes) {
        return SmsMapperDetection {
            mapper: SmsSoftwareMapper::Codemasters,
            basis: SmsMapperDetectionBasis::CodemastersHeaderSignature,
        };
    }

    if bytes.len() > STANDARD_SEGA_MAX_ROM_BYTES
        && bytes.len().is_multiple_of(ROM_BANK_BYTES)
        && has_sega_header(bytes)
    {
        return SmsMapperDetection {
            mapper: SmsSoftwareMapper::SegaExtended,
            basis: SmsMapperDetectionBasis::SegaExtendedHeaderAndCapacity,
        };
    }

    SmsMapperDetection {
        mapper: SmsSoftwareMapper::SegaStandard,
        basis: SmsMapperDetectionBasis::V1DefaultSegaFallback,
    }
}

const STANDARD_SEGA_MAX_ROM_BYTES: usize = 0x10_0000;
const ROM_BANK_BYTES: usize = 0x4000;
const TMR_SEGA_MAGIC: &[u8; 8] = b"TMR SEGA";
const CODEMASTERS_HEADER_OFFSET: usize = 0x7FE0;
const SEGA_HEADER_OFFSET: usize = 0x7FF0;

fn is_bcd(value: u8) -> bool {
    value >> 4 <= 9 && value & 0x0F <= 9
}

/// Narrow V1 Codemasters signature; arbitrary SDSC or TMR metadata is not enough.
fn has_codemasters_header(rom: &[u8]) -> bool {
    if rom.len() < 0x8000 || !rom.len().is_multiple_of(ROM_BANK_BYTES) {
        return false;
    }
    if &rom[SEGA_HEADER_OFFSET..SEGA_HEADER_OFFSET + TMR_SEGA_MAGIC.len()] != TMR_SEGA_MAGIC {
        return false;
    }

    let header = &rom[CODEMASTERS_HEADER_OFFSET..SEGA_HEADER_OFFSET];
    if usize::from(header[0]) != rom.len() / ROM_BANK_BYTES
        || !header[1..6].iter().copied().all(is_bcd)
        || header[10..].iter().any(|value| *value != 0)
    {
        return false;
    }

    let day = (header[1] >> 4) * 10 + (header[1] & 0x0F);
    let month = (header[2] >> 4) * 10 + (header[2] & 0x0F);
    let hour = (header[4] >> 4) * 10 + (header[4] & 0x0F);
    let minute = (header[5] >> 4) * 10 + (header[5] & 0x0F);
    if !(1..=31).contains(&day)
        || !(1..=12).contains(&month)
        || hour > 23
        || minute > 59
    {
        return false;
    }

    let checksum = u16::from_le_bytes([header[6], header[7]]);
    let complement = u16::from_le_bytes([header[8], header[9]]);
    checksum.wrapping_add(complement) == 0
}

fn has_sega_header(rom: &[u8]) -> bool {
    rom.len() >= 0x8000
        && &rom[SEGA_HEADER_OFFSET..SEGA_HEADER_OFFSET + TMR_SEGA_MAGIC.len()] == TMR_SEGA_MAGIC
}

#[cfg(test)]
mod tests {
    use super::{
        detect_sms_mapper, SmsMapperDetectionBasis, SmsSoftwareMapper, CODEMASTERS_HEADER_OFFSET,
        ROM_BANK_BYTES, SEGA_HEADER_OFFSET, TMR_SEGA_MAGIC,
    };
    use crate::CartridgeImage;

    fn image(bytes: Vec<u8>) -> CartridgeImage {
        CartridgeImage::from_bytes(bytes).unwrap()
    }

    fn codemasters_image(size: usize) -> Vec<u8> {
        assert!(size >= 0x8000 && size.is_multiple_of(ROM_BANK_BYTES));
        let mut bytes = vec![0; size];
        bytes[SEGA_HEADER_OFFSET..SEGA_HEADER_OFFSET + TMR_SEGA_MAGIC.len()]
            .copy_from_slice(TMR_SEGA_MAGIC);
        let header = &mut bytes[CODEMASTERS_HEADER_OFFSET..SEGA_HEADER_OFFSET];
        header[0] = (size / ROM_BANK_BYTES) as u8;
        header[1] = 0x01; // day
        header[2] = 0x01; // month
        header[3] = 0x24; // year (BCD)
        header[4] = 0x12; // hour
        header[5] = 0x34; // minute
        let checksum = 0x1234_u16;
        header[6..8].copy_from_slice(&checksum.to_le_bytes());
        header[8..10].copy_from_slice(&checksum.wrapping_neg().to_le_bytes());
        bytes
    }

    #[test]
    fn absent_or_non_codemasters_header_uses_v1_sega_standard_fallback() {
        for bytes in [vec![0x00; 0x4000], vec![0xFF; 0x8000]] {
            let detected = detect_sms_mapper(&image(bytes));
            assert_eq!(detected.mapper(), SmsSoftwareMapper::SegaStandard);
            assert_eq!(
                detected.basis(),
                SmsMapperDetectionBasis::V1DefaultSegaFallback
            );
        }
    }

    #[test]
    fn complete_codemasters_signature_has_priority_over_extended_sega_detection() {
        for size in [0x8000, 0x20_000, 0x20_0000] {
            let detected = detect_sms_mapper(&image(codemasters_image(size)));
            assert_eq!(detected.mapper(), SmsSoftwareMapper::Codemasters);
            assert_eq!(
                detected.basis(),
                SmsMapperDetectionBasis::CodemastersHeaderSignature
            );
        }
    }

    #[test]
    fn large_bank_aligned_tmr_sega_image_is_classified_as_extended() {
        let mut bytes = vec![0xFF; 0x10_4000];
        bytes[SEGA_HEADER_OFFSET..SEGA_HEADER_OFFSET + TMR_SEGA_MAGIC.len()]
            .copy_from_slice(TMR_SEGA_MAGIC);
        let detected = detect_sms_mapper(&image(bytes));
        assert_eq!(detected.mapper(), SmsSoftwareMapper::SegaExtended);
        assert_eq!(
            detected.basis(),
            SmsMapperDetectionBasis::SegaExtendedHeaderAndCapacity
        );
    }

    #[test]
    fn malformed_codemasters_signatures_do_not_override_v1_sega_fallback() {
        let mut invalid_bcd = codemasters_image(0x8000);
        invalid_bcd[CODEMASTERS_HEADER_OFFSET + 1] = 0x1A;

        let mut invalid_date = codemasters_image(0x8000);
        invalid_date[CODEMASTERS_HEADER_OFFSET + 1] = 0x00;

        let mut invalid_complement = codemasters_image(0x8000);
        invalid_complement[CODEMASTERS_HEADER_OFFSET + 8] ^= 1;

        let mut invalid_reserved = codemasters_image(0x8000);
        invalid_reserved[CODEMASTERS_HEADER_OFFSET + 10] = 1;

        for bytes in [
            invalid_bcd,
            invalid_date,
            invalid_complement,
            invalid_reserved,
        ] {
            let detected = detect_sms_mapper(&image(bytes));
            assert_eq!(detected.mapper(), SmsSoftwareMapper::SegaStandard);
            assert_eq!(
                detected.basis(),
                SmsMapperDetectionBasis::V1DefaultSegaFallback
            );
        }
    }

    #[test]
    fn codemasters_signature_requires_tmr_sega_and_bank_count_match() {
        let mut missing_marker = codemasters_image(0x8000);
        missing_marker[SEGA_HEADER_OFFSET] = b'X';

        let mut wrong_bank_count = codemasters_image(0x8000);
        wrong_bank_count[CODEMASTERS_HEADER_OFFSET] = 3;

        for bytes in [missing_marker, wrong_bank_count] {
            let detected = detect_sms_mapper(&image(bytes));
            assert_eq!(detected.mapper(), SmsSoftwareMapper::SegaStandard);
        }
    }
}
