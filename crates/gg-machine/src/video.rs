//! Sega Game Gear VDP 315-5377 color palette (12-bit CRAM) and 160×144 LCD window.
//!
//! Reuses `sun-sms-vdp` (`SmsVdp` configured as `VdpPartNumber::Sms3155246`) for
//! VRAM, registers, Mode 4 background/sprite composition, line counter (`R10`),
//! and frame/line IRQs, while isolating Game Gear's 64-byte 12-bit CRAM latch
//! and central 160×144 LCD viewport (`x = 48..208`, `y = 24..168`).

use sun_sms_vdp::{
    DisplayHeight, Sms1RgbColor, SmsVdp, SpriteLimitMode, VDP_SCANLINE_WIDTH, VdpDataTarget,
    VdpDataWriteEffect, VdpRgbScanline,
};

pub const GG_CRAM_BYTES: usize = 64;
pub const GG_LCD_WIDTH: usize = 160;
pub const GG_LCD_HEIGHT: usize = 144;
pub const GG_LCD_X_OFFSET: usize = 48;
pub const GG_LCD_Y_START: u16 = 24;
pub const GG_LCD_Y_END: u16 = GG_LCD_Y_START + (GG_LCD_HEIGHT as u16); // 168

/// Game Gear 12-bit CRAM state (32 entries × 2 bytes, BGR444) and even-byte latch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GgColorRam {
    cram: [u8; GG_CRAM_BYTES],
    latch: u8,
}

impl Default for GgColorRam {
    fn default() -> Self {
        Self {
            cram: [0; GG_CRAM_BYTES],
            latch: 0,
        }
    }
}

impl GgColorRam {
    pub const fn new() -> Self {
        Self {
            cram: [0; GG_CRAM_BYTES],
            latch: 0,
        }
    }

    pub const fn cram(&self) -> &[u8; GG_CRAM_BYTES] {
        &self.cram
    }

    pub const fn latch(&self) -> u8 {
        self.latch
    }

    /// Observe a committed VDP data-port write and update the 64-byte 12-bit GG CRAM.
    ///
    /// On the Game Gear VDP (315-5377):
    /// - Writing an even CRAM address (`addr & 1 == 0`) latches the low byte (`GGGGRRRR`).
    /// - Writing an odd CRAM address (`addr & 1 == 1`) commits the 12-bit pair
    ///   `(latch, bus_value & 0x0F)` into `cram[(addr & 0x3E)..+2]`.
    #[inline]
    pub fn on_vdp_data_write(&mut self, effect: VdpDataWriteEffect) {
        if effect.target != VdpDataTarget::Cram {
            return;
        }
        let addr = usize::from(effect.address) & (GG_CRAM_BYTES - 1);
        if (addr & 1) == 0 {
            self.latch = effect.bus_value;
        } else {
            let base = addr & !1;
            self.cram[base] = self.latch;
            self.cram[base + 1] = effect.bus_value & 0x0F;
        }
    }

    /// Convert one 12-bit GG CRAM palette entry (`0..32`) to RGB888.
    #[inline]
    pub const fn color_to_rgb(&self, palette_index: u8) -> Sms1RgbColor {
        let idx = (palette_index as usize & 0x1F) * 2;
        let lo = self.cram[idx];
        let hi = self.cram[idx + 1];
        let r4 = lo & 0x0F;
        let g4 = (lo >> 4) & 0x0F;
        let b4 = hi & 0x0F;
        Sms1RgbColor {
            red: (r4 << 4) | r4,
            green: (g4 << 4) | g4,
            blue: (b4 << 4) | b4,
        }
    }

    /// Compose one active Mode 4 scanline (`0..192`), latch sprite collision/overflow
    /// flags into `vdp`, and when `scanline` falls inside the 160×144 Game Gear LCD
    /// window (`24..168`), return the 12-bit RGB888 scanline packed in `pixels[0..160]`.
    pub fn render_scanline(
        &self,
        vdp: &mut SmsVdp,
        scanline: u16,
        latched_vscroll: u8,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Option<VdpRgbScanline> {
        let display_enabled = (vdp.register(1).unwrap_or(0) & 0x40) != 0;
        let mut out_pixels = [Sms1RgbColor {
            red: 0,
            green: 0,
            blue: 0,
        }; VDP_SCANLINE_WIDTH];

        if !display_enabled {
            let backdrop_idx = 16 + (vdp.register(7).unwrap_or(0) & 0x0F);
            let backdrop = self.color_to_rgb(backdrop_idx);
            if (GG_LCD_Y_START..GG_LCD_Y_END).contains(&scanline) {
                for px in &mut out_pixels[..GG_LCD_WIDTH] {
                    *px = backdrop;
                }
                return Some(VdpRgbScanline {
                    pixels: out_pixels,
                    backdrop: [true; VDP_SCANLINE_WIDTH],
                    sprite_indices: [u8::MAX; VDP_SCANLINE_WIDTH],
                    sprite_collision: false,
                    sprite_overflow: false,
                    sprite_overflow_index: None,
                    sprites_on_line: 0,
                });
            }
            return None;
        }

        if let Ok(composed) = vdp.render_mode4_scanline_with_sprite_limit(
            scanline,
            DisplayHeight::Lines192,
            latched_vscroll,
            sprite_limit_mode,
        ) {
            vdp.latch_sprite_scanline_status(&composed);
            if (GG_LCD_Y_START..GG_LCD_Y_END).contains(&scanline) {
                for x in 0..GG_LCD_WIDTH {
                    let pal_idx = composed.palette_indices[GG_LCD_X_OFFSET + x];
                    out_pixels[x] = self.color_to_rgb(pal_idx);
                }
                return Some(VdpRgbScanline {
                    pixels: out_pixels,
                    backdrop: composed.backdrop,
                    sprite_indices: composed.sprite_indices,
                    sprite_collision: composed.sprite_collision,
                    sprite_overflow: composed.sprite_overflow,
                    sprite_overflow_index: composed.sprite_overflow_index,
                    sprites_on_line: composed.sprites_on_line,
                });
            }
            return None;
        }

        // Fallback for non-Mode-4 / unconfigured display during early boot: backdrop color.
        if (GG_LCD_Y_START..GG_LCD_Y_END).contains(&scanline) {
            let backdrop_idx = 16 + (vdp.register(7).unwrap_or(0) & 0x0F);
            let backdrop = self.color_to_rgb(backdrop_idx);
            for px in &mut out_pixels[..GG_LCD_WIDTH] {
                *px = backdrop;
            }
            return Some(VdpRgbScanline {
                pixels: out_pixels,
                backdrop: [true; VDP_SCANLINE_WIDTH],
                sprite_indices: [u8::MAX; VDP_SCANLINE_WIDTH],
                sprite_collision: false,
                sprite_overflow: false,
                sprite_overflow_index: None,
                sprites_on_line: 0,
            });
        }
        None
    }
}
