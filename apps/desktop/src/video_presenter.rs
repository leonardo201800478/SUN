//! Direct WGPU texture presentation through Slint's shared renderer device.
//!
//! This module is a thin GUI publication wrapper. SMS RGB8 packing and WGPU
//! texture upload live in the GUI-independent sun-sms-presenter crate. This
//! module never produces frames, runs the VDP, or advances CHRONOS.

use slint::{Rgba8Pixel, SharedPixelBuffer};
use sun_sms_presenter::{Rgba8Frame, SmsWgpuPresenter};
use sun_sms_runtime::{ProfileMode, ProfileSnapshot, SmsRuntimeFrame};

use crate::MainWindow;

#[derive(Default)]
pub struct WgpuFramePresenter {
    presenter: Option<SmsWgpuPresenter>,
    opengl_active: bool,
    imported_image: Option<slint::Image>,
    imported_extent: Option<(u32, u32)>,
    crop_left_column: bool,
    profile_mode: ProfileMode,
}

impl WgpuFramePresenter {
    /// Reports whether Slint's WGPU 30 or legacy OpenGL rendering backend has been attached.
    pub fn is_initialized(&self) -> bool {
        self.presenter.is_some() || self.opengl_active
    }

    /// Selects presentation-only cropping of the first eight pixels per SMS line.
    ///
    /// The source runtime frame remains 256×192; only the uploaded host texture
    /// changes to 248×192. This option never mutates VDP state or scanline data.
    pub fn set_profile_mode(&mut self, mode: ProfileMode) {
        self.profile_mode = mode;
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.set_profile_mode(mode);
        }
    }

    pub fn reset_profile(&mut self) {
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.reset_profile();
        }
    }

    pub fn profile_snapshot(&self) -> ProfileSnapshot {
        self.presenter
            .as_ref()
            .map_or_else(ProfileSnapshot::default, SmsWgpuPresenter::profile_snapshot)
    }

    pub fn set_crop_left_column(&mut self, enabled: bool) {
        self.crop_left_column = enabled;
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.set_crop_left_column(enabled);
        }
        self.imported_image = None;
        self.imported_extent = None;
    }

    /// Attaches to the exact device and queue used by Slint's WGPU 30 renderer.
    pub fn initialize(
        &mut self,
        device: &slint::wgpu_30::wgpu::Device,
        queue: &slint::wgpu_30::wgpu::Queue,
    ) {
        let mut presenter =
            SmsWgpuPresenter::from_shared_device(device, queue, self.crop_left_column);
        presenter.set_profile_mode(self.profile_mode);
        self.presenter = Some(presenter);
        self.opengl_active = false;
        self.imported_image = None;
        self.imported_extent = None;
    }

    /// Enables legacy OpenGL (FemtoVG) presentation for GPUs without Vulkan/DX12.
    pub fn initialize_opengl(&mut self) {
        self.presenter = None;
        self.opengl_active = true;
        self.imported_image = None;
        self.imported_extent = None;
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
        self.presenter
            .as_mut()
            .ok_or_else(|| "Slint WGPU renderer has not initialized".to_owned())?
            .upload_rgba8(frame)
            .map_err(|error| error.to_string())?;
        self.publish_uploaded_frame(window, extent)
    }

    /// Converts and presents one completed SMS1 Mode 4 runtime frame.
    ///
    /// The runtime owns frame production and CHRONOS advancement. The
    /// GUI-independent presenter only packs RGB8 pixels and submits the texture.
    pub fn present_sms_frame(
        &mut self,
        window: &MainWindow,
        frame: &SmsRuntimeFrame,
    ) -> Result<(), String> {
        if let Some(presenter) = self.presenter.as_mut() {
            let report = presenter
                .present_sms_frame(frame)
                .map_err(|error| error.to_string())?;
            return self.publish_uploaded_frame(window, (report.width, report.height));
        }
        if self.opengl_active {
            let start_x = if self.crop_left_column {
                8usize
            } else {
                0usize
            };
            let width = (256usize - start_x) as u32;
            let height = frame.scanlines().len() as u32;
            let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
            let dst = buffer.make_mut_slice();
            let mut out_idx = 0usize;
            for line in frame.scanlines() {
                for color in &line.pixels[start_x..] {
                    dst[out_idx] = Rgba8Pixel::new(color.red, color.green, color.blue, u8::MAX);
                    out_idx += 1;
                }
            }
            window.set_frame_image(slint::Image::from_rgba8(buffer));
            window.set_has_frame(true);
            return Ok(());
        }
        Err("Slint graphics renderer has not initialized".to_owned())
    }

    fn publish_uploaded_frame(
        &mut self,
        window: &MainWindow,
        extent: (u32, u32),
    ) -> Result<(), String> {
        if self.imported_extent != Some(extent) || self.imported_image.is_none() {
            let texture = self
                .presenter
                .as_ref()
                .and_then(SmsWgpuPresenter::texture)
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
    pub fn reset_without_window(&mut self) {
        self.presenter = None;
        self.opengl_active = false;
        self.imported_image = None;
        self.imported_extent = None;
    }

    /// Releases renderer resources and clears the visible frame during teardown.
    pub fn reset(&mut self, window: &MainWindow) {
        self.reset_without_window();
        window.set_has_frame(false);
        window.set_frame_image(slint::Image::default());
    }
}
