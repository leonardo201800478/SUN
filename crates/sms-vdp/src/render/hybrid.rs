//! Incremental scanline materialization over caller-supplied pixel boundaries.
//!
//! This state machine does not derive pixel clocks, raster phase, or bus timing.
//! The caller must catch up before applying a visible VDP mutation and then call
//! `mark_vdp_state_changed`. Pixels already materialized are immutable. The
//! stable-state renderer supplies a line snapshot; this module copies only the
//! not-yet-materialized suffix, reusing the snapshot until the caller invalidates it.
//!
//! Collision/overflow are exposed only for a complete line rendered from one
//! stable VDP state. Mixed-state lines still return all valid pixels, while
//! line-wide COL/OVR observations are explicitly unavailable.

use core::fmt;

use super::{
    DisplayHeight, SmsVdp, SpriteLimitMode, VDP_SCANLINE_WIDTH, VdpComposedScanline, VdpRenderError,
};

/// Line-local status observations available after a complete stable scanline.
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
}

impl fmt::Display for HybridScanlineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for HybridScanlineError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CachedLineKey {
    display_height: DisplayHeight,
    latched_vertical_scroll: u8,
    sprite_limit_mode: SpriteLimitMode,
}

impl CachedLineKey {
    const fn new(
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Self {
        Self {
            display_height,
            latched_vertical_scroll,
            sprite_limit_mode,
        }
    }
}

#[derive(Debug, Clone)]
struct CachedLine {
    key: CachedLineKey,
    line: VdpComposedScanline,
}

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
    cached_line: Option<CachedLine>,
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

    /// Returns line-wide sprite status when it is reliable for the whole line.
    ///
    /// A mixed-state line has valid pixels but no aggregate COL/OVR observation.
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
        self.invalidate_cached_state();
    }

    fn invalidate_cached_state(&mut self) {
        if self.cursor != 0 {
            // The current renderer reports line-wide COL/OVR, not span-local
            // observations. A mixed-state line cannot safely publish either
            // aggregate without inventing when a flag became visible.
            self.status_reliable = false;
            self.status = None;
        }
        self.cached_line = None;
    }

    /// Materializes pixels up to (but not including) `pixel_boundary`.
    ///
    /// If no VDP mutation or render-input change occurred since the previous
    /// call, the cached line is borrowed in place. On invalidation, only the
    /// suffix beginning at the current cursor is copied from the new state.
    /// A render error leaves the cursor, pixels and cache unchanged.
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

        let key = CachedLineKey::new(display_height, latched_vertical_scroll, sprite_limit_mode);
        if self
            .cached_line
            .as_ref()
            .is_some_and(|cached| cached.key != key)
        {
            // The caller changed a rendering input without explicitly marking
            // the VDP state. Preserve the committed prefix and invalidate the
            // suffix cache/status rather than silently reusing stale pixels.
            self.invalidate_cached_state();
        }

        if pixel_boundary == self.cursor {
            return Ok(());
        }

        let rendered = if self.cached_line.is_none() {
            Some(
                vdp.render_mode4_scanline_with_sprite_limit(
                    self.scanline,
                    display_height,
                    latched_vertical_scroll,
                    sprite_limit_mode,
                )
                .map_err(HybridScanlineError::Render)?,
            )
        } else {
            None
        };

        let mut completed_status = None;
        {
            let line = rendered
                .as_ref()
                .or_else(|| self.cached_line.as_ref().map(|cached| &cached.line))
                .expect("a line is either newly rendered or cached");

            self.palette_indices[self.cursor..pixel_boundary]
                .copy_from_slice(&line.palette_indices[self.cursor..pixel_boundary]);
            self.backdrop[self.cursor..pixel_boundary]
                .copy_from_slice(&line.backdrop[self.cursor..pixel_boundary]);
            self.sprite_indices[self.cursor..pixel_boundary]
                .copy_from_slice(&line.sprite_indices[self.cursor..pixel_boundary]);

            if pixel_boundary == VDP_SCANLINE_WIDTH && self.status_reliable {
                completed_status = Some(HybridScanlineStatus {
                    sprite_collision: line.sprite_collision,
                    sprite_overflow: line.sprite_overflow,
                    sprites_on_line: line.sprites_on_line,
                });
            }
        }

        let materialized = (pixel_boundary - self.cursor) as u16;
        if self.cursor == 0 && pixel_boundary == VDP_SCANLINE_WIDTH {
            self.stats.fast_path_pixels = self.stats.fast_path_pixels.saturating_add(materialized);
        } else {
            self.stats.catch_up_pixels = self.stats.catch_up_pixels.saturating_add(materialized);
        }
        self.cursor = pixel_boundary;
        if self.is_complete() {
            self.status = completed_status;
        }

        // The complete-line fast path is one-shot: retaining a 256-pixel
        // snapshot after committing all pixels only keeps an unused allocation alive.
        if pixel_boundary == VDP_SCANLINE_WIDTH {
            self.cached_line = None;
        } else if let Some(line) = rendered {
            self.cached_line = Some(CachedLine { key, line });
        }
        Ok(())
    }

    /// Closes the remaining suffix and returns status availability explicitly.
    ///
    /// `Ok(None)` means the pixels are complete but line-wide COL/OVR status is
    /// unavailable because the line contains more than one VDP state.
    pub fn finish(
        &mut self,
        vdp: &SmsVdp,
        display_height: DisplayHeight,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<Option<HybridScanlineStatus>, HybridScanlineError> {
        self.catch_up_to_pixel(
            vdp,
            display_height,
            latched_vertical_scroll,
            sprite_limit_mode,
            VDP_SCANLINE_WIDTH,
        )?;
        Ok(self.status)
    }
}

#[cfg(test)]
mod tests {
    use super::{HybridScanlineError, HybridScanlineState};
    use crate::{
        CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, SpriteLimitMode, VRAM_BYTES,
        VdpPartNumber,
    };

    const NAME_TABLE_BASE: usize = 0x3800;
    const SAT_BASE: usize = 0x3F00;
    const SPRITE_XY_BASE: usize = 0x3F80;

    fn vdp(display_enabled: bool, mask_column_zero: bool, sprite_count: usize) -> SmsVdp {
        let mut registers = [0; 11];
        registers[0] = 0x06 | if mask_column_zero { 0x20 } else { 0 };
        registers[1] = if display_enabled { 0x40 } else { 0x00 };
        registers[2] = 0xFF;
        registers[3] = 0xFF;
        registers[4] = 0x07;
        registers[5] = 0xFF;
        registers[6] = 0xFB;
        registers[7] = 3;

        let mut vram = Box::new([0; VRAM_BYTES]);

        // Tile 1 fills the visible background with palette color 1.
        for column in 0..32 {
            let address = NAME_TABLE_BASE + column * 2;
            vram[address] = 1;
            vram[address + 1] = 0;
        }
        vram[0x20] = 0xFF;

        // Tile 2 fills each sprite with opaque color 1.
        vram[0x40] = 0xFF;

        // All requested sprites intersect scanline zero and overlap. The
        // ninth entry triggers the SMS1 eight-sprite line limit and OVR.
        for index in 0..sprite_count {
            vram[SAT_BASE + index] = 0xFF; // Stored Y=-1 means top=0.
            vram[SPRITE_XY_BASE + index * 2] = if index == 8 { 64 } else { 0 };
            vram[SPRITE_XY_BASE + index * 2 + 1] = 2;
        }
        vram[SAT_BASE + sprite_count] = 0xD0;

        SmsVdp::new(SmsVdpInitialState {
            part_number: VdpPartNumber::Sms3155124,
            registers,
            vram,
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

    fn finish(
        state: &mut HybridScanlineState,
        vdp: &SmsVdp,
    ) -> Option<super::HybridScanlineStatus> {
        state
            .finish(
                vdp,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
            )
            .unwrap()
    }

    #[test]
    fn partitioned_fast_path_matches_one_shot_scanline_with_display_enabled() {
        let vdp = vdp(true, false, 0);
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
        assert!(finish(&mut state, &vdp).is_some());

        assert!(state.is_complete());
        assert_eq!(state.palette_indices(), &expected.palette_indices);
        assert_eq!(state.backdrop_mask(), &expected.backdrop);
        assert_eq!(state.sprite_indices(), &expected.sprite_indices);
        assert!(state.palette_indices().iter().all(|index| *index == 1));
        assert!(state.backdrop_mask().iter().all(|backdrop| !backdrop));
    }

    #[test]
    fn mixed_state_finish_returns_complete_pixels_and_unavailable_status() {
        let before = vdp(true, false, 0);
        let mut after = vdp(true, false, 0);
        let mut snapshot = after.snapshot();
        snapshot.vram[0x20] = 0;
        snapshot.vram[0x21] = 0xFF;
        after.restore(snapshot).unwrap();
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
        let status = finish(&mut state, &after);

        assert_eq!(status, None);
        assert!(state.is_complete());
        assert_eq!(state.materialized_pixels(), 256);
        assert_eq!(&state.palette_indices()[..100], &prefix[..100]);
        assert!(
            state.palette_indices()[100..]
                .iter()
                .all(|value| *value == 2)
        );
    }

    #[test]
    fn display_enabled_sprites_report_real_collision_and_overflow() {
        let vdp = vdp(true, false, 9);
        let mut state = HybridScanlineState::new(0);
        let status = finish(&mut state, &vdp).expect("stable line status is available");

        assert!(status.sprite_collision);
        assert!(status.sprite_overflow);
        assert_eq!(status.sprites_on_line, 8);
        assert_eq!(state.sprite_indices()[0], 0);
    }

    #[test]
    fn mask_column_zero_hides_pixels_but_preserves_sprite_status_evaluation() {
        let vdp = vdp(true, true, 9);
        let mut state = HybridScanlineState::new(0);
        let status = finish(&mut state, &vdp).expect("stable line status is available");

        assert_eq!(state.palette_indices()[0], 19);
        assert!(state.backdrop_mask()[0]);
        assert_eq!(state.sprite_indices()[0], u8::MAX);
        assert!(status.sprite_collision);
        assert!(status.sprite_overflow);
        assert_eq!(status.sprites_on_line, 8);
    }

    #[test]
    fn changed_scroll_invalidates_cached_line_and_preserves_prefix() {
        let mut vdp_initial = vdp(true, false, 0);
        let mut snapshot = vdp_initial.snapshot();
        // Give tile row 1 a different pattern color (2) than row 0 (1).
        let row_one_name = NAME_TABLE_BASE + 64;
        for column in 0..32 {
            let address = row_one_name + column * 2;
            snapshot.vram[address] = 2;
            snapshot.vram[address + 1] = 0;
        }
        snapshot.vram[0x40] = 0;
        snapshot.vram[0x41] = 0xFF;
        vdp_initial.restore(snapshot).unwrap();

        let mut state = HybridScanlineState::new(0);
        state
            .catch_up_to_pixel(
                &vdp_initial,
                DisplayHeight::Lines192,
                0,
                SpriteLimitMode::HardwareLimit,
                64,
            )
            .unwrap();
        state
            .catch_up_to_pixel(
                &vdp_initial,
                DisplayHeight::Lines192,
                8,
                SpriteLimitMode::HardwareLimit,
                128,
            )
            .unwrap();
        assert!(
            state.palette_indices()[..64]
                .iter()
                .all(|value| *value == 1)
        );
        assert!(
            state.palette_indices()[64..128]
                .iter()
                .all(|value| *value == 2)
        );
        assert_eq!(state.status(), None);
    }

    #[test]
    fn changed_display_height_invalidates_cache_before_rejecting_unsupported_mode() {
        let vdp = vdp(true, false, 0);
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
        let prefix = *state.palette_indices();

        assert!(matches!(
            state.catch_up_to_pixel(
                &vdp,
                DisplayHeight::Lines224,
                0,
                SpriteLimitMode::HardwareLimit,
                128,
            ),
            Err(HybridScanlineError::Render(_))
        ));
        assert!(state.cached_line.is_none());
        assert_eq!(state.materialized_pixels(), 64);
        assert_eq!(&state.palette_indices()[..64], &prefix[..64]);
    }

    #[test]
    fn changed_sprite_limit_mode_invalidates_cached_line() {
        let vdp = vdp(true, false, 9);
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
                SpriteLimitMode::UnlockedCompatibility,
                128,
            )
            .unwrap();

        assert_eq!(state.sprite_indices()[64], 8);
        assert_eq!(
            state.cached_line.as_ref().unwrap().key.sprite_limit_mode,
            SpriteLimitMode::UnlockedCompatibility
        );
        assert_eq!(state.status(), None);
    }

    #[test]
    fn one_shot_path_is_counted_separately_and_does_not_retain_full_line_cache() {
        let vdp = vdp(true, false, 0);
        let mut fast = HybridScanlineState::new(0);
        assert!(finish(&mut fast, &vdp).is_some());
        assert_eq!(fast.stats().fast_path_pixels, 256);
        assert_eq!(fast.stats().catch_up_pixels, 0);
        assert!(fast.cached_line.is_none());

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
        assert!(incremental.cached_line.is_some());
        assert!(finish(&mut incremental, &vdp).is_some());
        assert_eq!(incremental.stats().fast_path_pixels, 0);
        assert_eq!(incremental.stats().catch_up_pixels, 256);
        assert!(incremental.cached_line.is_none());
    }

    #[test]
    fn rejected_pixel_boundaries_do_not_mutate_the_scanline() {
        let vdp = vdp(true, false, 0);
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
