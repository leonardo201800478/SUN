//! RGB8 expansion for an already-composed, static SMS1 Mode 4 frame.
//!
//! This is a pure presentation conversion. It does not sample or mutate VDP
//! state, publish a host framebuffer, advance CHRONOS, or infer raster timing.

use super::{VdpComposedScanline, VdpMode4StaticFrame};
use crate::{
    CRAM_BYTES, Sms1RgbColor, VDP_MODE4_STATIC_FRAME_LINES, VDP_SCANLINE_WIDTH,
    sms1_cram_palette_to_rgb,
};

/// One RGB8 scanline with the VDP composition metadata retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpRgbScanline {
    /// RGB8 pixels in left-to-right display order.
    pub pixels: [Sms1RgbColor; VDP_SCANLINE_WIDTH],
    /// Whether each output pixel originated from the backdrop.
    pub backdrop: [bool; VDP_SCANLINE_WIDTH],
    /// Visible SAT index, or `u8::MAX` when no sprite is visible.
    pub sprite_indices: [u8; VDP_SCANLINE_WIDTH],
    pub sprite_collision: bool,
    pub sprite_overflow: bool,
    pub sprite_overflow_index: Option<u8>,
    pub sprites_on_line: u8,
}

impl VdpRgbScanline {
    fn from_composed(scanline: &VdpComposedScanline, palette: &[Sms1RgbColor; CRAM_BYTES]) -> Self {
        Self {
            pixels: core::array::from_fn(|x| {
                palette[usize::from(scanline.palette_indices[x] & 0x1F)]
            }),
            backdrop: scanline.backdrop,
            sprite_indices: scanline.sprite_indices,
            sprite_collision: scanline.sprite_collision,
            sprite_overflow: scanline.sprite_overflow,
            sprite_overflow_index: scanline.sprite_overflow_index,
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

/// Exact output-buffer length required by the SMS1 Mode 4 RGBA8 conversion.
pub const VDP_RGBA8_FRAME_BYTES: usize = VDP_SCANLINE_WIDTH * VDP_MODE4_STATIC_FRAME_LINES * 4;

/// Failure to write a complete RGBA8 frame into a caller-owned buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpRgba8BufferError {
    InvalidLength { expected: usize, actual: usize },
}

impl core::fmt::Display for VdpRgba8BufferError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VdpRgba8BufferError {}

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

    /// Write the static frame into an exactly-sized, caller-owned RGBA8 buffer.
    ///
    /// Layout is row-major, tightly packed, four bytes per pixel in R, G, B, A
    /// order. Alpha is always 255 because the SMS1 palette conversion produces
    /// opaque presentation pixels; this is a host-format convention, not a
    /// claim about an electrical VDP alpha channel.
    ///
    /// The method performs no allocation and does not modify the frame or CRAM.
    /// Length is validated before the first output byte is written, so a length
    /// error leaves the caller's buffer unchanged.
    pub fn write_rgba8_into(
        &self,
        cram: &[u8; CRAM_BYTES],
        output: &mut [u8],
    ) -> Result<(), VdpRgba8BufferError> {
        if output.len() != VDP_RGBA8_FRAME_BYTES {
            return Err(VdpRgba8BufferError::InvalidLength {
                expected: VDP_RGBA8_FRAME_BYTES,
                actual: output.len(),
            });
        }

        let palette = sms1_cram_palette_to_rgb(cram);
        for (line_index, scanline) in self.scanlines.iter().enumerate() {
            let row_start = line_index * VDP_SCANLINE_WIDTH * 4;
            for (x, palette_index) in scanline.palette_indices.iter().copied().enumerate() {
                let color = palette[usize::from(palette_index)];
                let pixel_start = row_start + x * 4;
                output[pixel_start] = color.red;
                output[pixel_start + 1] = color.green;
                output[pixel_start + 2] = color.blue;
                output[pixel_start + 3] = u8::MAX;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{VDP_RGBA8_FRAME_BYTES, VdpRgbScanline, VdpRgbStaticFrame};
    use crate::{
        CRAM_BYTES, Sms1RgbColor, VDP_MODE4_STATIC_FRAME_LINES, VdpComposedScanline,
        VdpMode4StaticFrame,
    };

    fn composed_scanline(palette_index: u8) -> VdpComposedScanline {
        VdpComposedScanline {
            palette_indices: [palette_index; 256],
            backdrop: [true; 256],
            sprite_indices: [u8::MAX; 256],
            sprite_collision: true,
            sprite_overflow: true,
            sprite_overflow_index: Some(8),
            sprites_on_line: 8,
        }
    }

    fn static_frame(palette_index: u8) -> VdpMode4StaticFrame {
        VdpMode4StaticFrame {
            scanlines: vec![composed_scanline(palette_index); VDP_MODE4_STATIC_FRAME_LINES]
                .into_boxed_slice(),
        }
    }

    #[test]
    fn converts_all_static_frame_pixels_using_the_supplied_cram_snapshot() {
        let source = static_frame(20);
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
        let source = static_frame(0);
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
        let source = static_frame(31);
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

    #[test]
    fn writes_rgba8_in_row_major_rgba_order_with_opaque_alpha() {
        let source = static_frame(20);
        let mut cram = [0; CRAM_BYTES];
        cram[20] = 0b10_01_11;
        let mut output = vec![0xCC; VDP_RGBA8_FRAME_BYTES];

        source.write_rgba8_into(&cram, &mut output).unwrap();

        assert_eq!(&output[0..4], &[0xFF, 0x55, 0xAA, 0xFF]);
        let last_pixel = VDP_RGBA8_FRAME_BYTES - 4;
        assert_eq!(
            &output[last_pixel..last_pixel + 4],
            &[0xFF, 0x55, 0xAA, 0xFF]
        );
    }

    #[test]
    fn rejects_short_and_long_rgba8_buffers_without_mutation() {
        let source = static_frame(0);
        for length in [VDP_RGBA8_FRAME_BYTES - 1, VDP_RGBA8_FRAME_BYTES + 1] {
            let mut output = vec![0xA5; length];
            let original = output.clone();

            let error = source.write_rgba8_into(&[0; CRAM_BYTES], &mut output);

            assert_eq!(
                error,
                Err(super::VdpRgba8BufferError::InvalidLength {
                    expected: VDP_RGBA8_FRAME_BYTES,
                    actual: length,
                })
            );
            assert_eq!(output, original);
        }
    }

    #[test]
    fn writes_distinct_rows_at_the_expected_offsets() {
        let mut first = composed_scanline(1);
        let mut last = composed_scanline(31);
        first.palette_indices[0] = 1;
        last.palette_indices[0] = 31;
        let mut scanlines = vec![composed_scanline(0); VDP_MODE4_STATIC_FRAME_LINES];
        scanlines[0] = first;
        scanlines[191] = last;
        let source = VdpMode4StaticFrame {
            scanlines: scanlines.into_boxed_slice(),
        };
        let mut cram = [0; CRAM_BYTES];
        cram[1] = 0x03;
        cram[31] = 0x3F;
        let mut output = vec![0; VDP_RGBA8_FRAME_BYTES];

        source.write_rgba8_into(&cram, &mut output).unwrap();

        assert_eq!(&output[0..4], &[255, 0, 0, 255]);
        let last_row_first_pixel = 191 * 256 * 4;
        assert_eq!(
            &output[last_row_first_pixel..last_row_first_pixel + 4],
            &[255, 255, 255, 255]
        );
    }
}
