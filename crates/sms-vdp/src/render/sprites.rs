//! Pure SMS1 Mode 4 sprite scanline evaluation and composition.
//!
//! The renderer returns line-local sprite status instead of mutating the VDP.
//! The machine owner may latch collision/overflow through the VDP's existing
//! status-signal methods at its chosen scanline boundary.

use super::{SMS1_PLANAR_ROW_LUT, VdpBackgroundScanline, VdpRenderBlockReason, VdpRenderError};
use crate::{
    DisplayHeight, SmsVdp, VRAM_ADDRESS_MASK, VdpMode4Selection, VdpPartNumber, mode4_selection,
};

const SAT_BASE_MASK: u8 = 0x7E;
const SAT_XY_TABLE_OFFSET: u16 = 0x80;
const SPRITE_TERMINATOR: u8 = 0xD0;
const SPRITE_LIMIT_PER_LINE: u8 = 8;
const SPRITE_TABLE_CAPACITY: usize = 64;
const SPRITE_PALETTE_BASE: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpriteLimitMode {
    /// Match the SMS1 hardware line-buffer capacity.
    #[default]
    HardwareLimit,
    /// Compatibility mode: compose all SAT entries while retaining the
    /// hardware overflow observation once more than eight sprites intersect.
    UnlockedCompatibility,
}
const NO_SPRITE: u8 = u8::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpSpriteScanline {
    /// Palette indices from the sprite palette bank. Meaningful only where
    /// `opaque` is true.
    pub palette_indices: [u8; 256],
    pub opaque: [bool; 256],
    /// SAT index of the first opaque sprite at each pixel, or `u8::MAX`.
    pub sprite_indices: [u8; 256],
    pub collision: bool,
    pub overflow: bool,
    /// First additional SAT entry beyond the eight-sprite limit, if any.
    pub overflow_index: Option<u8>,
    /// Number of sprites selected under the active line-limit policy (0..=64).
    pub sprites_on_line: u8,
}

impl VdpSpriteScanline {
    fn empty() -> Self {
        Self {
            palette_indices: [0; 256],
            opaque: [false; 256],
            sprite_indices: [NO_SPRITE; 256],
            collision: false,
            overflow: false,
            overflow_index: None,
            sprites_on_line: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdpComposedScanline {
    pub palette_indices: [u8; 256],
    pub backdrop: [bool; 256],
    /// SAT index of the sprite visible after background priority, or
    /// `u8::MAX` when the background wins or no sprite is present.
    pub sprite_indices: [u8; 256],
    pub sprite_collision: bool,
    pub sprite_overflow: bool,
    /// First additional SAT entry beyond the eight-sprite limit, if any.
    pub sprite_overflow_index: Option<u8>,
    pub sprites_on_line: u8,
}

#[derive(Debug, Clone, Copy)]
struct SelectedSprite {
    index: u8,
    x: i16,
    pattern: u8,
    source_row: u8,
}

impl SelectedSprite {
    const EMPTY: Self = Self {
        index: 0,
        x: 0,
        pattern: 0,
        source_row: 0,
    };
}

impl SmsVdp {
    /// Evaluate and render the SMS1 Mode 4 sprite layer for one 192-line
    /// scanline. This is a stable-state line calculation, not a pixel-clock
    /// evaluator. It does not mutate VDP status or advance time.
    ///
    /// The SMS1 8x16 mode is supported. Vertical sprite doubling is documented,
    /// but the horizontal zoom slot-selection rule remains UNKNOWN (issue #898).
    /// If zoom is enabled and any sprite intersects this line, rendering is
    /// blocked rather than selecting either conflicting rule.
    pub fn render_sprites_scanline(
        &self,
        scanline: u16,
        display_height: DisplayHeight,
    ) -> Result<VdpSpriteScanline, VdpRenderError> {
        self.render_sprites_scanline_with_limit(
            scanline,
            display_height,
            SpriteLimitMode::HardwareLimit,
        )
    }

    /// Render one sprite scanline with an explicit compatibility line-limit policy.
    ///
    /// UnlockedCompatibility affects visible composition only. The overflow
    /// observation remains asserted when a ninth intersecting SAT entry exists.
    pub fn render_sprites_scanline_with_limit(
        &self,
        scanline: u16,
        display_height: DisplayHeight,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<VdpSpriteScanline, VdpRenderError> {
        if self.part_number == VdpPartNumber::Sms3155124
            && display_height != DisplayHeight::Lines192
        {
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
            VdpMode4Selection::Mode4(selected_height) => {
                if self.part_number == VdpPartNumber::Sms3155124 {
                    if selected_height != DisplayHeight::Lines192 {
                        return Err(VdpRenderError::BlockUnresolved(
                            VdpRenderBlockReason::UnsupportedDisplayHeight,
                        ));
                    }
                    if r0 & 0x02 == 0 {
                        return Err(VdpRenderError::BlockUnresolved(
                            VdpRenderBlockReason::Mode4M3ClearUnresolved,
                        ));
                    }
                }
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

        let mut output = VdpSpriteScanline::empty();
        // R1 D6 enables visible sprites; clear means display is blanked.
        if r1 & 0x40 == 0 {
            return Ok(output);
        }

        let tall = r1 & 0x02 != 0;
        let zoomed = r1 & 0x01 != 0;
        let sprite_height = if tall { 16i16 } else { 8i16 };
        let display_sprite_height = sprite_height * if zoomed { 2 } else { 1 };
        let terminator_enabled = display_height == DisplayHeight::Lines192;

        let sat_base = u16::from(self.registers[5] & SAT_BASE_MASK) << 7;
        // On SMS1 (315-5124), R5 bit 0 masks address bit 7 for the X/pattern table fetches.
        // On SMS2 (315-5246), R5 bit 0 does not alias.
        let xy_table_offset =
            if self.part_number == VdpPartNumber::Sms3155246 || self.registers[5] & 0x01 != 0 {
                SAT_XY_TABLE_OFFSET
            } else {
                0
            };

        let mut selected = [SelectedSprite::EMPTY; SPRITE_TABLE_CAPACITY];
        for sprite_index in 0..64u8 {
            let y_address = (sat_base + u16::from(sprite_index)) & VRAM_ADDRESS_MASK;
            let y = self.vram[y_address as usize];
            if terminator_enabled && y == SPRITE_TERMINATOR {
                break;
            }

            // Y is stored as the line immediately preceding the sprite.
            // In 192-line mode, values above $D0 wrap; in 224/240-line mode, values above $F0 wrap.
            let wrap_threshold = if terminator_enabled {
                SPRITE_TERMINATOR
            } else {
                0xF0
            };
            let sprite_top = if y > wrap_threshold {
                i16::from(y) + 1 - 256
            } else {
                i16::from(y) + 1
            };
            let line_offset = i16::try_from(scanline).unwrap_or(i16::MAX) - sprite_top;
            if !(0..display_sprite_height).contains(&line_offset) {
                continue;
            }

            if output.sprites_on_line >= SPRITE_LIMIT_PER_LINE {
                output.overflow = true;
                output.overflow_index.get_or_insert(sprite_index);
                if sprite_limit_mode == SpriteLimitMode::HardwareLimit {
                    break;
                }
            }

            let xy_address =
                (sat_base + xy_table_offset + u16::from(sprite_index) * 2) & VRAM_ADDRESS_MASK;
            let x = i16::from(self.vram[xy_address as usize]) - if r0 & 0x08 != 0 { 8 } else { 0 };
            let pattern_address = (xy_address + 1) & VRAM_ADDRESS_MASK;
            let pattern = self.vram[pattern_address as usize];
            let source_row = if zoomed {
                (line_offset / 2) as u8
            } else {
                line_offset as u8
            };

            selected[usize::from(output.sprites_on_line)] = SelectedSprite {
                index: sprite_index,
                x,
                pattern,
                source_row,
            };
            output.sprites_on_line += 1;
        }

        if zoomed && output.sprites_on_line > 0 {
            return Err(VdpRenderError::BlockUnresolved(
                VdpRenderBlockReason::Sms1HorizontalSpriteZoomSelectionUnresolved,
            ));
        }

        // Earlier SAT entries have visual priority. Collision is still
        // detected for later opaque pixels even when they lose that priority.
        let r6 = self.registers[6];
        let pattern_base = if r6 & 0x04 != 0 { 0x2000u16 } else { 0u16 };
        // R6 bits 1/0 mask sprite pattern address bits 12/11 on SMS1 (315-5124) only.
        let address_mask = if self.part_number == VdpPartNumber::Sms3155246 {
            VRAM_ADDRESS_MASK
        } else {
            (0x27FFu16 | (u16::from(r6 & 0x03) << 11)) & VRAM_ADDRESS_MASK
        };

        for sprite in selected.iter().take(usize::from(output.sprites_on_line)) {
            let start_px = if sprite.x < 0 {
                (-sprite.x) as usize
            } else {
                0
            };
            if start_px >= 8 || sprite.x >= 256 {
                continue;
            }
            let end_px = (256 - sprite.x).min(8) as usize;

            let source_row = sprite.source_row;
            let tile = if tall {
                u16::from(sprite.pattern & 0xFE) + u16::from(source_row >> 3)
            } else {
                u16::from(sprite.pattern)
            };
            let pattern_row = source_row & 0x07;
            let raw_base = pattern_base | (tile << 5) | (u16::from(pattern_row) << 2);
            let p0 = self.vram[(raw_base & address_mask) as usize];
            let p1 = self.vram[((raw_base | 1) & address_mask) as usize];
            let p2 = self.vram[((raw_base | 2) & address_mask) as usize];
            let p3 = self.vram[((raw_base | 3) & address_mask) as usize];
            if (p0 | p1 | p2 | p3) == 0 {
                continue;
            }

            let row_colors = (SMS1_PLANAR_ROW_LUT[0][usize::from(p0)]
                | SMS1_PLANAR_ROW_LUT[1][usize::from(p1)]
                | SMS1_PLANAR_ROW_LUT[2][usize::from(p2)]
                | SMS1_PLANAR_ROW_LUT[3][usize::from(p3)])
            .to_le_bytes();

            let base_x = (sprite.x + start_px as i16) as usize;
            for (offset, &color) in row_colors[start_px..end_px].iter().enumerate() {
                if color == 0 {
                    continue;
                }
                let destination = base_x + offset;
                if output.opaque[destination] {
                    output.collision = true;
                } else {
                    output.opaque[destination] = true;
                    output.palette_indices[destination] = SPRITE_PALETTE_BASE + color;
                    output.sprite_indices[destination] = sprite.index;
                }
            }
        }

        Ok(output)
    }

    /// Render and compose one complete SMS1 Mode 4 scanline.
    pub fn render_mode4_scanline(
        &self,
        scanline: u16,
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
    ) -> Result<VdpComposedScanline, VdpRenderError> {
        self.render_mode4_scanline_with_sprite_limit(
            scanline,
            display_height,
            latched_vertical_scroll,
            SpriteLimitMode::HardwareLimit,
        )
    }

    /// Render a complete scanline with an explicit sprite-limit policy.
    ///
    /// R0 bit 5 is applied after background/sprite composition. Sprite
    /// evaluation, collision and overflow are therefore independent of the
    /// visible left-column mask.
    pub fn render_mode4_scanline_with_sprite_limit(
        &self,
        scanline: u16,
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<VdpComposedScanline, VdpRenderError> {
        if self.part_number == VdpPartNumber::Sms3155124
            && display_height != DisplayHeight::Lines192
        {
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
            VdpMode4Selection::Mode4(selected_height) => {
                if self.part_number == VdpPartNumber::Sms3155124 {
                    if selected_height != DisplayHeight::Lines192 {
                        return Err(VdpRenderError::BlockUnresolved(
                            VdpRenderBlockReason::UnsupportedDisplayHeight,
                        ));
                    }
                    if r0 & 0x02 == 0 {
                        return Err(VdpRenderError::BlockUnresolved(
                            VdpRenderBlockReason::Mode4M3ClearUnresolved,
                        ));
                    }
                }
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

        let backdrop_index = SPRITE_PALETTE_BASE + (self.registers[7] & 0x0F);
        if r1 & 0x40 == 0 {
            return Ok(VdpComposedScanline {
                palette_indices: [backdrop_index; 256],
                backdrop: [true; 256],
                sprite_indices: [NO_SPRITE; 256],
                sprite_collision: false,
                sprite_overflow: false,
                sprite_overflow_index: None,
                sprites_on_line: 0,
            });
        }

        let tall = r1 & 0x02 != 0;
        let zoomed = r1 & 0x01 != 0;
        let sprite_height = if tall { 16i16 } else { 8i16 };
        let display_sprite_height = sprite_height * if zoomed { 2 } else { 1 };
        let terminator_enabled = display_height == DisplayHeight::Lines192;

        let sat_base = u16::from(self.registers[5] & SAT_BASE_MASK) << 7;
        let xy_table_offset =
            if self.part_number == VdpPartNumber::Sms3155246 || self.registers[5] & 0x01 != 0 {
                SAT_XY_TABLE_OFFSET
            } else {
                0
            };

        let mut selected = [SelectedSprite::EMPTY; SPRITE_TABLE_CAPACITY];
        let mut sprites_on_line = 0u8;
        let mut sprite_overflow = false;
        let mut sprite_overflow_index = None;
        let wrap_threshold = if terminator_enabled {
            SPRITE_TERMINATOR
        } else {
            0xF0
        };
        for sprite_index in 0..64u8 {
            let y_address = (sat_base + u16::from(sprite_index)) & VRAM_ADDRESS_MASK;
            let y = self.vram[y_address as usize];
            if terminator_enabled && y == SPRITE_TERMINATOR {
                break;
            }
            let sprite_top = if y > wrap_threshold {
                i16::from(y) + 1 - 256
            } else {
                i16::from(y) + 1
            };
            let line_offset = (scanline as i16) - sprite_top;
            if !(0..display_sprite_height).contains(&line_offset) {
                continue;
            }
            if sprites_on_line >= SPRITE_LIMIT_PER_LINE {
                sprite_overflow = true;
                sprite_overflow_index.get_or_insert(sprite_index);
                if sprite_limit_mode == SpriteLimitMode::HardwareLimit {
                    break;
                }
            }
            let xy_address =
                (sat_base + xy_table_offset + u16::from(sprite_index) * 2) & VRAM_ADDRESS_MASK;
            let x = i16::from(self.vram[xy_address as usize]) - if r0 & 0x08 != 0 { 8 } else { 0 };
            let pattern_address = (xy_address + 1) & VRAM_ADDRESS_MASK;
            let pattern = self.vram[pattern_address as usize];
            let source_row = if zoomed {
                (line_offset / 2) as u8
            } else {
                line_offset as u8
            };
            selected[usize::from(sprites_on_line)] = SelectedSprite {
                index: sprite_index,
                x,
                pattern,
                source_row,
            };
            sprites_on_line += 1;
        }

        if zoomed && sprites_on_line > 0 {
            return Err(VdpRenderError::BlockUnresolved(
                VdpRenderBlockReason::Sms1HorizontalSpriteZoomSelectionUnresolved,
            ));
        }

        let mut composed = VdpComposedScanline {
            palette_indices: [0; 256],
            backdrop: [false; 256],
            sprite_indices: [NO_SPRITE; 256],
            sprite_collision: false,
            sprite_overflow,
            sprite_overflow_index,
            sprites_on_line,
        };
        let mut bg_priority = [false; 256];
        self.render_background_into_buffers(
            scanline,
            display_height,
            latched_vertical_scroll,
            &mut composed.palette_indices,
            &mut bg_priority,
        );

        if sprites_on_line > 0 {
            let mut sprite_opaque = [false; 256];
            let r6 = self.registers[6];
            let pattern_base = if r6 & 0x04 != 0 { 0x2000u16 } else { 0u16 };
            let address_mask = if self.part_number == VdpPartNumber::Sms3155246 {
                VRAM_ADDRESS_MASK
            } else {
                (0x27FFu16 | (u16::from(r6 & 0x03) << 11)) & VRAM_ADDRESS_MASK
            };

            for sprite in selected.iter().take(usize::from(sprites_on_line)) {
                let start_px = if sprite.x < 0 {
                    (-sprite.x) as usize
                } else {
                    0
                };
                if start_px >= 8 || sprite.x >= 256 {
                    continue;
                }
                let end_px = (256 - sprite.x).min(8) as usize;

                let source_row = sprite.source_row;
                let tile = if tall {
                    u16::from(sprite.pattern & 0xFE) + u16::from(source_row >> 3)
                } else {
                    u16::from(sprite.pattern)
                };
                let pattern_row = source_row & 0x07;
                let raw_base = pattern_base | (tile << 5) | (u16::from(pattern_row) << 2);
                let p0 = self.vram[(raw_base & address_mask) as usize];
                let p1 = self.vram[((raw_base | 1) & address_mask) as usize];
                let p2 = self.vram[((raw_base | 2) & address_mask) as usize];
                let p3 = self.vram[((raw_base | 3) & address_mask) as usize];
                if (p0 | p1 | p2 | p3) == 0 {
                    continue;
                }

                let row_colors = (SMS1_PLANAR_ROW_LUT[0][usize::from(p0)]
                    | SMS1_PLANAR_ROW_LUT[1][usize::from(p1)]
                    | SMS1_PLANAR_ROW_LUT[2][usize::from(p2)]
                    | SMS1_PLANAR_ROW_LUT[3][usize::from(p3)])
                .to_le_bytes();

                let base_x = (sprite.x + start_px as i16) as usize;
                for (offset, &color) in row_colors[start_px..end_px].iter().enumerate() {
                    if color == 0 {
                        continue;
                    }
                    let destination = base_x + offset;
                    if sprite_opaque[destination] {
                        composed.sprite_collision = true;
                    } else {
                        sprite_opaque[destination] = true;
                        let bg_hides_sprite = bg_priority[destination]
                            && (composed.palette_indices[destination] & 0x0F) != 0;
                        if !bg_hides_sprite {
                            composed.palette_indices[destination] = SPRITE_PALETTE_BASE + color;
                            composed.sprite_indices[destination] = sprite.index;
                        }
                    }
                }
            }
        }

        if r0 & 0x20 != 0 {
            for x in 0..8 {
                composed.palette_indices[x] = backdrop_index;
                composed.backdrop[x] = true;
                composed.sprite_indices[x] = NO_SPRITE;
            }
        }

        Ok(composed)
    }
}

/// Compose the background and sprite layers using SMS Mode 4 priority:
/// background priority hides sprites only for tile colors 1-15. Background
/// color 0 and backdrop pixels remain behind sprites.
pub fn compose_mode4_scanline(
    background: &VdpBackgroundScanline,
    sprites: &VdpSpriteScanline,
) -> VdpComposedScanline {
    let mut output = VdpComposedScanline {
        palette_indices: background.palette_indices,
        backdrop: background.backdrop,
        sprite_indices: [NO_SPRITE; 256],
        sprite_collision: sprites.collision,
        sprite_overflow: sprites.overflow,
        sprite_overflow_index: sprites.overflow_index,
        sprites_on_line: sprites.sprites_on_line,
    };

    for x in 0..256 {
        if !sprites.opaque[x] {
            continue;
        }

        let background_color = background.palette_indices[x] & 0x0F;
        let background_hides_sprite =
            !background.backdrop[x] && background.priority[x] && background_color != 0;
        if !background_hides_sprite {
            output.palette_indices[x] = sprites.palette_indices[x];
            output.backdrop[x] = false;
            output.sprite_indices[x] = sprites.sprite_indices[x];
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::{
        SpriteLimitMode, VdpComposedScanline, VdpRenderBlockReason, VdpRenderError,
        VdpSpriteScanline, compose_mode4_scanline,
    };
    use crate::{DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES, VdpBackgroundScanline};

    const SAT_BASE: usize = 0x3F00;

    fn initial_state() -> SmsVdpInitialState {
        let mut registers = [0; 11];
        registers[0] = 0x06;
        registers[1] = 0x40;
        registers[2] = 0xFF;
        registers[3] = 0xFF;
        registers[4] = 0x07;
        registers[5] = 0xFF;
        registers[6] = 0xFB;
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

    fn set_sprite(state: &mut SmsVdpInitialState, index: usize, y: u8, x: u8, pattern: u8) {
        state.vram[SAT_BASE + index] = y;
        state.vram[SAT_BASE + 0x80 + index * 2] = x;
        state.vram[SAT_BASE + 0x81 + index * 2] = pattern;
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

    fn try_render_sprites(
        state: SmsVdpInitialState,
        scanline: u16,
    ) -> Result<VdpSpriteScanline, VdpRenderError> {
        SmsVdp::new(state)
            .unwrap()
            .render_sprites_scanline(scanline, DisplayHeight::Lines192)
    }

    fn render_sprites(state: SmsVdpInitialState, scanline: u16) -> VdpSpriteScanline {
        try_render_sprites(state, scanline).unwrap()
    }

    #[test]
    fn renders_8x8_sprite_pixels_from_sat_and_pattern_table() {
        let mut state = initial_state();
        set_sprite(&mut state, 0, 0xFF, 10, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render_sprites(state, 0);

        assert!(line.opaque[10]);
        assert_eq!(line.palette_indices[10], 17);
        assert_eq!(line.sprite_indices[10], 0);
        assert_eq!(line.sprites_on_line, 1);
        assert!(!line.collision);
        assert!(!line.overflow);
    }

    #[test]
    fn transparent_sprite_color_zero_does_not_write_pixels() {
        let mut state = initial_state();
        set_sprite(&mut state, 0, 0xFF, 10, 0);

        let line = render_sprites(state, 0);

        assert!(!line.opaque[10]);
        assert_eq!(line.sprites_on_line, 1);
    }

    #[test]
    fn earlier_sat_entry_wins_and_opaque_overlap_sets_collision() {
        let mut state = initial_state();
        set_sprite(&mut state, 0, 0xFF, 10, 0);
        set_sprite(&mut state, 1, 0xFF, 10, 1);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 1, 0, 1, 0x80);

        let line = render_sprites(state, 0);

        assert_eq!(line.palette_indices[10], 17);
        assert_eq!(line.sprite_indices[10], 0);
        assert!(line.collision);
    }

    #[test]
    fn ninth_intersecting_sprite_sets_overflow_even_when_offscreen_and_transparent() {
        let mut state = initial_state();
        for index in 0..9 {
            set_sprite(&mut state, index, 0xFF, 0xFF, 0);
        }

        let line = render_sprites(state, 0);

        assert_eq!(line.sprites_on_line, 8);
        assert!(line.overflow);
        assert_eq!(line.overflow_index, Some(8));
        assert!(!line.opaque.iter().any(|pixel| *pixel));
    }

    #[test]
    fn d0_terminator_stops_later_sat_entries() {
        let mut state = initial_state();
        set_sprite(&mut state, 0, 0xFF, 10, 0);
        set_sprite(&mut state, 1, 0xD0, 20, 1);
        set_sprite(&mut state, 2, 0xFF, 10, 1);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 1, 0, 0, 0x80);

        let line = render_sprites(state, 0);

        assert_eq!(line.sprites_on_line, 1);
        assert!(!line.overflow);
        assert_eq!(line.sprite_indices[10], 0);
    }

    #[test]
    fn wraps_y_values_above_d0_to_the_top_of_the_display() {
        let mut state = initial_state();
        set_sprite(&mut state, 0, 0xF8, 10, 0);
        set_pattern_byte(&mut state, 0, 7, 0, 0x80);

        let line = render_sprites(state, 0);

        assert_eq!(line.palette_indices[10], 17);
        assert!(line.opaque[10]);
    }

    #[test]
    fn r0_sprite_shift_moves_pixels_left_eight() {
        let mut state = initial_state();
        state.registers[0] |= 0x08;
        set_sprite(&mut state, 0, 0xFF, 8, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render_sprites(state, 0);

        assert!(line.opaque[0]);
        assert_eq!(line.palette_indices[0], 17);
    }

    #[test]
    fn sprite_layer_remains_intact_under_hardware_left_column_mask() {
        let mut state = initial_state();
        state.registers[0] |= 0x20;
        set_sprite(&mut state, 0, 0xFF, 0, 0);
        set_sprite(&mut state, 1, 0xFF, 0, 1);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 1, 0, 0, 0x80);

        let line = render_sprites(state, 0);

        assert!(line.opaque[0]);
        assert!(line.collision);
    }

    #[test]
    fn unlocked_sprite_compatibility_composes_ninth_sprite_but_keeps_overflow() {
        let mut state = initial_state();
        for index in 0..9 {
            set_sprite(&mut state, index, 0xFF, (index * 8) as u8, index as u8);
            set_pattern_byte(&mut state, index, 0, 0, 0x80);
        }
        let vdp = SmsVdp::new(state).unwrap();

        let hardware = vdp
            .render_sprites_scanline(0, DisplayHeight::Lines192)
            .unwrap();
        let unlocked = vdp
            .render_sprites_scanline_with_limit(
                0,
                DisplayHeight::Lines192,
                SpriteLimitMode::UnlockedCompatibility,
            )
            .unwrap();

        assert_eq!(hardware.sprites_on_line, 8);
        assert!(hardware.overflow);
        assert_eq!(hardware.overflow_index, Some(8));
        assert_eq!(unlocked.sprites_on_line, 9);
        assert!(unlocked.overflow);
        assert_eq!(unlocked.overflow_index, Some(8));
        assert_eq!(unlocked.sprite_indices[64], 8);
        assert!(unlocked.opaque[64]);
    }

    #[test]
    fn hardware_left_column_mask_is_applied_after_composition_with_r7_backdrop() {
        let mut state = initial_state();
        state.registers[0] |= 0x20;
        state.registers[7] = 0x0B;
        for index in 0..9 {
            set_sprite(&mut state, index, 0xFF, 0, index as u8);
            set_pattern_byte(&mut state, index, 0, 0, 0x80);
        }
        let vdp = SmsVdp::new(state).unwrap();

        let line = vdp
            .render_mode4_scanline(0, DisplayHeight::Lines192, 0)
            .unwrap();

        for x in 0..8 {
            assert_eq!(line.palette_indices[x], 27);
            assert!(line.backdrop[x]);
            assert_eq!(line.sprite_indices[x], u8::MAX);
        }
        assert!(line.sprite_collision);
        assert!(line.sprite_overflow);
        assert_eq!(line.sprites_on_line, 8);
    }

    #[test]
    fn renders_8x16_sprite_using_even_tile_index_and_sequential_lower_tile() {
        let build_state = || {
            let mut state = initial_state();
            state.registers[1] |= 0x02;
            set_sprite(&mut state, 0, 0xFF, 10, 3);
            set_pattern_byte(&mut state, 2, 0, 0, 0x80);
            set_pattern_byte(&mut state, 3, 0, 1, 0x80);
            state
        };

        let top = render_sprites(build_state(), 0);
        let bottom = render_sprites(build_state(), 8);

        assert_eq!(top.palette_indices[10], 17);
        assert_eq!(bottom.palette_indices[10], 18);
    }

    #[test]
    fn r6_bit_two_selects_sprite_pattern_bank_2000() {
        let mut state = initial_state();
        state.registers[6] = 0xFF;
        set_sprite(&mut state, 0, 0xFF, 10, 0);
        state.vram[0x2000] = 0x80;

        let line = render_sprites(state, 0);

        assert_eq!(line.palette_indices[10], 17);
    }

    #[test]
    fn r6_low_bits_mask_sms1_sprite_pattern_address_bits() {
        let mut state = initial_state();
        state.registers[6] = 0xFA; // bit 11 masked, bit 12 passed.
        set_sprite(&mut state, 0, 0xFF, 10, 64);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        set_pattern_byte(&mut state, 64, 0, 0, 0x00);

        let line = render_sprites(state, 0);

        assert_eq!(line.palette_indices[10], 17);
    }

    #[test]
    fn r5_bit_zero_masks_xy_table_select_into_y_table() {
        let mut state = initial_state();
        state.registers[5] = 0xFE;
        state.vram[SAT_BASE] = 0xFF; // Y for sprite 0; also aliases to X.
        state.vram[SAT_BASE + 1] = 0; // Y for sprite 1; also aliases to pattern.
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render_sprites(state, 0);

        assert_eq!(line.palette_indices[255], 17);
        assert!(line.opaque[255]);
    }

    #[test]
    fn zoom_enabled_with_one_to_eight_intersecting_sprites_blocks_unresolved_selection() {
        // The SMS1 horizontal-zoom rule conflicts between first-four and first-(N-4)
        // descriptions. Until evidence resolves it, every non-empty intersecting
        // sprite count must remain fail-closed rather than selecting either policy.
        for sprite_count in 1..=8 {
            let mut state = initial_state();
            state.registers[1] |= 0x01;
            for sprite_index in 0..sprite_count {
                set_sprite(
                    &mut state,
                    sprite_index,
                    0xFF,
                    10 + (sprite_index as u8) * 16,
                    0,
                );
            }
            set_pattern_byte(&mut state, 0, 0, 0, 0x80);
            let vdp = SmsVdp::new(state).unwrap();
            let before = vdp.snapshot();

            let result = vdp.render_sprites_scanline(0, DisplayHeight::Lines192);

            assert_eq!(
                result,
                Err(VdpRenderError::BlockUnresolved(
                    VdpRenderBlockReason::Sms1HorizontalSpriteZoomSelectionUnresolved,
                )),
                "sprite_count={sprite_count}",
            );
            assert_eq!(vdp.snapshot(), before, "sprite_count={sprite_count}");
        }
    }

    #[test]
    fn zoom_enabled_without_intersecting_sprites_returns_empty_layer() {
        let mut state = initial_state();
        state.registers[1] |= 0x01;

        let line = render_sprites(state, 0);

        assert_eq!(line.sprites_on_line, 0);
        assert!(!line.opaque.iter().any(|pixel| *pixel));
        assert!(!line.collision);
        assert!(!line.overflow);
    }

    #[test]
    fn sms1_sprite_renderer_requires_m3_and_rejects_invalid_text_mode() {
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
                    .render_sprites_scanline(0, DisplayHeight::Lines192)
                    .map(|_| ());

                assert_eq!(
                    actual, expected,
                    "SMS1 R0 selector={r0_selector:#04x}, R1 selector={r1_selector:#04x}"
                );
            }
        }
    }

    #[test]
    fn display_disabled_returns_an_empty_sprite_layer() {
        let mut state = initial_state();
        state.registers[1] &= !0x40;
        set_sprite(&mut state, 0, 0xFF, 10, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);

        let line = render_sprites(state, 0);

        assert_eq!(line.sprites_on_line, 0);
        assert!(!line.opaque.iter().any(|pixel| *pixel));
        assert!(!line.collision);
        assert!(!line.overflow);
    }

    #[test]
    fn background_priority_hides_only_nonzero_tile_pixels_from_sprites() {
        let mut background = VdpBackgroundScanline {
            palette_indices: [0; 256],
            priority: [false; 256],
            backdrop: [false; 256],
        };
        background.palette_indices[0] = 1;
        background.priority[0] = true;
        background.palette_indices[1] = 0;
        background.priority[1] = true;
        background.palette_indices[2] = 19;
        background.backdrop[2] = true;

        let mut sprites = VdpSpriteScanline::empty();
        for x in 0..3 {
            sprites.palette_indices[x] = 17;
            sprites.opaque[x] = true;
            sprites.sprite_indices[x] = 0;
        }

        let composed = compose_mode4_scanline(&background, &sprites);

        assert_eq!(composed.palette_indices[0], 1);
        assert_eq!(composed.palette_indices[1], 17);
        assert_eq!(composed.palette_indices[2], 17);
        assert_eq!(composed.sprite_indices[0], u8::MAX);
        assert_eq!(composed.sprite_indices[1], 0);
        assert_eq!(composed.sprite_indices[2], 0);
    }

    #[test]
    fn composed_scanline_returns_sprite_status_and_does_not_mutate_vdp() {
        let mut state = initial_state();
        set_sprite(&mut state, 0, 0xFF, 10, 0);
        set_pattern_byte(&mut state, 0, 0, 0, 0x80);
        let vdp = SmsVdp::new(state).unwrap();
        let before = vdp.snapshot();

        let line = vdp
            .render_mode4_scanline(0, DisplayHeight::Lines192, 0)
            .unwrap();

        assert_eq!(line.palette_indices[10], 17);
        assert_eq!(line.sprite_indices[10], 0);
        assert_eq!(vdp.snapshot(), before);
    }

    #[test]
    fn sprite_scanline_flags_are_preserved_in_composed_output() {
        let background = VdpBackgroundScanline {
            palette_indices: [0; 256],
            priority: [false; 256],
            backdrop: [true; 256],
        };
        let mut sprites = VdpSpriteScanline::empty();
        sprites.collision = true;
        sprites.overflow = true;
        sprites.sprites_on_line = 8;

        let composed: VdpComposedScanline = compose_mode4_scanline(&background, &sprites);

        assert!(composed.sprite_collision);
        assert!(composed.sprite_overflow);
        assert_eq!(composed.sprites_on_line, 8);
    }

    #[test]
    fn fused_mode4_scanline_matches_separate_background_sprite_composition_bit_for_bit() {
        let mut state = initial_state();
        // Deterministic pseudo-random VRAM covering name table, tiles, and SAT.
        let mut seed = 0x9E37_79B9_u32;
        for byte in &mut state.vram {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *byte = (seed >> 24) as u8;
        }
        // Populate 12 overlapping sprites across scanlines 0..32 (including offscreen edges).
        for idx in 0..12u8 {
            let x = match idx {
                0 => 0,
                1 => 252,
                _ => (idx * 17) % 240,
            };
            set_sprite(&mut state, usize::from(idx), 0xFF, x, idx * 2);
        }
        state.vram[0x3F00 + 12] = 0xD0;
        let mut vdp = SmsVdp::new(state).unwrap();
        let write_reg = |vdp: &mut SmsVdp, reg: u8, val: u8| {
            vdp.write_control_port(val);
            vdp.write_control_port(0x80 | reg);
        };
        write_reg(&mut vdp, 7, 0x0A);

        for r0 in [0x06u8, 0x26, 0x46, 0x86, 0xE6, 0xEE] {
            write_reg(&mut vdp, 0, r0);
            for r1 in [0x00u8, 0x40, 0x42] {
                write_reg(&mut vdp, 1, r1);
                for r2 in [0xFEu8, 0xFF] {
                    write_reg(&mut vdp, 2, r2);
                    for r8 in [0u8, 1, 3, 7, 13, 255] {
                        write_reg(&mut vdp, 8, r8);
                        for r9 in [0u8, 5, 191, 223] {
                            write_reg(&mut vdp, 9, r9);

                            for scanline in [0u16, 7, 15, 16, 191] {
                                for limit in [
                                    SpriteLimitMode::HardwareLimit,
                                    SpriteLimitMode::UnlockedCompatibility,
                                ] {
                                    let fused = vdp
                                        .render_mode4_scanline_with_sprite_limit(
                                            scanline,
                                            DisplayHeight::Lines192,
                                            r9,
                                            limit,
                                        )
                                        .unwrap();

                                    let bg = vdp
                                        .render_background_scanline(
                                            scanline,
                                            DisplayHeight::Lines192,
                                            r9,
                                        )
                                        .unwrap();
                                    let sp = vdp
                                        .render_sprites_scanline_with_limit(
                                            scanline,
                                            DisplayHeight::Lines192,
                                            limit,
                                        )
                                        .unwrap();
                                    let mut reference = compose_mode4_scanline(&bg, &sp);
                                    if r0 & 0x20 != 0 && r1 & 0x40 != 0 {
                                        let backdrop_index = 16 + (0x0A & 0x0F);
                                        for x in 0..8 {
                                            reference.palette_indices[x] = backdrop_index;
                                            reference.backdrop[x] = true;
                                            reference.sprite_indices[x] = u8::MAX;
                                        }
                                    }

                                    assert_eq!(
                                        fused, reference,
                                        "mismatch at r0={r0:#04x} r1={r1:#04x} r2={r2:#04x} r8={r8} r9={r9} line={scanline} limit={limit:?}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
