#![forbid(unsafe_code)]

//! SMS1 VDP device-state core.
//!
//! This crate deliberately does not own time. The machine/temporal owner supplies
//! line-boundary notifications and performs all bus sampling and commit timing.

use core::fmt;

mod palette;
mod render;
pub use palette::{Sms1RgbColor, sms1_cram_color_to_rgb, sms1_cram_palette_to_rgb};
pub use render::{
    VDP_MODE4_STATIC_FRAME_LINES, VDP_RGBA8_FRAME_BYTES, VDP_SCANLINE_WIDTH,
    VdpBackgroundScanline, VdpComposedScanline, VdpMode4StaticFrame, VdpRenderBlockReason,
    VdpRenderError, VdpRgbScanline, VdpRgbStaticFrame, VdpRgba8BufferError, VdpSpriteScanline,
    compose_mode4_scanline,
};

pub const VRAM_BYTES: usize = 0x4000;
pub const CRAM_BYTES: usize = 32;
pub const REGISTER_COUNT: usize = 11;
pub const VRAM_ADDRESS_MASK: u16 = 0x3FFF;
pub const SMS_VDP_PORT_WINDOW: u8 = 0x80;
pub const SMS_VDP_PORT_MASK: u8 = 0xC0;
/// Logical mask of status bits whose meanings are defined by the SMS1 VDP documentation.
/// This is not an electrical data-bus drive mask; bus ownership for bits 4-0 remains UNKNOWN.
pub const STATUS_KNOWN_MASK: u8 = 0xE0;
pub const VDP_SNAPSHOT_VERSION: u16 = 1;
