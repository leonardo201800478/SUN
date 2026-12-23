//! Direct WGPU texture presentation through Slint's shared renderer device.
//!
//! This module is a host-side presentation adapter. It does not produce frames,
//! run the VDP, or advance CHRONOS. Call presentation methods only on the Slint
//! UI thread after a complete frame has been produced by the runtime.

use sun_host_wgpu::{Rgba8Frame, WgpuVideoOutput};
use sun_sms_runtime::SmsRuntimeFrame;

use crate::MainWindow;

const SMS_FRAME_WIDTH_USIZE: usize = SMS_FRAME_WIDTH as usize;

fn sms_presentation_pixels<T>(pixels: &[T; SMS_FRAME_WIDTH_USIZE], crop_left_column: bool) -> &[T] {
    if crop_left_column {
        &pixels[8..]
    } else {
        pixels
    }
}

const SMS_FRAME_WIDTH: u32 = 256;
const SMS_CROPPED_FRAME_WIDTH: u32 = SMS_FRAME_WIDTH - 8;
const SMS_FRAME_HEIGHT: u32 = 192;

#[derive(Default)]
pub struct WgpuFramePresenter {
    output: Option<WgpuVideoOutput>,
    imported_image: Option<slint::Image>,
    imported_extent: Option<(u32, u32)>,
    rgba_scratch: Vec<u8>,
    crop_left_column: bool,
}

impl WgpuFramePresenter {
    /// Selects presentation-only cropping of the first eight pixels per SMS line.
    ///
    /// The source runtime frame remains 256×192; only the uploaded host texture
    /// changes to 248×192. This option never mutates VDP state or scanline data.
    pub fn set_crop_left_column(&mut self, enabled: bool) {
        self.crop_left_column = enabled;
        self.imported_image = None;
        self.imported_extent = None;
    }

    /// Attaches to the exact device and queue used by Slint's WGPU 30 renderer.
    pub fn initialize(
        &mut self,
        device: &slint::wgpu_30::wgpu::Device,
        queue: &slint::wgpu_30::wgpu::Queue,
    ) {
        self.output = Some(WgpuVideoOutput::from_shared_device(device, queue));
        self.imported_image = None;
        self.imported_extent = None;
        self.rgba_scratch.clear();
    }

    /// Uploads one complete tightly packed RGBA8 frame and publishes its shared texture.
    ///
    /// The imported Slint image is cached while the texture extent is unchanged.
    /// No GPU-to-CPU readback is performed on this presentation path.
    pub fn present_rgba8(
        &mut self,
        window: &MainWindow,
        frame: Rgba8Frame<'_>,
    ) -> Result<(), String> {
        let extent = (frame.width, frame.height);
        self.output
            .as_mut()
            .ok_or_else(|| "Slint WGPU renderer has not initialized".to_owned())?
            .upload_rgba8(frame)
            .map_err(|error| error.to_string())?;
        self.publish_uploaded_frame(window, extent)
    }

    /// Converts and presents one completed SMS1 Mode 4 runtime frame.
    ///
    /// The runtime owns frame production and CHRONOS advancement. This adapter
    /// only packs its 192 RGB scanlines into RGBA8 for the host GPU.
    pub fn present_sms_frame(
        &mut self,
        window: &MainWindow,
        frame: &SmsRuntimeFrame,
    ) -> Result<(), String> {
        if frame.scanlines().len() != SMS_FRAME_HEIGHT as usize {
            return Err(format!(
                "invalid SMS frame height: expected {}, got {}",
                SMS_FRAME_HEIGHT,
                frame.scanlines().len()
            ));
        }

        let output_width = if self.crop_left_column {
            SMS_CROPPED_FRAME_WIDTH
        } else {
            SMS_FRAME_WIDTH
        };
        self.rgba_scratch.clear();
        self.rgba_scratch
            .resize(output_width as usize * SMS_FRAME_HEIGHT as usize * 4, 0);
        let mut offset = 0;
        for scanline in frame.scanlines() {
            for pixel in sms_presentation_pixels(&scanline.pixels, self.crop_left_column) {
                self.rgba_scratch[offset..offset + 4].copy_from_slice(&[
                    pixel.red,
                    pixel.green,
                    pixel.blue,
                    0xFF,
                ]);
                offset += 4;
            }
        }

        let rgba = Rgba8Frame::new(output_width, SMS_FRAME_HEIGHT, &self.rgba_scratch)
            .map_err(|error| error.to_string())?;
        self.output
            .as_mut()
            .ok_or_else(|| "Slint WGPU renderer has not initialized".to_owned())?
            .upload_rgba8(rgba)
            .map_err(|error| error.to_string())?;
        self.publish_uploaded_frame(window, (output_width, SMS_FRAME_HEIGHT))
    }

    fn publish_uploaded_frame(
        &mut self,
        window: &MainWindow,
        extent: (u32, u32),
    ) -> Result<(), String> {
        if self.imported_extent != Some(extent) || self.imported_image.is_none() {
            let texture = self
                .output
                .as_ref()
                .and_then(WgpuVideoOutput::texture)
                .ok_or_else(|| "WGPU frame texture was not created".to_owned())?;
            let image = slint::Image::try_from(texture.clone())
                .map_err(|error| format!("Slint rejected WGPU frame texture: {error}"))?;
            self.imported_image = Some(image);
            self.imported_extent = Some(extent);
        }

        let image = self
            .imported_image
            .as_ref()
            .ok_or_else(|| "Slint WGPU frame image was not imported".to_owned())?;
        window.set_frame_image(image.clone());
        window.set_has_frame(true);
        Ok(())
    }

    /// Drops host-side WGPU and imported-image resources during renderer teardown.
    /// Releases renderer-owned resources when Slint tears down its WGPU backend.
    pub fn reset_without_window(&mut self) {
        self.output = None;
        self.imported_image = None;
        self.imported_extent = None;
        self.rgba_scratch.clear();
    }

    /// Releases renderer resources and clears the visible frame during teardown.
    pub fn reset(&mut self, window: &MainWindow) {
        self.reset_without_window();
        window.set_has_frame(false);
        window.set_frame_image(slint::Image::default());
    }
}

#[cfg(test)]
mod tests {
    use super::{sms_presentation_pixels, SMS_FRAME_WIDTH_USIZE};

    #[test]
    fn crop_left_column_changes_only_the_presentation_slice() {
        let pixels = core::array::from_fn::<_, SMS_FRAME_WIDTH_USIZE, _>(|index| index);

        let full = sms_presentation_pixels(&pixels, false);
        let cropped = sms_presentation_pixels(&pixels, true);

        assert_eq!(full.len(), SMS_FRAME_WIDTH_USIZE);
        assert_eq!(full[0], 0);
        assert_eq!(full.as_ptr(), pixels.as_ptr());
        assert_eq!(cropped.len(), SMS_FRAME_WIDTH_USIZE - 8);
        assert_eq!(cropped[0], 8);
        assert_eq!(cropped[SMS_FRAME_WIDTH_USIZE - 9], 255);
        assert_eq!(cropped.as_ptr(), pixels[8..].as_ptr());
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[8], 8);
    }
}
