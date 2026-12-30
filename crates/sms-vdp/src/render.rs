//! Pure, line-level SMS1 Mode 4 background rendering.
//!
//! This module reads the current VDP state but never advances time, mutates
//! registers/status, evaluates sprites, or models writes during a scanline.
//! It returns palette indices rather than RGB so CRAM conversion and host
//! presentation remain separate from the VDP device model.

use core::fmt;

mod frame_rgb;
pub use frame_rgb::{
    VDP_RGBA8_FRAME_BYTES, VdpRgbScanline, VdpRgbStaticFrame, VdpRgba8BufferError,
};

use super::{DisplayHeight, SmsVdp, VRAM_ADDRESS_MASK, VdpMode4Selection, mode4_selection};

mod sprites;
pub use sprites::{
    SpriteLimitMode, VdpComposedScanline, VdpSpriteScanline, compose_mode4_scanline,
};

pub const VDP_SCANLINE_WIDTH: usize = 256;
const SMS1_MODE4_NAME_TABLE_BASE_MASK: u8 = 0x0E;
const SMS1_MODE4_NAME_TABLE_ROW_BYTES: u16 = 64;
const SMS1_MODE4_NAME_TABLE_ROWS: u16 = 28;
const SMS1_MODE4_BACKDROP_PALETTE_BASE: u8 = 16;

const fn build_planar_row_lut() -> [[u64; 256]; 4] {
    let mut table = [[0u64; 256]; 4];
    let mut plane = 0;
    while plane < 4 {
        let mut value = 0;
        while value < 256 {
            let mut packed = 0u64;
            let mut pixel = 0;
            while pixel < 8 {
                let bit = (value >> (7 - pixel)) & 1;
                packed |= (bit as u64) << (pixel * 8 + plane);
                pixel += 1;
            }
            table[plane][value] = packed;
            value += 1;
        }
        plane += 1;
    }
    table
}

// Each entry expands one planar byte into eight byte-wide pixel contributions.
// Combining four entries produces eight complete 4-bit palette indices.
const SMS1_PLANAR_ROW_LUT: [[u64; 256]; 4] = build_planar_row_lut();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpRenderBlockReason {
    Mode4NotEnabled,
    UnsupportedDisplayHeight,
    Mode4M3ClearUnresolved,
    InvalidModeCombination,
    Sms1HorizontalSpriteZoomSelectionUnresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpRenderError {
    BlockUnresolved(VdpRenderBlockReason),
    InvalidScanline {
        scanline: u16,
        display_height: DisplayHeight,
    },
}

impl fmt::Display for VdpRenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VdpRenderError {}

/// Background-only scanline output. Values are CRAM indices, not RGB colors.
///
/// `priority` carries the tile priority bit for a future sprite compositor.
/// `backdrop` distinguishes border/backdrop pixels from actual tile pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpBackgroundScanline {
    pub palette_indices: [u8; VDP_SCANLINE_WIDTH],
    pub priority: [bool; VDP_SCANLINE_WIDTH],
    pub backdrop: [bool; VDP_SCANLINE_WIDTH],
}

impl SmsVdp {
    /// Render one 256-pixel SMS1 Mode 4 background scanline from the current
    /// register/VRAM state.
    ///
    /// The caller supplies the logical display height and the vertical-scroll
    /// value latched for this active display. This SMS1 implementation supports
    /// only 192-line Mode 4. 224/240-line modes belong to later VDP variants and
    /// remain unresolved here. The renderer does not infer when R9 becomes active.
    ///
    /// When the left-column mask is disabled, the leading fine-scroll pixels
    /// use the SMS1 tile-$100 palette selector (plane 1, pixel 4), including the
    /// low three bits of the caller-supplied latched vertical scroll and the R3
    /// plane-address mask. This models functional pixel selection only; it does
    /// not claim a dot-accurate fetch phase or bus-arbitration behavior.
    ///
    /// This is a stable-state pixel calculation, not a raster scheduler. It
    /// does not model mid-scanline register/CRAM writes, sprite composition,
    /// collision/overflow, horizontal timing, or frame publication.
    pub fn render_background_scanline(
        &self,
        scanline: u16,
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
    ) -> Result<VdpBackgroundScanline, VdpRenderError> {
        if display_height != DisplayHeight::Lines192 {
            return Err(VdpRenderError::BlockUnresolved(
                VdpRenderBlockReason::UnsupportedDisplayHeight,
            ));
        }
        if scanline >= display_height.lines() {
            return Err(VdpRenderError::InvalidScanline {
                scanline,
                display_height,
            });
        }

        let r0 = self.registers[0];
        let r1 = self.registers[1];
        match mode4_selection(self.part_number, r0, r1) {
            VdpMode4Selection::Mode4(DisplayHeight::Lines192) if r0 & 0x02 != 0 => {}
            VdpMode4Selection::Mode4(DisplayHeight::Lines192) => {
                return Err(VdpRenderError::BlockUnresolved(
                    VdpRenderBlockReason::Mode4M3ClearUnresolved,
                ));
            }
            VdpMode4Selection::Mode4(_) => {
                return Err(VdpRenderError::BlockUnresolved(
                    VdpRenderBlockReason::UnsupportedDisplayHeight,
                ));
            }
            VdpMode4Selection::NotMode4 => {
                return Err(VdpRenderError::BlockUnresolved(
                    VdpRenderBlockReason::Mode4NotEnabled,
                ));
            }
            VdpMode4Selection::InvalidTextMode => {
                return Err(VdpRenderError::BlockUnresolved(
                    VdpRenderBlockReason::InvalidModeCombination,
                ));
            }
        }

        let backdrop_index = SMS1_MODE4_BACKDROP_PALETTE_BASE + (self.registers[7] & 0x0F);

        // SMS1 R1 D6 is display enable: set means visible, clear means blank.
        if r1 & 0x40 == 0 {
            return Ok(VdpBackgroundScanline {
                palette_indices: [backdrop_index; VDP_SCANLINE_WIDTH],
                priority: [false; VDP_SCANLINE_WIDTH],
                backdrop: [true; VDP_SCANLINE_WIDTH],
            });
        }

        let mut output = VdpBackgroundScanline {
            palette_indices: [0; VDP_SCANLINE_WIDTH],
            priority: [false; VDP_SCANLINE_WIDTH],
            backdrop: [false; VDP_SCANLINE_WIDTH],
        };

        let horizontal_scroll = if r0 & 0x40 != 0 && scanline < 16 {
            0
        } else {
            self.registers[8]
        };
        let r2 = self.registers[2];
        let name_table_base = u16::from(r2 & SMS1_MODE4_NAME_TABLE_BASE_MASK) << 10;
        let mask_name_row_high_bit = r2 & 0x01 == 0;
        let pattern_mask_low_planes =
            ((u16::from(self.registers[3]) << 6) | 0x003F) & VRAM_ADDRESS_MASK;
        let pattern_mask_high_planes =
            ((u16::from(self.registers[4] & 0x07) << 11) | 0x07FF) & VRAM_ADDRESS_MASK;
        let fine_scroll_leading_pixels = usize::from(horizontal_scroll & 0x07);
        if fine_scroll_leading_pixels != 0 {
            // SMS1 selects BG color 0 for the leading fine-scroll pixels
            // from plane 1, pixel 4 of tile $100. The source row includes
            // the low three bits of the latched vertical scroll.
            let selector_row = (scanline + u16::from(latched_vertical_scroll & 0x07) + 7) & 0x07;
            let raw_selector_address = 0x2000 + selector_row * 4 + 1;
            let selector_address = raw_selector_address & pattern_mask_low_planes;
            let fine_scroll_leading_palette_base =
                if self.vram[selector_address as usize] & 0x08 != 0 {
                    16
                } else {
                    0
                };
            output.palette_indices[..fine_scroll_leading_pixels]
                .fill(fine_scroll_leading_palette_base);
        }

        let vertical_lock = r0 & 0x80 != 0;
        let split_x = if vertical_lock {
            192
        } else {
            VDP_SCANLINE_WIDTH
        };
        let raw_source_y_left = scanline + u16::from(latched_vertical_scroll);
        let source_y_left = if raw_source_y_left >= SMS1_MODE4_NAME_TABLE_ROWS * 8 {
            raw_source_y_left - SMS1_MODE4_NAME_TABLE_ROWS * 8
        } else {
            raw_source_y_left
        };

        self.render_background_segment(
            &mut output.palette_indices,
            &mut output.priority,
            fine_scroll_leading_pixels,
            split_x,
            horizontal_scroll,
            source_y_left,
            name_table_base,
            mask_name_row_high_bit,
            pattern_mask_low_planes,
            pattern_mask_high_planes,
        );
        if vertical_lock {
            // scanline < 192 < 224, so effective_vertical_scroll == 0 yields source_y == scanline.
            self.render_background_segment(
                &mut output.palette_indices,
                &mut output.priority,
                192,
                VDP_SCANLINE_WIDTH,
                horizontal_scroll,
                scanline,
                name_table_base,
                mask_name_row_high_bit,
                pattern_mask_low_planes,
                pattern_mask_high_planes,
            );
        }

        Ok(output)
    }

    fn render_background_into_buffers(
        &self,
        scanline: u16,
        latched_vertical_scroll: u8,
        palette_indices: &mut [u8; VDP_SCANLINE_WIDTH],
        priority: &mut [bool; VDP_SCANLINE_WIDTH],
    ) {
        let r0 = self.registers[0];
        let horizontal_scroll = if r0 & 0x40 != 0 && scanline < 16 {
            0
        } else {
            self.registers[8]
        };
        let r2 = self.registers[2];
        let name_table_base = u16::from(r2 & SMS1_MODE4_NAME_TABLE_BASE_MASK) << 10;
        let mask_name_row_high_bit = r2 & 0x01 == 0;
        let pattern_mask_low_planes =
            ((u16::from(self.registers[3]) << 6) | 0x003F) & VRAM_ADDRESS_MASK;
        let pattern_mask_high_planes =
            ((u16::from(self.registers[4] & 0x07) << 11) | 0x07FF) & VRAM_ADDRESS_MASK;
        let fine_scroll_leading_pixels = usize::from(horizontal_scroll & 0x07);
        if fine_scroll_leading_pixels != 0 {
            let selector_row = (scanline + u16::from(latched_vertical_scroll & 0x07) + 7) & 0x07;
            let raw_selector_address = 0x2000 + selector_row * 4 + 1;
            let selector_address = raw_selector_address & pattern_mask_low_planes;
            let fine_scroll_leading_palette_base =
                if self.vram[selector_address as usize] & 0x08 != 0 {
                    16
                } else {
                    0
                };
            palette_indices[..fine_scroll_leading_pixels].fill(fine_scroll_leading_palette_base);
        }

        let vertical_lock = r0 & 0x80 != 0;
        let split_x = if vertical_lock {
            192
        } else {
            VDP_SCANLINE_WIDTH
        };
        let raw_source_y_left = scanline + u16::from(latched_vertical_scroll);
        let source_y_left = if raw_source_y_left >= SMS1_MODE4_NAME_TABLE_ROWS * 8 {
            raw_source_y_left - SMS1_MODE4_NAME_TABLE_ROWS * 8
        } else {
            raw_source_y_left
        };

        self.render_background_segment(
            palette_indices,
            priority,
            fine_scroll_leading_pixels,
            split_x,
            horizontal_scroll,
            source_y_left,
            name_table_base,
            mask_name_row_high_bit,
            pattern_mask_low_planes,
            pattern_mask_high_planes,
        );
        if vertical_lock {
            self.render_background_segment(
                palette_indices,
                priority,
                192,
                VDP_SCANLINE_WIDTH,
                horizontal_scroll,
                scanline,
                name_table_base,
                mask_name_row_high_bit,
                pattern_mask_low_planes,
                pattern_mask_high_planes,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_background_segment(
        &self,
        output_palette: &mut [u8; VDP_SCANLINE_WIDTH],
        output_priority: &mut [bool; VDP_SCANLINE_WIDTH],
        start_x: usize,
        end_x: usize,
        horizontal_scroll: u8,
        source_y: u16,
        name_table_base: u16,
        mask_name_row_high_bit: bool,
        pattern_mask_low_planes: u16,
        pattern_mask_high_planes: u16,
    ) {
        let tile_row = source_y >> 3;
        // On the SMS1 VDP, R2 bit 0 masks the high bit of the
        // name-table row address. Clearing it mirrors rows 16-27
        // onto rows 0-11.
        let masked_tile_row = if mask_name_row_high_bit {
            tile_row & 0x0F
        } else {
            tile_row
        };
        let name_row_base = name_table_base + masked_tile_row * SMS1_MODE4_NAME_TABLE_ROW_BYTES;
        let tile_pixel_y = (source_y & 0x07) as u8;
        let flipped_pixel_y = 7 - tile_pixel_y;
        let hscroll = u16::from(horizontal_scroll);

        let mut x = start_x;
        while x < end_x {
            let source_x = (x as u16).wrapping_sub(hscroll) & 0x00FF;
            let tile_column = source_x >> 3;
            let first_px = usize::from(source_x & 0x07);
            let span = (8 - first_px).min(end_x - x);

            let name_address = (name_row_base + tile_column * 2) & VRAM_ADDRESS_MASK;
            let name_word = u16::from_le_bytes([
                self.vram[name_address as usize],
                self.vram[((name_address + 1) & VRAM_ADDRESS_MASK) as usize],
            ]);

            let tile_index = name_word & 0x01FF;
            let pattern_y = if name_word & 0x0400 != 0 {
                flipped_pixel_y
            } else {
                tile_pixel_y
            };
            let raw_pattern_base = (tile_index << 5) | (u16::from(pattern_y) << 2);
            let p0 = self.vram[(raw_pattern_base & pattern_mask_low_planes) as usize];
            let p1 = self.vram[((raw_pattern_base | 1) & pattern_mask_low_planes) as usize];
            let p2 = self.vram[((raw_pattern_base | 2) & pattern_mask_high_planes) as usize];
            let p3 = self.vram[((raw_pattern_base | 3) & pattern_mask_high_planes) as usize];
            let expanded = (SMS1_PLANAR_ROW_LUT[0][usize::from(p0)]
                | SMS1_PLANAR_ROW_LUT[1][usize::from(p1)]
                | SMS1_PLANAR_ROW_LUT[2][usize::from(p2)]
                | SMS1_PLANAR_ROW_LUT[3][usize::from(p3)])
            .to_le_bytes();

            let palette_base = if name_word & 0x0800 != 0 { 16u8 } else { 0u8 };
            let priority = name_word & 0x1000 != 0;
            let hflip = name_word & 0x0200 != 0;

            if span == 8 {
                let mut out = [0u8; 8];
                if hflip {
                    for i in 0..8 {
                        out[i] = palette_base + expanded[7 - i];
                    }
                } else {
                    for i in 0..8 {
                        out[i] = palette_base + expanded[i];
                    }
                }
                output_palette[x..x + 8].copy_from_slice(&out);
                if priority {
                    output_priority[x..x + 8].fill(true);
                }
            } else {
                let dst_pal = &mut output_palette[x..x + span];
                if hflip {
                    for (i, slot) in dst_pal.iter_mut().enumerate() {
                        *slot = palette_base + expanded[7 - (first_px + i)];
                    }
                } else {
                    for (i, slot) in dst_pal.iter_mut().enumerate() {
                        *slot = palette_base + expanded[first_px + i];
                    }
                }
                if priority {
                    output_priority[x..x + span].fill(true);
                }
            }

            x += span;
        }
    }
}

/// Number of active SMS1 Mode 4 display lines supported by the static renderer.
pub const VDP_MODE4_STATIC_FRAME_LINES: usize = 192;

/// A pure composition of 192 scanlines rendered from one stable VDP state.
///
/// This is deliberately not a temporally produced video frame: all register,
/// VRAM and CRAM reads come from the same current VDP state. The caller supplies
/// the already-latched vertical-scroll value for each line. No clocks, raster
/// phase, register latches, interrupts, or frame publication are advanced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpMode4StaticFrame {
    scanlines: Box<[VdpComposedScanline]>,
}

impl VdpMode4StaticFrame {
    /// Return the complete ordered scanline slice.
    pub fn scanlines(&self) -> &[VdpComposedScanline] {
        &self.scanlines
    }

    /// Return one composed scanline, or no value outside the 192-line display.
    pub fn scanline(&self, index: usize) -> Option<&VdpComposedScanline> {
        self.scanlines.get(index)
    }
}

impl SmsVdp {
    /// Render a static 192-line SMS1 Mode 4 image from the current VDP state.
    ///
    /// The per-line vertical-scroll values are explicit input because this pure
    /// renderer does not model the time at which R9 is sampled. All other VDP
    /// state is read unchanged for every line; mid-frame register, VRAM and
    /// CRAM writes therefore cannot be represented by this API.
    ///
    /// The method is all-or-error: if any scanline is unresolved, no partial
    /// frame is returned. It does not advance CHRONOS or mutate the VDP.
    pub fn render_mode4_static_frame(
        &self,
        latched_vertical_scroll_by_line: &[u8; VDP_MODE4_STATIC_FRAME_LINES],
    ) -> Result<VdpMode4StaticFrame, VdpRenderError> {
        self.render_mode4_static_frame_with_sprite_limit(
            latched_vertical_scroll_by_line,
            SpriteLimitMode::HardwareLimit,
        )
    }

    /// Render a static frame with an explicit sprite-limit compatibility policy.
    pub fn render_mode4_static_frame_with_sprite_limit(
        &self,
        latched_vertical_scroll_by_line: &[u8; VDP_MODE4_STATIC_FRAME_LINES],
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<VdpMode4StaticFrame, VdpRenderError> {
        let mut scanlines = Vec::with_capacity(VDP_MODE4_STATIC_FRAME_LINES);
        for (scanline, &latched_vertical_scroll) in
            latched_vertical_scroll_by_line.iter().enumerate()
        {
            let composed = self.render_mode4_scanline_with_sprite_limit(
                scanline as u16,
                DisplayHeight::Lines192,
                latched_vertical_scroll,
                sprite_limit_mode,
            )?;
            scanlines.push(composed);
        }

        Ok(VdpMode4StaticFrame {
            scanlines: scanlines.into_boxed_slice(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{VDP_SCANLINE_WIDTH, VdpBackgroundScanline, VdpRenderBlockReason, VdpRenderError};
    use crate::{DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES};

    const NAME_TABLE_BASE: usize = 0x3800;

    fn initial_state() -> SmsVdpInitialState {
        let mut registers = [0; 11];
        registers[0] = 0x06; // Mode 4 plus R0 bit 1 set; the selector also accepts it clear.
        registers[1] = 0x40; // Display enabled; 192-line mode.
        registers[2] = 0xFF; // Name table at $3800; SMS1 row mask enabled.
        registers[3] = 0xFF;
        registers[4] = 0x07;
        registers[7] = 0x03;

        SmsVdpInitialState {
            part_number: crate::VdpPartNumber::Sms3155124,
            registers,
            vram: Box::new([0; VRAM_BYTES]),
            cram: [0; 32],
            address: 0,
            code: 0,
            read_buffer: 0,
            control_pending: false,
            first_control_byte: 0,
            frame_interrupt_pending: false,
            line_interrupt_pending: false,
            sprite_overflow: false,
            sprite_collision: false,
            line_counter: 0,
        }
    }

    fn set_name_entry(state: &mut SmsVdpInitialState, row: usize, column: usize, word: u16) {
        let address = NAME_TABLE_BASE + row * 64 + column * 2;
        let [low, high] = word.to_le_bytes();
        state.vram[address] = low;
        state.vram[address + 1] = high;
    }

    fn set_pattern_byte(
        state: &mut SmsVdpInitialState,
        tile: usize,
        row: usize,
        plane: usize,
        value: u8,
    ) {
        state.vram[tile * 32 + row * 4 + plane] = value;
    }

    fn render(
        state: SmsVdpInitialState,
        scanline: u16,
        latched_vertical_scroll: u8,
    ) -> VdpBackgroundScanline {
        SmsVdp::new(state)
            .unwrap()
            .render_background_scanline(scanline, DisplayHeight::Lines192, latched_vertical_scroll)
            .unwrap()
    }

    #[test]
    fn renders_planar_background_pixels_to_cram_indices() {
        let mut state = initial_state();
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0b1000_0001);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 1);
        assert_eq!(line.palette_indices[1], 0);
        assert_eq!(line.palette_indices[7], 1);
        assert!(!line.backdrop[0]);
        assert!(!line.priority[0]);
    }

    #[test]
    fn applies_tile_palette_and_priority_attributes() {
        let mut state = initial_state();
        set_name_entry(&mut state, 0, 0, 0x1800);
        set_pattern_byte(&mut state, 0, 0, 1, 0x80);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 18);
        assert!(line.priority[0]);
        assert!(!line.backdrop[0]);
    }

    #[test]
    fn applies_horizontal_and_vertical_tile_flips() {
        let mut state = initial_state();
        set_name_entry(&mut state, 0, 0, 0x0600);
        set_pattern_byte(&mut state, 0, 7, 0, 0x80);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[7], 1);
        assert_eq!(line.palette_indices[0], 0);
    }

    #[test]
    fn background_layer_remains_unmasked_under_r0_bit5() {
        let mut state = initial_state();
        state.registers[0] |= 0x20;
        state.registers[7] = 0x0B;
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0xFF);

        let line = render(state, 0, 0);

        for x in 0..8 {
            assert_eq!(line.palette_indices[x], 1);
            assert!(!line.backdrop[x]);
        }
        assert_eq!(line.palette_indices[8], 1);
        assert!(!line.backdrop[8]);
    }

    #[test]
    fn horizontal_scroll_wraps_when_left_column_is_masked() {
        let mut state = initial_state();
        state.registers[0] |= 0x20;
        state.registers[8] = 8;
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render(state, 0, 0);

        // Output pixel 8 samples source pixel 0 after an eight-pixel scroll.
        assert_eq!(line.palette_indices[8], 1);
        assert!(!line.backdrop[8]);
    }

    #[test]
    fn fine_scroll_background_layer_is_unmasked_under_r0_bit5() {
        let mut state = initial_state();
        state.registers[0] |= 0x20;
        state.registers[7] = 2;
        state.registers[8] = 1;
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x01);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 0);
        assert!(!line.backdrop[0]);
        assert_eq!(line.palette_indices[8], 1);
        assert!(!line.backdrop[8]);
    }

    #[test]
    fn fine_scroll_leading_pixels_use_tile_100_selector_for_all_r8_and_r9_low_bits() {
        for vertical_scroll_low in 0..8_u8 {
            for horizontal_scroll in 1..8_u8 {
                let mut state = initial_state();
                state.registers[8] = horizontal_scroll;
                state.registers[3] = 0xFF;
                set_name_entry(&mut state, 0, 0, 0);
                for pattern_row in 0..8 {
                    set_pattern_byte(&mut state, 0, pattern_row, 0, 0x80);
                }

                let selector_row = (vertical_scroll_low + 7) & 0x07;
                let selector_address = 0x2000 + usize::from(selector_row) * 4 + 1;
                state.vram[selector_address] = 0x08;

                let line = render(state, 0, vertical_scroll_low);
                for x in 0..usize::from(horizontal_scroll) {
                    assert_eq!(
                        line.palette_indices[x], 16,
                        "R8={horizontal_scroll}, R9&7={vertical_scroll_low}, x={x}"
                    );
                    assert!(!line.priority[x]);
                    assert!(!line.backdrop[x]);
                }
                assert_eq!(
                    line.palette_indices[usize::from(horizontal_scroll)],
                    1,
                    "first non-leading pixel must sample source x=0"
                );
                assert!(!line.backdrop[usize::from(horizontal_scroll)]);
            }
        }
    }

    #[test]
    fn fine_scroll_leading_pixels_select_palette_zero_when_tile_100_selector_is_clear() {
        let mut state = initial_state();
        state.registers[8] = 3;
        state.registers[3] = 0xFF;
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render(state, 0, 0);

        for x in 0..3 {
            assert_eq!(line.palette_indices[x], 0);
            assert!(!line.backdrop[x]);
        }
        assert_eq!(line.palette_indices[3], 1);
    }

    #[test]
    fn fine_scroll_tile_100_selector_obeys_sms1_r3_plane_one_address_mask() {
        let mut state = initial_state();
        state.registers[8] = 3;
        state.registers[3] = 0x7F; // Clear address bit 13 for plane 1.
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        // Output line 0 with R9=0 selects tile-$100 row 7: raw $201D.
        // R3 masks address bit 13, so the selector is read from $001D.
        state.vram[0x001D] = 0x08;
        state.vram[0x201D] = 0x00;

        let line = render(state, 0, 0);

        for x in 0..3 {
            assert_eq!(line.palette_indices[x], 16);
            assert!(!line.backdrop[x]);
        }
        assert_eq!(line.palette_indices[3], 1);
    }

    #[test]
    fn coarse_horizontal_scroll_without_left_column_mask_uses_wrapped_name_table_pixels() {
        let mut state = initial_state();
        state.registers[8] = 8;
        set_name_entry(&mut state, 0, 31, 1);
        set_pattern_byte(&mut state, 1, 0, 0, 0x80);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 1);
        assert!(!line.backdrop[0]);
    }

    #[test]
    fn horizontal_scroll_inhibit_keeps_top_two_rows_fixed() {
        let mut state = initial_state();
        state.registers[0] |= 0x40;
        state.registers[8] = 8;
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 1);
    }

    #[test]
    fn vertical_scroll_inhibit_keeps_rightmost_eight_columns_fixed() {
        let mut state = initial_state();
        state.registers[0] |= 0x80;
        state.registers[9] = 0; // Live R9 is not treated as an already-latched value.
        set_name_entry(&mut state, 0, 0, 0);
        set_name_entry(&mut state, 1, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 0, 1, 0, 0x00);

        let line = render(state, 0, 1);

        assert_eq!(line.palette_indices[0], 0);
        assert_eq!(line.palette_indices[192], 1);
    }

    #[test]
    fn sms1_name_table_mask_mirrors_rows_when_r2_bit_zero_is_clear() {
        let mut state = initial_state();
        state.registers[2] = 0xFE; // Base $3800, SMS1 row mask disabled.
        set_name_entry(&mut state, 0, 0, 0);
        set_name_entry(&mut state, 16, 0, 1);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 1, 0, 0, 0x00);

        let line = render(state, 128, 0);

        assert_eq!(line.palette_indices[0], 1);
    }

    #[test]
    fn applies_register_three_and_four_pattern_address_masks() {
        let mut state = initial_state();
        set_name_entry(&mut state, 0, 0, 64);
        // R3 bit 5 masks pattern address bit 11 for planes 0 and 1.
        state.registers[3] = 0xDF;
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 64, 0, 0, 0x00);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 1);

        let mut state = initial_state();
        set_name_entry(&mut state, 0, 0, 64);
        // R4 bit 0 masks pattern address bit 11 for planes 2 and 3.
        state.registers[4] = 0x06;
        set_pattern_byte(&mut state, 0, 0, 2, 0x80);
        set_pattern_byte(&mut state, 64, 0, 2, 0x00);

        let line = render(state, 0, 0);

        assert_eq!(line.palette_indices[0], 4);
    }

    #[test]
    fn unsupported_modes_and_heights_remain_blocked() {
        let mut state = initial_state();
        state.registers[0] = 0;
        assert_eq!(
            SmsVdp::new(state)
                .unwrap()
                .render_background_scanline(0, DisplayHeight::Lines192, 0),
            Err(VdpRenderError::BlockUnresolved(
                VdpRenderBlockReason::Mode4NotEnabled
            ))
        );

        let state = initial_state();
        assert_eq!(
            SmsVdp::new(state)
                .unwrap()
                .render_background_scanline(0, DisplayHeight::Lines224, 0),
            Err(VdpRenderError::BlockUnresolved(
                VdpRenderBlockReason::UnsupportedDisplayHeight
            ))
        );
    }

    #[test]
    fn sms1_renderer_requires_m3_and_rejects_invalid_text_mode() {
        for r0_selector in [0x00, 0x02] {
            for r1_selector in [0x00, 0x08, 0x10, 0x18] {
                let mut state = initial_state();
                state.registers[0] = 0x04 | r0_selector;
                state.registers[1] = 0x40 | r1_selector;
                let vdp = SmsVdp::new(state).unwrap();

                let expected = if r1_selector & 0x10 != 0 {
                    Err(VdpRenderError::BlockUnresolved(
                        VdpRenderBlockReason::InvalidModeCombination,
                    ))
                } else if r0_selector & 0x02 == 0 {
                    Err(VdpRenderError::BlockUnresolved(
                        VdpRenderBlockReason::Mode4M3ClearUnresolved,
                    ))
                } else {
                    Ok(())
                };
                let actual = vdp
                    .render_background_scanline(0, DisplayHeight::Lines192, 0)
                    .map(|_| ());

                assert_eq!(
                    actual, expected,
                    "SMS1 R0 selector={r0_selector:#04x}, R1 selector={r1_selector:#04x}"
                );
            }
        }
    }

    #[test]
    fn blank_display_outputs_backdrop_without_mutating_vdp_state() {
        let mut state = initial_state();
        state.registers[1] &= !0x40;
        state.registers[7] = 5;
        let vdp = SmsVdp::new(state).unwrap();
        let before = vdp.snapshot();

        let line = vdp
            .render_background_scanline(10, DisplayHeight::Lines192, 0)
            .unwrap();

        assert_eq!(line.palette_indices, [21; VDP_SCANLINE_WIDTH]);
        assert!(line.backdrop.into_iter().all(|pixel| pixel));
        assert_eq!(vdp.snapshot(), before);
    }

    #[test]
    fn rejects_scanlines_outside_the_explicit_display_height() {
        assert_eq!(
            SmsVdp::new(initial_state())
                .unwrap()
                .render_background_scanline(192, DisplayHeight::Lines192, 0),
            Err(VdpRenderError::InvalidScanline {
                scanline: 192,
                display_height: DisplayHeight::Lines192
            })
        );
    }

    #[test]
    fn static_frame_contains_all_192_composed_scanlines_without_mutating_vdp() {
        let mut state = initial_state();
        state.registers[1] &= !0x40;
        state.registers[7] = 4;
        let vdp = SmsVdp::new(state).unwrap();
        let before = vdp.snapshot();

        let frame = vdp.render_mode4_static_frame(&[0; 192]).unwrap();

        assert_eq!(frame.scanlines().len(), 192);
        assert_eq!(frame.scanline(0).unwrap().palette_indices, [20; 256]);
        assert_eq!(frame.scanline(191).unwrap().palette_indices, [20; 256]);
        assert!(frame.scanline(192).is_none());
        assert_eq!(vdp.snapshot(), before);
    }

    #[test]
    fn static_frame_uses_the_explicit_scroll_value_for_each_line() {
        let mut state = initial_state();
        set_name_entry(&mut state, 0, 0, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 0, 1, 0, 0x00);
        set_pattern_byte(&mut state, 0, 2, 0, 0x00);
        set_pattern_byte(&mut state, 0, 3, 0, 0x80);
        // Place the SAT at $3F00 so its terminator does not overlap the
        // background pattern bytes used by this fixture (R5 defaults to zero).
        state.registers[5] = 0xFF;
        state.vram[0x3F00] = 0xD0;
        let vdp = SmsVdp::new(state).unwrap();
        let mut scroll = [0; 192];
        scroll[1] = 1;
        scroll[2] = 1;

        let frame = vdp.render_mode4_static_frame(&scroll).unwrap();

        assert_eq!(frame.scanline(0).unwrap().palette_indices[0], 1);
        assert_eq!(frame.scanline(1).unwrap().palette_indices[0], 0);
        assert_eq!(frame.scanline(2).unwrap().palette_indices[0], 1);
    }

    #[test]
    fn static_frame_fails_closed_if_any_line_has_unresolved_rendering() {
        let mut state = initial_state();
        state.registers[1] |= 0x01;
        state.vram[0x3F00] = 0xFF; // Sprite Y intersects line zero.
        state.vram[0x3F80] = 10; // Sprite X.
        state.vram[0x3F81] = 0; // Sprite pattern index.
        state.vram[0] = 0x80; // One opaque sprite pixel.
        let vdp = SmsVdp::new(state).unwrap();
        let before = vdp.snapshot();

        assert_eq!(
            vdp.render_mode4_static_frame(&[0; 192]),
            Err(VdpRenderError::BlockUnresolved(
                VdpRenderBlockReason::Sms1HorizontalSpriteZoomSelectionUnresolved,
            )),
        );
        assert_eq!(vdp.snapshot(), before);
    }

    fn reference_background_scanline(
        vdp: &SmsVdp,
        scanline: u16,
        latched_vertical_scroll: u8,
    ) -> VdpBackgroundScanline {
        let r0 = vdp.registers[0];
        let mut output = VdpBackgroundScanline {
            palette_indices: [16 + (vdp.registers[7] & 0x0F); VDP_SCANLINE_WIDTH],
            priority: [false; VDP_SCANLINE_WIDTH],
            backdrop: [true; VDP_SCANLINE_WIDTH],
        };
        if vdp.registers[1] & 0x40 == 0 {
            return output;
        }

        let horizontal_scroll = if r0 & 0x40 != 0 && scanline < 16 {
            0
        } else {
            vdp.registers[8]
        };
        let name_table_base =
            u16::from(vdp.registers[2] & super::SMS1_MODE4_NAME_TABLE_BASE_MASK) << 10;

        let fine_scroll_leading_pixels = usize::from(horizontal_scroll & 0x07);
        let fine_scroll_leading_palette_base = if fine_scroll_leading_pixels != 0 {
            let selector_row = (scanline + u16::from(latched_vertical_scroll & 0x07) + 7) & 0x07;
            let raw_selector_address = 0x2000 + selector_row * 4 + 1;
            let selector_mask = (u16::from(vdp.registers[3]) << 6) | 0x003F;
            let selector_address =
                (raw_selector_address & selector_mask & crate::VRAM_ADDRESS_MASK) as usize;
            if vdp.vram[selector_address] & 0x08 != 0 {
                16
            } else {
                0
            }
        } else {
            0
        };

        for x in 0..VDP_SCANLINE_WIDTH {
            if x < fine_scroll_leading_pixels {
                output.palette_indices[x] = fine_scroll_leading_palette_base;
                output.backdrop[x] = false;
                continue;
            }
            let source_x = (x as u16).wrapping_sub(u16::from(horizontal_scroll)) & 0x00FF;
            let effective_vertical_scroll = if r0 & 0x80 != 0 && x >= 192 {
                0
            } else {
                latched_vertical_scroll
            };
            let source_y = (scanline + u16::from(effective_vertical_scroll)) % 224;
            let tile_row = source_y / 8;
            let tile_column = source_x / 8;
            let masked_tile_row = if vdp.registers[2] & 0x01 == 0 {
                tile_row & 0x0F
            } else {
                tile_row
            };
            let name_address = (name_table_base + masked_tile_row * 64 + tile_column * 2)
                & crate::VRAM_ADDRESS_MASK;
            let name_word = u16::from_le_bytes([
                vdp.vram[name_address as usize],
                vdp.vram[((name_address + 1) & crate::VRAM_ADDRESS_MASK) as usize],
            ]);
            let tile_index = name_word & 0x01FF;
            let tile_pixel_x = (source_x & 0x07) as u8;
            let tile_pixel_y = (source_y & 0x07) as u8;
            let pattern_x = if name_word & 0x0200 != 0 {
                7 - tile_pixel_x
            } else {
                tile_pixel_x
            };
            let pattern_y = if name_word & 0x0400 != 0 {
                7 - tile_pixel_y
            } else {
                tile_pixel_y
            };
            let mut color = 0u8;
            for plane in 0..4u8 {
                let raw_pattern_address =
                    (tile_index << 5) | (u16::from(pattern_y) << 2) | u16::from(plane);
                let address_mask = if plane < 2 {
                    (u16::from(vdp.registers[3]) << 6) | 0x003F
                } else {
                    (u16::from(vdp.registers[4] & 0x07) << 11) | 0x07FF
                };
                let pattern_address = raw_pattern_address & address_mask & crate::VRAM_ADDRESS_MASK;
                let bit = (vdp.vram[pattern_address as usize] >> (7 - pattern_x)) & 1;
                color |= bit << plane;
            }
            let palette_base = if name_word & 0x0800 != 0 { 16 } else { 0 };
            output.palette_indices[x] = palette_base + color;
            output.priority[x] = name_word & 0x1000 != 0;
            output.backdrop[x] = false;
        }
        output
    }

    #[test]
    fn planar_row_lut_expands_all_byte_values_in_msb_first_pixel_order() {
        for plane in 0..4usize {
            for value in 0..=255usize {
                let expanded = super::SMS1_PLANAR_ROW_LUT[plane][value];
                for pixel in 0..8usize {
                    let actual = ((expanded >> (pixel * 8)) & 0xFF) as u8;
                    let expected = (((value >> (7 - pixel)) & 1) << plane) as u8;
                    assert_eq!(
                        actual, expected,
                        "plane={plane}, value={value}, pixel={pixel}"
                    );
                }
            }
        }
    }

    #[test]
    fn cached_tile_fetch_matches_reference_pixel_renderer_for_varied_vram_and_scroll() {
        for case in 0..12u32 {
            let mut state = initial_state();
            state.registers[0] = 0x06
                | if case & 1 == 0 { 0x20 } else { 0 }
                | if case & 2 == 0 { 0x40 } else { 0 }
                | if case & 4 == 0 { 0x80 } else { 0 };
            state.registers[1] = 0x40;
            state.registers[2] = case.wrapping_mul(37) as u8;
            state.registers[3] = case.wrapping_mul(19) as u8;
            state.registers[4] = case.wrapping_mul(11) as u8 & 0x07;
            state.registers[7] = case as u8 & 0x0F;
            state.registers[8] = if state.registers[0] & 0x20 != 0 {
                case.wrapping_mul(23) as u8
            } else {
                0
            };

            let mut value = 0x9E37_79B9u32 ^ case;
            for byte in state.vram.iter_mut() {
                value ^= value << 13;
                value ^= value >> 17;
                value ^= value << 5;
                *byte = value as u8;
            }

            let vdp = SmsVdp::new(state).unwrap();
            for &scanline in &[0u16, 1, 15, 16, 63, 127, 191] {
                for &scroll in &[0u8, 1, 7, 15, 127, 255] {
                    let actual = vdp
                        .render_background_scanline(scanline, DisplayHeight::Lines192, scroll)
                        .unwrap();
                    let expected = reference_background_scanline(&vdp, scanline, scroll);
                    assert_eq!(
                        actual, expected,
                        "cached renderer mismatch: case={case}, scanline={scanline}, scroll={scroll}"
                    );
                }
            }
        }
    }
}
