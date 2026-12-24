//! Incremental scanline materialization over caller-supplied pixel boundaries.
//!
//! This state machine does not derive pixel clocks, raster phase, or bus timing.
//! The caller must catch up before applying a visible VDP mutation and then call
//! `mark_vdp_state_changed`. Pixels already materialized are immutable. The
//! stable-state renderer supplies a line snapshot; this module copies only the
//! not-yet-materialized suffix, reusing the snapshot until the caller invalidates it.
//!
//! Collision/overflow are exposed only after the complete line has been
//! materialized. Their exact intra-line assertion point remains unresolved.

use core::fmt;

use super::{
    DisplayHeight, SmsVdp, SpriteLimitMode, VDP_SCANLINE_WIDTH, VdpComposedScanline, VdpRenderError,
};

/// Line-local status observations available after a complete scanline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HybridScanlineStatus {
    pub sprite_collision: bool,
    pub sprite_overflow: bool,
    pub sprites_on_line: u8,
}

/// Counters for the two supported materialization paths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HybridScanlineStats {
    pub fast_path_pixels: u16,
    pub catch_up_pixels: u16,
}

/// Errors from incremental scanline materialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HybridScanlineError {
    Render(VdpRenderError),
    PixelBoundaryOutOfRange { boundary: usize },
    PixelBoundaryRegressed { current: usize, requested: usize },
    StatusUnavailableAfterMixedStateMutation,
}

impl fmt::Display for HybridScanlineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for HybridScanlineError {}

/// Incremental SMS1 scanline output, driven by explicit pixel boundaries.
///
/// A boundary is an output-pixel cursor in the range 0..=256. It is not a
/// CHRONOS timestamp or a claim about the physical dot-to-Z80 phase. Callers
/// must establish the boundary from an independently accepted timing contract.
#[derive(Debug, Clone)]
pub struct HybridScanlineState {
    scanline: u16,
    cursor: usize,
    palette_indices: [u8; VDP_SCANLINE_WIDTH],
    backdrop: [bool; VDP_SCANLINE_WIDTH],
    sprite_indices: [u8; VDP_SCANLINE_WIDTH],
    cached_line: Option<VdpComposedScanline>,
    status: Option<HybridScanlineStatus>,
    status_reliable: bool,
    stats: HybridScanlineStats,
}

impl HybridScanlineState {
    /// Starts a fresh scanline with no pixels materialized.
    pub const fn new(scanline: u16) -> Self {
        Self {
            scanline,
            cursor: 0,
            palette_indices: [0; VDP_SCANLINE_WIDTH],
            backdrop: [true; VDP_SCANLINE_WIDTH],
            sprite_indices: [u8::MAX; VDP_SCANLINE_WIDTH],
            cached_line: None,
            status: None,
            status_reliable: true,
            stats: HybridScanlineStats {
                fast_path_pixels: 0,
                catch_up_pixels: 0,
            },
        }
    }

    pub const fn scanline(&self) -> u16 {
        self.scanline
    }

    /// Number of output pixels already committed to this scanline.
    pub const fn materialized_pixels(&self) -> usize {
        self.cursor
    }

    pub const fn is_complete(&self) -> bool {
        self.cursor == VDP_SCANLINE_WIDTH
    }

    pub const fn palette_indices(&self) -> &[u8; VDP_SCANLINE_WIDTH] {
        &self.palette_indices
    }

    pub const fn backdrop_mask(&self) -> &[bool; VDP_SCANLINE_WIDTH] {
        &self.backdrop
    }

    pub const fn sprite_indices(&self) -> &[u8; VDP_SCANLINE_WIDTH] {
        &self.sprite_indices
    }

    /// Returns sprite status only after a complete line rendered from one stable VDP state.
    pub const fn status(&self) -> Option<HybridScanlineStatus> {
        self.status
    }

    /// Pixels materialized by the one-shot path versus incremental catch-up.
    pub const fn stats(&self) -> HybridScanlineStats {
        self.stats
    }

    /// Invalidates the cached stable-state line after a VDP-visible mutation.
    ///
    /// The caller must first call `catch_up_to_pixel` at the mutation's
    /// externally established pixel boundary. This method never rewinds pixels.
    pub fn mark_vdp_state_changed(&mut self) {
        if self.cursor != 0 {
            // The current renderer reports line-wide COL/OVR, not span-local
            // observations. A mixed-state line cannot safely publish either
            // aggregate without inventing when a flag became visible.
            self.status_reliable = false;
        }
        self.cached_line = None;
        self.status = None;
    }

    /// Materializes pixels up to (but not including) `pixel_boundary`.
    ///
    /// If no VDP mutation occurred since the previous call, the cached line is
    /// reused. On invalidation, only the suffix beginning at the current cursor
    /// is copied from the new stable-state rendering. A render error leaves the
    /// cursor, pixels and cached state unchanged.
    pub fn catch_up_to_pixel(
        &mut self,
        vdp: &SmsVdp,
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
        pixel_boundary: usize,
    ) -> Result<(), HybridScanlineError> {
        if pixel_boundary > VDP_SCANLINE_WIDTH {
            return Err(HybridScanlineError::PixelBoundaryOutOfRange {
                boundary: pixel_boundary,
            });
        }
        if pixel_boundary < self.cursor {
            return Err(HybridScanlineError::PixelBoundaryRegressed {
                current: self.cursor,
                requested: pixel_boundary,
            });
        }
        if pixel_boundary == self.cursor {
            return Ok(());
        }

        let line = match self.cached_line.as_ref() {
            Some(line) => line.clone(),
            None => vdp
                .render_mode4_scanline_with_sprite_limit(
                    self.scanline,
                    display_height,
                    latched_vertical_scroll,
                    sprite_limit_mode,
                )
                .map_err(HybridScanlineError::Render)?,
        };

        self.palette_indices[self.cursor..pixel_boundary]
            .copy_from_slice(&line.palette_indices[self.cursor..pixel_boundary]);
        self.backdrop[self.cursor..pixel_boundary]
            .copy_from_slice(&line.backdrop[self.cursor..pixel_boundary]);
        self.sprite_indices[self.cursor..pixel_boundary]
            .copy_from_slice(&line.sprite_indices[self.cursor..pixel_boundary]);
        let materialized = (pixel_boundary - self.cursor) as u16;
        if self.cursor == 0 && pixel_boundary == VDP_SCANLINE_WIDTH {
            self.stats.fast_path_pixels = self.stats.fast_path_pixels.saturating_add(materialized);
        } else {
            self.stats.catch_up_pixels = self.stats.catch_up_pixels.saturating_add(materialized);
        }
        self.cursor = pixel_boundary;
        self.cached_line = Some(line.clone());

        if self.is_complete() && self.status_reliable {
            self.status = Some(HybridScanlineStatus {
                sprite_collision: line.sprite_collision,
                sprite_overflow: line.sprite_overflow,
                sprites_on_line: line.sprites_on_line,
            });
        }
        Ok(())
    }

    /// Closes the remaining suffix of this scanline.
    pub fn finish(
        &mut self,
        vdp: &SmsVdp,
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<(), HybridScanlineError> {
        self.catch_up_to_pixel(
            vdp,
            display_height,
            latched_vertical_scroll,
            sprite_limit_mode,
            VDP_SCANLINE_WIDTH,
        )?;
        if self.is_complete() && !self.status_reliable {
            return Err(HybridScanlineError::StatusUnavailableAfterMixedStateMutation);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{HybridScanlineError, HybridScanlineState};
    use crate::{
        CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, SpriteLimitMode, VRAM_BYTES,
        VdpPartNumber,
    };

    fn vdp(backdrop: u8) -> SmsVdp {
        let mut registers = [0; 11];
        registers[0] = 0x06;
        registers[1] = 0x00; // Display disabled: every output pixel is the R7 backdrop.
        registers[2] = 0xFF;
        registers[3] = 0xFF;
        registers[4] = 0x07;
        registers[7] = backdrop;
        SmsVdp::new(SmsVdpInitialState {
            part_number: VdpPartNumber::Sms3155124,
            registers,
            vram: Box::new([0; VRAM_BYTES]),
            cram: [0; CRAM_BYTES],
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
        })
        .unwrap()
    }

    #[test]
    fn partitioned_fast_path_matches_one_shot_scanline() {
        let vdp = vdp(3);
        let expected = vdp
            .render_mode4_scanline_with_sprite_limit(
                0,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
            )
            .unwrap();
        let mut state = HybridScanlineState::new(0);
        state
            .catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                64,
            )
            .unwrap();
        state
            .catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                128,
            )
            .unwrap();
        state
            .finish(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
            )
            .unwrap();

        assert!(state.is_complete());
        assert_eq!(state.palette_indices(), &expected.palette_indices);
        assert_eq!(state.backdrop_mask(), &expected.backdrop);
        assert_eq!(state.sprite_indices(), &expected.sprite_indices);
        assert_eq!(
            state.status().unwrap().sprite_collision,
            expected.sprite_collision
        );
        assert_eq!(
            state.status().unwrap().sprite_overflow,
            expected.sprite_overflow
        );
    }

    #[test]
    fn invalidated_line_preserves_prefix_and_uses_new_state_for_suffix() {
        let before = vdp(1);
        let after = vdp(7);
        let mut state = HybridScanlineState::new(0);
        state
            .catch_up_to_pixel(
                &before,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                100,
            )
            .unwrap();
        let prefix = *state.palette_indices();
        state.mark_vdp_state_changed();
        assert_eq!(
            state.finish(
                &after,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
            ),
            Err(HybridScanlineError::StatusUnavailableAfterMixedStateMutation)
        );

        assert_eq!(&state.palette_indices()[..100], &prefix[..100]);
        assert!(
            state.palette_indices()[100..]
                .iter()
                .all(|value| *value == 23)
        );
    }

    #[test]
    fn one_shot_path_is_counted_separately_from_incremental_catch_up() {
        let vdp = vdp(2);
        let mut fast = HybridScanlineState::new(0);
        fast.finish(
            &vdp,
            DisplayHeight::Lines192,
            0,
            SpriteLimitMode::HardwareLimit,
        )
        .unwrap();
        assert_eq!(fast.stats().fast_path_pixels, 256);
        assert_eq!(fast.stats().catch_up_pixels, 0);

        let mut incremental = HybridScanlineState::new(0);
        incremental
            .catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                96,
            )
            .unwrap();
        incremental
            .finish(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
            )
            .unwrap();
        assert_eq!(incremental.stats().fast_path_pixels, 0);
        assert_eq!(incremental.stats().catch_up_pixels, 256);
    }

    #[test]
    fn mixed_state_line_does_not_publish_unresolved_line_wide_sprite_status() {
        let before = vdp(1);
        let after = vdp(7);
        let mut state = HybridScanlineState::new(0);
        state
            .catch_up_to_pixel(
                &before,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                80,
            )
            .unwrap();
        state.mark_vdp_state_changed();
        assert_eq!(
            state.finish(
                &after,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit
            ),
            Err(HybridScanlineError::StatusUnavailableAfterMixedStateMutation)
        );
        assert!(state.is_complete());
        assert_eq!(state.materialized_pixels(), 256);
        assert_eq!(state.status(), None);
    }

    #[test]
    fn rejected_pixel_boundaries_do_not_mutate_the_scanline() {
        let vdp = vdp(2);
        let mut state = HybridScanlineState::new(0);
        assert_eq!(
            state.catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                257,
            ),
            Err(HybridScanlineError::PixelBoundaryOutOfRange { boundary: 257 })
        );
        state
            .catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                80,
            )
            .unwrap();
        assert_eq!(
            state.catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                79,
            ),
            Err(HybridScanlineError::PixelBoundaryRegressed {
                current: 80,
                requested: 79
            })
        );
        assert_eq!(state.materialized_pixels(), 80);
    }
}
