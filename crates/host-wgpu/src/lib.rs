#![forbid(unsafe_code)]

//! WGPU host-side frame transport. This crate does not own emulated time.

mod shader;
mod video;

pub use shader::{ShaderConfig, ShaderPreset};
pub use video::{Rgba8Frame, VideoOutputError, WgpuVideoOutput, detect_supported_gpu_apis};
