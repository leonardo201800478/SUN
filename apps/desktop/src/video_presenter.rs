//! Direct WGPU texture presentation through Slint's shared renderer device.
//!
//! This module is a host-side presentation adapter. It does not produce frames,
//! run the VDP, or advance CHRONOS. Call `present_rgba8` only on the Slint UI
//! thread after a complete frame has been produced by the runtime.

use slint::ComponentHandle;
use sun_host_wgpu::{Rgba8Frame, WgpuVideoOutput};

use crate::MainWindow;

#[derive(Default)]
pub struct WgpuFramePresenter {
    output: Option<WgpuVideoOutput>,
}

impl WgpuFramePresenter {
    /// Attaches to the exact device and queue used by Slint's WGPU 30 renderer.
    pub fn initialize(
        &mut self,
        device: &slint::wgpu_30::wgpu::Device,
        queue: &slint::wgpu_30::wgpu::Queue,
    ) {
        self.output = Some(WgpuVideoOutput::from_shared_device(device, queue));
    }

    /// Uploads one complete frame and publishes its shared GPU texture as a Slint image.
    ///
    /// The imported texture is recreated when the frame extent changes. No GPU-to-CPU
    /// readback is performed on this presentation path.
    pub fn present_rgba8(
        &mut self,
        window: &MainWindow,
        frame: Rgba8Frame<'_>,
    ) -> Result<(), String> {
        let output = self
            .output
            .as_mut()
            .ok_or_else(|| "Slint WGPU renderer has not initialized".to_owned())?;
        output
            .upload_rgba8(frame)
            .map_err(|error| error.to_string())?;
        let texture = output
            .texture()
            .ok_or_else(|| "WGPU frame texture was not created".to_owned())?;
        let image = slint::Image::try_from(texture.clone())
            .map_err(|error| format!("Slint rejected WGPU frame texture: {error}"))?;
        window.set_frame_image(image);
        window.set_has_frame(true);
        Ok(())
    }

    /// Drops the host-side WGPU transport during renderer teardown.
    pub fn reset(&mut self, window: &MainWindow) {
        self.output = None;
        window.set_has_frame(false);
        window.set_frame_image(slint::Image::default());
    }
}
