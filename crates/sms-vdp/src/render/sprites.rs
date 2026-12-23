//! Pure SMS1 Mode 4 sprite scanline evaluation and composition.
//!
//! The renderer returns line-local sprite status instead of mutating the VDP.
//! The machine owner may latch collision/overflow through the VDP's existing
//! status-signal methods at its chosen scanline boundary.

use super::{VdpBackgroundScanline, VdpRenderBlockReason, VdpRenderError};
use crate::{DisplayHeight, SmsVdp, VRAM_ADDRESS_MASK, VdpMode4Selection, mode4_selection};

const SAT_BASE_MASK: u8 = 0x7E;
const SAT_XY_TABLE_OFFSET: u16 = 0x80;
const SPRITE_TERMINATOR: u8 = 0xD0;
const SPRITE_LIMIT_PER_LINE: u8 = 8;
const HARDWARE_SPRITE_CAPACITY: usize = SPRITE_LIMIT_PER_LINE as usize;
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

enum SelectedSpriteBuffer {
    Hardware([SelectedSprite; HARDWARE_SPRITE_CAPACITY]),
    Unlocked([SelectedSprite; SPRITE_TABLE_CAPACITY]),
}

impl SelectedSpriteBuffer {
    fn as_mut_slice(&mut self) -> &mut [SelectedSprite] {
        match self {
            Self::Hardware(sprites) => sprites,
            Self::Unlocked(sprites) => sprites,
        }
    }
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

        let mut output = VdpSpriteScanline::empty();
        if r1 & 0x40 == 0 {
            return Ok(output);
        }

        let tall = r1 & 0x02 != 0;
        let zoomed = r1 & 0x01 != 0;
        let sprite_height = if tall { 16i16 } else { 8i16 };
        let display_sprite_height = sprite_height * if zoomed { 2 } else { 1 };

        let sat_base = u16::from(self.registers[5] & SAT_BASE_MASK) << 7;
        // On SMS1, R5 bit 0 masks address bit 7 for the X/pattern table
        // fetches. A clear bit aliases those fetches into the Y table.
        let xy_table_offset = if self.registers[5] & 0x01 != 0 {
            SAT_XY_TABLE_OFFSET
        } else {
            0
        };

        // Use one rendering body while initializing only the active policy's capacity.
        let mut selected_storage = match sprite_limit_mode {
            SpriteLimitMode::HardwareLimit => {
                SelectedSpriteBuffer::Hardware([SelectedSprite::EMPTY; HARDWARE_SPRITE_CAPACITY])
            }
            SpriteLimitMode::UnlockedCompatibility => {
                SelectedSpriteBuffer::Unlocked([SelectedSprite::EMPTY; SPRITE_TABLE_CAPACITY])
            }
        };
        let selected = selected_storage.as_mut_slice();
        for sprite_index in 0..64u8 {
            let y_address = (sat_base + u16::from(sprite_index)) & VRAM_ADDRESS_MASK;
            let y = self.vram[y_address as usize];
            if y == SPRITE_TERMINATOR {
                break;
            }

            // Y is stored as the line immediately preceding the sprite.
            // Values above $D0 wrap to the top of the 192-line display.
            let sprite_top = if y > SPRITE_TERMINATOR {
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
        for sprite in selected.iter().take(usize::from(output.sprites_on_line)) {
            let sprite_width = 8i16;
            let source_x_scale = 1u8;
            let source_row = sprite.source_row;
            let tile = if tall {
                u16::from(sprite.pattern & 0xFE) + u16::from(source_row / 8)
            } else {
                u16::from(sprite.pattern)
            };
            let pattern_row = source_row & 0x07;

            for output_x in 0..sprite_width {
                let destination_x = sprite.x + output_x;
                if !(0..256).contains(&destination_x) {
                    continue;
                }
                let pattern_x = (output_x as u8) / source_x_scale;
                let color = self.sprite_pixel_color(tile, pattern_row, pattern_x);
                if color == 0 {
                    continue;
                }

                let destination = destination_x as usize;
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
        let background =
            self.render_background_scanline(scanline, display_height, latched_vertical_scroll)?;
        let sprites =
            self.render_sprites_scanline_with_limit(scanline, display_height, sprite_limit_mode)?;
        let mut composed = compose_mode4_scanline(&background, &sprites);

        if self.registers[0] & 0x20 != 0 {
            let backdrop_index = SPRITE_PALETTE_BASE + (self.registers[7] & 0x0F);
            for x in 0..8 {
                composed.palette_indices[x] = backdrop_index;
                composed.backdrop[x] = true;
                composed.sprite_indices[x] = NO_SPRITE;
            }
        }

        Ok(composed)
    }

    fn sprite_pixel_color(&self, tile: u16, row: u8, x: u8) -> u8 {
        let r6 = self.registers[6];
        let pattern_base = if r6 & 0x04 != 0 { 0x2000 } else { 0 };
        // R6 bits 1/0 mask sprite pattern address bits 12/11 on SMS1.
        let address_mask = 0x27FF | (u16::from(r6 & 0x03) << 11);
        let mut color = 0u8;

        for plane in 0..4u8 {
            let raw_address = pattern_base | (tile << 5) | (u16::from(row) << 2) | u16::from(plane);
            let address = raw_address & address_mask & VRAM_ADDRESS_MASK;
            let bit = (self.vram[address as usize] >> (7 - x)) & 0x01;
            color |= bit << plane;
        }

        color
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
        assert_eq!(unlocked.sprites_on_line, 9);
        assert!(unlocked.overflow);
        assert_eq!(unlocked.sprite_indices[64], 8);
        assert!(unlocked.opaque[64]);
    }

    #[test]
    fn unlocked_sprite_compatibility_handles_all_64_sat_entries() {
        let mut state = initial_state();
        for index in 0..64 {
            set_sprite(&mut state, index, 0xFF, (index * 4) as u8, index as u8);
            set_pattern_byte(&mut state, index, 0, 0, 0x80);
        }
        let vdp = SmsVdp::new(state).unwrap();

        let line = vdp
            .render_sprites_scanline_with_limit(
                0,
                DisplayHeight::Lines192,
                SpriteLimitMode::UnlockedCompatibility,
            )
            .unwrap();

        assert_eq!(line.sprites_on_line, 64);
        assert!(line.overflow);
        for index in 0..64 {
            let x = index * 4;
            assert!(line.opaque[x]);
            assert_eq!(line.sprite_indices[x], index as u8);
        }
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
}
