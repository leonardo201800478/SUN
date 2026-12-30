//! V1-compatible software mapper classification for SMS cartridge images.
//!
//! This classifier describes software-visible mapper behavior only. It does not
//! identify a physical mapper chip, board revision, or ASIC. The initial V2
//! runtime admits Sega Standard; recognized variants without a V2 implementation
//! must be rejected rather than silently treated as Sega Standard.

use crate::{CartridgeImage, KoreanMultiCartVariant};

/// Mapper behavior selected by the software cartridge classifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsSoftwareMapper {
    /// Fallback mapper when no recognized special signature is present.
    SegaStandard,
    /// Extended Sega bank-latch path for images larger than 1 MiB (up to 4 MiB).
    SegaExtended,
    /// Codemasters mapper ($0000/$4000/$8000, optional 8 KiB RAM at $A000-$BFFF).
    Codemasters,
    /// Korean mapper (fixed slots 0-1, switchable slot 2 via $A000).
    Korean,
    /// MSX / Zemina 8 KiB mapper ($0000-$0003 controlling $4000-$BFFF).
    Msx,
    /// Nemesis (MSX 8 KiB variant with $0000-$1FFF initially mapped to last 8 KiB bank).
    Nemesis,
    /// Janggun 8 KiB mapper ($4000/$6000/$8000/$A000 + $FFFE/$FFFF with bit-reversal).
    Janggun,
    /// 4 PAK All Action mapper ($3FFE/$7FFF/$BFFF).
    FourPak,
    /// Korean multi-cartridge mapper family (11 Gearsystem variants).
    KoreanMultiCart(KoreanMultiCartVariant),
}

/// Reason used by the software classifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsMapperDetectionBasis {
    /// Exact CRC-32 match against verified special-mapper catalog entries.
    KnownCrc32Table,
    /// Valid Codemasters signature at $7FE0 with the TMR SEGA marker.
    CodemastersHeaderSignature,
    /// Bank-aligned image larger than 1 MiB (Sega Extended up to 4 MiB).
    SegaExtendedHeaderAndCapacity,
    /// Z80 bank-write instruction heuristic ($A000 / $0002-$0003 vs $FFFF).
    Z80BankWriteHeuristic,
    /// No special signature matched; defaults to the Sega Standard mapper.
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

/// Classify a cartridge using Gearsystem-aligned decision order:
/// 1. Exact CRC-32 catalog for non-standard mappers (Nemesis, Janggun, 4PAK, MSX, Korean, Codemasters).
/// 2. Codemasters header signature at $7FE0.
/// 3. Large bank-aligned images (> 1 MiB) -> Sega Extended.
/// 4. Z80 bank-write heuristic for unheadered Korean ($A000) / MSX ($0002-$0003) ROMs.
/// 5. Sega Standard fallback.
pub fn detect_sms_mapper(image: &CartridgeImage) -> SmsMapperDetection {
    if let Some(mapper) = lookup_known_crc32_mapper(image.crc32()) {
        return SmsMapperDetection {
            mapper,
            basis: SmsMapperDetectionBasis::KnownCrc32Table,
        };
    }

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

    if bytes.len() > 0x8000
        && !has_sega_header(bytes)
        && let Some(mapper) = detect_by_z80_bank_write_heuristic(bytes)
    {
        return SmsMapperDetection {
            mapper,
            basis: SmsMapperDetectionBasis::Z80BankWriteHeuristic,
        };
    }

    SmsMapperDetection {
        mapper: SmsSoftwareMapper::SegaStandard,
        basis: SmsMapperDetectionBasis::V1DefaultSegaFallback,
    }
}

/// Verified CRC-32 catalog for non-standard SMS mappers (aligned with Gearsystem / SMS Power).
fn lookup_known_crc32_mapper(crc32: u32) -> Option<SmsSoftwareMapper> {
    use KoreanMultiCartVariant as Kmc;
    match crc32 {
        // Nemesis (Korea) — MSX 8 KiB variant with last bank at $0000-$1FFF
        0xE316_C06D => Some(SmsSoftwareMapper::Nemesis),
        // Janggun-ui Adeul (Korea)
        0x1929_49D5 => Some(SmsSoftwareMapper::Janggun),
        // 4 PAK All Action (Australia)
        0xA67F_2A5C => Some(SmsSoftwareMapper::FourPak),
        // Codemasters titles (including variants without TMR SEGA header)
        0x2982_2980 // Cosmic Spacehead (Europe)
        | 0x6CAA_625B // Cosmic Spacehead (Europe) (En,Fr,De,Es)
        | 0xB966_4AE1 // Fantastic Dizzy (Europe)
        | 0xC888_222B // Fantastic Dizzy (Europe) (En,Fr,De,Es,It)
        | 0xA577_CE46 // Micro Machines (Europe)
        | 0x8813_514B // Excellent Dizzy Collection (Europe)
        | 0xAA14_0C9C // Excellent Dizzy Collection (Proto)
        | 0xC870_3D4C // Ernie Els Golf (Europe)
        | 0x7298_1057 // Dropzone (Europe)
        | 0xD87A_C9B8 // S.S. Lucifer - Man Overboard! (Europe)
        | 0x688E_9661 // Pete Sampras Tennis (Europe)
        => Some(SmsSoftwareMapper::Codemasters),
        // Korean ($A000) mapper titles
        0x89B7_9E77 // Dallyeora Pigu-Wang / Dodgeball King (Korea)
        | 0x97D0_3541 // Sangokushi 3 (Korea)
        | 0x9292_22C4 // Jang Pung II (Korea)
        | 0x18FB_98A3 // Jang Pung 3 (Korea)
        | 0x17AB_6883 // FA Tetris (Korea)
        | 0x9FA7_27A0 // Street Fighter II (Korea)
        => Some(SmsSoftwareMapper::Korean),
        // MSX / Zemina 8 KiB mapper titles
        0x4455_25E2 // Penguin Adventure (Korea)
        | 0xF89A_F3CC // Knightmare II - The Maze of Galious (Korea)
        | 0x5A1C_3DDE // Knightmare II alt
        | 0x83F0_EEDE // Street Master (Korea)
        | 0x9195_C34C // Super Boy 3 (Korea)
        | 0xA052_58F5 // Wonsiin (Korea)
        | 0x0696_5ED9 // F-1 Spirit - The Way to Formula-1 (Korea)
        | 0x77EF_E84A // Cyborg Z (Korea)
        | 0x0A77_FA5E // Nemesis 2 (Korea)
        | 0x8640_E7E8 // The Three Dragon Story (Korea)
        | 0x565C_799F // Xyzolog (Korea)
        | 0xC84D_2559 // Zemina / Nemesis 2 alt
        | 0x4C1B_E662 // Super Bioman 1 (Korea)
        | 0xD1CC_08EE // Flashpoint (Korea)
        => Some(SmsSoftwareMapper::Msx),
        // Korean Multi-carts: Hi-Com 3-in-1 (A..F) & 8-in-1 (A..C)
        0x98AF_0236 | 0x6EBF_E1C3 | 0x81A3_6A4F | 0x8D2D_695D | 0x82C0_9B57 | 0x4088_EEB4
        | 0xFBA9_4148 | 0x8333_C86E | 0x00E9_809F => {
            Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::FfffHiCom))
        }
        // Korean Multi-carts: 128 Hap, Game Mo-eumjip 188 Hap (v0/v1)
        0xBA5E_C0E3 | 0x380D_7400 | 0xC766_01E0 => {
            Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Addr2000Xor1F))
        }
        // Korean Multi-carts: 11 Hap Gam-Boy
        0x4342_DB9D => Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Sms32Kb2000)),
        // Korean Multi-carts: 2 Hap in 1 (Moai-ui Bomul + David II)
        0x1B3E_032E => Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Msx32Kb2000)),
        // Korean Multi-carts: Zemina 4-in-1
        0x7CD5_1467 => Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Addr0000XorFf)),
        // Korean Multi-carts: Game Chongjiphap 200, Super Game World 30/75/260, Super Multi Game 75/125, 270 Hap
        0x38B3_A72F | 0xD305_6492 | 0xAB07_ECD4 | 0x0CDE_0938 | 0xE6AD_4D4B | 0xC29B_B8CD
        | 0x660B_F6EC | 0xEB77_90DE => Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Msx8Kb0300)),
        // Korean Multi-carts: Zemina Best 25 / 39 / 88
        0xE6C9_C046 | 0xD816_9FE2 | 0x3C33_9D9E => {
            Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::MsxSms8000))
        }
        // Korean Multi-carts: Super Game 45
        0xEDB1_3847 => Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Fffe)),
        // Korean Multi-carts: Super Game 180 / 200 / 52 Hap
        0x4E20_2AA2 | 0xBA5D_2776 | 0xA841_C0B7 => {
            Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Bffc))
        }
        // Korean Multi-carts: Super Game 150 / 270
        0x1B89_56D1 | 0xD9EF_7D69 => Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::Fff3Fffc)),
        // Korean Multi-carts: Pigu-Wang 7 Hap / 42 Hap / 65 Hap / Mega Mode 138
        0xF60E_71EC | 0x5390_4167 | 0x7F66_7485 | 0xC0AC_6956 => {
            Some(SmsSoftwareMapper::KoreanMultiCart(Kmc::MdFff5))
        }
        _ => None,
    }
}

/// Scan the first 32 KiB for `LD ($nnnn), A` (`0x32 lo hi`) bank-switch opcodes
/// to classify unheadered Korean ($A000) and MSX ($0002/$0003) ROMs.
fn detect_by_z80_bank_write_heuristic(rom: &[u8]) -> Option<SmsSoftwareMapper> {
    let limit = rom.len().min(0x8000);
    if limit < 3 {
        return None;
    }
    let mut sega_hits = 0u32;
    let mut korean_hits = 0u32;
    let mut msx_hits = 0u32;
    let mut xor1f_hits = 0u32;
    let mut i = 0;
    while i + 2 < limit {
        if rom[i] == 0x32 {
            let addr = u16::from_le_bytes([rom[i + 1], rom[i + 2]]);
            match addr {
                0xFFFD..=0xFFFF => sega_hits += 1,
                0xA000 => korean_hits += 1,
                0x0000..=0x0003 => msx_hits += 1,
                0x2000 => xor1f_hits += 1,
                _ => {}
            }
        }
        i += 1;
    }
    if korean_hits >= 2 && korean_hits > sega_hits && korean_hits >= msx_hits {
        Some(SmsSoftwareMapper::Korean)
    } else if xor1f_hits >= 2 && xor1f_hits > sega_hits && xor1f_hits >= msx_hits {
        Some(SmsSoftwareMapper::KoreanMultiCart(
            KoreanMultiCartVariant::Addr2000Xor1F,
        ))
    } else if msx_hits >= 2 && msx_hits > sega_hits {
        Some(SmsSoftwareMapper::Msx)
    } else {
        None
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
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) || hour > 23 || minute > 59 {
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
        CODEMASTERS_HEADER_OFFSET, ROM_BANK_BYTES, SEGA_HEADER_OFFSET, SmsMapperDetectionBasis,
        SmsSoftwareMapper, TMR_SEGA_MAGIC, detect_sms_mapper,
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

    #[test]
    fn z80_heuristic_detects_unheadered_korean_and_msx_roms() {
        let mut korean = vec![0u8; 0x1_0000];
        // Two LD ($A000), A instructions
        korean[0x100..0x103].copy_from_slice(&[0x32, 0x00, 0xA0]);
        korean[0x200..0x203].copy_from_slice(&[0x32, 0x00, 0xA0]);
        let detected_korean = detect_sms_mapper(&image(korean));
        assert_eq!(detected_korean.mapper(), SmsSoftwareMapper::Korean);
        assert_eq!(
            detected_korean.basis(),
            SmsMapperDetectionBasis::Z80BankWriteHeuristic
        );

        let mut msx = vec![0u8; 0x1_0000];
        // LD ($0002), A and LD ($0003), A instructions
        msx[0x100..0x103].copy_from_slice(&[0x32, 0x02, 0x00]);
        msx[0x200..0x203].copy_from_slice(&[0x32, 0x03, 0x00]);
        let detected_msx = detect_sms_mapper(&image(msx));
        assert_eq!(detected_msx.mapper(), SmsSoftwareMapper::Msx);
        assert_eq!(
            detected_msx.basis(),
            SmsMapperDetectionBasis::Z80BankWriteHeuristic
        );
    }
}
