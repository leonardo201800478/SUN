//! Validated RGBA8 upload and reusable GPU-to-host readback.

use std::{error::Error, fmt, sync::mpsc};

use crate::shader::{PostShaderPipeline, ShaderConfig};

const BYTES_PER_PIXEL: u32 = 4;
const COPY_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoOutputError {
    ZeroExtent,
    ExtentOverflow,
    InvalidBufferLength { expected: usize, actual: usize },
    Adapter(String),
    Device(String),
    Readback(String),
}

impl fmt::Display for VideoOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroExtent => write!(f, "frame dimensions must be non-zero"),
            Self::ExtentOverflow => write!(f, "frame extent or readback allocation overflows"),
            Self::InvalidBufferLength { expected, actual } => write!(
                f,
                "invalid RGBA8 frame length: expected {expected}, got {actual}"
            ),
            Self::Adapter(message) => write!(f, "WGPU adapter initialization failed: {message}"),
            Self::Device(message) => write!(f, "WGPU device initialization failed: {message}"),
            Self::Readback(message) => write!(f, "WGPU frame readback failed: {message}"),
        }
    }
}

impl Error for VideoOutputError {}

/// Validated tightly packed RGBA8 pixels supplied by the VDP/output adapter.
#[derive(Debug, Clone, Copy)]
pub struct Rgba8Frame<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
}

impl<'a> Rgba8Frame<'a> {
    /// Validates non-zero dimensions and an exact width × height × 4 byte buffer.
    pub fn new(width: u32, height: u32, pixels: &'a [u8]) -> Result<Self, VideoOutputError> {
        if width == 0 || height == 0 {
            return Err(VideoOutputError::ZeroExtent);
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|count| count.checked_mul(BYTES_PER_PIXEL as usize))
            .ok_or(VideoOutputError::ExtentOverflow)?;
        width
            .checked_mul(BYTES_PER_PIXEL)
            .ok_or(VideoOutputError::ExtentOverflow)?;
        if pixels.len() != expected {
            return Err(VideoOutputError::InvalidBufferLength {
                expected,
                actual: pixels.len(),
            });
        }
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
    let padded_bytes_per_row = unpadded_bytes_per_row
        .checked_add(COPY_ALIGNMENT - 1)
        .ok_or(VideoOutputError::ExtentOverflow)?
        .checked_div(COPY_ALIGNMENT)
        .ok_or(VideoOutputError::ExtentOverflow)?
        .checked_mul(COPY_ALIGNMENT)
        .ok_or(VideoOutputError::ExtentOverflow)?;
    let buffer_size = u64::from(padded_bytes_per_row)
        .checked_mul(u64::from(height))
        .ok_or(VideoOutputError::ExtentOverflow)?;
    Ok(ReadbackLayout {
        unpadded_bytes_per_row,
        padded_bytes_per_row,
        buffer_size,
    })
}

/// Probes whether Vulkan and DirectX 12 hardware/software adapters are available on this host.
pub fn detect_supported_gpu_apis() -> (bool, bool) {
    let probe = |backend: wgpu::Backends| -> bool {
        let desc = wgpu::InstanceDescriptor {
            backends: backend,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        };
        let instance = wgpu::Instance::new(desc);
        !pollster::block_on(instance.enumerate_adapters(backend)).is_empty()
    };
    (probe(wgpu::Backends::VULKAN), probe(wgpu::Backends::DX12))
}

/// Owns the WGPU device, upload texture and reusable readback allocation.
///
/// The synchronous readback is a compatibility bridge for a CPU-backed UI image.
/// It must run on the host/render thread, outside CHRONOS and real-time callbacks.
pub struct WgpuVideoOutput {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: Option<wgpu::AdapterInfo>,
    texture: Option<wgpu::Texture>,
    extent: (u32, u32),
    readback: Option<wgpu::Buffer>,
    readback_capacity: u64,
    shader_config: ShaderConfig,
    post_shader: Option<PostShaderPipeline>,
}

impl WgpuVideoOutput {
    /// Creates a WGPU instance and requests a high-performance adapter/device.
    pub fn new() -> Result<Self, VideoOutputError> {
        pollster::block_on(Self::new_async())
    }

    async fn new_async() -> Result<Self, VideoOutputError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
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
            adapter_info: Some(adapter_info),
            texture: None,
            extent: (0, 0),
            readback: None,
            readback_capacity: 0,
            shader_config: ShaderConfig::default(),
            post_shader: None,
        })
    }

    /// Creates a transport that shares Slint's WGPU device and queue.
    ///
    /// Resources created by this instance are compatible with the renderer that
    /// supplied the handles. No second adapter or device is requested.
    pub fn from_shared_device(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            adapter_info: None,
            texture: None,
            extent: (0, 0),
            readback: None,
            readback_capacity: 0,
            shader_config: ShaderConfig::default(),
            post_shader: None,
        }
    }

    /// Returns selected adapter metadata when this crate created the device.
    pub fn adapter_info(&self) -> Option<&wgpu::AdapterInfo> {
        self.adapter_info.as_ref()
    }

    /// Updates the live GPU post-processing shader configuration.
    pub fn set_shader_config(&mut self, config: ShaderConfig) {
        let normalized = config.normalized();
        self.shader_config = normalized;
        if normalized.is_active()
            && let Some(src_texture) = self.texture.as_ref()
        {
            let post = self
                .post_shader
                .get_or_insert_with(|| PostShaderPipeline::new(&self.device));
            post.render(
                &self.device,
                &self.queue,
                src_texture,
                self.extent,
                normalized,
            );
        }
    }

    pub const fn shader_config(&self) -> ShaderConfig {
        self.shader_config
    }

    /// Returns the current presentation texture (post-processed when a shader is active).
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        if self.shader_config.is_active()
            && let Some(tex) = self
                .post_shader
                .as_ref()
                .and_then(PostShaderPipeline::output_texture)
        {
            return Some(tex);
        }
        self.texture.as_ref()
    }

    /// Returns the dimensions of the texture returned by `texture()`.
    pub fn presentation_extent(&self) -> (u32, u32) {
        if self.shader_config.is_active()
            && let Some(post) = self.post_shader.as_ref()
        {
            let ext = post.output_extent();
            if ext.0 > 0 && ext.1 > 0 {
                return ext;
            }
        }
        self.extent
    }

    /// Uploads a complete tightly packed RGBA8 frame to the GPU texture.
    pub fn upload_rgba8(&mut self, frame: Rgba8Frame<'_>) -> Result<(), VideoOutputError> {
        let bytes_per_row = frame
            .width
            .checked_mul(BYTES_PER_PIXEL)
            .ok_or(VideoOutputError::ExtentOverflow)?;
        if self.extent != (frame.width, frame.height) {
            self.texture = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SUN SMS RGBA8 frame"),
                size: wgpu::Extent3d {
                    width: frame.width,
                    height: frame.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
            self.extent = (frame.width, frame.height);
            if let Some(post) = self.post_shader.as_mut() {
                post.invalidate_bind_group();
            }
        }
        let texture = self
            .texture
            .as_ref()
            .expect("non-zero validated frame creates texture");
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
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(frame.height),
            },
            wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
        );
        if self.shader_config.is_active() {
            let post = self
                .post_shader
                .get_or_insert_with(|| PostShaderPipeline::new(&self.device));
            post.render(
                &self.device,
                &self.queue,
                texture,
                self.extent,
                self.shader_config,
            );
        }
        Ok(())
    }

    /// Reads the last uploaded frame into tightly packed RGBA8 host memory.
    ///
    /// The staging buffer is retained and reused while its capacity is sufficient.
    pub fn readback_rgba8(&mut self) -> Result<Vec<u8>, VideoOutputError> {
        let texture = self
            .texture
            .as_ref()
            .ok_or_else(|| VideoOutputError::Readback("no frame has been uploaded".to_owned()))?;
        let (width, height) = self.extent;
        let layout = readback_layout(width, height)?;
        if self.readback_capacity < layout.buffer_size {
            self.readback = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("SUN reusable RGBA8 readback"),
                size: layout.buffer_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
            self.readback_capacity = layout.buffer_size;
        }
        let readback = self
            .readback
            .as_ref()
            .expect("readback buffer allocated above");
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("SUN RGBA8 readback encoder"),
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
        let slice = readback.slice(..layout.buffer_size);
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
        let output_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|count| count.checked_mul(BYTES_PER_PIXEL as usize))
            .ok_or(VideoOutputError::ExtentOverflow)?;
        let mut pixels = Vec::with_capacity(output_len);
        for row in mapped
            .chunks_exact(layout.padded_bytes_per_row as usize)
            .take(height as usize)
        {
            pixels.extend_from_slice(&row[..layout.unpadded_bytes_per_row as usize]);
        }
        drop(mapped);
        readback.unmap();
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::{Rgba8Frame, VideoOutputError, readback_layout};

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
    fn readback_layout_pads_rows_to_wgpu_copy_alignment() {
        let one_pixel = readback_layout(1, 3).unwrap();
        assert_eq!(one_pixel.unpadded_bytes_per_row, 4);
        assert_eq!(one_pixel.padded_bytes_per_row, 256);
        assert_eq!(one_pixel.buffer_size, 768);

        let aligned = readback_layout(64, 2).unwrap();
        assert_eq!(aligned.unpadded_bytes_per_row, 256);
        assert_eq!(aligned.padded_bytes_per_row, 256);
        assert_eq!(aligned.buffer_size, 512);

        let unaligned = readback_layout(65, 2).unwrap();
        assert_eq!(unaligned.unpadded_bytes_per_row, 260);
        assert_eq!(unaligned.padded_bytes_per_row, 512);
        assert_eq!(unaligned.buffer_size, 1024);
    }

    #[test]
    fn readback_layout_rejects_zero_and_overflow() {
        assert_eq!(readback_layout(0, 1), Err(VideoOutputError::ZeroExtent));
        assert_eq!(
            readback_layout(u32::MAX, 1),
            Err(VideoOutputError::ExtentOverflow)
        );
    }

    #[test]
    fn shared_device_transport_uploads_and_reads_back_without_requesting_another_adapter() {
        use super::WgpuVideoOutput;

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .expect("Windows CI must provide a WGPU adapter for shared-device transport");

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("WGPU adapter must provide a device for shared-device transport");

        let mut output = WgpuVideoOutput::from_shared_device(&device, &queue);
        assert!(output.adapter_info().is_none());

        let source: Vec<u8> = (0..65 * 3 * 4)
            .map(|index| ((index * 7 + 13) % 251) as u8)
            .collect();
        output
            .upload_rgba8(Rgba8Frame::new(65, 3, &source).unwrap())
            .unwrap();
        assert_eq!(output.readback_rgba8().unwrap(), source);

        let resized = [0xAB, 0xCD, 0xEF, 0xFF];
        output
            .upload_rgba8(Rgba8Frame::new(1, 1, &resized).unwrap())
            .unwrap();
        assert_eq!(output.readback_rgba8().unwrap(), resized);
    }

    #[test]
    fn gpu_upload_readback_preserves_rgba8_and_supports_extent_changes() {
        use super::WgpuVideoOutput;

        let mut output = WgpuVideoOutput::new()
            .expect("Windows CI must provide a WGPU adapter for the transport test");
        let source: Vec<u8> = (0..65 * 3 * 4).map(|index| (index % 251) as u8).collect();
        let frame = Rgba8Frame::new(65, 3, &source).unwrap();
        output.upload_rgba8(frame).unwrap();
        assert_eq!(output.readback_rgba8().unwrap(), source);

        let resized = [0x12, 0x34, 0x56, 0xFF];
        output
            .upload_rgba8(Rgba8Frame::new(1, 1, &resized).unwrap())
            .unwrap();
        assert_eq!(output.readback_rgba8().unwrap(), resized);
    }
}
