#![deny(unsafe_code)]

pub mod audio_output;
mod backend;
mod commands;
mod firmware_manager;
mod input;
mod media;
mod preferences;
pub mod video_presenter;

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use backend::{BackendCapabilities, SmsRuntimeTarget, SmsSessionPreflight};
use commands::CommandId;
use firmware_manager::{
    available_firmware_names, firmware_id_for_name, firmware_name_for_id, firmware_path_for_id,
    format_scan_report,
};
use input::KeyboardInput;
use media::load_rom;
use preferences::Preferences;
use rfd::FileDialog;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use sun_sms_firmware::{SmsFirmwareCatalog, SmsFirmwareScanEntry};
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
    let firmware_entries = Arc::new(Mutex::new(Vec::<SmsFirmwareScanEntry>::new()));
    let firmware_scan_generation = Arc::new(AtomicU64::new(0));
    let video_presenter = Rc::new(RefCell::new(WgpuFramePresenter::default()));
    let backend = BackendCapabilities::unavailable();
    let mut initial_preflight = SmsSessionPreflight::new();
    initial_preflight.select_target(SmsRuntimeTarget::Sms1JapanNtsc);
    let session_preflight = Rc::new(RefCell::new(initial_preflight));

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
    window.set_firmware_directory(preferences.borrow().firmware_directory.clone().into());
    window.set_firmware_region(firmware_region_label(&preferences.borrow().firmware_region).into());
    window.set_firmware_console(
        firmware_console_label(&preferences.borrow().firmware_console).into(),
    );
    window
        .set_firmware_status("Selecione uma pasta e execute o scan explícito de firmware.".into());
    refresh_firmware_options(&window, &firmware_entries, &preferences.borrow());
    window.set_backend_status(backend.status().into());
    window.set_session_ready(backend.sms_session);
    window.set_status_text(session_preflight.borrow().status(backend).into());
    window.set_input_status(keyboard.borrow().status_line().into());

    let weak_window = window.as_weak();
    let command_preferences = Rc::clone(&preferences);
    let command_media = Rc::clone(&loaded_media);
    let command_preflight = Rc::clone(&session_preflight);
    let command_presenter = Rc::clone(&video_presenter);
    let command_firmware_entries = Arc::clone(&firmware_entries);
    let command_firmware_generation = Arc::clone(&firmware_scan_generation);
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
                    if select_media(&window, &command_media, &path) {
                        command_preflight.borrow_mut().set_media_selected(true);
                        window.set_status_text(command_preflight.borrow().status(backend).into());
                    }
                }
            }
            CommandId::OpenRecent(path) => {
                if select_media(&window, &command_media, Path::new(&path)) {
                    command_preflight.borrow_mut().set_media_selected(true);
                    window.set_status_text(command_preflight.borrow().status(backend).into());
                }
            }
            CommandId::ClearMedia => {
                command_media.borrow_mut().take();
                command_preflight.borrow_mut().set_media_selected(false);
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

            CommandId::ChooseFirmwareDirectory => {
                if let Some(path) = FileDialog::new()
                    .set_title("Selecionar diretório de BIOS e firmware SMS")
                    .pick_folder()
                {
                    command_firmware_generation.fetch_add(1, Ordering::Relaxed);
                    if let Ok(mut entries) = command_firmware_entries.lock() { entries.clear(); }
                    set_firmware_option_model(&window, Vec::new(), None);
                    let directory = path.to_string_lossy().into_owned();
                    command_preferences.borrow_mut().firmware_directory = directory.clone();
                    window.set_firmware_directory(directory.into());
                    if let Err(error) = command_preferences.borrow().save() {
                        window.set_status_text(format!("Diretório selecionado, mas não foi possível salvar a preferência: {error}").into());
                    } else {
                        window.set_firmware_status("Diretório salvo. Execute o scan para identificar os arquivos.".into());
                        window.set_status_text("Diretório de firmware atualizado; nenhuma BIOS foi carregada na máquina.".into());
                    }
                }
            }
            CommandId::ScanFirmware => {
                let directory = command_preferences.borrow().firmware_directory.clone();
                if directory.is_empty() {
                    window.set_firmware_status("Selecione primeiro um diretório de firmware.".into());
                } else {
                    window.set_firmware_status("Varredura em andamento fora da thread da interface e do CHRONOS…".into());
                    window.set_status_text("Scan de firmware SMS em andamento.".into());
                    let path = PathBuf::from(directory);
                    if let Ok(mut entries) = command_firmware_entries.lock() { entries.clear(); }
                    set_firmware_option_model(&window, Vec::new(), None);
                    let generation = command_firmware_generation.fetch_add(1, Ordering::Relaxed) + 1;
                    let generation_source = Arc::clone(&command_firmware_generation);
                    let weak_window = window.as_weak();
                    let shared_entries = Arc::clone(&command_firmware_entries);
                    let selected_selections = command_preferences.borrow().firmware_selections.clone();
                    std::thread::spawn(move || {
                        let catalog = SmsFirmwareCatalog::sms_default();
                        let scan_result = catalog.scan_directory(&path);
                        if generation_source.load(Ordering::Relaxed) != generation { return; }
                        match scan_result {
                            Ok(entries) => {
                                if let Ok(mut current) = shared_entries.lock() {
                                    *current = entries.clone();
                                }
                                let report = format_scan_report(&entries);
                                let callback_generation = Arc::clone(&generation_source);
                                let _ = weak_window.upgrade_in_event_loop(move |window| {
                                    if callback_generation.load(Ordering::Relaxed) != generation {
                                        return;
                                    }
                                    let region = firmware_region_key(window.get_firmware_region().as_str());
                                    let console = firmware_console_key(window.get_firmware_console().as_str());
                                    let options = available_firmware_names(&entries, region, console);
                                    let selected = selected_selections
                                        .get(&format!("{console}_{region}"))
                                        .map(|selection| {
                                            selection
                                                .split_once('|')
                                                .map_or(selection.as_str(), |(id, _)| id)
                                        })
                                        .and_then(firmware_name_for_id);
                                    window.set_firmware_status(report.into());
                                    set_firmware_option_model(&window, options, selected);
                                    window.set_status_text("Scan concluído. Identificação não equivale a boot validado.".into());
                                });
                            }
                            Err(error) => {
                                if let Ok(mut current) = shared_entries.lock() {
                                    current.clear();
                                }
                                let message = format!("Falha ao percorrer o diretório: {error}");
                                let callback_generation = Arc::clone(&generation_source);
                                let _ = weak_window.upgrade_in_event_loop(move |window| {
                                    if callback_generation.load(Ordering::Relaxed) != generation {
                                        return;
                                    }
                                    window.set_firmware_status(message.clone().into());
                                    set_firmware_option_model(&window, Vec::new(), None);
                                    window.set_status_text(message.into());
                                });
                            }
                        }
                    });
                }
            }
            CommandId::SetFirmwareRegion(region) => {
                command_preferences.borrow_mut().firmware_region = region.clone();
                window.set_firmware_region(firmware_region_label(&region).into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Região não salva: {error}").into());
                }
                refresh_firmware_options(&window, &command_firmware_entries, &command_preferences.borrow());
            }
            CommandId::SetFirmwareConsole(console) => {
                command_preferences.borrow_mut().firmware_console = console.clone();
                window.set_firmware_console(firmware_console_label(&console).into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Modelo não salvo: {error}").into());
                }
                refresh_firmware_options(&window, &command_firmware_entries, &command_preferences.borrow());
            }
            CommandId::SelectFirmware(name) => {
                let region = command_preferences.borrow().firmware_region.clone();
                let console = command_preferences.borrow().firmware_console.clone();
                let options = command_firmware_entries
                    .lock()
                    .map(|entries| available_firmware_names(&entries, &region, &console))
                    .unwrap_or_default();
                if options.contains(&name) {
                    if let Some(id) = firmware_id_for_name(&name) {
                        let selected_path = command_firmware_entries
                            .lock()
                            .ok()
                            .and_then(|entries| firmware_path_for_id(&entries, &id));
                        if let Some(selected_path) = selected_path {
                            command_preferences
                                .borrow_mut()
                                .set_selected_firmware(&console, &region, id, selected_path);
                            if let Err(error) = command_preferences.borrow().save() {
                                window.set_status_text(format!("Seleção alterada, mas não foi possível salvar: {error}").into());
                            } else {
                                window.set_selected_firmware(name.into());
                            window.set_status_text("Firmware e arquivo selecionados para o próximo carregamento; o runtime ainda não consome esta seleção.".into());
                            }
                        } else {
                            window.set_status_text("Seleção recusada: arquivo não está mais disponível no resultado do scan.".into());
                        }
                    }
                } else {
                    window.set_status_text("Seleção recusada: firmware não identificado ou incompatível com o modelo/região selecionados.".into());
                    refresh_firmware_options(&window, &command_firmware_entries, &command_preferences.borrow());
                }
            }
            CommandId::SelectSms1 => {
                command_preflight
                    .borrow_mut()
                    .select_target(SmsRuntimeTarget::Sms1JapanNtsc);
                window.set_selected_system(SmsRuntimeTarget::Sms1JapanNtsc.label().into());
                window.set_status_text(command_preflight.borrow().status(backend).into());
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
                let blockers = command_preflight.borrow().blockers(backend);
                let details = blockers
                    .into_iter()
                    .map(backend::SessionBlocker::description)
                    .collect::<Vec<_>>()
                    .join("; ");
                window.set_session_ready(false);
                window.set_status_text(format!("Execução não iniciada: {details}").into());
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

/// Map the visible region label to its stable preference key.
fn firmware_region_key(label: &str) -> &'static str {
    match label {
        "Brasil" => "brazil",
        "USA" => "usa",
        "Europa" => "europe",
        "Japão" => "japan",
        "Coreia" => "korea",
        _ => "auto",
    }
}

/// Map the visible console label to its stable preference key.
fn firmware_console_key(label: &str) -> &'static str {
    match label {
        "Master System II (SMS2)" => "sms2",
        "Samsung Gam*Boy II" => "samsung",
        _ => "sms1",
    }
}

/// Convert a persisted region key into the localized label used by Slint.
fn firmware_region_label(region: &str) -> &'static str {
    match region {
        "brazil" => "Brasil",
        "usa" => "USA",
        "europe" => "Europa",
        "japan" => "Japão",
        "korea" => "Coreia",
        _ => "Automático",
    }
}

/// Convert a persisted console key into the localized label used by Slint.
fn firmware_console_label(console: &str) -> &'static str {
    match console {
        "sms2" => "Master System II (SMS2)",
        "samsung" => "Samsung Gam*Boy II",
        _ => "Master System I (SMS1)",
    }
}

/// Replace the Slint ComboBox model and retain only a selection present in it.
fn set_firmware_option_model(window: &MainWindow, options: Vec<String>, selected: Option<String>) {
    let selected = selected
        .filter(|value| options.contains(value))
        .unwrap_or_default();
    let model = ModelRc::new(VecModel::from(
        options
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ));
    window.set_firmware_options(model);
    window.set_selected_firmware(selected.into());
}

/// Rebuild firmware choices for the active model/region without touching runtime state.
fn refresh_firmware_options(
    window: &MainWindow,
    entries: &Arc<Mutex<Vec<SmsFirmwareScanEntry>>>,
    preferences: &Preferences,
) {
    let region = preferences.firmware_region.as_str();
    let console = preferences.firmware_console.as_str();
    let options = entries
        .lock()
        .map(|entries| available_firmware_names(&entries, region, console))
        .unwrap_or_default();
    let selected = preferences
        .selected_firmware(console, region)
        .and_then(firmware_name_for_id);
    set_firmware_option_model(window, options, selected);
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
) -> bool {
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
                    "ROM carregada em memória: {size_bytes} bytes · SHA-256 {sha256} · {header_status}. Pré-verificação de sessão disponível; boot ainda não admitido."
                )
                .into(),
            );
            true
        }
        Err(error) => {
            window.set_status_text(format!("Seleção não alterada: {error}").into());
            false
        }
    }
}

fn update_aspect(window: &MainWindow, preferences: &Rc<RefCell<Preferences>>, aspect: &str) {
    window.set_aspect_ratio(aspect.into());
    preferences.borrow_mut().aspect_ratio = aspect.to_owned();
    if let Err(error) = preferences.borrow().save() {
        window.set_status_text(format!("Preferência não salva: {error}").into());
    }
}
