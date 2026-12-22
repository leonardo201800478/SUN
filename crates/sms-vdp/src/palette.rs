//! Pure SMS1 CRAM entry decoding and deterministic RGB8 expansion.
//!
//! The SMS1 CRAM byte layout is `--BBGGRR`: two blue, green and red bits.
//! RGB8 expansion repeats the two-bit component pattern (0x00, 0x55, 0xAA,
//! 0xFF). This is a digital presentation mapping, not a measured analogue
//! DAC transfer function or a claim about display gamma.

/// One SMS1 palette color expanded to 8-bit RGB components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sms1RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

const fn expand_two_bit_component(value: u8) -> u8 {
    (value & 0x03) * 0x55
}

/// Decode one SMS1 CRAM byte (`--BBGGRR`) into deterministic RGB8.
///
/// The upper two bits are unused by the SMS1 CRAM format and are ignored.
/// Each two-bit component is expanded to an evenly spaced 8-bit value:
/// 0 -> 0, 1 -> 85, 2 -> 170, 3 -> 255.
///
/// This function is pure and has no VDP, timing, host, or color-profile
/// dependency. The expansion is a software RGB8 convention, not an analogue
/// output measurement.
pub const fn sms1_cram_color_to_rgb(value: u8) -> Sms1RgbColor {
    Sms1RgbColor {
        red: expand_two_bit_component(value),
        green: expand_two_bit_component(value >> 2),
        blue: expand_two_bit_component(value >> 4),
    }
}

/// Convert all 32 SMS1 CRAM entries into an RGB8 palette, preserving indices.
///
/// CRAM is supplied explicitly so this helper cannot mutate or sample VDP
/// state at an implicit time.
pub fn sms1_cram_palette_to_rgb(
    cram: &[u8; crate::CRAM_BYTES],
) -> [Sms1RgbColor; crate::CRAM_BYTES] {
    core::array::from_fn(|index| sms1_cram_color_to_rgb(cram[index]))
}

#[cfg(test)]
mod tests {
    use super::{Sms1RgbColor, sms1_cram_color_to_rgb, sms1_cram_palette_to_rgb};

    #[test]
    fn decodes_red_green_blue_fields_from_sms1_cram_layout() {
        // --BBGGRR: R=1, G=3, B=2.
        assert_eq!(
            sms1_cram_color_to_rgb(0b10_11_01),
            Sms1RgbColor {
                red: 0x55,
                green: 0xFF,
                blue: 0xAA,
            }
        );
    }

    #[test]
    fn maps_all_sixty_four_sms1_colors_to_evenly_spaced_rgb8_values() {
        let levels = [0x00, 0x55, 0xAA, 0xFF];

        for value in 0u8..=0x3F {
            let color = sms1_cram_color_to_rgb(value);
            assert_eq!(color.red, levels[usize::from(value & 0x03)]);
            assert_eq!(color.green, levels[usize::from((value >> 2) & 0x03)]);
            assert_eq!(color.blue, levels[usize::from((value >> 4) & 0x03)]);
        }
    }

    #[test]
    fn ignores_unused_upper_cram_bits() {
        for value in 0u8..=0x3F {
            assert_eq!(
                sms1_cram_color_to_rgb(value),
                sms1_cram_color_to_rgb(value | 0xC0)
            );
        }
    }

    #[test]
    fn converts_all_thirty_two_palette_entries_without_reordering() {
        let mut cram = [0; crate::CRAM_BYTES];
        cram[0] = 0x03;
        cram[1] = 0x0C;
        cram[16] = 0x30;
        cram[31] = 0x3F;

        let palette = sms1_cram_palette_to_rgb(&cram);

        assert_eq!(
            palette[0],
            Sms1RgbColor {
                red: 0xFF,
                green: 0,
                blue: 0,
            }
        );
        assert_eq!(
            palette[1],
            Sms1RgbColor {
                red: 0,
                green: 0xFF,
                blue: 0,
            }
        );
        assert_eq!(
            palette[16],
            Sms1RgbColor {
                red: 0,
                green: 0,
                blue: 0xFF,
            }
        );
        assert_eq!(
            palette[31],
            Sms1RgbColor {
                red: 0xFF,
                green: 0xFF,
                blue: 0xFF,
            }
        );
    }
}
