use std::{cell::Cell, rc::Rc, time::Duration};

use slint::{ComponentHandle, Timer, TimerMode};
use slint::wgpu_30::wgpu;
use wgpu::util::DeviceExt;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut settings = slint::wgpu_30::WGPUSettings::default();
    settings.backends = wgpu::Backends::VULKAN;

    slint::BackendSelector::new()
        .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Automatic(settings))
        .select()?;

    let window = MainWindow::new()?;
    window.set_graphics_backend("WGPU 30 / Vulkan — smoke test".into());
    window.set_backend_status("Aguardando RenderingSetup do Slint…".into());
    window.set_status_text("Teste de apresentação WGPU: quadro sintético de diagnóstico, sem runtime SMS.".into());
    window.set_telemetry_text("GUI smoke test — não é frame emulado".into());
    window.set_audio_status("Áudio desativado neste teste de apresentação".into());

    let setup_seen = Rc::new(Cell::new(false));
    let image_published = Rc::new(Cell::new(false));
    let weak_window = window.as_weak();
    let setup_flag = Rc::clone(&setup_seen);
    let image_flag = Rc::clone(&image_published);

    window.window().set_rendering_notifier(move |state, graphics_api| {
        let (
            slint::RenderingState::RenderingSetup,
            slint::GraphicsAPI::WGPU30 { device, queue, .. },
        ) = (state, graphics_api)
        else {
            return;
        };

        setup_flag.set(true);
        let Some(window) = weak_window.upgrade() else {
            return;
        };

        let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(320, 192);
        for (index, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
            let x = index % 320;
            let y = index / 320;
            *pixel = slint::Rgba8Pixel {
                r: if (x / 32 + y / 24) % 2 == 0 { 0x20 } else { 0xe0 },
                g: if (x / 32 + y / 24) % 2 == 0 { 0x90 } else { 0x30 },
                b: if x < 160 { 0xe0 } else { 0x40 },
                a: 0xff,
            };
        }

        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("sun-wgpu30-vulkan-smoke-frame"),
                size: wgpu::Extent3d {
                    width: 320,
                    height: 192,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::default(),
            pixels.as_bytes(),
        );

        match slint::Image::try_from(texture) {
            Ok(image) => {
                window.set_frame_image(image);
                window.set_has_frame(true);
                window.set_backend_status("WGPU 30 / Vulkan inicializado; textura importada.".into());
                image_flag.set(true);
                eprintln!("SUN_GUI_SMOKE: WGPU30_RENDERING_SETUP=PASS; TEXTURE_IMPORT=PASS");
            }
            Err(error) => {
                window.set_backend_status(format!("Falha ao importar textura WGPU: {error}").into());
                eprintln!("SUN_GUI_SMOKE: TEXTURE_IMPORT=FAIL: {error}");
            }
        }
    })?;

    let timer = Timer::default();
    timer.start(TimerMode::SingleShot, Duration::from_secs(8), || {
        let _ = slint::quit_event_loop();
    });

    window.run()?;

    if !setup_seen.get() {
        return Err("Slint never delivered RenderingSetup/WGPU30".into());
    }
    if !image_published.get() {
        return Err("WGPU30 initialized but the test texture was not imported into MainWindow".into());
    }

    println!("SUN_GUI_SMOKE: PASS — actual MainWindow ran and published a WGPU texture.");
    Ok(())
}
