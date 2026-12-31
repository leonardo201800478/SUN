//! GUI-independent SMS frame packing and WGPU presentation.
//!
//! This adapter accepts completed RGB8 runtime frames. It does not execute
//! emulation, advance CHRONOS, schedule raster boundaries or read input. A GUI
//! may share its WGPU device/queue and import the resulting texture; headless
//! tools may create their own WGPU output.

#![forbid(unsafe_code)]

use std::time::Instant;

pub use sun_host_wgpu::{Rgba8Frame, ShaderConfig, ShaderPreset, detect_supported_gpu_apis};
use sun_host_wgpu::{VideoOutputError, WgpuVideoOutput};
use sun_performance::{ProfileMetric, ProfileMode, ProfileRecorder, ProfileSnapshot};
use sun_sms_runtime::SmsRuntimeFrame;

/// SMS Mode 4 visible frame width before optional left-column cropping.
pub const SMS_FRAME_WIDTH: usize = 256;
/// SMS Mode 4 visible frame height.
pub const SMS_FRAME_HEIGHT: usize = 192;
/// Width after cropping the eight-pixel left column.
pub const SMS_CROPPED_FRAME_WIDTH: usize = SMS_FRAME_WIDTH - 8;
/// Game Gear native LCD frame width (central 160 px window of Mode 4).
pub const GG_FRAME_WIDTH: usize = 160;
/// Game Gear native LCD frame height (central 144 lines of Mode 4).
pub const GG_FRAME_HEIGHT: usize = 144;

/// A packed RGBA8 view borrowing the caller-owned scratch buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsRgba8Frame<'a> {
    width: u32,
    height: u32,
    pixels: &'a [u8],
}

impl SmsRgba8Frame<'_> {
    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn pixels(&self) -> &[u8] {
        self.pixels
    }

    pub const fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}

/// Errors while converting a completed SMS runtime frame to RGBA8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsFramePackError {
    InvalidFrameHeight { expected: usize, actual: usize },
    ExtentOverflow,
}

impl core::fmt::Display for SmsFramePackError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsFramePackError {}

/// Packs a completed RGB8 runtime frame into reusable caller-owned RGBA8 storage.
///
/// The optional crop removes exactly the first eight source pixels from every
/// scanline. No scaling, filtering, palette conversion or timing inference is
/// performed. Alpha is set to 0xFF.
pub fn pack_sms_frame_rgba8_into<'a>(
    frame: &SmsRuntimeFrame,
    crop_left_column: bool,
    output: &'a mut Vec<u8>,
) -> Result<SmsRgba8Frame<'a>, SmsFramePackError> {
    let scanlines = frame.scanlines();
    let height = scanlines.len();
    if !matches!(height, 144 | 192 | 224 | 240) {
        return Err(SmsFramePackError::InvalidFrameHeight {
            expected: SMS_FRAME_HEIGHT,
            actual: height,
        });
    }

    let is_game_gear = height == GG_FRAME_HEIGHT;
    let width = if is_game_gear {
        GG_FRAME_WIDTH
    } else if crop_left_column {
        SMS_CROPPED_FRAME_WIDTH
    } else {
        SMS_FRAME_WIDTH
    };
    let byte_len = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(SmsFramePackError::ExtentOverflow)?;

    output.clear();
    output.resize(byte_len, 0);

    let mut destination_offset = 0;
    for scanline in scanlines {
        let pixels = if is_game_gear {
            &scanline.pixels[..GG_FRAME_WIDTH]
        } else {
            sms_presentation_pixels(&scanline.pixels, crop_left_column)
        };
        for pixel in pixels {
            write_rgba8_pixel(
                &mut output[destination_offset..destination_offset + 4],
                pixel.red,
                pixel.green,
                pixel.blue,
            );
            destination_offset += 4;
        }
    }

    Ok(SmsRgba8Frame {
        width: u32::try_from(width).map_err(|_| SmsFramePackError::ExtentOverflow)?,
        height: u32::try_from(height).map_err(|_| SmsFramePackError::ExtentOverflow)?,
        pixels: output,
    })
}

#[inline]
fn write_rgba8_pixel(destination: &mut [u8], red: u8, green: u8, blue: u8) {
    destination[0] = red;
    destination[1] = green;
    destination[2] = blue;
    destination[3] = 0xFF;
}

/// WGPU presenter for completed SMS runtime frames.
pub struct SmsWgpuPresenter {
    output: WgpuVideoOutput,
    rgba_scratch: Vec<u8>,
    crop_left_column: bool,
    profile_recorder: ProfileRecorder,
}

/// Summary of one successful frame upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsWgpuPresenterReport {
    pub width: u32,
    pub height: u32,
    pub uploaded_bytes: usize,
}

/// Error while packing or uploading an SMS frame.
#[derive(Debug)]
pub enum SmsWgpuPresenterError {
    Pack(SmsFramePackError),
    VideoOutput(VideoOutputError),
}

impl core::fmt::Display for SmsWgpuPresenterError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsWgpuPresenterError {}

impl SmsWgpuPresenter {
    /// Creates a headless WGPU output using the host adapter selection policy.
    pub fn new_headless(crop_left_column: bool) -> Result<Self, VideoOutputError> {
        Ok(Self::with_output(WgpuVideoOutput::new()?, crop_left_column))
    }

    /// Uses the GUI's existing WGPU device and queue; no second device is made.
    pub fn from_shared_device(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        crop_left_column: bool,
    ) -> Self {
        Self::with_output(
            WgpuVideoOutput::from_shared_device(device, queue),
            crop_left_column,
        )
    }

    fn with_output(output: WgpuVideoOutput, crop_left_column: bool) -> Self {
        Self {
            output,
            rgba_scratch: Vec::new(),
            crop_left_column,
            profile_recorder: ProfileRecorder::default(),
        }
    }

    pub fn set_crop_left_column(&mut self, crop_left_column: bool) {
        self.crop_left_column = crop_left_column;
    }

    pub const fn crop_left_column(&self) -> bool {
        self.crop_left_column
    }

    pub fn set_shader_config(&mut self, config: ShaderConfig) {
        self.output.set_shader_config(config);
    }

    pub const fn shader_config(&self) -> ShaderConfig {
        self.output.shader_config()
    }

    pub fn presentation_extent(&self) -> (u32, u32) {
        self.output.presentation_extent()
    }

    pub fn set_profile_mode(&mut self, mode: ProfileMode) {
        if self.profile_recorder.mode() != mode {
            self.profile_recorder.reset();
        }
        self.profile_recorder.set_mode(mode);
    }

    pub fn profile_snapshot(&self) -> ProfileSnapshot {
        self.profile_recorder.snapshot()
    }

    pub const fn profile_enabled(&self) -> bool {
        self.profile_recorder.is_enabled()
    }

    pub fn reset_profile(&mut self) {
        self.profile_recorder.reset();
    }

    /// Packs RGB8 and submits the completed frame to the WGPU texture.
    pub fn present_sms_frame(
        &mut self,
        frame: &SmsRuntimeFrame,
    ) -> Result<SmsWgpuPresenterReport, SmsWgpuPresenterError> {
        let pack_started = self.profile_recorder.is_enabled().then(Instant::now);
        let packed_result =
            pack_sms_frame_rgba8_into(frame, self.crop_left_column, &mut self.rgba_scratch);
        if let Some(started) = pack_started {
            self.profile_recorder.record_work(
                ProfileMetric::PresenterPack,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                u64::try_from(frame.scanlines().iter().fold(0_usize, |total, scanline| {
                    total.saturating_add(
                        scanline
                            .pixels
                            .len()
                            .saturating_sub(if self.crop_left_column { 8 } else { 0 }),
                    )
                }))
                .unwrap_or(u64::MAX),
            );
        }
        let packed = packed_result.map_err(SmsWgpuPresenterError::Pack)?;
        let rgba = Rgba8Frame::new(packed.width(), packed.height(), packed.pixels())
            .map_err(SmsWgpuPresenterError::VideoOutput)?;
        let upload_started = self.profile_recorder.is_enabled().then(Instant::now);
        let upload_result = upload_rgba8_to_output(&mut self.output, rgba);
        if let Some(started) = upload_started {
            self.profile_recorder.record_work(
                ProfileMetric::PresenterUpload,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                u64::try_from(packed.byte_len()).unwrap_or(u64::MAX),
            );
        }
        upload_result
    }

    /// Uploads an already packed frame, allowing pack and transport to be timed separately.
    pub fn upload_packed_frame(
        &mut self,
        frame: SmsRgba8Frame<'_>,
    ) -> Result<SmsWgpuPresenterReport, SmsWgpuPresenterError> {
        let rgba = Rgba8Frame::new(frame.width(), frame.height(), frame.pixels())
            .map_err(SmsWgpuPresenterError::VideoOutput)?;
        let upload_started = self.profile_recorder.is_enabled().then(Instant::now);
        let upload_result = upload_rgba8_to_output(&mut self.output, rgba);
        if let Some(started) = upload_started {
            self.profile_recorder.record_work(
                ProfileMetric::PresenterUpload,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                u64::try_from(frame.byte_len()).unwrap_or(u64::MAX),
            );
        }
        upload_result
    }

    /// Uploads a caller-provided RGBA8 frame without SMS-specific conversion.
    pub fn upload_rgba8(
        &mut self,
        frame: Rgba8Frame<'_>,
    ) -> Result<SmsWgpuPresenterReport, SmsWgpuPresenterError> {
        let work_units = u64::from(frame.width)
            .saturating_mul(u64::from(frame.height))
            .saturating_mul(4);
        let upload_started = self.profile_recorder.is_enabled().then(Instant::now);
        let upload_result = upload_rgba8_to_output(&mut self.output, frame);
        if let Some(started) = upload_started {
            self.profile_recorder.record_work(
                ProfileMetric::PresenterUpload,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                work_units,
            );
        }
        upload_result
    }

    /// Current WGPU texture, if a frame has been uploaded.
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.output.texture()
    }

    /// Adapter metadata for benchmark/reporting purposes.
    pub fn adapter_info(&self) -> Option<&wgpu::AdapterInfo> {
        self.output.adapter_info()
    }

    /// Explicit diagnostic readback; not part of the normal presentation path.
    pub fn readback_rgba8(&mut self) -> Result<Vec<u8>, VideoOutputError> {
        self.output.readback_rgba8()
    }
}

fn upload_rgba8_to_output(
    output: &mut WgpuVideoOutput,
    frame: Rgba8Frame<'_>,
) -> Result<SmsWgpuPresenterReport, SmsWgpuPresenterError> {
    let width = frame.width;
    let height = frame.height;
    let uploaded_bytes = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(SmsWgpuPresenterError::VideoOutput(
            VideoOutputError::ExtentOverflow,
        ))?;
    output
        .upload_rgba8(frame)
        .map_err(SmsWgpuPresenterError::VideoOutput)?;
    Ok(SmsWgpuPresenterReport {
        width,
        height,
        uploaded_bytes,
    })
}

fn sms_presentation_pixels<T>(pixels: &[T; SMS_FRAME_WIDTH], crop_left_column: bool) -> &[T] {
    if crop_left_column {
        &pixels[8..]
    } else {
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::{SMS_FRAME_WIDTH, sms_presentation_pixels, write_rgba8_pixel};

    #[test]
    fn crop_left_column_changes_only_the_presentation_slice() {
        let pixels = core::array::from_fn::<_, SMS_FRAME_WIDTH, _>(|index| index);

        let full = sms_presentation_pixels(&pixels, false);
        let cropped = sms_presentation_pixels(&pixels, true);

        assert_eq!(full.len(), SMS_FRAME_WIDTH);
        assert_eq!(full[0], 0);
        assert_eq!(full.as_ptr(), pixels.as_ptr());
        assert_eq!(cropped.len(), SMS_FRAME_WIDTH - 8);
        assert_eq!(cropped[0], 8);
        assert_eq!(cropped[SMS_FRAME_WIDTH - 9], 255);
        assert_eq!(cropped.as_ptr(), pixels[8..].as_ptr());
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[8], 8);
    }

    #[test]
    fn rgb8_channels_are_copied_and_alpha_is_opaque() {
        let mut output = [0; 4];
        write_rgba8_pixel(&mut output, 0x12, 0x34, 0x56);
        assert_eq!(output, [0x12, 0x34, 0x56, 0xFF]);
    }
}
