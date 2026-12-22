//! WGPU frame upload and readback bridge.
//!
//! The first integration stage uses an off-screen WGPU texture and a CPU
//! readback bridge so the existing Slint image surface can consume frames.
//! This is an integration baseline, not the final zero-copy presentation path.
//! It does not generate pixels or emulate VDP timing.

use std::{error::Error, fmt, sync::mpsc};

const BYTES_PER_PIXEL: usize = 4;
const COPY_BYTES_PER_ROW_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoOutputError {
    ZeroExtent,
    InvalidBufferLength { expected: usize, actual: usize },
    Adapter(String),
    Device(String),
    Readback(String),
}

impl fmt::Display for VideoOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroExtent => write!(f, "frame dimensions must be non-zero"),
            Self::InvalidBufferLength { expected, actual } =>
                write!(f, "invalid RGBA8 frame length: expected {expected}, got {actual}"),
            Self::Adapter(message) => write!(f, "WGPU adapter initialization failed: {message}"),
            Self::Device(message) => write!(f, "WGPU device initialization failed: {message}"),
            Self::Readback(message) => write!(f, "WGPU frame readback failed: {message}"),
        }
    }
}

impl Error for VideoOutputError {}

/// Validated tightly-packed RGBA8 pixels supplied by a producer.
#[derive(Debug, Clone, Copy)]
pub struct Rgba8Frame<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
}

impl<'a> Rgba8Frame<'a> {
    pub fn new(width: u32, height: u32, pixels: &'a [u8]) -> Result<Self, VideoOutputError> {
        if width == 0 || height == 0 {
            return Err(VideoOutputError::ZeroExtent);
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL))
            .ok_or(VideoOutputError::ZeroExtent)?;
        if pixels.len() != expected {
            return Err(VideoOutputError::InvalidBufferLength { expected, actual: pixels.len() });
        }
        Ok(Self { width, height, pixels })
    }
}

/// Owns the WGPU device and an uploadable frame texture.
///
/// readback_rgba8 is a bridge for the current Slint image surface. It is
/// synchronous and must run on the host/render thread, never in CHRONOS or
/// a real-time audio callback.
pub struct WgpuVideoOutput {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: wgpu::AdapterInfo,
    texture: Option<wgpu::Texture>,
    extent: (u32, u32),
}

impl WgpuVideoOutput {
    pub fn new() -> Result<Self, VideoOutputError> {
        pollster::block_on(Self::new_async())
    }

    async fn new_async() -> Result<Self, VideoOutputError> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: None,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|error| VideoOutputError::Adapter(error.to_string()))?;
        let adapter_info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|error| VideoOutputError::Device(error.to_string()))?;
        Ok(Self { device, queue, adapter_info, texture: None, extent: (0, 0) })
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// Uploads a complete RGBA8 frame to a GPU texture.
    pub fn upload_rgba8(&mut self, frame: Rgba8Frame<'_>) -> Result<(), VideoOutputError> {
        if self.extent != (frame.width, frame.height) {
            self.texture = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SUN SMS frame texture"),
                size: wgpu::Extent3d {
                    width: frame.width,
                    height: frame.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            }));
            self.extent = (frame.width, frame.height);
        }

        let texture = self.texture.as_ref().expect("texture created for non-zero extent");
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            frame.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(frame.width * BYTES_PER_PIXEL as u32),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d { width: frame.width, height: frame.height, depth_or_array_layers: 1 },
        );
        Ok(())
    }

    /// Copies the last uploaded frame back into tightly-packed RGBA8 memory.
    ///
    /// This is intended for initial Slint integration and diagnostics. It is
    /// not a claim of zero-copy GPU presentation.
    pub fn readback_rgba8(&self) -> Result<Vec<u8>, VideoOutputError> {
        let texture = self.texture.as_ref()
            .ok_or_else(|| VideoOutputError::Readback("no frame has been uploaded".to_owned()))?;
        let (width, height) = self.extent;
        let unpadded_bytes_per_row = width * BYTES_PER_PIXEL as u32;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT)
            * COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer_size = u64::from(padded_bytes_per_row) * u64::from(height);

        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SUN frame readback buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("SUN frame readback encoder"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let submission = self.queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::PollType::Wait { submission_index: Some(submission), timeout: None })
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?;
        receiver.recv()
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?;

        let mapped = slice.get_mapped_range()
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?;
        let mut pixels = Vec::with_capacity(width as usize * height as usize * BYTES_PER_PIXEL);
        for row in mapped.chunks_exact(padded_bytes_per_row as usize).take(height as usize) {
            pixels.extend_from_slice(&row[..unpadded_bytes_per_row as usize]);
        }
        drop(mapped);
        readback.unmap();
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::{Rgba8Frame, VideoOutputError};

    #[test]
    fn rgba8_frame_requires_non_zero_extent_and_exact_byte_count() {
        assert_eq!(Rgba8Frame::new(0, 1, &[]).unwrap_err(), VideoOutputError::ZeroExtent);
        assert_eq!(
            Rgba8Frame::new(2, 1, &[0; 7]).unwrap_err(),
            VideoOutputError::InvalidBufferLength { expected: 8, actual: 7 }
        );
        assert!(Rgba8Frame::new(2, 1, &[0; 8]).is_ok());
    }
}
