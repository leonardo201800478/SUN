#![deny(unsafe_code)]

pub mod audio_output;
mod backend;
mod commands;
mod input;
mod media;
mod preferences;
pub mod video_presenter;

use std::{cell::RefCell, path::Path, rc::Rc};

use backend::BackendCapabilities;
use commands::CommandId;
use input::KeyboardInput;
use media::load_rom;
use preferences::Preferences;
use rfd::FileDialog;
use slint::ComponentHandle;
use sun_sms_runtime::SmsRuntimeMedia;
use video_presenter::WgpuFramePresenter;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let preferences = Rc::new(RefCell::new(Preferences::load()));
    let (graphics_backend, wgpu30_active) =
        select_graphics_backend(&preferences.borrow().graphics_mode)?;
    let window = MainWindow::new()?;
    let keyboard = Rc::new(RefCell::new(KeyboardInput::default()));
    let loaded_media = Rc::new(RefCell::new(None::<SmsRuntimeMedia>));
    let video_presenter = Rc::new(RefCell::new(WgpuFramePresenter::default()));
    let backend = BackendCapabilities::unavailable();

    if wgpu30_active {
        let presenter = Rc::clone(&video_presenter);
        let weak_window = window.as_weak();
        window
            .window()
            .set_rendering_notifier(move |state, graphics_api| match (state, graphics_api) {
                (
                    slint::RenderingState::RenderingSetup,
                    slint::GraphicsAPI::WGPU30 { device, queue, .. },
                ) => {
                    presenter.borrow_mut().initialize(device, queue);
                    if let Some(window) = weak_window.upgrade() {
                        window.set_graphics_backend("WGPU 30 / Vulkan".into());
                    }
                }
                (slint::RenderingState::RenderingTeardown, _) => {
                    if let Some(window) = weak_window.upgrade() {
                        presenter.borrow_mut().reset(&window);
                    } else {
                        presenter.borrow_mut().reset_without_window();
                    }
                }
                _ => {}
            })?;
    }

    window.set_aspect_ratio(preferences.borrow().aspect_ratio.clone().into());
    window.set_crop_left_column(preferences.borrow().crop_left_column);
    window.set_sprite_limit_enabled(preferences.borrow().sprite_limit_enabled);
    video_presenter
        .borrow_mut()
        .set_crop_left_column(preferences.borrow().crop_left_column);
    window.set_graphics_backend(graphics_backend.into());
    window.set_graphics_mode(preferences.borrow().graphics_mode.clone().into());
    window.set_backend_status(backend.status().into());
    window.set_session_ready(backend.sms_session);
    window.set_status_text(
        "Interface pronta. O carregamento de mídia SMS está integrado; a execução permanece bloqueada até a admissão de boot e sessão."
            .into(),
    );
    window.set_input_status(keyboard.borrow().status_line().into());

    let weak_window = window.as_weak();
    let command_preferences = Rc::clone(&preferences);
    let command_media = Rc::clone(&loaded_media);
    let command_presenter = Rc::clone(&video_presenter);
    window.on_command_requested(move |raw_command| {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let Some(command) = CommandId::parse(raw_command.as_str()) else {
            window.set_status_text(format!("Comando desconhecido: {raw_command}").into());
            return;
        };

        match command {
            CommandId::OpenMedia => {
                if let Some(path) = FileDialog::new()
                    .set_title("Selecionar imagem de cartucho SMS")
                    .add_filter("ROM Sega Master System", &["sms", "bin"])
                    .pick_file()
                {
                    select_media(&window, &command_media, &path);
                }
            }
            CommandId::OpenRecent(path) => {
                select_media(&window, &command_media, Path::new(&path));
            }
            CommandId::ClearMedia => {
                command_media.borrow_mut().take();
                window.set_rom_path("".into());
                window.set_has_media(false);
                window.set_status_text("Seleção de mídia removida.".into());
            }
            CommandId::Quit => slint::quit_event_loop().unwrap_or(()),
            CommandId::CloseMenu => {
                if window.window().is_fullscreen() {
                    window.window().set_fullscreen(false);
                    window.set_fullscreen(false);
                }
                window.set_active_menu("none".into());
            },
            CommandId::SelectSms1 => {
                window.set_selected_system("Master System · SMS1".into());
                window.set_status_text(
                    "SMS1 selecionado na interface; perfil físico e sessão ainda não inicializados.".into(),
                );
            }
            CommandId::SelectRendererVulkan => {
                command_preferences.borrow_mut().graphics_mode = "vulkan".to_owned();
                window.set_graphics_mode("vulkan".into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        "Vulkan selecionado. A alteração do renderer será aplicada ao reiniciar o SUN.".into(),
                    );
                }
            }
            CommandId::SelectRendererOpenGl => {
                command_preferences.borrow_mut().graphics_mode = "opengl".to_owned();
                window.set_graphics_mode("opengl".into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        "OpenGL de compatibilidade selecionado. A alteração será aplicada ao reiniciar o SUN.".into(),
                    );
                }
            }
            CommandId::Aspect4x3 => update_aspect(&window, &command_preferences, "4:3"),
            CommandId::Aspect1x1 => update_aspect(&window, &command_preferences, "1:1"),
            CommandId::Aspect16x9 => update_aspect(&window, &command_preferences, "16:9"),
            CommandId::SetCropLeftColumn(enabled) => {
                command_preferences.borrow_mut().crop_left_column = enabled;
                window.set_crop_left_column(enabled);
                command_presenter.borrow_mut().set_crop_left_column(enabled);
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        if enabled {
                            "Crop Left Column ativado: o presenter publicará 248×192, sem alterar o frame 256×192 do VDP.".into()
                        } else {
                            "Crop Left Column desativado: o presenter publicará o frame completo 256×192.".into()
                        },
                    );
                }
            }
            CommandId::SetSpriteLimitEnabled(enabled) => {
                command_preferences.borrow_mut().sprite_limit_enabled = enabled;
                window.set_sprite_limit_enabled(enabled);
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        if enabled {
                            "Limite de 8 sprites por linha ativado. A preferência será usada pelo renderer SMS quando a sessão estiver conectada.".into()
                        } else {
                            "Composição sem limite de 8 sprites ativada (compatibilidade). A observação de overflow por scanline permanece; a opção será usada quando a sessão estiver conectada.".into()
                        },
                    );
                }
            }
            CommandId::ToggleFullscreen => {
                let fullscreen = !window.window().is_fullscreen();
                window.window().set_fullscreen(fullscreen);
                window.set_fullscreen(fullscreen);
            }
            CommandId::Start
            | CommandId::Pause
            | CommandId::Stop
            | CommandId::Reset
            | CommandId::StepFrame => {
                window.set_status_text(
                    "Comando bloqueado: não existe sessão SMS executável conectada.".into(),
                );
            }
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&keyboard);
    window.on_key_pressed(move |action| {
        input_state.borrow_mut().set(action.as_str(), true);
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&keyboard);
    window.on_key_released(move |action| {
        input_state.borrow_mut().set(action.as_str(), false);
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    window.on_focus_lost(move || {
        keyboard.borrow_mut().release_all();
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status("foco perdido; todas as teclas liberadas".into());
        }
    });

    window.run()?;
    Ok(())
}

fn select_graphics_backend(
    preferred: &str,
) -> Result<(&'static str, bool), Box<dyn std::error::Error>> {
    if preferred == "opengl" {
        return slint::BackendSelector::new()
            .require_opengl()
            .select()
            .map(|()| ("OpenGL (compatibilidade)", false))
            .map_err(|error| {
                std::io::Error::other(format!(
                    "OpenGL de compatibilidade solicitado, mas não foi possível inicializar: {error}"
                ))
                .into()
            });
    }

    let mut settings = slint::wgpu_30::WGPUSettings::default();
    settings.backends = slint::wgpu_30::wgpu::Backends::VULKAN;
    let wgpu_result = slint::BackendSelector::new()
        .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Automatic(settings))
        .select();

    match wgpu_result {
        Ok(()) => Ok(("WGPU 30 / Vulkan", true)),
        Err(wgpu_error) => {
            eprintln!("WGPU 30 / Vulkan indisponível ({wgpu_error}); tentando OpenGL.");
            match slint::BackendSelector::new().require_opengl().select() {
                Ok(()) => Ok(("OpenGL (fallback automático)", false)),
                Err(opengl_error) => Err(std::io::Error::other(format!(
                    "Não foi possível inicializar WGPU/Vulkan nem OpenGL. WGPU: {wgpu_error}; OpenGL: {opengl_error}"
                ))
                .into()),
            }
        }
    }
}

fn select_media(
    window: &MainWindow,
    loaded_media: &Rc<RefCell<Option<SmsRuntimeMedia>>>,
    path: &Path,
) {
    match load_rom(path) {
        Ok(media) => {
            let display_path = media.source().to_string_lossy().into_owned();
            let size_bytes = media.size_bytes();
            let sha256 = media.sha256_hex();
            let header = media.header();
            *loaded_media.borrow_mut() = Some(media);
            window.set_rom_path(display_path.into());
            window.set_has_media(true);
            let header_status = header.map_or_else(
                || "cabeçalho TMR SEGA ausente (não conclusivo)".to_owned(),
                |value| {
                    format!(
                        "cabeçalho TMR SEGA em 0x{:04X}, versão {}",
                        value.offset(),
                        value.version()
                    )
                },
            );
            window.set_status_text(
                format!(
                    "ROM carregada em memória: {size_bytes} bytes · SHA-256 {sha256} · {header_status}. Boot bloqueado até admissão de perfil, mapper e firmware."
                )
                .into(),
            );
        }
        Err(error) => window.set_status_text(format!("Seleção não alterada: {error}").into()),
    }
}

fn update_aspect(window: &MainWindow, preferences: &Rc<RefCell<Preferences>>, aspect: &str) {
    window.set_aspect_ratio(aspect.into());
    preferences.borrow_mut().aspect_ratio = aspect.to_owned();
    if let Err(error) = preferences.borrow().save() {
        window.set_status_text(format!("Preferência não salva: {error}").into());
    }
}
