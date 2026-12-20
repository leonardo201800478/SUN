//! RGB8 expansion for an already-composed, static SMS1 Mode 4 frame.
//!
//! This is a pure presentation conversion. It does not sample or mutate VDP
//! state, publish a host framebuffer, advance CHRONOS, or infer raster timing.

use super::{VDP_MODE4_STATIC_FRAME_LINES, VdpComposedScanline, VdpMode4StaticFrame};
use crate::{CRAM_BYTES, Sms1RgbColor, sms1_cram_palette_to_rgb};

/// One RGB8 scanline with the VDP composition metadata retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpRgbScanline {
    /// RGB8 pixels in left-to-right display order.
    pub pixels: [Sms1RgbColor; 256],
    /// Whether each output pixel originated from the backdrop.
    pub backdrop: [bool; 256],
    /// Visible SAT index, or `u8::MAX` when no sprite is visible.
    pub sprite_indices: [u8; 256],
    pub sprite_collision: bool,
    pub sprite_overflow: bool,
    pub sprites_on_line: u8,
}

impl VdpRgbScanline {
    fn from_composed(scanline: &VdpComposedScanline, palette: &[Sms1RgbColor; CRAM_BYTES]) -> Self {
        Self {
            pixels: core::array::from_fn(|x| palette[usize::from(scanline.palette_indices[x])]),
            backdrop: scanline.backdrop,
            sprite_indices: scanline.sprite_indices,
            sprite_collision: scanline.sprite_collision,
            sprite_overflow: scanline.sprite_overflow,
            sprites_on_line: scanline.sprites_on_line,
        }
    }
}

/// RGB8 representation of a static SMS1 Mode 4 frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpRgbStaticFrame {
    scanlines: Box<[VdpRgbScanline]>,
}

impl VdpRgbStaticFrame {
    /// Return all 192 RGB8 scanlines in display order.
    pub fn scanlines(&self) -> &[VdpRgbScanline] {
        &self.scanlines
    }

    /// Return one scanline, or `None` outside the 192-line display.
    pub fn scanline(&self, index: usize) -> Option<&VdpRgbScanline> {
        self.scanlines.get(index)
    }
}

impl VdpMode4StaticFrame {
    /// Convert this static palette-index frame using an explicitly supplied
    /// snapshot of all 32 SMS1 CRAM entries.
    ///
    /// Every palette index is resolved through the supplied CRAM snapshot.
    /// The source frame and CRAM are not modified. This conversion is a
    /// deterministic RGB8 presentation mapping, not an analogue DAC model.
    pub fn convert_to_rgb8(&self, cram: &[u8; CRAM_BYTES]) -> VdpRgbStaticFrame {
        let palette = sms1_cram_palette_to_rgb(cram);
        let scanlines = self
            .scanlines
            .iter()
            .map(|scanline| VdpRgbScanline::from_composed(scanline, &palette))
            .collect::<Vec<_>>()
            .into_boxed_slice();

        VdpRgbStaticFrame { scanlines }
    }
}

#[cfg(test)]
mod tests {
    use super::{VDP_MODE4_STATIC_FRAME_LINES, VdpRgbScanline, VdpRgbStaticFrame};
    use crate::{CRAM_BYTES, Sms1RgbColor, VdpComposedScanline, VdpMode4StaticFrame};

    fn composed_scanline(palette_index: u8) -> VdpComposedScanline {
        VdpComposedScanline {
            palette_indices: [palette_index; 256],
            backdrop: [true; 256],
            sprite_indices: [u8::MAX; 256],
            sprite_collision: true,
            sprite_overflow: true,
            sprites_on_line: 8,
        }
    }

    #[test]
    fn converts_all_static_frame_pixels_using_the_supplied_cram_snapshot() {
        let source = VdpMode4StaticFrame {
            scanlines: vec![composed_scanline(20); VDP_MODE4_STATIC_FRAME_LINES].into_boxed_slice(),
        };
        let mut cram = [0; CRAM_BYTES];
        cram[20] = 0b10_01_11; // R=3, G=1, B=2.

        let frame = source.convert_to_rgb8(&cram);

        let expected = Sms1RgbColor {
            red: 0xFF,
            green: 0x55,
            blue: 0xAA,
        };
        assert_eq!(frame.scanlines().len(), VDP_MODE4_STATIC_FRAME_LINES);
        assert_eq!(frame.scanline(0).unwrap().pixels, [expected; 256]);
        assert_eq!(frame.scanline(191).unwrap().pixels, [expected; 256]);
        assert!(frame.scanline(192).is_none());
    }

    #[test]
    fn retains_scanline_composition_metadata() {
        let source = VdpMode4StaticFrame {
            scanlines: vec![composed_scanline(0); VDP_MODE4_STATIC_FRAME_LINES].into_boxed_slice(),
        };

        let frame = source.convert_to_rgb8(&[0; CRAM_BYTES]);
        let line = frame.scanline(0).unwrap();

        assert_eq!(line.backdrop, [true; 256]);
        assert_eq!(line.sprite_indices, [u8::MAX; 256]);
        assert!(line.sprite_collision);
        assert!(line.sprite_overflow);
        assert_eq!(line.sprites_on_line, 8);
    }

    #[test]
    fn conversion_does_not_mutate_the_source_frame_or_cram() {
        let source = VdpMode4StaticFrame {
            scanlines: vec![composed_scanline(31); VDP_MODE4_STATIC_FRAME_LINES].into_boxed_slice(),
        };
        let original_source = source.clone();
        let cram = [0x3F; CRAM_BYTES];

        let _: VdpRgbStaticFrame = source.convert_to_rgb8(&cram);

        assert_eq!(source, original_source);
        assert_eq!(cram, [0x3F; CRAM_BYTES]);
    }

    #[test]
    fn palette_indices_remain_in_their_original_pixel_positions() {
        let mut scanline = composed_scanline(0);
        scanline.palette_indices[0] = 1;
        scanline.palette_indices[255] = 31;
        let source = VdpMode4StaticFrame {
            scanlines: vec![scanline; VDP_MODE4_STATIC_FRAME_LINES].into_boxed_slice(),
        };
        let mut cram = [0; CRAM_BYTES];
        cram[1] = 0x03;
        cram[31] = 0x3F;

        let frame = source.convert_to_rgb8(&cram);
        let line = frame.scanline(0).unwrap();

        assert_eq!(
            line.pixels[0],
            Sms1RgbColor {
                red: 255,
                green: 0,
                blue: 0
            }
        );
        assert_eq!(
            line.pixels[255],
            Sms1RgbColor {
                red: 255,
                green: 255,
                blue: 255
            }
        );
    }

    #[test]
    fn rgb_scanline_type_keeps_expected_pixel_width() {
        let _: Option<VdpRgbScanline> = None;
        assert_eq!(core::mem::size_of::<[Sms1RgbColor; 256]>(), 768);
    }
}
