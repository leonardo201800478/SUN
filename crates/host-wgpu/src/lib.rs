#![forbid(unsafe_code)]

//! WGPU host-side frame transport. This crate does not own emulated time.

mod video;

pub use video::{Rgba8Frame, VideoOutputError, WgpuVideoOutput};
