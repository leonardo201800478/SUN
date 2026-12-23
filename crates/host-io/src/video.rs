//! WGPU frame upload and readback bridge.
//!
//! The first integration stage uses an off-screen WGPU texture and a CPU
//! readback bridge so the existing Slint image surface can consume frames.
//! This is an integration baseline, not the final zero-copy presentation path.
//! It does not generate pixels or emulate VDP timing.

use std::{error::Error, fmt, sync::mpsc};

const BYTES_PER_PIXEL: u32 = 4;
const COPY_BYTES_PER_ROW_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoOutputError {
    ZeroExtent,
    ExtentOverflow,
    TextureExtentTooLarge { width: u32, height: u32, max: u32 },
    InvalidBufferLength { expected: usize, actual: usize },
    InvalidReadbackLength { expected: usize, actual: usize },
    Adapter(String),
    Device(String),
    Readback(String),
}

impl fmt::Display for VideoOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroExtent => write!(f, "frame dimensions must be non-zero"),
            Self::ExtentOverflow => {
                write!(f, "frame extent or row layout overflows supported size")
            }
            Self::TextureExtentTooLarge { width, height, max } => write!(
                f,
                "frame extent {width}x{height} exceeds WGPU 2D texture limit {max}"
            ),
            Self::InvalidBufferLength { expected, actual } => write!(
                f,
                "invalid RGBA8 frame length: expected {expected}, got {actual}"
            ),
            Self::InvalidReadbackLength { expected, actual } => write!(
                f,
                "invalid padded readback length: expected {expected}, got {actual}"
            ),
            Self::Adapter(message) => {
                write!(f, "WGPU adapter initialization failed: {message}")
            }
            Self::Device(message) => {
                write!(f, "WGPU device initialization failed: {message}")
            }
            Self::Readback(message) => {
                write!(f, "WGPU frame readback failed: {message}")
            }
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
            .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL as usize))
            .ok_or(VideoOutputError::ExtentOverflow)?;
        if pixels.len() != expected {
            return Err(VideoOutputError::InvalidBufferLength {
                expected,
                actual: pixels.len(),
            });
        }
        width
            .checked_mul(BYTES_PER_PIXEL)
            .ok_or(VideoOutputError::ExtentOverflow)?;
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReadbackLayout {
    unpadded_bytes_per_row: u32,
    padded_bytes_per_row: u32,
    buffer_size: u64,
}

fn readback_layout(width: u32, height: u32) -> Result<ReadbackLayout, VideoOutputError> {
    if width == 0 || height == 0 {
        return Err(VideoOutputError::ZeroExtent);
    }
    let unpadded_bytes_per_row = width
        .checked_mul(BYTES_PER_PIXEL)
        .ok_or(VideoOutputError::ExtentOverflow)?;
    let alignment = COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row
        .checked_add(alignment - 1)
        .ok_or(VideoOutputError::ExtentOverflow)?
        / alignment
        * alignment;
    let buffer_size = u64::from(padded_bytes_per_row)
        .checked_mul(u64::from(height))
        .ok_or(VideoOutputError::ExtentOverflow)?;
    Ok(ReadbackLayout {
        unpadded_bytes_per_row,
        padded_bytes_per_row,
        buffer_size,
    })
}

fn pack_readback_rows(
    mapped: &[u8],
    width: u32,
    height: u32,
    layout: ReadbackLayout,
    pixels: &mut Vec<u8>,
) -> Result<(), VideoOutputError> {
    let expected =
        usize::try_from(layout.buffer_size).map_err(|_| VideoOutputError::ExtentOverflow)?;
    if mapped.len() != expected {
        return Err(VideoOutputError::InvalidReadbackLength {
            expected,
            actual: mapped.len(),
        });
    }
    let packed_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL as usize))
        .ok_or(VideoOutputError::ExtentOverflow)?;
    pixels.clear();
    if pixels.capacity() < packed_len {
        pixels.reserve_exact(packed_len);
    }
    for row in mapped.chunks_exact(layout.padded_bytes_per_row as usize) {
        pixels.extend_from_slice(&row[..layout.unpadded_bytes_per_row as usize]);
    }
    Ok(())
}

/// Packs RGB8 pixels into tightly packed opaque RGBA8 storage.
///
/// The iterator must report its exact length. The output allocation is reused
/// when its capacity is sufficient. This conversion is a byte-layout adapter;
/// it does not apply gamma, filtering, scaling, or analogue color correction.
pub fn pack_rgb8_into<I>(pixels: I, output: &mut Vec<u8>) -> Result<(), VideoOutputError>
where
    I: ExactSizeIterator<Item = (u8, u8, u8)>,
{
    let required = pixels
        .len()
        .checked_mul(BYTES_PER_PIXEL as usize)
        .ok_or(VideoOutputError::ExtentOverflow)?;
    output.clear();
    if output.capacity() < required {
        output.reserve_exact(required);
    }
    for (red, green, blue) in pixels {
        output.extend_from_slice(&[red, green, blue, u8::MAX]);
    }
    Ok(())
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
    readback_buffer: Option<wgpu::Buffer>,
    readback_capacity: u64,
    extent: (u32, u32),
}

impl WgpuVideoOutput {
    pub fn new() -> Result<Self, VideoOutputError> {
        pollster::block_on(Self::new_async())
    }

    async fn new_async() -> Result<Self, VideoOutputError> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(descriptor);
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
        Ok(Self {
            device,
            queue,
            adapter_info,
            texture: None,
            readback_buffer: None,
            readback_capacity: 0,
            extent: (0, 0),
        })
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// Uploads a complete RGBA8 frame to a GPU texture.
    pub fn upload_rgba8(&mut self, frame: Rgba8Frame<'_>) -> Result<(), VideoOutputError> {
        let max = self.device.limits().max_texture_dimension_2d;
        if frame.width > max || frame.height > max {
            return Err(VideoOutputError::TextureExtentTooLarge {
                width: frame.width,
                height: frame.height,
                max,
            });
        }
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

        let texture = self
            .texture
            .as_ref()
            .expect("texture created for non-zero extent");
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
                bytes_per_row: Some(frame.width * BYTES_PER_PIXEL),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    /// Copies the last uploaded frame back into tightly-packed RGBA8 memory.
    ///
    /// This is intended for initial Slint integration and diagnostics. It is
    /// not a claim of zero-copy GPU presentation.
    pub fn readback_rgba8(&mut self) -> Result<Vec<u8>, VideoOutputError> {
        let mut pixels = Vec::new();
        self.readback_rgba8_into(&mut pixels)?;
        Ok(pixels)
    }

    /// Reuses a staging buffer and caller-owned pixel allocation when capacity
    /// is sufficient. This remains a synchronous host/render-thread operation.
    pub fn readback_rgba8_into(&mut self, pixels: &mut Vec<u8>) -> Result<(), VideoOutputError> {
        let texture = self
            .texture
            .as_ref()
            .ok_or_else(|| VideoOutputError::Readback("no frame has been uploaded".to_owned()))?;
        let (width, height) = self.extent;
        let layout = readback_layout(width, height)?;

        if self.readback_capacity < layout.buffer_size {
            self.readback_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("SUN reusable frame readback buffer"),
                size: layout.buffer_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
            self.readback_capacity = layout.buffer_size;
        }
        let readback = self
            .readback_buffer
            .as_ref()
            .expect("readback buffer created when capacity is insufficient");

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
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
                buffer: readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(layout.padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let submission = self.queue.submit([encoder.finish()]);
        let slice = readback.slice(0..layout.buffer_size);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?;
        receiver
            .recv()
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|error| VideoOutputError::Readback(error.to_string()))?;
        let result = pack_readback_rows(&mapped, width, height, layout, pixels);
        drop(mapped);
        readback.unmap();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Rgba8Frame, VideoOutputError, WgpuVideoOutput, pack_readback_rows, pack_rgb8_into,
        readback_layout,
    };

    #[test]
    fn rgb8_packing_reuses_caller_capacity_and_sets_opaque_alpha() {
        let mut output = Vec::with_capacity(32);
        pack_rgb8_into(
            [(0x12, 0x34, 0x56), (0xAB, 0xCD, 0xEF)].into_iter(),
            &mut output,
        )
        .unwrap();

        assert_eq!(output, [0x12, 0x34, 0x56, 0xFF, 0xAB, 0xCD, 0xEF, 0xFF]);
        assert_eq!(output.capacity(), 32);
    }

    #[test]
    #[ignore = "requires a Windows host with a Vulkan-capable physical GPU and driver"]
    fn wgpu_vulkan_upload_readback_round_trip_and_resize_smoke() {
        let mut output = WgpuVideoOutput::new().expect("Vulkan adapter/device should initialize");
        assert_eq!(output.adapter_info().backend, wgpu::Backend::Vulkan);

        let mut source = Vec::with_capacity(65 * 2 * 4);
        for index in 0..(65 * 2 * 4) {
            source.push((index as u8).wrapping_mul(37));
        }
        let frame = Rgba8Frame::new(65, 2, &source).unwrap();
        output.upload_rgba8(frame).unwrap();

        let mut readback = Vec::with_capacity(65 * 2 * 4);
        output.readback_rgba8_into(&mut readback).unwrap();
        assert_eq!(readback, source);
        let staging_capacity = output.readback_capacity;
        let output_pointer = readback.as_ptr();

        let smaller = [0x11, 0x22, 0x33, 0xFF];
        output
            .upload_rgba8(Rgba8Frame::new(1, 1, &smaller).unwrap())
            .unwrap();
        output.readback_rgba8_into(&mut readback).unwrap();

        assert_eq!(readback, smaller);
        assert_eq!(output.readback_capacity, staging_capacity);
        assert_eq!(readback.as_ptr(), output_pointer);
    }

    #[test]
    fn rgba8_frame_requires_non_zero_extent_and_exact_byte_count() {
        assert_eq!(
            Rgba8Frame::new(0, 1, &[]).unwrap_err(),
            VideoOutputError::ZeroExtent
        );
        assert_eq!(
            Rgba8Frame::new(2, 1, &[0; 7]).unwrap_err(),
            VideoOutputError::InvalidBufferLength {
                expected: 8,
                actual: 7
            }
        );
        assert!(Rgba8Frame::new(2, 1, &[0; 8]).is_ok());
    }

    #[test]
    fn readback_layout_obeys_wgpu_row_alignment() {
        assert_eq!(readback_layout(1, 1).unwrap().padded_bytes_per_row, 256);
        assert_eq!(readback_layout(64, 3).unwrap().padded_bytes_per_row, 256);
        assert_eq!(readback_layout(65, 2).unwrap().padded_bytes_per_row, 512);
        assert_eq!(readback_layout(0, 1), Err(VideoOutputError::ZeroExtent));
        assert_eq!(
            readback_layout(u32::MAX, 1),
            Err(VideoOutputError::ExtentOverflow)
        );
    }

    #[test]
    fn readback_strips_padding_without_changing_pixel_bytes() {
        let layout = readback_layout(1, 2).unwrap();
        let mut mapped = vec![0xEE; layout.buffer_size as usize];
        mapped[..4].copy_from_slice(&[1, 2, 3, 4]);
        mapped[256..260].copy_from_slice(&[5, 6, 7, 8]);
        let mut pixels = Vec::with_capacity(64);
        pack_readback_rows(&mapped, 1, 2, layout, &mut pixels).unwrap();
        assert_eq!(pixels, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(pixels.capacity(), 64);
    }

    #[test]
    fn readback_rejects_truncated_or_oversized_mapped_data() {
        let layout = readback_layout(1, 1).unwrap();
        assert_eq!(
            pack_readback_rows(&[0; 255], 1, 1, layout, &mut Vec::new()).unwrap_err(),
            VideoOutputError::InvalidReadbackLength {
                expected: 256,
                actual: 255
            }
        );
        assert_eq!(
            pack_readback_rows(&[0; 257], 1, 1, layout, &mut Vec::new()).unwrap_err(),
            VideoOutputError::InvalidReadbackLength {
                expected: 256,
                actual: 257
            }
        );
    }
}
