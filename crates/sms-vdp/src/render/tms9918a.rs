//! TMS9918A legacy video modes (Mode 0 Graphics I, Mode 1 Text, Mode 2 Graphics II,
//! Mode 3 Multicolor) and TMS9918A sprites for SMS VDP backward compatibility.
//!
//! Many Korean MSX/Zemina ports and multi-game menus configure the SMS VDP with
//! M4=0 (R0 bit 2 clear) and Display Enabled (R1 bit 6 set).

use super::{SpriteLimitMode, VDP_SCANLINE_WIDTH, VdpRgbScanline};
use crate::{Sms1RgbColor, SmsVdp};

const fn rgb(red: u8, green: u8, blue: u8) -> Sms1RgbColor {
    Sms1RgbColor { red, green, blue }
}

/// Official TMS9918A 16-color fixed palette (SMS legacy mode RGB approximation).
const TMS9918A_PALETTE: [Sms1RgbColor; 16] = [
    rgb(0x00, 0x00, 0x00), // 0: Transparent (uses backdrop)
    rgb(0x00, 0x00, 0x00), // 1: Black
    rgb(0x21, 0xC8, 0x42), // 2: Medium Green
    rgb(0x5E, 0xDC, 0x78), // 3: Light Green
    rgb(0x54, 0x55, 0xED), // 4: Dark Blue
    rgb(0x7D, 0x76, 0xFC), // 5: Light Blue
    rgb(0xD4, 0x52, 0x4D), // 6: Dark Red
    rgb(0x42, 0xEB, 0xF5), // 7: Cyan
    rgb(0xFC, 0x55, 0x54), // 8: Medium Red
    rgb(0xFF, 0x79, 0x78), // 9: Light Red
    rgb(0xD4, 0xC1, 0x54), // 10: Dark Yellow
    rgb(0xE6, 0xCE, 0x80), // 11: Light Yellow
    rgb(0x21, 0xB0, 0x3B), // 12: Dark Green
    rgb(0xC9, 0x5B, 0xBA), // 13: Magenta
    rgb(0xCC, 0xCC, 0xCC), // 14: Gray
    rgb(0xFF, 0xFF, 0xFF), // 15: White
];

impl SmsVdp {
    /// Render one 256-pixel TMS9918A legacy-mode RGB8 scanline when M4=0 (R0 bit 2 clear)
    /// and the display is enabled (R1 bit 6 set). Returns `None` when M4 is set, when the
    /// display is disabled (preserving power-on `Unconfigured` behavior), or for scanline >= 192.
    pub fn render_tms9918a_rgb8_scanline(
        &self,
        scanline: u16,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Option<VdpRgbScanline> {
        let r0 = self.registers[0];
        let r1 = self.registers[1];
        if (r0 & 0x04) != 0 || scanline >= 192 {
            return None;
        }
        // Preserve power-on `Unconfigured` behavior while all TMS mode/display registers are zero.
        let display_enabled = (r1 & 0x40) != 0;
        let tms_configured =
            display_enabled || (r0 & 0x02) != 0 || (r1 & 0x18) != 0 || self.registers[7] != 0;
        if !tms_configured {
            return None;
        }

        let backdrop_idx = usize::from(self.registers[7] & 0x0F);
        let backdrop_color = TMS9918A_PALETTE[backdrop_idx];
        if !display_enabled {
            return Some(VdpRgbScanline {
                pixels: [backdrop_color; VDP_SCANLINE_WIDTH],
                backdrop: [true; VDP_SCANLINE_WIDTH],
                sprite_indices: [u8::MAX; VDP_SCANLINE_WIDTH],
                sprite_collision: false,
                sprite_overflow: false,
                sprite_overflow_index: None,
                sprites_on_line: 0,
            });
        }

        let m1 = (r1 & 0x10) != 0;
        let m2 = (r1 & 0x08) != 0;
        let m3 = (r0 & 0x02) != 0;

        let mut pixels = [backdrop_color; VDP_SCANLINE_WIDTH];
        let mut backdrop = [true; VDP_SCANLINE_WIDTH];
        let mut sprite_indices = [u8::MAX; VDP_SCANLINE_WIDTH];
        let mut sprite_collision = false;
        let mut sprite_overflow = false;
        let mut sprite_overflow_index = None;
        let mut sprites_on_line = 0u8;

        let name_table_base = usize::from(self.registers[2] & 0x0F) << 10;
        let y = usize::from(scanline);
        let tile_row = y >> 3;
        let fine_y = y & 7;

        if m1 && !m2 && !m3 {
            // Mode 1: Text (40x24 characters, 6px wide, centered with 8px borders)
            let fg_idx = usize::from((self.registers[7] >> 4) & 0x0F);
            let fg_color = if fg_idx == 0 {
                backdrop_color
            } else {
                TMS9918A_PALETTE[fg_idx]
            };
            let pattern_base = usize::from(self.registers[4] & 0x07) << 11;
            for col in 0..40usize {
                let name_addr = (name_table_base + tile_row * 40 + col) & 0x3FFF;
                let tile = usize::from(self.vram[name_addr]);
                let pat_addr = (pattern_base + tile * 8 + fine_y) & 0x3FFF;
                let bits = self.vram[pat_addr];
                let base_x = 8 + col * 6;
                for px in 0..6usize {
                    let set = (bits & (0x80 >> px)) != 0;
                    if set {
                        pixels[base_x + px] = fg_color;
                        backdrop[base_x + px] = false;
                    }
                }
            }
            return Some(VdpRgbScanline {
                pixels,
                backdrop,
                sprite_indices,
                sprite_collision,
                sprite_overflow,
                sprite_overflow_index,
                sprites_on_line,
            });
        }

        if m2 && !m1 && !m3 {
            // Mode 3: Multicolor (64x48 blocks of 4x4 pixels)
            let pattern_base = usize::from(self.registers[4] & 0x07) << 11;
            let sub_row = (y >> 2) & 7;
            for col in 0..32usize {
                let name_addr = (name_table_base + tile_row * 32 + col) & 0x3FFF;
                let tile = usize::from(self.vram[name_addr]);
                let pat_addr = (pattern_base + tile * 8 + sub_row) & 0x3FFF;
                let color_byte = self.vram[pat_addr];
                let left_idx = usize::from((color_byte >> 4) & 0x0F);
                let right_idx = usize::from(color_byte & 0x0F);
                let base_x = col * 8;
                if left_idx != 0 {
                    let c = TMS9918A_PALETTE[left_idx];
                    for x in base_x..base_x + 4 {
                        pixels[x] = c;
                        backdrop[x] = false;
                    }
                }
                if right_idx != 0 {
                    let c = TMS9918A_PALETTE[right_idx];
                    for x in base_x + 4..base_x + 8 {
                        pixels[x] = c;
                        backdrop[x] = false;
                    }
                }
            }
        } else if m3 {
            // Mode 2: Graphics II (3 thirds of 256 tiles, per-row color table)
            let pattern_base = usize::from(self.registers[4] & 0x04) << 11;
            let pattern_mask = (usize::from(self.registers[4] & 0x03) << 8) | 0xFF;
            let color_base = usize::from(self.registers[3] & 0x80) << 6;
            let color_mask = (usize::from(self.registers[3] & 0x7F) << 3) | 0x07;
            let third_offset = (tile_row >> 3) << 8;

            for col in 0..32usize {
                let name_addr = (name_table_base + tile_row * 32 + col) & 0x3FFF;
                let raw_tile = third_offset | usize::from(self.vram[name_addr]);
                let pat_tile = raw_tile & pattern_mask;
                let col_tile = raw_tile & color_mask;
                let pat_byte = self.vram[(pattern_base + pat_tile * 8 + fine_y) & 0x3FFF];
                let color_byte = self.vram[(color_base + col_tile * 8 + fine_y) & 0x3FFF];
                let fg_idx = usize::from((color_byte >> 4) & 0x0F);
                let bg_idx = usize::from(color_byte & 0x0F);
                let base_x = col * 8;
                for px in 0..8usize {
                    let idx = if (pat_byte & (0x80 >> px)) != 0 {
                        fg_idx
                    } else {
                        bg_idx
                    };
                    if idx != 0 {
                        pixels[base_x + px] = TMS9918A_PALETTE[idx];
                        backdrop[base_x + px] = false;
                    }
                }
            }
        } else {
            // Mode 0: Graphics I (256 tiles, 1 color byte per 8 tiles)
            let pattern_base = usize::from(self.registers[4] & 0x07) << 11;
            let color_base = usize::from(self.registers[3]) << 6;
            for col in 0..32usize {
                let name_addr = (name_table_base + tile_row * 32 + col) & 0x3FFF;
                let tile = usize::from(self.vram[name_addr]);
                let pat_byte = self.vram[(pattern_base + tile * 8 + fine_y) & 0x3FFF];
                let color_byte = self.vram[(color_base + (tile >> 3)) & 0x3FFF];
                let fg_idx = usize::from((color_byte >> 4) & 0x0F);
                let bg_idx = usize::from(color_byte & 0x0F);
                let base_x = col * 8;
                for px in 0..8usize {
                    let idx = if (pat_byte & (0x80 >> px)) != 0 {
                        fg_idx
                    } else {
                        bg_idx
                    };
                    if idx != 0 {
                        pixels[base_x + px] = TMS9918A_PALETTE[idx];
                        backdrop[base_x + px] = false;
                    }
                }
            }
        }

        // TMS9918A Sprites (active in Modes 0, 2, 3)
        let sat_base = usize::from(self.registers[5] & 0x7F) << 7;
        let spg_base = usize::from(self.registers[6] & 0x07) << 11;
        let size_16 = (r1 & 0x02) != 0;
        let magnified = (r1 & 0x01) != 0;
        let base_dim = if size_16 { 16i32 } else { 8i32 };
        let sprite_dim = if magnified { base_dim * 2 } else { base_dim };
        let scan_i32 = i32::from(scanline);
        let max_sprites: u8 = match sprite_limit_mode {
            SpriteLimitMode::HardwareLimit => 4,
            SpriteLimitMode::UnlockedCompatibility => 32,
        };

        for idx in 0..32u8 {
            let entry = (sat_base + usize::from(idx) * 4) & 0x3FFF;
            let raw_y = self.vram[entry];
            if raw_y == 0xD0 {
                break;
            }
            let mut sprite_y = i32::from(raw_y) + 1;
            if sprite_y > 0xD0 {
                sprite_y -= 256;
            }
            let rel_y = scan_i32 - sprite_y;
            if rel_y < 0 || rel_y >= sprite_dim {
                continue;
            }
            if sprites_on_line >= 4 && !sprite_overflow {
                sprite_overflow = true;
                sprite_overflow_index = Some(idx);
            }
            if sprites_on_line >= max_sprites {
                break;
            }
            sprites_on_line = sprites_on_line.saturating_add(1);

            let raw_x = i32::from(self.vram[(entry + 1) & 0x3FFF]);
            let pattern = self.vram[(entry + 2) & 0x3FFF];
            let attr = self.vram[(entry + 3) & 0x3FFF];
            let color_idx = usize::from(attr & 0x0F);
            let early_clock = (attr & 0x80) != 0;
            let sprite_x = if early_clock { raw_x - 32 } else { raw_x };

            let pat_y = usize::try_from(if magnified { rel_y >> 1 } else { rel_y }).unwrap_or(0);
            let base_tile = if size_16 {
                usize::from(pattern & 0xFC)
            } else {
                usize::from(pattern)
            };

            for px in 0..sprite_dim {
                let screen_x = sprite_x + px;
                if !(0..256).contains(&screen_x) {
                    continue;
                }
                let pat_x = usize::try_from(if magnified { px >> 1 } else { px }).unwrap_or(0);
                let (tile_offset, bit_x) = if pat_x < 8 {
                    (0usize, pat_x)
                } else {
                    (2usize, pat_x - 8)
                };
                let byte_addr = (spg_base + (base_tile + tile_offset) * 8 + pat_y) & 0x3FFF;
                if (self.vram[byte_addr] & (0x80 >> bit_x)) != 0 {
                    let sx = usize::try_from(screen_x).unwrap_or(0);
                    if sprite_indices[sx] != u8::MAX {
                        sprite_collision = true;
                    } else {
                        sprite_indices[sx] = idx;
                        if color_idx != 0 {
                            pixels[sx] = TMS9918A_PALETTE[color_idx];
                            backdrop[sx] = false;
                        }
                    }
                }
            }
        }

        Some(VdpRgbScanline {
            pixels,
            backdrop,
            sprite_indices,
            sprite_collision,
            sprite_overflow,
            sprite_overflow_index,
            sprites_on_line,
        })
    }
}
