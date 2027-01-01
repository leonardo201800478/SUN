#![deny(unsafe_code)]

pub mod audio_output;
pub(crate) mod backend;
mod commands;
mod firmware_manager;
mod input;
mod media;
mod preferences;
mod ra_manager;
mod sram_store;
mod telemetry;
pub mod video_presenter;

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use audio_output::{PcmSinkStats, SmsAudioCounters};
use backend::{
    BackendCapabilities, EmulationEnhancementsConfig, SmsDesktopBootMode, SmsDesktopWorker,
    WorkerStatus, is_europe_pal_rom_name, resolve_desktop_profile_for_media,
};
use commands::CommandId;
use firmware_manager::{
    available_firmware_names, firmware_id_for_name, firmware_name_for_id, firmware_path_for_id,
    format_scan_report, resolve_selected_firmware_boot_mode,
};
use input::{ControllerSnapshot, KeyboardInput, combine_sms_controller_input};
use media::{load_rom, load_rom_with_extension_hint};
use preferences::{
    Preferences, clear_firmware_scan_cache, ensure_default_directories, load_firmware_scan_cache,
    save_firmware_scan_cache,
};
use ra_manager::{RaEvent, RaManager};
use rfd::FileDialog;
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use sun_host_sdl3::{
    DualSenseTriggerMode, GamepadAnalogAxis, GamepadButton, GamepadDeviceInfo, GamepadHotplugEvent,
    Sdl3GamepadHost,
};
use sun_sms_firmware::{SmsFirmwareCatalog, SmsFirmwareScanEntry};
use sun_sms_runtime::{
    ProfileMetric, ProfileSnapshot, SegaScopeEye, SmsControllerInput, SmsLightPhaserInput,
    SmsMachinePerformanceCounters, SmsRuntimeCompletedFrame, SmsRuntimeMedia,
    SmsRuntimePerformanceCounters, SpriteLimitMode,
};
use telemetry::{
    LogManager, LogRetentionLimits, LogSeverity, LogSubsystem, MonitoringLevel,
    ObservabilityConfig, clear_sun_log_files, count_sun_log_files, effective_log_directory,
};
use video_presenter::WgpuFramePresenter;

slint::include_modules!();

thread_local! {
    static FRAME_PRESENT_HOOK: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let observability_config = ObservabilityConfig::from_env();
    ensure_default_directories()?;
    let preferences = Rc::new(RefCell::new(Preferences::load()));
    let initial_log_level =
        MonitoringLevel::from_key(&preferences.borrow().monitoring_level).unwrap_or_default();
    let initial_log_dir = effective_log_directory(&preferences.borrow().logs_directory)?;
    let operational_log = Rc::new(RefCell::new(
        LogManager::start(
            initial_log_dir,
            initial_log_level,
            env!("CARGO_PKG_VERSION"),
            LogRetentionLimits::default(),
        )
        .ok(),
    ));
    if let Some(log) = operational_log.borrow().as_ref() {
        log.install_panic_hook();
    }
    let requested_graphics_mode = preferences.borrow().graphics_mode.clone();
    let graphics_backend = match select_graphics_backend(&requested_graphics_mode) {
        Ok(selection) => selection,
        Err(error) => {
            let message = format!(
                "O SUN V2 não conseguiu inicializar nenhum renderer gráfico (Vulkan, DirectX 12 ou OpenGL legado).\n\nDetalhes: {error}\n\nAtualize o driver da GPU e tente novamente."
            );
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("SUN V2 — Renderer gráfico indisponível")
                .set_description(&message)
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            return Err(error);
        }
    };
    let window = MainWindow::new()?;
    apply_keyboard_mapping(&window, &preferences.borrow());
    let keyboard = Rc::new(RefCell::new(KeyboardInput::default()));
    let controls_state = Rc::new(RefCell::new(ControlsManagerState::init()));
    sync_controls_panel(&window, &preferences.borrow(), &controls_state.borrow());
    let loaded_media = Rc::new(RefCell::new(None::<SmsRuntimeMedia>));
    let initial_firmware_entries =
        load_firmware_scan_cache(&preferences.borrow().firmware_directory);
    let initial_firmware_status = if initial_firmware_entries.is_empty() {
        "Selecione uma pasta e execute o scan explícito de firmware.".to_owned()
    } else {
        format_scan_report(&initial_firmware_entries)
    };
    let firmware_entries = Arc::new(Mutex::new(initial_firmware_entries));
    let firmware_scan_generation = Arc::new(AtomicU64::new(0));
    let video_presenter = Rc::new(RefCell::new(WgpuFramePresenter::default()));
    video_presenter
        .borrow_mut()
        .set_profile_mode(observability_config.mode);
    let session_worker = Rc::new(RefCell::new(None::<SmsDesktopWorker>));
    let gui_telemetry = Rc::new(RefCell::new(GuiTelemetry::default()));
    let ra_state = Rc::new(RefCell::new(RaUiState::new()));
    if preferences.borrow().ra_enabled {
        ra_state.borrow().manager.restore_saved_session();
    }
    let backend = BackendCapabilities::integrated_idle();

    let presenter = Rc::clone(&video_presenter);
    let weak_window = window.as_weak();
    let backend_label_for_notifier = graphics_backend;
    window
        .window()
        .set_rendering_notifier(move |state, graphics_api| match (state, graphics_api) {
            (
                slint::RenderingState::RenderingSetup,
                slint::GraphicsAPI::WGPU30 { device, queue, .. },
            ) => {
                presenter.borrow_mut().initialize(device, queue);
                if let Some(window) = weak_window.upgrade() {
                    window.set_graphics_backend(backend_label_for_notifier.into());
                }
            }
            (slint::RenderingState::RenderingSetup, slint::GraphicsAPI::NativeOpenGL { .. }) => {
                presenter.borrow_mut().initialize_opengl();
                if let Some(window) = weak_window.upgrade() {
                    window.set_graphics_backend("OpenGL (Legado)".into());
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

    window.set_app_version(env!("CARGO_PKG_VERSION").into());
    window.set_aspect_ratio(preferences.borrow().aspect_ratio.clone().into());
    window.set_crop_left_column(preferences.borrow().crop_left_column);
    window.set_sprite_limit_enabled(preferences.borrow().sprite_limit_enabled);
    window.set_integer_scale(preferences.borrow().integer_scale);
    window.set_pixel_filter(preferences.borrow().pixel_filter.clone().into());
    window.set_sync_mode(preferences.borrow().sync_mode.clone().into());
    window.set_show_fps(preferences.borrow().show_fps);
    apply_audio_dsp_to_window(&window, &preferences.borrow());
    apply_enhancements_to_window(&window, &preferences.borrow());
    apply_recent_roms_to_window(&window, &preferences.borrow());
    apply_hotkeys_to_window(&window, &preferences.borrow(), None);
    {
        let mut presenter = video_presenter.borrow_mut();
        presenter.set_crop_left_column(preferences.borrow().crop_left_column);
        apply_shader_to_window_and_presenter(&window, &preferences.borrow(), &mut presenter);
    }
    let (vulkan_available, dx12_available) = detect_supported_gpu_apis();
    window.set_graphics_backend(graphics_backend.into());
    window.set_graphics_mode(preferences.borrow().graphics_mode.clone().into());
    window.set_vulkan_available(vulkan_available);
    window.set_dx12_available(dx12_available);
    window.set_firmware_directory(preferences.borrow().firmware_directory.clone().into());
    window.set_roms_directory(preferences.borrow().roms_directory.clone().into());
    window.set_sg1000_roms_directory(preferences.borrow().sg1000_roms_directory.clone().into());
    window.set_gg_roms_directory(preferences.borrow().gg_roms_directory.clone().into());
    window.set_gg_region(preferences.borrow().gg_region.clone().into());
    window.set_gg_bios_enabled(preferences.borrow().gg_bios_enabled);
    window.set_gg_bios_path(preferences.borrow().gg_bios_path.clone().into());
    window.set_is_sg1000(false);
    window.set_is_game_gear(false);
    window.set_save_state_directory(preferences.borrow().save_state_directory.clone().into());
    window.set_sram_directory(preferences.borrow().sram_directory.clone().into());
    window.set_controls_directory(preferences.borrow().controls_directory.clone().into());
    window.set_shaders_directory(preferences.borrow().shaders_directory.clone().into());
    {
        let mut prefs = preferences.borrow_mut();
        if prefs.firmware_console == "samsung" && prefs.firmware_region != "korea" {
            prefs.firmware_region = "korea".to_owned();
        }
    }
    window.set_firmware_region(firmware_region_label(&preferences.borrow().firmware_region).into());
    window.set_firmware_console(
        firmware_console_label(&preferences.borrow().firmware_console).into(),
    );
    window.set_firmware_boot_mode(preferences.borrow().firmware_boot_mode.clone().into());
    window.set_firmware_status(initial_firmware_status.into());
    refresh_firmware_options(&window, &firmware_entries, &preferences.borrow());
    window.set_can_start(can_start_from_state(
        &window,
        &preferences.borrow(),
        &firmware_entries,
    ));
    let log_path = operational_log
        .borrow()
        .as_ref()
        .map(|log| log.directory().display().to_string())
        .unwrap_or_else(|| "indisponível".to_owned());
    window.set_backend_status(format!("{} · logs: {}", backend.status(), log_path).into());
    if let Some(log) = operational_log.borrow().as_ref() {
        log.record(
            LogSeverity::Info,
            LogSubsystem::Video,
            "HOST",
            None,
            None,
            "RENDERER_INIT",
            format!("Renderer gráfico inicializado: {graphics_backend}"),
            format!("requested={requested_graphics_mode}"),
        );
        sync_diagnostics_log_ui(&window, log);
    }
    window.set_session_ready(backend.sms_session);
    window.set_status_text(
        "Interface pronta. Selecione uma ROM SMS; a sessão só será marcada como pronta após a confirmação do worker."
            .into(),
    );
    window.set_input_status(keyboard.borrow().status_line().into());
    window.set_telemetry_text("CHRONOS, frame e áudio aguardando sessão executável".into());
    window.set_audio_status("PSG/WASAPI aguardando sessão".into());

    let weak_window = window.as_weak();
    let command_preferences = Rc::clone(&preferences);
    let command_media = Rc::clone(&loaded_media);
    let command_presenter = Rc::clone(&video_presenter);
    let command_worker = Rc::clone(&session_worker);
    let command_keyboard = Rc::clone(&keyboard);
    let command_controls = Rc::clone(&controls_state);
    let command_ra = Rc::clone(&ra_state);
    let command_firmware_entries = Arc::clone(&firmware_entries);
    let command_firmware_generation = Arc::clone(&firmware_scan_generation);
    let command_log = Rc::clone(&operational_log);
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
                let is_sg1000 = window.get_is_sg1000();
                let is_game_gear = window.get_is_game_gear();
                let dialog = FileDialog::new()
                    .set_title(if is_game_gear {
                        "Selecionar imagem de cartucho Game Gear"
                    } else if is_sg1000 {
                        "Selecionar imagem de cartucho SG-1000"
                    } else {
                        "Selecionar imagem de cartucho SMS"
                    })
                    .add_filter(
                        "ROMs Sega (SMS / GG / SG-1000 / ZIP)",
                        &["sms", "gg", "sg", "sc", "bin", "zip"],
                    );
                let initial_dir = {
                    let prefs = command_preferences.borrow();
                    if is_game_gear && !prefs.gg_roms_directory.trim().is_empty() {
                        prefs.gg_roms_directory.clone()
                    } else if is_sg1000 && !prefs.sg1000_roms_directory.trim().is_empty() {
                        prefs.sg1000_roms_directory.clone()
                    } else {
                        prefs.roms_directory.clone()
                    }
                };
                let dialog = if initial_dir.trim().is_empty() {
                    dialog
                } else {
                    dialog.set_directory(&initial_dir)
                };
                if let Some(path) = dialog.pick_file()
                {
                    let stopping_worker = command_worker.borrow().as_ref().is_some_and(|worker| {
                        worker.stop();
                        true
                    });
                    window.set_session_ready(false);
                    select_media(&window, &command_media, &path);
                    if command_media.borrow().is_some() {
                        let path_str = path.to_string_lossy().into_owned();
                        command_preferences.borrow_mut().push_recent_rom(&path_str);
                        let _ = command_preferences.borrow().save();
                        apply_recent_roms_to_window(&window, &command_preferences.borrow());
                    }
                    if stopping_worker {
                        window.set_can_start(false);
                    }
                }
            }
            CommandId::OpenRecent(path) => {
                let stopping_worker = command_worker.borrow().as_ref().is_some_and(|worker| {
                    worker.stop();
                    true
                });
                window.set_session_ready(false);
                select_media(&window, &command_media, Path::new(&path));
                if command_media.borrow().is_some() {
                    command_preferences.borrow_mut().push_recent_rom(&path);
                    let _ = command_preferences.borrow().save();
                    apply_recent_roms_to_window(&window, &command_preferences.borrow());
                }
                if stopping_worker {
                    window.set_can_start(false);
                }
            }
            CommandId::ClearMedia => {
                let stopping = command_worker.borrow().as_ref().is_some_and(|worker| {
                    worker.stop();
                    true
                });
                window.set_session_ready(false);
                command_media.borrow_mut().take();
                window.set_rom_path("".into());
                window.set_rom_uses_light_phaser(false);
                window.set_has_media(false);
                window.set_can_start(
                    !stopping
                        && can_start_from_state(
                            &window,
                            &command_preferences.borrow(),
                            &command_firmware_entries,
                        ),
                );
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
                    clear_firmware_scan_cache();
                    set_firmware_option_model(&window, Vec::new(), None);
                    let directory = path.to_string_lossy().into_owned();
                    command_preferences.borrow_mut().firmware_directory = directory.clone();
                    window.set_firmware_directory(directory.into());
                    window.set_can_start(can_start_from_state(
                        &window,
                        &command_preferences.borrow(),
                        &command_firmware_entries,
                    ));
                    if let Err(error) = command_preferences.borrow().save() {
                        window.set_status_text(format!("Diretório selecionado, mas não foi possível salvar a preferência: {error}").into());
                    } else {
                        window.set_firmware_status("Diretório salvo. Execute o scan para identificar os arquivos.".into());
                        window.set_status_text("Diretório de firmware atualizado; nenhuma BIOS foi carregada na máquina.".into());
                    }
                }
            }
            CommandId::ChooseDirectory(key) => {
                let title = match key.as_str() {
                    "roms" => "Selecionar diretório de ROMs (Master System)",
                    "sg1000_roms" => "Selecionar diretório de ROMs (SG-1000)",
                    "gg_roms" => "Selecionar diretório de ROMs (Game Gear)",
                    "save_states" => "Selecionar diretório de Save States",
                    "sram" => "Selecionar diretório de saves SRAM",
                    "controls" => "Selecionar diretório de mapeamento de controles",
                    "shaders" => "Selecionar diretório de shaders",
                    _ => return,
                };
                if let Some(path) = FileDialog::new().set_title(title).pick_folder() {
                    let directory = path.to_string_lossy().into_owned();
                    if command_preferences.borrow_mut().set_directory(&key, directory.clone()) {
                        match key.as_str() {
                            "roms" => window.set_roms_directory(directory.into()),
                            "sg1000_roms" => window.set_sg1000_roms_directory(directory.into()),
                            "gg_roms" => window.set_gg_roms_directory(directory.into()),
                            "save_states" => window.set_save_state_directory(directory.into()),
                            "sram" => window.set_sram_directory(directory.into()),
                            "controls" => window.set_controls_directory(directory.into()),
                            "shaders" => window.set_shaders_directory(directory.into()),
                            _ => {}
                        }
                        if let Err(error) = command_preferences.borrow().save() {
                            window.set_status_text(format!("Diretório selecionado, mas não foi possível salvar: {error}").into());
                        } else {
                            window.set_status_text(format!("Diretório de {title} atualizado e salvo.").into());
                        }
                    }
                }
            }
            CommandId::ResetDirectory(key) => {
                if command_preferences.borrow_mut().set_directory(&key, String::new()) {
                    match key.as_str() {
                        "roms" => window.set_roms_directory("".into()),
                        "sg1000_roms" => window.set_sg1000_roms_directory("".into()),
                        "gg_roms" => window.set_gg_roms_directory("".into()),
                        "bios" => {
                            command_firmware_generation.fetch_add(1, Ordering::Relaxed);
                            if let Ok(mut entries) = command_firmware_entries.lock() { entries.clear(); }
                            clear_firmware_scan_cache();
                            set_firmware_option_model(&window, Vec::new(), None);
                            window.set_firmware_directory("".into());
                            window.set_firmware_status("Diretório de firmware não configurado.".into());
                            window.set_can_start(can_start_from_state(&window, &command_preferences.borrow(), &command_firmware_entries));
                        }
                        "save_states" => window.set_save_state_directory("".into()),
                        "sram" => window.set_sram_directory("".into()),
                        "controls" => window.set_controls_directory("".into()),
                        "shaders" => window.set_shaders_directory("".into()),
                        _ => {}
                    }
                    if let Err(error) = command_preferences.borrow().save() {
                        window.set_status_text(format!("Não foi possível restaurar o diretório padrão: {error}").into());
                    } else {
                        window.set_status_text(format!("Diretório {key} restaurado ao padrão do sistema.").into());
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
                    let scanned_directory = directory.clone();
                    let path = PathBuf::from(directory);
                    if let Ok(mut entries) = command_firmware_entries.lock() { entries.clear(); }
                    set_firmware_option_model(&window, Vec::new(), None);
                    let generation = command_firmware_generation.fetch_add(1, Ordering::Relaxed) + 1;
                    let generation_source = Arc::clone(&command_firmware_generation);
                    let weak_window = window.as_weak();
                    let shared_entries = Arc::clone(&command_firmware_entries);
                    let selected_selections = command_preferences.borrow().firmware_selections.clone();
                    let boot_mode_snapshot = command_preferences.borrow().firmware_boot_mode.clone();
                    std::thread::spawn(move || {
                        let catalog = SmsFirmwareCatalog::sms_default();
                        let scan_result = catalog.scan_directory(&path);
                        if generation_source.load(Ordering::Relaxed) != generation { return; }
                        match scan_result {
                            Ok(entries) => {
                                let save_warning = save_firmware_scan_cache(&scanned_directory, &entries).err();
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
                                    let selected_entry = selected_selections
                                        .get(&format!("{console}_{region}"))
                                        .map(|selection| {
                                            selection
                                                .split_once('|')
                                                .unwrap_or((selection.as_str(), ""))
                                        });
                                    let selected = selected_entry
                                        .and_then(|(id, _)| firmware_name_for_id(id));
                                    let bios_ready = boot_mode_snapshot == "selected_firmware"
                                        && selected_entry.is_some_and(|(id, sel_path)| {
                                            resolve_selected_firmware_boot_mode(id, sel_path, &entries).is_ok()
                                        });
                                    window.set_firmware_status(report.into());
                                    set_firmware_option_model(&window, options, selected);
                                    window.set_can_start(!window.get_rom_path().is_empty() || bios_ready);
                                    if let Some(error) = save_warning {
                                        window.set_status_text(format!("Scan concluído, mas não foi possível salvar o cache: {error}").into());
                                    } else {
                                        window.set_status_text("Scan concluído e salvo. Você pode iniciar com ROM ou direto pela BIOS selecionada.".into());
                                    }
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
                let effective_region = if command_preferences.borrow().firmware_console == "samsung" {
                    "korea".to_owned()
                } else {
                    region
                };
                command_preferences.borrow_mut().firmware_region = effective_region.clone();
                window.set_firmware_region(firmware_region_label(&effective_region).into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Região não salva: {error}").into());
                }
                refresh_firmware_options(&window, &command_firmware_entries, &command_preferences.borrow());
                if command_worker.borrow().is_none() {
                    window.set_can_start(can_start_from_state(
                        &window,
                        &command_preferences.borrow(),
                        &command_firmware_entries,
                    ));
                }
            }
            CommandId::SetFirmwareConsole(console) => {
                command_preferences.borrow_mut().firmware_console = console.clone();
                window.set_firmware_console(firmware_console_label(&console).into());
                if console == "samsung" {
                    command_preferences.borrow_mut().firmware_region = "korea".to_owned();
                    window.set_firmware_region("Coreia".into());
                }
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Modelo não salvo: {error}").into());
                }
                refresh_firmware_options(&window, &command_firmware_entries, &command_preferences.borrow());
                if command_worker.borrow().is_none() {
                    window.set_can_start(can_start_from_state(
                        &window,
                        &command_preferences.borrow(),
                        &command_firmware_entries,
                    ));
                }
            }
            CommandId::SetFirmwareBootMode(mode) => {
                command_preferences.borrow_mut().firmware_boot_mode = mode.clone();
                window.set_firmware_boot_mode(mode.clone().into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Modo de boot não salvo: {error}").into());
                }
                if command_worker.borrow().is_none() {
                    window.set_can_start(can_start_from_state(
                        &window,
                        &command_preferences.borrow(),
                        &command_firmware_entries,
                    ));
                }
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
                                if command_worker.borrow().is_none() {
                                    window.set_can_start(can_start_from_state(
                                        &window,
                                        &command_preferences.borrow(),
                                        &command_firmware_entries,
                                    ));
                                }
                                window.set_status_text("Firmware e arquivo selecionados. Você pode iniciar com ROM ou direto pela BIOS.".into());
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
                window.set_selected_system("Master System · SMS1".into());
                window.set_is_sg1000(false);
                window.set_is_game_gear(false);
                apply_keyboard_mapping(&window, &command_preferences.borrow());
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_status_text("Master System selecionado.".into());
            }
            CommandId::SelectSg1000 => {
                window.set_selected_system("SG-1000".into());
                window.set_is_sg1000(true);
                window.set_is_game_gear(false);
                window.set_rom_uses_light_phaser(false);
                if window.get_active_config_section() == "firmware" {
                    window.set_active_config_section("system".into());
                }
                apply_keyboard_mapping(&window, &command_preferences.borrow());
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_can_start(!window.get_rom_path().is_empty());
                window.set_status_text(
                    "SG-1000 selecionado (Z80 + TMS9918A + SN76489AN · CHRONOS · sem BIOS).".into(),
                );
            }
            CommandId::SelectGameGear => {
                window.set_selected_system("Game Gear".into());
                window.set_is_sg1000(false);
                window.set_is_game_gear(true);
                window.set_rom_uses_light_phaser(false);
                command_controls.borrow_mut().active_player = 1;
                apply_keyboard_mapping(&window, &command_preferences.borrow());
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_can_start(!window.get_rom_path().is_empty());
                window.set_status_text(
                    "Game Gear selecionado (Z80 + VDP 315-5377 160×144 4.096 cores + PSG Estéreo · CHRONOS)."
                        .into(),
                );
            }
            CommandId::SetGgRegion(region) => {
                command_preferences.borrow_mut().gg_region = region.clone();
                window.set_gg_region(region.clone().into());
                let _ = command_preferences.borrow().save();
                let label = if region == "japan" {
                    "Japão"
                } else {
                    "Export / Internacional"
                };
                window.set_status_text(
                    format!("Região do Game Gear alterada para {label} (aplicada no próximo início/reset).").into(),
                );
            }
            CommandId::SetGgBiosEnabled(enabled) => {
                command_preferences.borrow_mut().gg_bios_enabled = enabled;
                window.set_gg_bios_enabled(enabled);
                let _ = command_preferences.borrow().save();
                window.set_status_text(if enabled {
                    "BIOS opcional do Game Gear ativada (será usada no próximo boot se selecionada).".into()
                } else {
                    "BIOS opcional do Game Gear desativada (boot direto do cartucho).".into()
                });
            }
            CommandId::ChooseGgBiosFile => {
                let dialog = FileDialog::new()
                    .set_title("Selecionar BIOS do Game Gear (1 KiB)")
                    .add_filter("BIOS Game Gear", &["gg", "sms", "bin", "rom", "zip"]);
                if let Some(path) = dialog.pick_file() {
                    let path_str = path.to_string_lossy().into_owned();
                    {
                        let mut prefs = command_preferences.borrow_mut();
                        prefs.gg_bios_path = path_str.clone();
                        prefs.gg_bios_enabled = true;
                    }
                    window.set_gg_bios_path(path_str.into());
                    window.set_gg_bios_enabled(true);
                    let _ = command_preferences.borrow().save();
                    window.set_status_text("BIOS opcional do Game Gear selecionada e ativada.".into());
                }
            }
            CommandId::ClearGgBiosFile => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.gg_bios_path.clear();
                    prefs.gg_bios_enabled = false;
                }
                window.set_gg_bios_path("".into());
                window.set_gg_bios_enabled(false);
                let _ = command_preferences.borrow().save();
                window.set_status_text("BIOS opcional do Game Gear removida.".into());
            }
            CommandId::SelectRendererVulkan => {
                command_preferences.borrow_mut().graphics_mode = "vulkan".to_owned();
                window.set_graphics_mode("vulkan".into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        "Vulkan (WGPU 30) selecionado. A alteração do renderer será aplicada ao reiniciar o SUN.".into(),
                    );
                }
            }
            CommandId::SelectRendererDx12 => {
                command_preferences.borrow_mut().graphics_mode = "dx12".to_owned();
                window.set_graphics_mode("dx12".into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        "DirectX 12 (WGPU 30) selecionado. A alteração do renderer será aplicada ao reiniciar o SUN.".into(),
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
                        "OpenGL (Legado) selecionado para GPUs antigas. A alteração será aplicada ao reiniciar o SUN.".into(),
                    );
                }
            }
            CommandId::Aspect4x3 => update_aspect(&window, &command_preferences, "4:3"),
            CommandId::AspectNative => update_aspect(&window, &command_preferences, "native"),
            CommandId::AspectReal => update_aspect(&window, &command_preferences, "real"),
            CommandId::Aspect1x1 => update_aspect(&window, &command_preferences, "1:1"),
            CommandId::Aspect16x9 => update_aspect(&window, &command_preferences, "16:9"),
            CommandId::SetIntegerScale(enabled) => {
                command_preferences.borrow_mut().integer_scale = enabled;
                window.set_integer_scale(enabled);
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(if enabled {
                        "Escala inteira ativada (múltiplos exatos da resolução SMS).".into()
                    } else {
                        "Escala inteira desativada (ajuste proporcional livre).".into()
                    });
                }
            }
            CommandId::SetPixelFilter(filter) => {
                command_preferences.borrow_mut().pixel_filter = filter.clone();
                window.set_pixel_filter(filter.clone().into());
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(if filter == "linear" {
                        "Filtro de imagem ajustado para suavizado (Linear).".into()
                    } else {
                        "Filtro de imagem ajustado para pixelado (Nearest).".into()
                    });
                }
            }
            CommandId::SetShowFps(enabled) => {
                command_preferences.borrow_mut().show_fps = enabled;
                window.set_show_fps(enabled);
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                }
            }
            CommandId::SetShaderPreset(preset) => {
                command_preferences.borrow_mut().shader_preset = preset.clone();
                apply_shader_to_window_and_presenter(
                    &window,
                    &command_preferences.borrow(),
                    &mut command_presenter.borrow_mut(),
                );
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(format!("Shader GPU aplicado ao vivo: {preset}.").into());
                }
            }
            CommandId::SetShaderNtscFilter(enabled) => {
                command_preferences.borrow_mut().shader_ntsc_filter = enabled;
                apply_shader_to_window_and_presenter(
                    &window,
                    &command_preferences.borrow(),
                    &mut command_presenter.borrow_mut(),
                );
                let _ = command_preferences.borrow().save();
                window.set_status_text(if enabled {
                    "Filtro NTSC Composite (YIQ) ativado ao vivo.".into()
                } else {
                    "Filtro NTSC Composite (YIQ) desativado.".into()
                });
            }
            CommandId::SetShaderCurvature(enabled) => {
                command_preferences.borrow_mut().shader_curvature = enabled;
                apply_shader_to_window_and_presenter(
                    &window,
                    &command_preferences.borrow(),
                    &mut command_presenter.borrow_mut(),
                );
                let _ = command_preferences.borrow().save();
            }
            CommandId::SetSyncMode(mode) => {
                command_preferences.borrow_mut().sync_mode = mode.clone();
                window.set_sync_mode(mode.clone().into());
                let _ = command_preferences.borrow().save();
                window.set_status_text(match mode.as_str() {
                    "vrr" => "Modo VRR / G-Sync / FreeSync ativo: entrega imediata sincronizada ao clock do console (59,92 Hz / 49,70 Hz).".into(),
                    "vsync" => "VSync do monitor selecionado.".into(),
                    _ => "Sincronização ajustada para Automático (pacing SUN).".into(),
                });
            }
            CommandId::SetShaderIntensity(val) => {
                command_preferences.borrow_mut().shader_intensity = val;
                apply_shader_to_window_and_presenter(
                    &window,
                    &command_preferences.borrow(),
                    &mut command_presenter.borrow_mut(),
                );
                let _ = command_preferences.borrow().save();
            }
            CommandId::SetShaderHdrBoost(enabled) => {
                command_preferences.borrow_mut().shader_hdr_boost = enabled;
                apply_shader_to_window_and_presenter(
                    &window,
                    &command_preferences.borrow(),
                    &mut command_presenter.borrow_mut(),
                );
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(if enabled {
                        "Compensação de brilho HDR (CRT) ativada ao vivo.".into()
                    } else {
                        "Compensação de brilho HDR (CRT) desativada.".into()
                    });
                }
            }
            CommandId::SetShaderHdrGain(val) => {
                command_preferences.borrow_mut().shader_hdr_gain = val;
                apply_shader_to_window_and_presenter(
                    &window,
                    &command_preferences.borrow(),
                    &mut command_presenter.borrow_mut(),
                );
                let _ = command_preferences.borrow().save();
            }
            CommandId::SetHotkeyKey { action, key } => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    match action.as_str() {
                        "save_state" => prefs.hotkey_save_state = key.clone(),
                        "load_state" => prefs.hotkey_load_state = key.clone(),
                        "fast_forward" => prefs.fast_forward_key = key.clone(),
                        "rewind" => prefs.rewind_key = key.clone(),
                        "pause" => prefs.hotkey_pause = key.clone(),
                        "reset" => prefs.hotkey_reset = key.clone(),
                        "fullscreen" => prefs.hotkey_fullscreen = key.clone(),
                        _ => {}
                    }
                    let _ = prefs.save();
                }
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                apply_hotkeys_to_window(
                    &window,
                    &command_preferences.borrow(),
                    command_controls.borrow().hotkey_capture.as_deref(),
                );
                window.set_status_text(format!("Atalho '{action}' alterado para '{key}'.").into());
            }
            CommandId::SetHotkeyModifier { action, modifier } => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    match action.as_str() {
                        "save_state" => prefs.hotkey_mod_save_state = modifier.clone(),
                        "load_state" => prefs.hotkey_mod_load_state = modifier.clone(),
                        "fast_forward" => prefs.hotkey_mod_fast_forward = modifier.clone(),
                        "rewind" => prefs.hotkey_mod_rewind = modifier.clone(),
                        "pause" => prefs.hotkey_mod_pause = modifier.clone(),
                        "reset" => prefs.hotkey_mod_reset = modifier.clone(),
                        "fullscreen" => prefs.hotkey_mod_fullscreen = modifier.clone(),
                        _ => {}
                    }
                    let _ = prefs.save();
                }
                apply_hotkeys_to_window(
                    &window,
                    &command_preferences.borrow(),
                    command_controls.borrow().hotkey_capture.as_deref(),
                );
                window.set_status_text(
                    format!("Modificador de '{action}' alterado para '{modifier}'.").into(),
                );
            }
            CommandId::BeginHotkeyGamepadCapture(action) => {
                {
                    let mut controls = command_controls.borrow_mut();
                    controls.capture = None;
                    controls.hotkey_capture = Some(action.clone());
                }
                apply_hotkeys_to_window(
                    &window,
                    &command_preferences.borrow(),
                    Some(action.as_str()),
                );
                window.set_status_text(
                    "Pressione qualquer botão no controle para atribuir o atalho…".into(),
                );
            }
            CommandId::ClearHotkeyGamepad(action) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    set_gamepad_hotkey(&mut prefs, &action, None);
                    let _ = prefs.save();
                }
                apply_hotkeys_to_window(
                    &window,
                    &command_preferences.borrow(),
                    command_controls.borrow().hotkey_capture.as_deref(),
                );
                window.set_status_text(format!("Botão de controle removido de '{action}'.").into());
            }
            CommandId::CancelHotkeyGamepadCapture => {
                command_controls.borrow_mut().hotkey_capture = None;
                apply_hotkeys_to_window(&window, &command_preferences.borrow(), None);
            }
            CommandId::ResetHotkeys => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.reset_hotkeys_to_defaults();
                    let _ = prefs.save();
                }
                command_controls.borrow_mut().hotkey_capture = None;
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                apply_hotkeys_to_window(&window, &command_preferences.borrow(), None);
                window.set_status_text("Atalhos restaurados para o padrão.".into());
            }
            CommandId::ResetSectionDefaults(section) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.reset_section_to_defaults(&section);
                    let _ = prefs.save();
                }
                let prefs = command_preferences.borrow();
                match section.as_str() {
                    "video" => {
                        window.set_aspect_ratio(prefs.aspect_ratio.clone().into());
                        window.set_graphics_mode(prefs.graphics_mode.clone().into());
                        window.set_crop_left_column(prefs.crop_left_column);
                        window.set_sprite_limit_enabled(prefs.sprite_limit_enabled);
                        window.set_integer_scale(prefs.integer_scale);
                        window.set_pixel_filter(prefs.pixel_filter.clone().into());
                        window.set_sync_mode(prefs.sync_mode.clone().into());
                        window.set_show_fps(prefs.show_fps);
                        let mut presenter = command_presenter.borrow_mut();
                        presenter.set_crop_left_column(prefs.crop_left_column);
                        apply_shader_to_window_and_presenter(&window, &prefs, &mut presenter);
                    }
                    "audio" => {
                        apply_audio_dsp_to_window(&window, &prefs);
                        if let Some(worker) = command_worker.borrow().as_ref() {
                            worker.set_audio_dsp(prefs.audio_dsp_settings());
                        }
                    }
                    "controls" => {
                        window.set_input_key_up(prefs.keyboard_up.clone().into());
                        window.set_input_key_down(prefs.keyboard_down.clone().into());
                        window.set_input_key_left(prefs.keyboard_left.clone().into());
                        window.set_input_key_right(prefs.keyboard_right.clone().into());
                        window.set_input_key_button_1(prefs.keyboard_button_1.clone().into());
                        window.set_input_key_button_2(prefs.keyboard_button_2.clone().into());
                        window.set_input_key_pause(prefs.keyboard_pause.clone().into());
                        sync_controls_panel(&window, &prefs, &command_controls.borrow());
                    }
                    "firmware" => {
                        window.set_firmware_region(
                            firmware_region_label(&prefs.firmware_region).into(),
                        );
                        window.set_firmware_console(
                            firmware_console_label(&prefs.firmware_console).into(),
                        );
                        window.set_firmware_boot_mode(prefs.firmware_boot_mode.clone().into());
                        refresh_firmware_options(&window, &command_firmware_entries, &prefs);
                        window.set_can_start(can_start_from_state(
                            &window,
                            &prefs,
                            &command_firmware_entries,
                        ));
                    }
                    "directories" => {
                        window.set_firmware_directory(prefs.firmware_directory.clone().into());
                        window.set_roms_directory(prefs.roms_directory.clone().into());
                        window.set_sg1000_roms_directory(prefs.sg1000_roms_directory.clone().into());
                        window.set_gg_roms_directory(prefs.gg_roms_directory.clone().into());
                        window.set_save_state_directory(prefs.save_state_directory.clone().into());
                        window.set_sram_directory(prefs.sram_directory.clone().into());
                        window.set_controls_directory(prefs.controls_directory.clone().into());
                        window.set_shaders_directory(prefs.shaders_directory.clone().into());
                    }
                    "enhancements" => {
                        apply_enhancements_to_window(&window, &prefs);
                        if let Some(worker) = command_worker.borrow().as_ref() {
                            worker.set_enhancements(enhancements_from_preferences(&prefs));
                        }
                    }
                    "hotkeys" => {
                        command_controls.borrow_mut().hotkey_capture = None;
                        apply_enhancements_to_window(&window, &prefs);
                        apply_hotkeys_to_window(&window, &prefs, None);
                    }
                    "retroachievements" => {
                        apply_enhancements_to_window(&window, &prefs);
                        if let Some(worker) = command_worker.borrow().as_ref() {
                            worker.set_enhancements(enhancements_from_preferences(&prefs));
                        }
                    }
                    _ => {}
                }
                window.set_status_text(
                    format!("Configurações da guia '{section}' restauradas para o padrão.").into(),
                );
            }
            CommandId::OpenGithubUrl => {
                open_external_url("https://github.com/leonardo201800478/SUN");
            }
            CommandId::OpenLicenseUrl => {
                open_external_url("https://github.com/leonardo201800478/SUN/blob/main/LICENSE");
            }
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
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_sprite_limit_mode(if enabled {
                        SpriteLimitMode::HardwareLimit
                    } else {
                        SpriteLimitMode::UnlockedCompatibility
                    });
                }
                if let Err(error) = command_preferences.borrow().save() {
                    window.set_status_text(format!("Preferência não salva: {error}").into());
                } else {
                    window.set_status_text(
                        if enabled {
                            "Limite de 8 sprites por linha salvo; na sessão ativa será aplicado após Reset.".into()
                        } else {
                            "Composição sem limite de 8 sprites salva para o próximo Reset (compatibilidade). A observação de overflow por scanline permanece.".into()
                        },
                    );
                }
            }
            CommandId::ToggleFullscreen => {
                let fullscreen = !window.window().is_fullscreen();
                window.window().set_fullscreen(fullscreen);
                window.set_fullscreen(fullscreen);
            }
            CommandId::Start => {
                if !command_presenter.borrow().is_initialized() {
                    window.set_status_text(
                        "Início aguardando: o presenter WGPU 30/Vulkan ainda não recebeu o dispositivo gráfico do Slint.".into(),
                    );
                    return;
                }
                let finished = command_worker
                    .borrow()
                    .as_ref()
                    .is_some_and(SmsDesktopWorker::is_finished);
                if finished {
                    let worker = command_worker.borrow_mut().take();
                    if let Some(mut worker) = worker
                        && let Err(error) = worker.join()
                    {
                        window.set_status_text(
                            format!("Worker SMS terminou com falha: {error}").into(),
                        );
                    }
                    window.set_session_ready(false);
                }
                if let Some(worker) = command_worker.borrow().as_ref() {
                    if worker.is_stopping() {
                        window.set_status_text(
                            "Parada em andamento; aguarde o encerramento do worker antes de iniciar outra sessão.".into(),
                        );
                    } else if worker.is_finished() {
                        window.set_status_text(
                            "Worker SMS já terminou; aguarde a liberação da sessão no próximo ciclo da interface.".into(),
                        );
                    } else {
                        worker.resume();
                        window.set_status_text("Retomada solicitada; CHRONOS continua da posição preservada.".into());
                    }
                } else {
                    let media = match command_media.borrow_mut().take() {
                        Some(media) => Some(media),
                        None => {
                            let path = window.get_rom_path();
                            if path.is_empty() {
                                None
                            } else {
                                match load_rom(Path::new(path.as_str())) {
                                    Ok(media) => Some(media),
                                    Err(error) => {
                                        window.set_status_text(format!("Não foi possível recarregar a ROM: {error}").into());
                                        return;
                                    }
                                }
                            }
                        }
                    };
                    let sprite_mode = if command_preferences.borrow().sprite_limit_enabled {
                        SpriteLimitMode::HardwareLimit
                    } else {
                        SpriteLimitMode::UnlockedCompatibility
                    };
                    let initial_controller_input =
                        command_keyboard.borrow().snapshot().into();
                    let is_sg1000 = window.get_selected_system().as_str() == "SG-1000";
                    let is_game_gear = window.get_selected_system().as_str() == "Game Gear";
                    if is_game_gear {
                        let Some(gg_media) = media else {
                            window.set_status_text(
                                "Selecione uma ROM Game Gear (.gg / .zip) antes de iniciar.".into(),
                            );
                            return;
                        };
                        let gg_region = if command_preferences.borrow().gg_region == "japan" {
                            sun_gg_machine::GgRegion::Japan
                        } else {
                            sun_gg_machine::GgRegion::Export
                        };
                        let audio_policy = if command_preferences.borrow().audio_enabled {
                            sun_audio_policy::AudioProcessingMode::Enabled
                        } else {
                            sun_audio_policy::AudioProcessingMode::Disabled
                        };
                        let gg_ra_rom_bytes = gg_media.rom_bytes().to_vec();
                        let sram_dir = sram_store::effective_directory(
                            &command_preferences.borrow().sram_directory,
                        );
                        let gg_bios_bytes: Option<Vec<u8>> = {
                            let prefs = command_preferences.borrow();
                            if prefs.gg_bios_enabled && !prefs.gg_bios_path.trim().is_empty() {
                                let bios_path = Path::new(prefs.gg_bios_path.trim());
                                load_rom_with_extension_hint(bios_path)
                                    .map(|(m, _)| m.rom_bytes().to_vec())
                                    .or_else(|_| std::fs::read(bios_path))
                                    .ok()
                            } else {
                                None
                            }
                        };
                        match SmsDesktopWorker::spawn_game_gear(
                            gg_media,
                            gg_bios_bytes,
                            gg_region,
                            sprite_mode,
                            initial_controller_input,
                            sram_dir,
                            audio_policy,
                            command_preferences.borrow().audio_dsp_settings(),
                        ) {
                            Ok(worker) => {
                                worker.set_enhancements(enhancements_from_preferences(
                                    &command_preferences.borrow(),
                                ));
                                let wakeup_pending = Arc::new(AtomicBool::new(false));
                                let wakeup_flag = Arc::clone(&wakeup_pending);
                                worker.set_frame_wakeup(Arc::new(move || {
                                    if !wakeup_flag.swap(true, Ordering::AcqRel) {
                                        let clear_flag = Arc::clone(&wakeup_flag);
                                        let _ = slint::invoke_from_event_loop(move || {
                                            clear_flag.store(false, Ordering::Release);
                                            FRAME_PRESENT_HOOK.with(|hook| {
                                                if let Some(cb) = hook.borrow().as_ref() {
                                                    cb();
                                                }
                                            });
                                        });
                                    }
                                }));
                                *command_worker.borrow_mut() = Some(worker);
                                window.set_is_pal_region(false);
                                window.set_frame_source_height(144);
                                if command_preferences.borrow().ra_enabled
                                    && command_ra.borrow().logged_in
                                {
                                    let rom_path_str = window.get_rom_path();
                                    if !rom_path_str.is_empty() {
                                        command_ra.borrow().manager.identify_rom(
                                            PathBuf::from(rom_path_str.as_str()),
                                            gg_ra_rom_bytes,
                                            command_preferences.borrow().ra_hardcore,
                                        );
                                    }
                                }
                                window.set_session_ready(false);
                                window.set_can_start(false);
                                window.set_audio_status(if audio_policy.is_enabled() {
                                    "PSG/WASAPI inicializando (Game Gear)".into()
                                } else {
                                    "Áudio desativado (ADR-0014)".into()
                                });
                                window.set_status_text(
                                    format!("Iniciando Game Gear ({})…", gg_region.label()).into(),
                                );
                            }
                            Err(error) => {
                                window.set_status_text(
                                    format!("Falha ao iniciar Game Gear: {error}").into(),
                                );
                            }
                        }
                        return;
                    }
                    if is_sg1000 {
                        let Some(sg_media) = media else {
                            window.set_status_text(
                                "Selecione uma ROM SG-1000 (.sg / .sc / .bin) antes de iniciar.".into(),
                            );
                            return;
                        };
                        let sg_file_name = sg_media
                            .source()
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("");
                        let sg_standard = if command_preferences.borrow().firmware_region == "europe"
                            || is_europe_pal_rom_name(sg_file_name)
                        {
                            sun_sg1000_machine::Sg1000VideoStandard::Pal50
                        } else {
                            sun_sg1000_machine::Sg1000VideoStandard::Ntsc60
                        };
                        let audio_policy = if command_preferences.borrow().audio_enabled {
                            sun_audio_policy::AudioProcessingMode::Enabled
                        } else {
                            sun_audio_policy::AudioProcessingMode::Disabled
                        };
                        let sg_ra_rom_bytes = sg_media.rom_bytes().to_vec();
                        match SmsDesktopWorker::spawn_sg1000(
                            sg_media,
                            sg_standard,
                            sprite_mode,
                            initial_controller_input,
                            audio_policy,
                            command_preferences.borrow().audio_dsp_settings(),
                        ) {
                            Ok(worker) => {
                                worker.set_enhancements(enhancements_from_preferences(
                                    &command_preferences.borrow(),
                                ));
                                let wakeup_pending = Arc::new(AtomicBool::new(false));
                                let wakeup_flag = Arc::clone(&wakeup_pending);
                                worker.set_frame_wakeup(Arc::new(move || {
                                    if !wakeup_flag.swap(true, Ordering::AcqRel) {
                                        let clear_flag = Arc::clone(&wakeup_flag);
                                        let _ = slint::invoke_from_event_loop(move || {
                                            clear_flag.store(false, Ordering::Release);
                                            FRAME_PRESENT_HOOK.with(|hook| {
                                                if let Some(cb) = hook.borrow().as_ref() {
                                                    cb();
                                                }
                                            });
                                        });
                                    }
                                }));
                                *command_worker.borrow_mut() = Some(worker);
                                window.set_is_pal_region(
                                    sg_standard == sun_sg1000_machine::Sg1000VideoStandard::Pal50,
                                );
                                window.set_frame_source_height(192);
                                if command_preferences.borrow().ra_enabled
                                    && command_ra.borrow().logged_in
                                {
                                    let rom_path_str = window.get_rom_path();
                                    if !rom_path_str.is_empty() {
                                        command_ra.borrow().manager.identify_rom(
                                            PathBuf::from(rom_path_str.as_str()),
                                            sg_ra_rom_bytes,
                                            command_preferences.borrow().ra_hardcore,
                                        );
                                    }
                                }
                                window.set_session_ready(false);
                                window.set_can_start(false);
                                window.set_audio_status(if audio_policy.is_enabled() {
                                    "PSG/WASAPI inicializando (SG-1000)".into()
                                } else {
                                    "Áudio desativado (ADR-0014)".into()
                                });
                                window.set_status_text(
                                    format!("Iniciando SG-1000 ({})…", sg_standard.label()).into(),
                                );
                            }
                            Err(error) => {
                                window.set_status_text(
                                    format!("Falha ao iniciar SG-1000: {error}").into(),
                                );
                            }
                        }
                        return;
                    }
                    let active_profile = {
                        let prefs = command_preferences.borrow();
                        resolve_desktop_profile_for_media(
                            prefs.firmware_console.as_str(),
                            prefs.firmware_region.as_str(),
                            media.as_ref(),
                        )
                    };
                    let boot_mode = {
                        let preferences = command_preferences.borrow();
                        if preferences.firmware_boot_mode == "compatibility_bypass" {
                            if media.is_none() {
                                Err("Selecione uma ROM SMS ou ative uma BIOS catalogada antes de iniciar.".to_owned())
                            } else {
                                Ok(SmsDesktopBootMode::ExplicitCompatibilityBypass)
                            }
                        } else {
                            let console = preferences.firmware_console.as_str();
                            let region = preferences.firmware_region.as_str();
                            let descriptor_id = preferences.selected_firmware(console, region);
                            let selected_path = preferences.selected_firmware_path(console, region);
                            match (descriptor_id, selected_path) {
                                (Some(id), Some(path)) => {
                                    match command_firmware_entries.lock() {
                                        Ok(entries) => resolve_selected_firmware_boot_mode(id, path, &entries),
                                        Err(_) => Err("Não foi possível acessar o scan de firmware.".to_owned()),
                                    }
                                }
                                _ => Err("Selecione e faça o scan de um firmware compatível ou escolha explicitamente o bypass de compatibilidade.".to_owned()),
                            }
                        }
                    };
                    match boot_mode {
                        Ok(boot_mode) => {
                            window.set_firmware_controls_enabled(false);
                            let boot_label = match &boot_mode {
                                SmsDesktopBootMode::SelectedFirmware { .. } if media.is_none() => {
                                    "BIOS catalogada (sem cartucho — jogo embutido se presente)"
                                }
                                SmsDesktopBootMode::SelectedFirmware { .. } => "firmware catalogado",
                                SmsDesktopBootMode::ExplicitCompatibilityBypass => "bypass explícito",
                            };
                            let ra_rom_bytes: Option<Vec<u8>> =
                                media.as_ref().map(|m| m.rom_bytes().to_vec());
                            match SmsDesktopWorker::start_with_boot_mode(
                                media,
                                active_profile,
                                sprite_mode,
                                initial_controller_input,
                                boot_mode,
                                sram_store::effective_directory(&command_preferences.borrow().sram_directory),
                                if command_preferences.borrow().audio_enabled {
                                    sun_audio_policy::AudioProcessingMode::Enabled
                                } else {
                                    sun_audio_policy::AudioProcessingMode::Disabled
                                },
                                command_preferences.borrow().audio_dsp_settings(),
                            ) {
                                Ok(worker) => {
                                    worker.set_enhancements(enhancements_from_preferences(
                                        &command_preferences.borrow(),
                                    ));
                                    let wakeup_pending = Arc::new(AtomicBool::new(false));
                                    let wakeup_flag = Arc::clone(&wakeup_pending);
                                    worker.set_frame_wakeup(Arc::new(move || {
                                        if !wakeup_flag.swap(true, Ordering::AcqRel) {
                                            let clear_flag = Arc::clone(&wakeup_flag);
                                            let _ = slint::invoke_from_event_loop(move || {
                                                clear_flag.store(false, Ordering::Release);
                                                FRAME_PRESENT_HOOK.with(|hook| {
                                                    if let Some(cb) = hook.borrow().as_ref() {
                                                        cb();
                                                    }
                                                });
                                            });
                                        }
                                    }));
                                    *command_worker.borrow_mut() = Some(worker);
                                    window.set_is_pal_region(
                                        active_profile == sun_sms_runtime::SMS1_PAL_EUROPE
                                            || active_profile == sun_sms_runtime::SMS2_PAL_EUROPE,
                                    );
                                    if command_preferences.borrow().ra_enabled
                                        && command_ra.borrow().logged_in
                                        && let Some(rom_bytes) = ra_rom_bytes
                                    {
                                        let rom_path_str = window.get_rom_path();
                                        if !rom_path_str.is_empty() {
                                            command_ra.borrow().manager.identify_rom(
                                                PathBuf::from(rom_path_str.as_str()),
                                                rom_bytes,
                                                command_preferences.borrow().ra_hardcore,
                                            );
                                        }
                                    }
                                    window.set_session_ready(false);
                                    window.set_can_start(false);
                                    let audio_enabled = command_preferences.borrow().audio_enabled;
                                    window.set_audio_status(if audio_enabled {
                                        "PSG/WASAPI inicializando".into()
                                    } else {
                                        "Processamento de áudio totalmente desativado".into()
                                    });
                                    window.set_backend_status(format!(
                                        "Inicializando runtime SMS1, {boot_label} e {}…",
                                        if audio_enabled { "saída WASAPI" } else { "áudio desativado" }
                                    ).into());
                                    window.set_status_text("Composição SMS1 solicitada; o worker revalidará firmware e ROM antes de publicar a sessão. Identidade física permanece UNKNOWN.".into());
                                }
                                Err(error) => {
                                    window.set_firmware_controls_enabled(true);
                                    window.set_session_ready(false);
                                    window.set_can_start(can_start_from_state(
                                        &window,
                                        &command_preferences.borrow(),
                                        &command_firmware_entries,
                                    ));
                                    window.set_status_text(format!("Falha ao iniciar sessão SMS1: {error}").into());
                                }
                            }
                        }
                        Err(error) => {
                            window.set_firmware_controls_enabled(true);
                            window.set_session_ready(false);
                            window.set_can_start(can_start_from_state(
                                &window,
                                &command_preferences.borrow(),
                                &command_firmware_entries,
                            ));
                            window.set_status_text(format!("Boot SMS1 não autorizado: {error}").into());
                        }
                    }
                }
            }
            CommandId::ConsolePause => {
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.console_pause();
                    window.set_status_text("PAUSE do console enviado ao Z80 como NMI; não é a pausa do emulador.".into());
                } else {
                    window.set_status_text("PAUSE do console indisponível: inicie uma sessão SMS primeiro.".into());
                }
            }
            CommandId::Pause => {
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.pause();
                    window.set_status_text("Pausa solicitada; o worker concluirá o avanço corrente sem bloquear a GUI.".into());
                }
            }
            CommandId::Stop => {
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.stop();
                    window.set_session_ready(false);
                    window.set_can_start(false);
                    window.set_status_text(
                        "Parada solicitada; aguardando o encerramento do worker e da saída de áudio, se ativa.".into(),
                    );
                } else {
                    window.set_can_start(can_start_from_state(
                        &window,
                        &command_preferences.borrow(),
                        &command_firmware_entries,
                    ));
                }
            }
            CommandId::Reset => {
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.reset();
                    window.set_status_text("Reset solicitado no worker; a mídia será recarregada fora da GUI.".into());
                }
            }
            CommandId::StepFrame => {
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.step_frame();
                    window.set_status_text("Execução de um quadro solicitada.".into());
                }
            }
            CommandId::SetAudioVolume(volume) => {
                command_preferences.borrow_mut().audio_volume = volume;
                window.set_audio_volume(i32::from(volume));
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_master_volume(f32::from(volume) / 100.0);
                }
                let _ = command_preferences.borrow().save();
                window.set_status_text(format!("Volume de saída do host ajustado para {volume}%.").into());
            }
            CommandId::SetAudioMuted(muted) => {
                command_preferences.borrow_mut().audio_muted = muted;
                window.set_audio_muted(muted);
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_muted(muted);
                }
                let _ = command_preferences.borrow().save();
                window.set_status_text(if muted { "Saída de áudio silenciada no host; PSG e CHRONOS continuam." } else { "Saída de áudio reativada no host." }.into());
            }
            CommandId::SetAudioProcessingEnabled(enabled) => {
                let mut updated = command_preferences.borrow().clone();
                updated.audio_enabled = enabled;
                match updated.save() {
                    Ok(()) => {
                        *command_preferences.borrow_mut() = updated;
                        window.set_audio_enabled(enabled);
                        window.set_status_text(if enabled {
                            "Processamento de áudio ativado; será aplicado na próxima sessão.".into()
                        } else {
                            "Processamento de áudio totalmente desativado; será aplicado na próxima sessão.".into()
                        });
                    }
                    Err(error) => window.set_status_text(
                        format!("Não foi possível salvar a preferência de áudio: {error}").into(),
                    ),
                }
            }
            CommandId::SetAudioFmMode(mode) => {
                command_preferences.borrow_mut().audio_fm_mode = mode.clone();
                let label = match mode.as_str() {
                    "off" => "Desligado (somente PSG)",
                    "on" => "Ativado (FM + PSG forçado)",
                    _ => "Automático (FM via detecção da ROM)",
                };
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    &format!("Som FM (YM2413) alterado para: {label}."),
                );
            }
            CommandId::SetAudioFmGain(percent) => {
                command_preferences.borrow_mut().audio_fm_gain_percent = percent;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    &format!("Ganho FM (YM2413) ajustado ao vivo para {percent}%."),
                );
            }
            CommandId::SetAudioTransferCurve(curve) => {
                command_preferences.borrow_mut().audio_transfer_curve = curve.clone();
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    &format!("Curva de transferência PSG alterada para {curve}."),
                );
            }
            CommandId::SetAudioChannelEnabled { channel, enabled } => {
                if channel < 4 {
                    command_preferences.borrow_mut().audio_channel_enabled[channel] = enabled;
                    let label = match channel {
                        0 => "Tom 0",
                        1 => "Tom 1",
                        2 => "Tom 2",
                        _ => "Ruído",
                    };
                    apply_audio_dsp_change(
                        &window,
                        &command_preferences.borrow(),
                        command_worker.borrow().as_ref(),
                        &format!(
                            "Canal PSG {label} {}.",
                            if enabled { "ativado" } else { "silenciado no DSP" }
                        ),
                    );
                }
            }
            CommandId::SetAudioHighPassEnabled(enabled) => {
                command_preferences.borrow_mut().audio_high_pass_enabled = enabled;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    if enabled {
                        "Filtro Passa-Alta / DC Blocker ativado."
                    } else {
                        "Filtro Passa-Alta / DC Blocker desativado."
                    },
                );
            }
            CommandId::SetAudioHighPassHz(hz) => {
                command_preferences.borrow_mut().audio_high_pass_hz = hz;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    &format!("Corte do Passa-Alta / DC Blocker ajustado para {hz} Hz."),
                );
            }
            CommandId::SetAudioLowPassEnabled(enabled) => {
                command_preferences.borrow_mut().audio_low_pass_enabled = enabled;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    if enabled {
                        "Filtro Passa-Baixa RC ativado."
                    } else {
                        "Filtro Passa-Baixa RC desativado."
                    },
                );
            }
            CommandId::SetAudioLowPassHz(hz) => {
                command_preferences.borrow_mut().audio_low_pass_hz = hz;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    &format!("Corte do Passa-Baixa RC ajustado para {hz} Hz."),
                );
            }
            CommandId::SetAudioSoftClipEnabled(enabled) => {
                command_preferences.borrow_mut().audio_soft_clip_enabled = enabled;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    if enabled {
                        "Soft Clip (saturação suave) ativado."
                    } else {
                        "Soft Clip desativado."
                    },
                );
            }
            CommandId::SetAudioSoftClipKnee(knee) => {
                command_preferences.borrow_mut().audio_soft_clip_knee_hundredths = knee;
                apply_audio_dsp_change(
                    &window,
                    &command_preferences.borrow(),
                    command_worker.borrow().as_ref(),
                    &format!(
                        "Joelho do Soft Clip ajustado para {:.2}.",
                        knee as f32 / 100.0
                    ),
                );
            }
            CommandId::ApplyAudioDspPreset(preset) => {
                if command_preferences.borrow_mut().apply_audio_dsp_preset(&preset) {
                    apply_audio_dsp_change(
                        &window,
                        &command_preferences.borrow(),
                        command_worker.borrow().as_ref(),
                        &format!("Preset de áudio DSP '{preset}' aplicado."),
                    );
                }
            }
            CommandId::SelectControlsPlayer(player) => {
                {
                    let mut controls = command_controls.borrow_mut();
                    controls.active_player = player;
                    controls.capture = None;
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
            }
            CommandId::SetControlsSource { player, source } => {
                let sys = active_system_key(&window);
                {
                    let mut prefs = command_preferences.borrow_mut();
                    match sys {
                        "gg" => prefs.gg_input_source = source.clone(),
                        "sg1000" => {
                            if player == 1 {
                                prefs.sg1000_player1_input_source = source.clone();
                            } else {
                                prefs.sg1000_player2_input_source = source.clone();
                            }
                        }
                        _ => {
                            if player == 1 {
                                prefs.player1_input_source = source.clone();
                            } else {
                                prefs.player2_input_source = source.clone();
                            }
                        }
                    }
                    let _ = prefs.save();
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_status_text(
                    format!("Dispositivo do Jogador {player} ({sys}) alterado para '{source}'.")
                        .into(),
                );
            }
            CommandId::BeginGamepadCapture { player, action } => {
                {
                    let mut controls = command_controls.borrow_mut();
                    controls.active_player = player;
                    controls.capture = Some((player, action.clone()));
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_status_text(
                    format!(
                        "Aguardando botão no gamepad para '{}' (Jogador {player})…",
                        action_display_name(&action)
                    )
                    .into(),
                );
            }
            CommandId::CancelGamepadCapture => {
                command_controls.borrow_mut().capture = None;
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_status_text("Captura de botão cancelada.".into());
            }
            CommandId::SetGamepadLeftStick { player, enabled } => {
                let devices = command_controls.borrow().devices();
                {
                    let mut prefs = command_preferences.borrow_mut();
                    let source = if player == 1 {
                        prefs.player1_input_source.clone()
                    } else {
                        prefs.player2_input_source.clone()
                    };
                    if let Some(dev) = resolve_player_gamepad(&source, player, &devices) {
                        prefs
                            .gamepad_mapping_for_profile_mut(&dev.profile_key())
                            .use_left_stick = enabled;
                    } else if player == 1 {
                        prefs.player1_gamepad.use_left_stick = enabled;
                    } else {
                        prefs.player2_gamepad.use_left_stick = enabled;
                    }
                    let _ = prefs.save();
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
            }
            CommandId::SetGamepadDeadzone { player, percent } => {
                let devices = command_controls.borrow().devices();
                {
                    let mut prefs = command_preferences.borrow_mut();
                    let source = if player == 1 {
                        prefs.player1_input_source.clone()
                    } else {
                        prefs.player2_input_source.clone()
                    };
                    if let Some(dev) = resolve_player_gamepad(&source, player, &devices) {
                        prefs
                            .gamepad_mapping_for_profile_mut(&dev.profile_key())
                            .deadzone_percent = percent;
                    } else if player == 1 {
                        prefs.player1_gamepad.deadzone_percent = percent;
                    } else {
                        prefs.player2_gamepad.deadzone_percent = percent;
                    }
                    let _ = prefs.save();
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
            }
            CommandId::ResetGamepadMapping(player) => {
                let devices = command_controls.borrow().devices();
                let label = {
                    let mut prefs = command_preferences.borrow_mut();
                    let source = if player == 1 {
                        prefs.player1_input_source.clone()
                    } else {
                        prefs.player2_input_source.clone()
                    };
                    let name = if let Some(dev) = resolve_player_gamepad(&source, player, &devices)
                    {
                        prefs.reset_gamepad_profile(&dev.profile_key());
                        dev.name.clone()
                    } else {
                        if player == 1 {
                            prefs.player1_gamepad = input::GamepadMapping::default();
                        } else {
                            prefs.player2_gamepad = input::GamepadMapping::default();
                        }
                        format!("Jogador {player}")
                    };
                    let _ = prefs.save();
                    name
                };
                command_controls.borrow_mut().capture = None;
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_status_text(
                    format!("Mapeamento padrão restaurado para '{label}'.").into(),
                );
            }
            CommandId::RescanGamepads => {
                {
                    let mut controls = command_controls.borrow_mut();
                    if let Some(sdl) = controls.sdl.as_mut() {
                        let _ = sdl.poll();
                    }
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
                window.set_status_text("Lista de gamepads SDL3 atualizada.".into());
            }
            CommandId::SaveStateSlot(slot) => {
                command_preferences.borrow_mut().save_state_slot = slot;
                let _ = command_preferences.borrow().save();
                window.set_save_state_slot(i32::from(slot));
                window.set_status_text(format!("Slot de Save State selecionado: {slot}.").into());
            }
            CommandId::SaveStateSave => {
                let slot = command_preferences.borrow().save_state_slot;
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.save_state(slot);
                } else {
                    window.set_status_text("Inicie uma sessão antes de salvar Save State.".into());
                }
            }
            CommandId::SaveStateLoad => {
                let prefs = command_preferences.borrow();
                if prefs.ra_enabled && prefs.ra_hardcore {
                    window.set_hud_notice(
                        "Save State bloqueado (RetroAchievements Hardcore)".into(),
                    );
                    command_ra.borrow_mut().top_hud_expires_at =
                        Some(Instant::now() + Duration::from_secs(3));
                    window.set_status_text(
                        "Carregar Save State está bloqueado no Modo Hardcore do RetroAchievements."
                            .into(),
                    );
                } else if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.load_state(prefs.save_state_slot);
                } else {
                    window.set_status_text(
                        "Inicie uma sessão antes de carregar Save State.".into(),
                    );
                }
            }
            CommandId::SetFastForwardSpeed(speed) => {
                command_preferences.borrow_mut().fast_forward_speed = speed;
                let _ = command_preferences.borrow().save();
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_enhancements(enhancements_from_preferences(
                        &command_preferences.borrow(),
                    ));
                }
            }
            CommandId::SetFastForwardKey(key) => {
                command_preferences.borrow_mut().fast_forward_key = key.clone();
                let _ = command_preferences.borrow().save();
                window.set_fast_forward_key(key.into());
            }
            CommandId::SetRewindEnabled(enabled) => {
                command_preferences.borrow_mut().rewind_enabled = enabled;
                let _ = command_preferences.borrow().save();
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_enhancements(enhancements_from_preferences(
                        &command_preferences.borrow(),
                    ));
                }
            }
            CommandId::SetRewindSeconds(sec) => {
                command_preferences.borrow_mut().rewind_seconds = sec;
                let _ = command_preferences.borrow().save();
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_enhancements(enhancements_from_preferences(
                        &command_preferences.borrow(),
                    ));
                }
            }
            CommandId::SetRewindKey(key) => {
                command_preferences.borrow_mut().rewind_key = key.clone();
                let _ = command_preferences.borrow().save();
                window.set_rewind_key(key.into());
            }
            CommandId::SetRunAheadFrames(frames) => {
                command_preferences.borrow_mut().run_ahead_frames = frames;
                let _ = command_preferences.borrow().save();
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_enhancements(enhancements_from_preferences(
                        &command_preferences.borrow(),
                    ));
                }
            }
            CommandId::SetRaEnabled(enabled) => {
                command_preferences.borrow_mut().ra_enabled = enabled;
                let _ = command_preferences.borrow().save();
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_enhancements(enhancements_from_preferences(
                        &command_preferences.borrow(),
                    ));
                    if !enabled {
                        worker.set_ra_evaluator(None);
                    }
                }
                if enabled && !command_ra.borrow().logged_in {
                    command_ra.borrow().manager.restore_saved_session();
                } else if !enabled {
                    command_ra.borrow().manager.clear_game();
                }
            }
            CommandId::SetRaHardcore(hardcore) => {
                command_preferences.borrow_mut().ra_hardcore = hardcore;
                let _ = command_preferences.borrow().save();
                apply_enhancements_to_window(&window, &command_preferences.borrow());
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_enhancements(enhancements_from_preferences(
                        &command_preferences.borrow(),
                    ));
                }
                window.set_status_text(if hardcore {
                    "RetroAchievements Hardcore ativado: Save State Load, Avanço Rápido e Rebobinar bloqueados.".into()
                } else {
                    "RetroAchievements Softcore ativado: recursos de conveniência liberados.".into()
                });
            }
            CommandId::SetRaHudNotifications(enabled) => {
                command_preferences.borrow_mut().ra_hud_notifications = enabled;
                let _ = command_preferences.borrow().save();
                window.set_ra_hud_notifications(enabled);
                if !enabled {
                    window.set_ra_hud_title("".into());
                    window.set_ra_hud_detail("".into());
                }
            }
            CommandId::RaLogout => {
                command_ra.borrow().manager.logout();
                if let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_ra_evaluator(None);
                }
            }
            CommandId::SetMonitoringLevel(level_key) => {
                if let Some(level) = MonitoringLevel::from_key(&level_key) {
                    {
                        let mut prefs = command_preferences.borrow_mut();
                        prefs.monitoring_level = level.as_key().to_owned();
                        let _ = prefs.save();
                    }
                    if let Some(log) = command_log.borrow().as_ref() {
                        log.set_level(level);
                        log.record(
                            LogSeverity::Info,
                            LogSubsystem::Observability,
                            "HOST",
                            None,
                            None,
                            "MONITORING_LEVEL_CHANGED",
                            format!("Nível de monitoramento alterado para {}", level.label()),
                            format!("level={}", level.as_key()),
                        );
                        sync_diagnostics_log_ui(&window, log);
                    }
                    window.set_monitoring_level(level.as_key().into());
                    window.set_logs_action_feedback(
                        format!("Nível ativo: {}.", level.label()).into(),
                    );
                }
            }
            CommandId::ChooseLogsDirectory => {
                let current_dir = command_log
                    .borrow()
                    .as_ref()
                    .map(|log| log.directory())
                    .unwrap_or_default();
                let mut dialog = FileDialog::new();
                if current_dir.is_dir() {
                    dialog = dialog.set_directory(&current_dir);
                }
                if let Some(selected) = dialog.pick_folder() {
                    let result = if let Some(log) = command_log.borrow().as_ref() {
                        log.set_directory(selected.clone())
                    } else {
                        telemetry::validate_log_directory(&selected)
                    };
                    match result {
                        Ok(()) => {
                            {
                                let mut prefs = command_preferences.borrow_mut();
                                prefs.logs_directory = selected.display().to_string();
                                let _ = prefs.save();
                            }
                            if let Some(log) = command_log.borrow().as_ref() {
                                log.record(
                                    LogSeverity::Info,
                                    LogSubsystem::Observability,
                                    "HOST",
                                    None,
                                    None,
                                    "LOGS_DIR_CHANGED",
                                    "Pasta de logs alterada sem interromper a sessão.",
                                    format!("dir={}", selected.display()),
                                );
                                sync_diagnostics_log_ui(&window, log);
                            }
                            window.set_logs_action_feedback(
                                format!(
                                    "Pasta de logs atualizada: {}",
                                    selected.display()
                                )
                                .into(),
                            );
                        }
                        Err(error) => {
                            window.set_logs_action_feedback(
                                format!("Erro de permissão/escrita na pasta: {error}").into(),
                            );
                        }
                    }
                }
            }
            CommandId::ResetLogsDirectory => {
                match effective_log_directory("") {
                    Ok(default_dir) => {
                        let result = if let Some(log) = command_log.borrow().as_ref() {
                            log.set_directory(default_dir.clone())
                        } else {
                            telemetry::validate_log_directory(&default_dir)
                        };
                        match result {
                            Ok(()) => {
                                {
                                    let mut prefs = command_preferences.borrow_mut();
                                    prefs.logs_directory.clear();
                                    let _ = prefs.save();
                                }
                                if let Some(log) = command_log.borrow().as_ref() {
                                    sync_diagnostics_log_ui(&window, log);
                                }
                                window.set_logs_action_feedback(
                                    format!(
                                        "Pasta padrão restaurada: {}",
                                        default_dir.display()
                                    )
                                    .into(),
                                );
                            }
                            Err(error) => {
                                window.set_logs_action_feedback(
                                    format!("Falha ao restaurar pasta padrão: {error}").into(),
                                );
                            }
                        }
                    }
                    Err(error) => {
                        window.set_logs_action_feedback(
                            format!("Falha ao resolver pasta padrão: {error}").into(),
                        );
                    }
                }
            }
            CommandId::OpenLogsDirectory => {
                let dir = command_log
                    .borrow()
                    .as_ref()
                    .map(|log| log.directory())
                    .or_else(|| effective_log_directory(&command_preferences.borrow().logs_directory).ok());
                if let Some(dir) = dir {
                    let _ = std::fs::create_dir_all(&dir);
                    #[cfg(target_os = "windows")]
                    let open_result = std::process::Command::new("explorer").arg(&dir).spawn();
                    #[cfg(target_os = "macos")]
                    let open_result = std::process::Command::new("open").arg(&dir).spawn();
                    #[cfg(all(unix, not(target_os = "macos")))]
                    let open_result = std::process::Command::new("xdg-open").arg(&dir).spawn();
                    match open_result {
                        Ok(_) => {
                            window.set_logs_action_feedback(
                                format!("Pasta aberta: {}", dir.display()).into(),
                            );
                        }
                        Err(error) => {
                            window.set_logs_action_feedback(
                                format!("Não foi possível abrir a pasta: {error}").into(),
                            );
                        }
                    }
                }
            }
            CommandId::RequestClearLogs => {
                if let Some(log) = command_log.borrow().as_ref() {
                    let count = count_sun_log_files(&log.directory()).unwrap_or(0);
                    window.set_logs_file_count(count as i32);
                    window.set_logs_clear_confirm_open(true);
                    window.set_logs_action_feedback(
                        format!(
                            "Confirme a remoção de {count} arquivo(s) de log do SUN."
                        )
                        .into(),
                    );
                }
            }
            CommandId::CancelClearLogs => {
                window.set_logs_clear_confirm_open(false);
                window.set_logs_action_feedback("Limpeza cancelada.".into());
            }
            CommandId::ConfirmClearLogs => {
                window.set_logs_clear_confirm_open(false);
                if let Some(log) = command_log.borrow().as_ref() {
                    let dir = log.directory();
                    let active_file = log.status_snapshot().last_persisted_path;
                    match clear_sun_log_files(&dir, active_file.as_deref()) {
                        Ok(report) => {
                            log.record(
                                LogSeverity::Info,
                                LogSubsystem::Observability,
                                "HOST",
                                None,
                                None,
                                "LOGS_CLEARED",
                                format!(
                                    "Limpeza de logs concluída: {} removido(s), {} preservado(s), {} erro(s).",
                                    report.removed,
                                    report.skipped_active + report.skipped_external,
                                    report.errors
                                ),
                                format!("dir={}", dir.display()),
                            );
                            sync_diagnostics_log_ui(&window, log);
                            window.set_logs_action_feedback(
                                format!(
                                    "Removidos: {} · preservados: {} · falhas: {}.",
                                    report.removed,
                                    report.skipped_active + report.skipped_external,
                                    report.errors
                                )
                                .into(),
                            );
                        }
                        Err(error) => {
                            window.set_logs_action_feedback(
                                format!("Falha ao limpar logs: {error}").into(),
                            );
                        }
                    }
                }
            }
            CommandId::SetSegaScopeMode(mode) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_sega_scope_mode = mode.clone();
                    let _ = prefs.save();
                }
                window.set_sega_scope_mode(mode.clone().into());
                window.set_status_text(
                    format!("SegaScope 3-D apresentação: {mode} (hardware preservado).").into(),
                );
            }
            CommandId::SetLightPhaserEnabled(enabled) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_enabled = enabled;
                    let _ = prefs.save();
                }
                window.set_light_phaser_enabled(enabled);
                if !enabled && let Some(worker) = command_worker.borrow().as_ref() {
                    worker.set_light_phaser_input(SmsLightPhaserInput::default());
                }
                window.set_status_text(
                    if enabled {
                        "Light Phaser ativado na Porta 1 (detecção óptica no backend)."
                    } else {
                        "Light Phaser desativado."
                    }
                    .into(),
                );
            }
            CommandId::SetLightPhaserInput(src) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_input = src.clone();
                    let _ = prefs.save();
                }
                window.set_light_phaser_input(src.into());
            }
            CommandId::SetLightPhaserAxisX(axis) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_axis_x = axis.clone();
                    let _ = prefs.save();
                }
                window.set_light_phaser_axis_x(axis.into());
            }
            CommandId::SetLightPhaserAxisY(axis) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_axis_y = axis.clone();
                    let _ = prefs.save();
                }
                window.set_light_phaser_axis_y(axis.into());
            }
            CommandId::SetLightPhaserSensitivity(val) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_sensitivity = val;
                    let _ = prefs.save();
                }
                window.set_light_phaser_sensitivity(i32::from(val));
            }
            CommandId::SetLightPhaserDeadzone(val) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_deadzone = val;
                    let _ = prefs.save();
                }
                window.set_light_phaser_deadzone(i32::from(val));
            }
            CommandId::SetLightPhaserCalX(val) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_cal_x = val;
                    let _ = prefs.save();
                }
                window.set_light_phaser_cal_x(i32::from(val));
            }
            CommandId::SetLightPhaserCalY(val) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_cal_y = val;
                    let _ = prefs.save();
                }
                window.set_light_phaser_cal_y(i32::from(val));
            }
            CommandId::SetLightPhaserCrosshair(show) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_show_crosshair = show;
                    let _ = prefs.save();
                }
                window.set_light_phaser_show_crosshair(show);
            }
            CommandId::SetLightPhaserCrosshairSize(size) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_crosshair_size = size;
                    let _ = prefs.save();
                }
                window.set_light_phaser_crosshair_size(i32::from(size));
            }
            CommandId::SetLightPhaserDualsenseTrigger(enabled) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_dualsense_trigger = enabled;
                    let _ = prefs.save();
                }
                window.set_light_phaser_dualsense_trigger(enabled);
                if !enabled {
                    let mut c = command_controls.borrow_mut();
                    if c.dualsense_r2_effect_state.0 != DualSenseTriggerMode::Off {
                        if let Some(sdl) = c.sdl.as_ref() {
                            sdl.set_dualsense_r2_trigger_effect(DualSenseTriggerMode::Off, 1);
                        }
                        c.dualsense_r2_effect_state = (DualSenseTriggerMode::Off, 0);
                    }
                }
            }
            CommandId::SetLightPhaserDualsenseMode(mode) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_dualsense_mode = mode.clone();
                    let _ = prefs.save();
                }
                window.set_light_phaser_dualsense_mode(mode.into());
            }
            CommandId::SetLightPhaserDualsenseStrength(strength) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_dualsense_strength = strength;
                    let _ = prefs.save();
                }
                window.set_light_phaser_dualsense_strength(i32::from(strength));
            }
            CommandId::SetLightPhaserFireKey(key) => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_fire_key = key.clone();
                    let _ = prefs.save();
                }
                window.set_light_phaser_fire_key(key.into());
            }
            CommandId::SetLightPhaserFireGamepad(label) => {
                let button = GamepadButton::from_label(&label);
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_fire_gamepad = button;
                    let _ = prefs.save();
                }
                window.set_light_phaser_fire_gamepad(
                    button.map(|b| b.label()).unwrap_or("RT / R2").into(),
                );
            }
            CommandId::ResetLightPhaserCalibration => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    prefs.sms_light_phaser_cal_x = 0;
                    prefs.sms_light_phaser_cal_y = 0;
                    let _ = prefs.save();
                }
                window.set_light_phaser_cal_x(0);
                window.set_light_phaser_cal_y(0);
            }
            CommandId::RecenterLightPhaserAim => {
                {
                    let mut c = command_controls.borrow_mut();
                    c.light_phaser_norm_x = 0.5;
                    c.light_phaser_norm_y = 0.5;
                }
                window.set_light_phaser_norm_x(0.5);
                window.set_light_phaser_norm_y(0.5);
            }
            CommandId::SetRapidFire {
                system,
                button,
                enabled,
            } => {
                {
                    let mut prefs = command_preferences.borrow_mut();
                    match (system.as_str(), button) {
                        ("sms", 1) => prefs.sms_rapid_fire_b1 = enabled,
                        ("sms", 2) => prefs.sms_rapid_fire_b2 = enabled,
                        ("sg1000", 1) => prefs.sg1000_rapid_fire_b1 = enabled,
                        ("sg1000", 2) => prefs.sg1000_rapid_fire_b2 = enabled,
                        ("gg", 1) => prefs.gg_rapid_fire_b1 = enabled,
                        ("gg", 2) => prefs.gg_rapid_fire_b2 = enabled,
                        _ => {}
                    }
                    let _ = prefs.save();
                }
                sync_controls_panel(
                    &window,
                    &command_preferences.borrow(),
                    &command_controls.borrow(),
                );
            }

        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&keyboard);
    let input_controls = Rc::clone(&controls_state);
    let input_preferences = Rc::clone(&preferences);
    let input_worker = Rc::clone(&session_worker);
    window.on_key_pressed(move |action| {
        let changed = input_state.borrow_mut().set(action.as_str(), true);
        if changed {
            let mut controls = input_controls.borrow_mut();
            let devices = controls.devices();
            let p1_source = input_preferences.borrow().player1_input_source.clone();
            let kb = if player1_keyboard_active(&p1_source, &devices) {
                input_state.borrow().snapshot()
            } else {
                ControllerSnapshot::default()
            };
            let combined = combine_sms_controller_input(
                kb,
                controls.last_p1_gamepad,
                controls.last_p2_gamepad,
            );
            controls.last_sent_input = combined;
            if let Some(worker) = input_worker.borrow().as_ref() {
                worker.set_controller_input(combined);
            }
        }
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&keyboard);
    let input_controls = Rc::clone(&controls_state);
    let input_preferences = Rc::clone(&preferences);
    let input_worker = Rc::clone(&session_worker);
    window.on_key_released(move |action| {
        let changed = input_state.borrow_mut().set(action.as_str(), false);
        if changed {
            let mut controls = input_controls.borrow_mut();
            let devices = controls.devices();
            let p1_source = input_preferences.borrow().player1_input_source.clone();
            let kb = if player1_keyboard_active(&p1_source, &devices) {
                input_state.borrow().snapshot()
            } else {
                ControllerSnapshot::default()
            };
            let combined = combine_sms_controller_input(
                kb,
                controls.last_p1_gamepad,
                controls.last_p2_gamepad,
            );
            controls.last_sent_input = combined;
            if let Some(worker) = input_worker.borrow().as_ref() {
                worker.set_controller_input(combined);
            }
        }
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let mapping_preferences = Rc::clone(&preferences);
    let mapping_keyboard = Rc::clone(&keyboard);
    let mapping_worker = Rc::clone(&session_worker);
    let mapping_window = window.as_weak();
    window.on_keyboard_mapping_changed(move |action, key| {
        let Some(window) = mapping_window.upgrade() else {
            return;
        };
        let sys = active_system_key(&window);
        let mut updated = mapping_preferences.borrow().clone();
        if !updated.set_keyboard_binding_for_system(sys, action.as_str(), key.as_str()) {
            window.set_input_status("Tecla inválida ou já atribuída a outra ação.".into());
            return;
        }
        if let Err(error) = updated.save() {
            window
                .set_input_status(format!("Não foi possível salvar o mapeamento: {error}").into());
            return;
        }
        *mapping_preferences.borrow_mut() = updated;
        apply_keyboard_mapping(&window, &mapping_preferences.borrow());
        mapping_keyboard.borrow_mut().release_all();
        let snapshot = mapping_keyboard.borrow().snapshot();
        if let Some(worker) = mapping_worker.borrow().as_ref() {
            worker.set_controller_input(snapshot.into());
        }
        window.set_input_status(format!("Mapeamento de {} ({sys}) salvo.", action.as_str()).into());
    });

    {
        let ptr_controls = Rc::clone(&controls_state);
        let ptr_prefs = Rc::clone(&preferences);
        let ptr_window = window.as_weak();
        window.on_pointer_moved(move |nx, ny| {
            let Some(window) = ptr_window.upgrade() else {
                return;
            };
            if ptr_prefs.borrow().sms_light_phaser_input == "mouse" {
                let cx = nx.clamp(0.0, 1.0);
                let cy = ny.clamp(0.0, 1.0);
                {
                    let mut c = ptr_controls.borrow_mut();
                    c.light_phaser_norm_x = cx;
                    c.light_phaser_norm_y = cy;
                }
                window.set_light_phaser_norm_x(cx);
                window.set_light_phaser_norm_y(cy);
            }
        });
    }
    {
        let trig_controls = Rc::clone(&controls_state);
        window.on_pointer_trigger_changed(move |pressed| {
            let mut c = trig_controls.borrow_mut();
            c.light_phaser_mouse_trigger = pressed;
            if pressed {
                c.light_phaser_trigger_hold_until =
                    Some(Instant::now() + Duration::from_millis(55));
            }
        });
    }

    let weak_window = window.as_weak();
    let focus_keyboard = Rc::clone(&keyboard);
    let focus_worker = Rc::clone(&session_worker);
    window.on_focus_lost(move || {
        focus_keyboard.borrow_mut().release_all();
        let snapshot = focus_keyboard.borrow().snapshot();
        if let Some(worker) = focus_worker.borrow().as_ref() {
            worker.set_controller_input(snapshot.into());
            worker.set_fast_forward_active(false);
            worker.set_rewind_active(false);
        }
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status("foco perdido; todas as teclas liberadas".into());
        }
    });

    let ff_worker = Rc::clone(&session_worker);
    window.on_fast_forward_changed(move |active| {
        if let Some(worker) = ff_worker.borrow().as_ref() {
            worker.set_fast_forward_active(active);
        }
    });

    let rw_worker = Rc::clone(&session_worker);
    window.on_rewind_changed(move |active| {
        if let Some(worker) = rw_worker.borrow().as_ref() {
            worker.set_rewind_active(active);
        }
    });

    let login_ra = Rc::clone(&ra_state);
    let login_window = window.as_weak();
    window.on_ra_login_requested(move |user, pass| {
        if let Some(window) = login_window.upgrade() {
            window.set_ra_status_text("Autenticando no RetroAchievements…".into());
        }
        login_ra
            .borrow()
            .manager
            .login(user.to_string(), pass.to_string());
    });

    // Register event-driven frame presentation hook (eliminates 0-5 ms timer jitter).
    {
        let hook_worker = Rc::clone(&session_worker);
        let hook_presenter = Rc::clone(&video_presenter);
        let hook_telemetry = Rc::clone(&gui_telemetry);
        let hook_log = Rc::clone(&operational_log);
        let hook_config = observability_config;
        let hook_window = window.as_weak();
        let present_cb: Rc<dyn Fn()> = Rc::new(move || {
            let Some(window) = hook_window.upgrade() else {
                return;
            };
            let worker_borrow = hook_worker.borrow();
            let Some(worker) = worker_borrow.as_ref() else {
                return;
            };
            while let Ok(packet) = worker.try_recv_frame() {
                present_desktop_frame_packet(
                    &window,
                    packet,
                    &hook_presenter,
                    &hook_telemetry,
                    &hook_log,
                    hook_config,
                );
            }
        });
        FRAME_PRESENT_HOOK.with(|slot| {
            *slot.borrow_mut() = Some(present_cb);
        });
    }

    let poll_worker = Rc::clone(&session_worker);
    let poll_presenter = Rc::clone(&video_presenter);
    let poll_telemetry = Rc::clone(&gui_telemetry);
    let poll_log = Rc::clone(&operational_log);
    let poll_preferences = Rc::clone(&preferences);
    let poll_keyboard = Rc::clone(&keyboard);
    let poll_controls = Rc::clone(&controls_state);
    let poll_ra = Rc::clone(&ra_state);
    let poll_firmware_entries = Arc::clone(&firmware_entries);
    let poll_config = observability_config;
    let weak_window = window.as_weak();
    let ui_timer = Timer::default();
    ui_timer.start(TimerMode::Repeated, Duration::from_millis(5), move || {
        let Some(window) = weak_window.upgrade() else { return; };

        {
            let worker_ref = poll_worker.borrow();
            poll_sdl3_controls_tick(
                &window,
                &poll_preferences,
                &poll_keyboard,
                &poll_controls,
                worker_ref.as_ref(),
            );
            poll_ra_events(&window, &poll_ra, &poll_preferences, worker_ref.as_ref());
        }

        let mut worker_borrow = poll_worker.borrow_mut();
        let Some(worker) = worker_borrow.as_ref() else { return; };

        while let Ok(status) = worker.try_recv_status() {
            match status {
                WorkerStatus::HudNotice(notice) => {
                    window.set_hud_notice(notice.into());
                    poll_ra.borrow_mut().top_hud_expires_at =
                        Some(Instant::now() + Duration::from_secs(3));
                }
                WorkerStatus::RaAchievementUnlocked(unlocked) => {
                    let hardcore = poll_preferences.borrow().ra_hardcore;
                    let mut ra = poll_ra.borrow_mut();
                    if let Some(game) = ra.game.as_mut()
                        && let Some(ach) = game.achievements.iter_mut().find(|a| a.id == unlocked.id)
                    {
                        ach.unlocked_softcore = true;
                        if hardcore {
                            ach.unlocked_hardcore = true;
                        }
                    }
                    sync_ra_achievements_to_window(&window, &ra);
                    let mode_tag = if hardcore { "Hardcore" } else { "Softcore" };
                    show_ra_hud(
                        &window,
                        &mut ra,
                        &poll_preferences.borrow(),
                        format!("🏆 Conquista desbloqueada! (+{} pts · {mode_tag})", unlocked.points),
                        unlocked.title.clone(),
                        true,
                    );
                    ra.manager.award_achievement(&unlocked, hardcore);
                }
                WorkerStatus::Info(message) => {
                    // The worker emits its first Info only after the runtime and audio session exist.
                    window.set_session_ready(true);
                    window.set_can_start(true);
                    let presenter_profile = poll_presenter.borrow().profile_snapshot();
                    let startup = {
                        let mut telemetry = poll_telemetry.borrow_mut();
                        if telemetry.session_started {
                            false
                        } else {
                            *telemetry = GuiTelemetry {
                                session_started: true,
                                last_reported_at: Some(Instant::now()),
                                previous_profile: presenter_profile,
                                latest_profile: presenter_profile,
                                ..GuiTelemetry::default()
                            };
                            true
                        }
                    };
                    let log_path = poll_log
                        .borrow()
                        .as_ref()
                        .map(|log| log.directory().display().to_string())
                        .unwrap_or_else(|| "indisponível".to_owned());
                    let audio_disabled = message.contains("processamento de áudio totalmente desativado");
                    window.set_audio_status(if audio_disabled {
                        "Processamento de áudio totalmente desativado".into()
                    } else {
                        "PSG/WASAPI conectado".into()
                    });
                    let active_machine = if window.get_is_game_gear() {
                        "GAMEGEAR"
                    } else if window.get_is_sg1000() {
                        "SG1000"
                    } else {
                        "SMS"
                    };
                    if startup {
                        if let Some(log) = poll_log.borrow().as_ref() {
                            log.update_session_context(
                                1,
                                active_machine,
                                window.get_rom_path().as_str(),
                                0,
                            );
                            if log.level() != MonitoringLevel::Zero {
                                log.record(
                                    LogSeverity::Info,
                                    LogSubsystem::Session,
                                    active_machine,
                                    Some(0),
                                    Some(0),
                                    "SESSION_START",
                                    format!(
                                        "Sessão iniciada ({active_machine}) · {message}"
                                    ),
                                    format!(
                                        "audio={} observability={} interval_ms={} budget_us={} dir={}",
                                        if audio_disabled { "DISABLED" } else { "WASAPI" },
                                        poll_config.mode_label(),
                                        poll_config.interval.as_millis(),
                                        poll_config.frame_budget.as_micros(),
                                        log_path,
                                    ),
                                );
                            }
                            sync_diagnostics_log_ui(&window, log);
                        }
                    } else if let Some(log) = poll_log.borrow().as_ref() {
                        log.record(
                            LogSeverity::Info,
                            LogSubsystem::Session,
                            active_machine,
                            None,
                            None,
                            "WORKER_STATUS",
                            message.clone(),
                            "",
                        );
                    }
                    window.set_backend_status(format!("{message} · logs: {log_path}").into());
                }
                WorkerStatus::ResetComplete => {
                    poll_presenter.borrow_mut().reset_profile();
                    let presenter_profile = poll_presenter.borrow().profile_snapshot();
                    *poll_telemetry.borrow_mut() = GuiTelemetry {
                        session_started: true,
                        last_reported_at: Some(Instant::now()),
                        previous_profile: presenter_profile,
                        latest_profile: presenter_profile,
                        ..GuiTelemetry::default()
                    };
                    if let Some(log) = poll_log.borrow().as_ref() {
                        log.record(
                            LogSeverity::Info,
                            LogSubsystem::Session,
                            "SESSION",
                            Some(0),
                            Some(0),
                            "SESSION_RESET",
                            "SESSION RESET | counters and profile interval restarted",
                            "",
                        );
                    }
                    window.set_backend_status("Sessão reiniciada.".into());
                    window.set_diagnostic_error("".into());
                    window.set_diagnostic_pc("".into());
                    window.set_diagnostic_operation("".into());
                    window.set_diagnostic_chronos("".into());
                    window.set_video_counters_text(
                        "Mode4: 0 · Unconfigured: 0 · linhas fora Mode4: 0/0".into(),
                    );
                }
                WorkerStatus::InitFailed(diagnostic) => {
                    if let Some(log) = poll_log.borrow().as_ref() {
                        log.record(
                            LogSeverity::Error,
                            LogSubsystem::Session,
                            "SESSION",
                            None,
                            None,
                            "INIT_FAILED",
                            diagnostic.summary(),
                            format!("kind={}", diagnostic.error_kind),
                        );
                        sync_diagnostics_log_ui(&window, log);
                    }
                    window.set_session_ready(false);
                    window.set_can_start(false);
                    window.set_diagnostic_error(diagnostic.error_kind.clone().into());
                    window.set_diagnostic_pc(diagnostic.pc_label().into());
                    window.set_diagnostic_operation(diagnostic.operation_label().into());
                    window.set_diagnostic_chronos(diagnostic.chronos_label().into());
                    window.set_backend_status(diagnostic.summary().into());
                }
                WorkerStatus::Stopped(diagnostic)
                | WorkerStatus::RuntimeError(diagnostic)
                | WorkerStatus::AudioError(diagnostic) => {
                    if let Some(log) = poll_log.borrow().as_ref() {
                        let subsystem = if diagnostic.error_kind.contains("Audio") {
                            LogSubsystem::Audio
                        } else {
                            LogSubsystem::Session
                        };
                        let severity = if diagnostic.error_kind == "Stopped" {
                            LogSeverity::Info
                        } else {
                            LogSeverity::Warn
                        };
                        log.record(
                            severity,
                            subsystem,
                            "SESSION",
                            None,
                            None,
                            "RUNTIME_STATUS",
                            diagnostic.summary(),
                            format!("kind={}", diagnostic.error_kind),
                        );
                        sync_diagnostics_log_ui(&window, log);
                    }
                    // The session still exists but is paused; keep Stop/Reset available.
                    window.set_session_ready(true);
                    window.set_can_start(true);
                    window.set_diagnostic_error(diagnostic.error_kind.clone().into());
                    window.set_diagnostic_pc(diagnostic.pc_label().into());
                    window.set_diagnostic_operation(diagnostic.operation_label().into());
                    window.set_diagnostic_chronos(diagnostic.chronos_label().into());
                    window.set_backend_status(diagnostic.summary().into());
                }
            }
        }

        if let Ok(packet) = worker.try_recv_frame() {
            present_desktop_frame_packet(
                &window,
                packet,
                &poll_presenter,
                &poll_telemetry,
                &poll_log,
                poll_config,
            );
        }

        if worker.is_finished() {
            if let Some(mut finished_worker) = worker_borrow.take() {
                match finished_worker.join() {
                    Ok(()) => window.set_backend_status("Worker SMS encerrado.".into()),
                    Err(error) => window.set_backend_status(
                        format!("Worker SMS encerrado com falha: {error}").into(),
                    ),
                }
            }
            {
                let mut telemetry = poll_telemetry.borrow_mut();
                if telemetry.session_started {
                    if let Some(log) = poll_log.borrow().as_ref() {
                        if log.level() != MonitoringLevel::Zero {
                            let summary = format!(
                                "SESSION FINAL | submitted={} | display_presented=N/A | presenter_submission_failures={} | deadline_misses={} | machine_frames={} | Z80 instructions={} | CHRONOS cycles={} | last_worker_slice_ms={:.2} | backend_frame_ms={:?} | integrated_frame_ms={:?} | PCM accepted/dropped={}/{} | endpoint written={} | sink_status={:?} underruns={} overflows={} queue={} | integrated profile={}",
                                telemetry.frames_submitted_to_presenter,
                                telemetry.presenter_submission_failures,
                                telemetry.deadline_misses,
                                telemetry.latest_runtime.frames_completed,
                                telemetry.latest_machine.z80_instructions_completed,
                                telemetry.latest_machine.chronos_clock_cycles_advanced,
                                telemetry.latest_emulation_time.as_secs_f64() * 1_000.0,
                                telemetry
                                    .latest_backend_frame_time_ns
                                    .map(|value| value as f64 / 1_000_000.0),
                                telemetry
                                    .latest_integrated_frame_time_ns
                                    .map(|value| value as f64 / 1_000_000.0),
                                telemetry.latest_audio.pcm_frames_delivered,
                                telemetry.latest_audio.pcm_frames_dropped,
                                telemetry.latest_sink.rendered_frames,
                                telemetry.latest_sink.status,
                                telemetry.latest_sink.underrun_frames,
                                telemetry.latest_sink.overflow_frames,
                                telemetry.latest_sink.queued_frames,
                                metric_summary(
                                    &telemetry.latest_profile,
                                    ProfileMetric::IntegratedMachineFrame,
                                ),
                            );
                            log.record(
                                LogSeverity::Info,
                                LogSubsystem::Session,
                                "SESSION",
                                Some(telemetry.latest_runtime.frames_completed),
                                Some(telemetry.latest_machine.chronos_clock_cycles_advanced),
                                "SESSION_FINAL",
                                summary,
                                "",
                            );
                        }
                        sync_diagnostics_log_ui(&window, log);
                    }
                    telemetry.session_started = false;
                    telemetry.last_reported_at = None;
                }
            }
            window.set_session_ready(false);
            window.set_firmware_controls_enabled(true);
            window.set_fps_text("".into());
            window.set_can_start(can_start_from_state(
                &window,
                &poll_preferences.borrow(),
                &poll_firmware_entries,
            ));
        }
    });

    let event_loop_result = window.run();
    FRAME_PRESENT_HOOK.with(|slot| {
        *slot.borrow_mut() = None;
    });

    // The event loop has stopped, so it is now safe to wait for the worker's
    // bounded shutdown and reap its thread before process teardown.
    if let Some(mut worker) = session_worker.borrow_mut().take() {
        worker.stop();
        while !worker.is_finished() {
            std::thread::sleep(Duration::from_millis(1));
        }
        worker.join()?;
    }
    {
        let mut telemetry = gui_telemetry.borrow_mut();
        if telemetry.session_started {
            if let Some(log) = operational_log.borrow().as_ref()
                && log.level() != MonitoringLevel::Zero
            {
                let summary = format!(
                    "SESSION FINAL | submitted={} | display_presented=N/A | presenter_submission_failures={} | deadline_misses={} | machine_frames={} | Z80 instructions={} | CHRONOS cycles={} | last_worker_slice_ms={:.2} | backend_frame_ms={:?} | integrated_frame_ms={:?} | PCM accepted/dropped={}/{} | endpoint written={} | sink_status={:?} underruns={} overflows={} queue={} | integrated profile={}",
                    telemetry.frames_submitted_to_presenter,
                    telemetry.presenter_submission_failures,
                    telemetry.deadline_misses,
                    telemetry.latest_runtime.frames_completed,
                    telemetry.latest_machine.z80_instructions_completed,
                    telemetry.latest_machine.chronos_clock_cycles_advanced,
                    telemetry.latest_emulation_time.as_secs_f64() * 1_000.0,
                    telemetry
                        .latest_backend_frame_time_ns
                        .map(|value| value as f64 / 1_000_000.0),
                    telemetry
                        .latest_integrated_frame_time_ns
                        .map(|value| value as f64 / 1_000_000.0),
                    telemetry.latest_audio.pcm_frames_delivered,
                    telemetry.latest_audio.pcm_frames_dropped,
                    telemetry.latest_sink.rendered_frames,
                    telemetry.latest_sink.status,
                    telemetry.latest_sink.underrun_frames,
                    telemetry.latest_sink.overflow_frames,
                    telemetry.latest_sink.queued_frames,
                    metric_summary(
                        &telemetry.latest_profile,
                        ProfileMetric::IntegratedMachineFrame,
                    ),
                );
                log.record(
                    LogSeverity::Info,
                    LogSubsystem::Session,
                    "SESSION",
                    Some(telemetry.latest_runtime.frames_completed),
                    Some(telemetry.latest_machine.chronos_clock_cycles_advanced),
                    "SESSION_FINAL",
                    summary,
                    "",
                );
            }
            telemetry.session_started = false;
        }
    }
    if let Some(log) = operational_log.borrow_mut().as_mut() {
        log.shutdown();
    }
    event_loop_result?;
    Ok(())
}

#[derive(Default)]
struct GuiTelemetry {
    frames_submitted_to_presenter: u64,
    presenter_submission_failures: u64,
    last_submission_at: Option<Instant>,
    last_reported_at: Option<Instant>,
    session_started: bool,
    deadline_misses: u64,
    previous_deadline_misses: u64,
    previous_profile: ProfileSnapshot,
    previous_machine: SmsMachinePerformanceCounters,
    previous_runtime: SmsRuntimePerformanceCounters,
    previous_audio: SmsAudioCounters,
    previous_sink: PcmSinkStats,
    previous_produced_frames: u64,
    previous_submitted_frames: u64,
    previous_dropped_frames: u64,
    latest_profile: ProfileSnapshot,
    latest_machine: SmsMachinePerformanceCounters,
    latest_runtime: SmsRuntimePerformanceCounters,
    latest_audio: SmsAudioCounters,
    latest_sink: PcmSinkStats,

    latest_emulation_time: Duration,
    latest_backend_frame_time_ns: Option<u64>,
    latest_integrated_frame_time_ns: Option<u64>,
}

fn delta_machine_counters(
    current: SmsMachinePerformanceCounters,
    previous: SmsMachinePerformanceCounters,
) -> SmsMachinePerformanceCounters {
    SmsMachinePerformanceCounters {
        z80_tstates_completed: current
            .z80_tstates_completed
            .saturating_sub(previous.z80_tstates_completed),
        z80_instructions_completed: current
            .z80_instructions_completed
            .saturating_sub(previous.z80_instructions_completed),
        chronos_clock_cycles_advanced: current
            .chronos_clock_cycles_advanced
            .saturating_sub(previous.chronos_clock_cycles_advanced),
        bus_transactions_completed: current
            .bus_transactions_completed
            .saturating_sub(previous.bus_transactions_completed),
        memory_read_transactions: current
            .memory_read_transactions
            .saturating_sub(previous.memory_read_transactions),
        memory_write_transactions: current
            .memory_write_transactions
            .saturating_sub(previous.memory_write_transactions),
        io_read_transactions: current
            .io_read_transactions
            .saturating_sub(previous.io_read_transactions),
        io_write_transactions: current
            .io_write_transactions
            .saturating_sub(previous.io_write_transactions),
        wait_samples_recorded: current
            .wait_samples_recorded
            .saturating_sub(previous.wait_samples_recorded),
        psg_input_clocks_advanced: current
            .psg_input_clocks_advanced
            .saturating_sub(previous.psg_input_clocks_advanced),
        instruction_family_counts: std::array::from_fn(|index| {
            current.instruction_family_counts[index]
                .saturating_sub(previous.instruction_family_counts[index])
        }),
    }
}

fn delta_runtime_counters(
    current: SmsRuntimePerformanceCounters,
    previous: SmsRuntimePerformanceCounters,
) -> SmsRuntimePerformanceCounters {
    SmsRuntimePerformanceCounters {
        scanlines_dispatched: current
            .scanlines_dispatched
            .saturating_sub(previous.scanlines_dispatched),
        vdp_scanlines_rendered: current
            .vdp_scanlines_rendered
            .saturating_sub(previous.vdp_scanlines_rendered),
        unconfigured_scanlines: current
            .unconfigured_scanlines
            .saturating_sub(previous.unconfigured_scanlines),
        frames_completed: current
            .frames_completed
            .saturating_sub(previous.frames_completed),
    }
}

fn delta_audio_counters(current: SmsAudioCounters, previous: SmsAudioCounters) -> SmsAudioCounters {
    SmsAudioCounters {
        psg_samples_captured: current
            .psg_samples_captured
            .saturating_sub(previous.psg_samples_captured),
        psg_samples_consumed: current
            .psg_samples_consumed
            .saturating_sub(previous.psg_samples_consumed),
        pcm_frames_produced: current
            .pcm_frames_produced
            .saturating_sub(previous.pcm_frames_produced),
        pcm_frames_delivered: current
            .pcm_frames_delivered
            .saturating_sub(previous.pcm_frames_delivered),
        pcm_frames_dropped: current
            .pcm_frames_dropped
            .saturating_sub(previous.pcm_frames_dropped),
    }
}

fn delta_sink_stats(current: PcmSinkStats, previous: PcmSinkStats) -> PcmSinkStats {
    PcmSinkStats {
        status: current.status,
        queued_frames: current.queued_frames,
        underrun_frames: current
            .underrun_frames
            .saturating_sub(previous.underrun_frames),
        overflow_frames: current
            .overflow_frames
            .saturating_sub(previous.overflow_frames),
        rendered_frames: current
            .rendered_frames
            .saturating_sub(previous.rendered_frames),
    }
}

fn metric_summary(profile: &ProfileSnapshot, metric: ProfileMetric) -> String {
    let stats = *profile.metric(metric);
    if stats.samples == 0 {
        return "N/A".to_owned();
    }
    let mean_us = stats.mean_ns().unwrap_or(0) / 1_000;
    let p50_us = stats.percentile_upper_bound_ns(50).unwrap_or(0) / 1_000;
    let p95_us = stats.percentile_upper_bound_ns(95).unwrap_or(0) / 1_000;
    let p99_us = stats.percentile_upper_bound_ns(99).unwrap_or(0) / 1_000;
    let max_us = stats.max_ns / 1_000;
    format!(
        "avg={mean_us}us p50_upper={p50_us}us p95_upper={p95_us}us p99_upper={p99_us}us max_bucket_upper={max_us}us n={} work_units={} {}",
        stats.samples,
        stats.work_units,
        metric_work_unit_label(metric),
    )
}

fn metric_work_unit_label(metric: ProfileMetric) -> &'static str {
    match metric {
        ProfileMetric::Chronos => "grant/preview operations",
        ProfileMetric::Z80 => "T-states",
        ProfileMetric::BusMemory => "memory endpoint operations",
        ProfileMetric::Vdp => "scanlines",
        ProfileMetric::Psg => "PSG input-clock advancement attempts",
        ProfileMetric::MachineTotal => "T-states",
        ProfileMetric::PsgCaptureRun => "PSG capture samples",
        ProfileMetric::AudioDsp => "PSG input samples",
        ProfileMetric::VdpFrame => "scanlines",
        ProfileMetric::PresenterPack => "pixels",
        ProfileMetric::PresenterUpload => "bytes",
        ProfileMetric::AudioHostPipeline => "PCM output frames",
        ProfileMetric::IntegratedMachineFrame => "T-states",
        ProfileMetric::BusIo => "I/O endpoint operations",
        ProfileMetric::BackendFrame => "T-states",
    }
}

fn profile_bottleneck(profile: &ProfileSnapshot) -> &'static str {
    let candidates = [
        (ProfileMetric::Z80, "Z80 completion"),
        (ProfileMetric::BusMemory, "BUS/MEM endpoint"),
        (ProfileMetric::BusIo, "BUS I/O"),
        (ProfileMetric::Vdp, "VDP render"),
        (ProfileMetric::Psg, "PSG clock"),
        (ProfileMetric::AudioDsp, "AUDIO DSP"),
        (ProfileMetric::AudioHostPipeline, "AUDIO HOST"),
        (ProfileMetric::PresenterPack, "PRESENTER pack"),
        (
            ProfileMetric::PresenterUpload,
            "PRESENTER upload submission",
        ),
    ];
    candidates
        .into_iter()
        .filter(|(metric, _)| profile.metric(*metric).samples > 0)
        .max_by_key(|(metric, _)| profile.metric(*metric).total_ns)
        .map_or("dados insuficientes", |(_, label)| label)
}

fn format_optional_ms(value: Option<u64>) -> String {
    value
        .map(|nanoseconds| format!("{:.2}", nanoseconds as f64 / 1_000_000.0))
        .unwrap_or_else(|| "N/A".to_owned())
}

struct OperationalSummaryInput<'a> {
    config: ObservabilityConfig,
    elapsed: Duration,
    profile: &'a ProfileSnapshot,
    machine: SmsMachinePerformanceCounters,
    runtime: SmsRuntimePerformanceCounters,
    audio: SmsAudioCounters,
    sink: PcmSinkStats,
    chronos_ticks: u128,
    pending_psg_samples: usize,
    pending_bus_transaction: bool,
    produced_frames: u64,
    submitted_frames: u64,
    dropped_frames: u64,
    deadline_misses: u64,
    interval_deadline_misses: u64,
}

fn operational_summary(input: OperationalSummaryInput<'_>) -> String {
    let OperationalSummaryInput {
        config,
        elapsed,
        profile,
        machine,
        runtime,
        audio,
        sink,
        chronos_ticks,
        pending_psg_samples,
        pending_bus_transaction,
        produced_frames,
        submitted_frames,
        dropped_frames,
        deadline_misses,
        interval_deadline_misses,
    } = input;
    let seconds = elapsed.as_secs_f64().max(0.001);
    let submission_rate_hz = submitted_frames as f64 / seconds;
    let instructions_per_second = machine.z80_instructions_completed as f64 / seconds;
    let tstates_per_second = machine.z80_tstates_completed as f64 / seconds;
    let memory_transactions = machine
        .memory_read_transactions
        .saturating_add(machine.memory_write_transactions);
    let io_transactions = machine
        .io_read_transactions
        .saturating_add(machine.io_write_transactions);
    let family_summary = if config.mode == sun_sms_runtime::ProfileMode::Deep {
        format!(
            "BASE +{} | CB +{} | ED +{} | DD +{} | FD +{} | DDCB +{} | FDCB +{}",
            machine.instruction_family_counts[0],
            machine.instruction_family_counts[1],
            machine.instruction_family_counts[2],
            machine.instruction_family_counts[3],
            machine.instruction_family_counts[4],
            machine.instruction_family_counts[5],
            machine.instruction_family_counts[6],
        )
    } else {
        "N/A (DEEP PROFILE only)".to_owned()
    };
    let deadline_status = if config.mode == sun_sms_runtime::ProfileMode::Normal {
        "N/A (PROFILE/DEEP PROFILE required)"
    } else if profile.metric(ProfileMetric::BackendFrame).samples == 0 {
        "N/A (no completed backend frame in interval)"
    } else if interval_deadline_misses == 0 {
        "no backend frame budget misses"
    } else {
        "backend frame budget exceeded"
    };
    format!(
        "SUN V2 | SMS | SOFTWARE_PROFILE=SMS1_NTSC_JAPAN | PHYSICAL_IDENTITY=UNKNOWN | RUNNING | OBSERVABILITY={}\n\
         PRESENTER SUBMIT/s: {submission_rate_hz:.1} | frames generated: {produced_frames} | submitted to presenter: {submitted_frames} | display-presented=N/A | dropped: {dropped_frames}\n\
         CHRONOS: ticks={chronos_ticks} | cycles +{} | events=N/A | host grant path: {}\n\
         Z80: instructions +{} ({instructions_per_second:.0}/s) | T-states +{} ({tstates_per_second:.0}/s) | completion: {}\n\
         Z80 families: {family_summary}\n\
         BUS/MEM: pending_request={} | bus tx +{} (memory +{}, I/O +{}) | memory R/W +{}/+{} | endpoint: {} | I/O R/W +{}/+{} | I/O path: {}\n\
         VDP: frames +{} | scanlines +{} | rendered +{} | unconfigured +{} | render: {} | device advance: N/A\n\
         PSG: input clocks +{} | samples captured/consumed +{}/+{} | clock: {}\n\
         AUDIO: DSP {} | host delivery {} | sink_status={:?} | PCM produced/accepted/dropped +{}/{}/{} | endpoint written +{} | queue={} | underruns +{} | overflows +{} | pending samples={}\n\
         PRESENT: pack {} | upload submission {}\n\
         BACKEND FRAME (host submit excluded): {} | MACHINE RUNTIME SLICES (inclusive): {} | INTEGRATED FRAME (inclusive): {} | OTHER/unattributed exclusive cost: N/A\n\
         BOTTLENECK: {}\n\
         UNINSTRUMENTED: CHRONOS event queue/dispatch; VDP device advance; Z80 family duration; GPU completion/VSync; host callback duration; allocations\n\
         PROFILE OVERHEAD: N/A (deferred to commercial-ROM gameplay) | ALLOCATIONS: N/A\n\
         DEADLINE (backend frame): {deadline_status} | interval misses={interval_deadline_misses} | session misses={deadline_misses} | budget={}us",
        config.mode_label(),
        machine.chronos_clock_cycles_advanced,
        metric_summary(profile, ProfileMetric::Chronos),
        machine.z80_instructions_completed,
        machine.z80_tstates_completed,
        metric_summary(profile, ProfileMetric::Z80),
        pending_bus_transaction,
        machine.bus_transactions_completed,
        memory_transactions,
        io_transactions,
        machine.memory_read_transactions,
        machine.memory_write_transactions,
        metric_summary(profile, ProfileMetric::BusMemory),
        machine.io_read_transactions,
        machine.io_write_transactions,
        metric_summary(profile, ProfileMetric::BusIo),
        runtime.frames_completed,
        runtime.scanlines_dispatched,
        runtime.vdp_scanlines_rendered,
        runtime.unconfigured_scanlines,
        metric_summary(profile, ProfileMetric::Vdp),
        machine.psg_input_clocks_advanced,
        audio.psg_samples_captured,
        audio.psg_samples_consumed,
        metric_summary(profile, ProfileMetric::Psg),
        metric_summary(profile, ProfileMetric::AudioDsp),
        metric_summary(profile, ProfileMetric::AudioHostPipeline),
        sink.status,
        audio.pcm_frames_produced,
        audio.pcm_frames_delivered,
        audio.pcm_frames_dropped,
        sink.rendered_frames,
        sink.queued_frames,
        sink.underrun_frames,
        sink.overflow_frames,
        pending_psg_samples,
        metric_summary(profile, ProfileMetric::PresenterPack),
        metric_summary(profile, ProfileMetric::PresenterUpload),
        metric_summary(profile, ProfileMetric::BackendFrame),
        metric_summary(profile, ProfileMetric::MachineTotal),
        metric_summary(profile, ProfileMetric::IntegratedMachineFrame),
        profile_bottleneck(profile),
        config.frame_budget.as_micros(),
    )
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

fn apply_audio_dsp_to_window(window: &MainWindow, preferences: &Preferences) {
    window.set_audio_enabled(preferences.audio_enabled);
    window.set_audio_volume(i32::from(preferences.audio_volume));
    window.set_audio_muted(preferences.audio_muted);
    window.set_audio_fm_mode(preferences.audio_fm_mode.clone().into());
    window.set_audio_fm_gain(i32::from(preferences.audio_fm_gain_percent));
    window.set_audio_transfer_curve(preferences.audio_transfer_curve.clone().into());
    window.set_audio_channel_0(preferences.audio_channel_enabled[0]);
    window.set_audio_channel_1(preferences.audio_channel_enabled[1]);
    window.set_audio_channel_2(preferences.audio_channel_enabled[2]);
    window.set_audio_channel_3(preferences.audio_channel_enabled[3]);
    window.set_audio_high_pass_enabled(preferences.audio_high_pass_enabled);
    window.set_audio_high_pass_hz(preferences.audio_high_pass_hz as i32);
    window.set_audio_low_pass_enabled(preferences.audio_low_pass_enabled);
    window.set_audio_low_pass_hz(preferences.audio_low_pass_hz as i32);
    window.set_audio_soft_clip_enabled(preferences.audio_soft_clip_enabled);
    window.set_audio_soft_clip_knee(preferences.audio_soft_clip_knee_hundredths as i32);
}

fn apply_audio_dsp_change(
    window: &MainWindow,
    preferences: &Preferences,
    worker: Option<&SmsDesktopWorker>,
    message: &str,
) {
    apply_audio_dsp_to_window(window, preferences);
    let runtime_update_queued = worker
        .map(|worker| worker.set_audio_dsp(preferences.audio_dsp_settings()))
        .unwrap_or(true);
    if let Err(error) = preferences.save() {
        window.set_status_text(format!("Preferência DSP não salva: {error}").into());
    } else if !runtime_update_queued {
        window.set_status_text(
            "Preferência DSP salva, mas a sessão de emulação não recebeu a alteração; ela será usada na próxima sessão.".into(),
        );
    } else {
        window.set_status_text(message.into());
    }
}

struct ControlsManagerState {
    sdl: Option<Sdl3GamepadHost>,
    sdl_error: Option<String>,
    active_player: u8,
    capture: Option<(u8, String)>,
    hotkey_capture: Option<String>,
    last_gp_hotkeys: [bool; 7],
    last_p1_gamepad: ControllerSnapshot,
    last_p2_gamepad: ControllerSnapshot,
    last_sent_input: SmsControllerInput,
    last_pause_pressed: bool,
    hud_notice_until: Option<Instant>,
    light_phaser_norm_x: f32,
    light_phaser_norm_y: f32,
    light_phaser_mouse_trigger: bool,
    light_phaser_trigger_hold_until: Option<Instant>,
    last_sent_light_phaser: SmsLightPhaserInput,
    dualsense_r2_effect_state: (DualSenseTriggerMode, u8),
    rapid_fire_tick: u32,
}

impl ControlsManagerState {
    fn init() -> Self {
        let (sdl, sdl_error) = match Sdl3GamepadHost::init() {
            Ok(host) => (Some(host), None),
            Err(error) => (None, Some(error)),
        };
        Self {
            sdl,
            sdl_error,
            active_player: 1,
            capture: None,
            hotkey_capture: None,
            last_gp_hotkeys: [false; 7],
            last_p1_gamepad: ControllerSnapshot::default(),
            last_p2_gamepad: ControllerSnapshot::default(),
            last_sent_input: SmsControllerInput::default(),
            last_pause_pressed: false,
            hud_notice_until: None,
            light_phaser_norm_x: 0.5,
            light_phaser_norm_y: 0.5,
            light_phaser_mouse_trigger: false,
            light_phaser_trigger_hold_until: None,
            last_sent_light_phaser: SmsLightPhaserInput::default(),
            dualsense_r2_effect_state: (DualSenseTriggerMode::Off, 0),
            rapid_fire_tick: 0,
        }
    }

    fn devices(&self) -> Vec<GamepadDeviceInfo> {
        self.sdl
            .as_ref()
            .map(Sdl3GamepadHost::devices)
            .unwrap_or_default()
    }
}

fn action_display_name(action: &str) -> &'static str {
    match action {
        "up" => "Cima",
        "down" => "Baixo",
        "left" => "Esquerda",
        "right" => "Direita",
        "button1" => "Botão 1",
        "button2" => "Botão 2",
        "pause" => "PAUSE (NMI)",
        _ => "Ação",
    }
}

/// Resolve the active gamepad device for `player`.
///
/// In `"Automático"`, `devices` is already ordered by Windows priority
/// (lowest OS player index first), so P1 receives the highest-priority
/// plugged-in controller and P2 receives the second.
fn resolve_player_gamepad<'a>(
    source: &str,
    player: u8,
    devices: &'a [GamepadDeviceInfo],
) -> Option<&'a GamepadDeviceInfo> {
    match source {
        "Desativado" | "Teclado" => None,
        "Automático" => devices.get(usize::from(player.saturating_sub(1))),
        selected => devices
            .iter()
            .find(|d| d.display_label() == selected || d.name == selected),
    }
}

/// In `"Automático"`, the highest-priority plugged-in Windows gamepad takes
/// precedence over the keyboard; keyboard is used only when `"Teclado"` is
/// explicitly selected or when no gamepad is connected in `"Automático"`.
fn player1_keyboard_active(source: &str, devices: &[GamepadDeviceInfo]) -> bool {
    match source {
        "Teclado" => true,
        "Automático" => devices.is_empty(),
        _ => false,
    }
}

fn sync_controls_panel(
    window: &MainWindow,
    preferences: &Preferences,
    controls: &ControlsManagerState,
) {
    let devices = controls.devices();

    let status = if let Some(error) = &controls.sdl_error {
        format!("SDL3 indisponível ({error}) · usando teclado")
    } else if devices.is_empty() {
        "SDL3 HIDAPI ativo · nenhum gamepad conectado (Automático → Teclado)".to_owned()
    } else if devices.len() == 1 {
        format!("SDL3 HIDAPI ativo · prioridade #1: {}", devices[0].name)
    } else {
        format!(
            "SDL3 HIDAPI ativo · {} controles (#1: {})",
            devices.len(),
            devices[0].name
        )
    };
    window.set_controls_sdl_status(status.into());

    let player = controls.active_player;
    window.set_controls_active_player(i32::from(player));

    let mut options = Vec::with_capacity(devices.len() + 3);
    options.push(SharedString::from("Automático"));
    if player == 1 {
        options.push(SharedString::from("Teclado"));
    }
    options.push(SharedString::from("Desativado"));
    for device in &devices {
        options.push(SharedString::from(device.display_label()));
    }
    let sys = active_system_key(window);
    let selected = match sys {
        "gg" => preferences.gg_input_source.as_str(),
        "sg1000" => {
            if player == 1 {
                preferences.sg1000_player1_input_source.as_str()
            } else {
                preferences.sg1000_player2_input_source.as_str()
            }
        }
        _ => {
            if player == 1 {
                preferences.player1_input_source.as_str()
            } else {
                preferences.player2_input_source.as_str()
            }
        }
    };
    let effective_selected = if options.iter().any(|opt| opt.as_str() == selected) {
        selected.to_owned()
    } else {
        "Automático".to_owned()
    };
    window.set_controls_source_options(ModelRc::new(VecModel::from(options)));
    window.set_controls_selected_source(effective_selected.as_str().into());
    window.set_sega_scope_mode(preferences.sms_sega_scope_mode.clone().into());
    window.set_light_phaser_enabled(preferences.sms_light_phaser_enabled);
    window.set_light_phaser_input(preferences.sms_light_phaser_input.clone().into());
    window.set_light_phaser_axis_x(preferences.sms_light_phaser_axis_x.clone().into());
    window.set_light_phaser_axis_y(preferences.sms_light_phaser_axis_y.clone().into());
    window.set_light_phaser_sensitivity(i32::from(preferences.sms_light_phaser_sensitivity));
    window.set_light_phaser_deadzone(i32::from(preferences.sms_light_phaser_deadzone));
    window.set_light_phaser_cal_x(i32::from(preferences.sms_light_phaser_cal_x));
    window.set_light_phaser_cal_y(i32::from(preferences.sms_light_phaser_cal_y));
    window.set_light_phaser_show_crosshair(preferences.sms_light_phaser_show_crosshair);
    window.set_light_phaser_crosshair_size(i32::from(preferences.sms_light_phaser_crosshair_size));
    window.set_light_phaser_dualsense_trigger(preferences.sms_light_phaser_dualsense_trigger);
    window.set_light_phaser_dualsense_mode(
        preferences.sms_light_phaser_dualsense_mode.clone().into(),
    );
    window.set_light_phaser_dualsense_strength(i32::from(
        preferences.sms_light_phaser_dualsense_strength,
    ));
    window.set_light_phaser_fire_key(preferences.sms_light_phaser_fire_key.clone().into());
    window.set_light_phaser_fire_gamepad(
        preferences
            .sms_light_phaser_fire_gamepad
            .map(|b| b.label())
            .unwrap_or("RT / R2")
            .into(),
    );
    let (rf1, rf2) = match sys {
        "gg" => (preferences.gg_rapid_fire_b1, preferences.gg_rapid_fire_b2),
        "sg1000" => (
            preferences.sg1000_rapid_fire_b1,
            preferences.sg1000_rapid_fire_b2,
        ),
        _ => (preferences.sms_rapid_fire_b1, preferences.sms_rapid_fire_b2),
    };
    window.set_rapid_fire_b1(rf1);
    window.set_rapid_fire_b2(rf2);
    let gyro_status = if let Some(dev) = devices.iter().find(|d| d.has_gyro) {
        format!("Giroscópio SDL3 ativo: {}", dev.name)
    } else {
        "Conecte um DualSense, DualShock 4 ou Switch Pro Controller para usar o giroscópio."
            .to_owned()
    };
    window.set_light_phaser_gyro_status(gyro_status.into());

    let capture_action = controls
        .capture
        .as_ref()
        .filter(|(p, _)| *p == player)
        .map(|(_, a)| a.as_str())
        .unwrap_or("");
    window.set_controls_capture_action(capture_action.into());

    let resolved_dev = resolve_player_gamepad(&effective_selected, player, &devices);
    let (profile_label, mapping) = if let Some(dev) = resolved_dev {
        (
            dev.name.clone(),
            preferences.gamepad_mapping_for_profile(&dev.profile_key()),
        )
    } else if player == 1 {
        (
            "Padrão (sem gamepad)".to_owned(),
            preferences.player1_gamepad,
        )
    } else {
        (
            "Padrão (sem gamepad)".to_owned(),
            preferences.player2_gamepad,
        )
    };
    window.set_controls_active_profile(profile_label.into());
    window.set_gamepad_up(mapping.up.label().into());
    window.set_gamepad_down(mapping.down.label().into());
    window.set_gamepad_left(mapping.left.label().into());
    window.set_gamepad_right(mapping.right.label().into());
    window.set_gamepad_button_1(mapping.button_1.label().into());
    window.set_gamepad_button_2(mapping.button_2.label().into());
    window.set_gamepad_pause(mapping.console_pause.label().into());
    window.set_gamepad_use_left_stick(mapping.use_left_stick);
    window.set_gamepad_deadzone(i32::from(mapping.deadzone_percent));
}

fn poll_sdl3_controls_tick(
    window: &MainWindow,
    preferences_cell: &Rc<RefCell<Preferences>>,
    keyboard_cell: &Rc<RefCell<KeyboardInput>>,
    controls_cell: &Rc<RefCell<ControlsManagerState>>,
    worker: Option<&SmsDesktopWorker>,
) {
    let mut controls = controls_cell.borrow_mut();

    // Expire HUD hotplug notice after its display window.
    if let Some(until) = controls.hud_notice_until
        && Instant::now() >= until
    {
        controls.hud_notice_until = None;
        window.set_hud_notice("".into());
    }

    let hotplug_events = controls
        .sdl
        .as_mut()
        .map(Sdl3GamepadHost::poll)
        .unwrap_or_default();
    let devices = controls.devices();

    if !hotplug_events.is_empty() {
        let mut hud_message = String::new();
        let mut connected_device: Option<GamepadDeviceInfo> = None;
        let mut had_disconnect = false;
        for event in &hotplug_events {
            match event {
                GamepadHotplugEvent::Connected(info) => {
                    connected_device = Some(info.clone());
                    hud_message = format!("Controle conectado: {} (ativo)", info.name);
                }
                GamepadHotplugEvent::Disconnected(info) => {
                    had_disconnect = true;
                    hud_message = if worker.is_some() {
                        format!("Controle desconectado: {} (jogo pausado)", info.name)
                    } else {
                        format!("Controle desconectado: {}", info.name)
                    };
                }
            }
        }
        if let Some(info) = connected_device {
            {
                let mut prefs = preferences_cell.borrow_mut();
                prefs.player1_input_source = info.display_label();
                let _ = prefs.save();
            }
            if let Some(active_worker) = worker {
                active_worker.resume();
            }
        } else if had_disconnect && let Some(active_worker) = worker {
            active_worker.pause();
        }
        window.set_hud_notice(hud_message.clone().into());
        window.set_status_text(hud_message.into());
        controls.hud_notice_until = Some(Instant::now() + Duration::from_secs(4));
        sync_controls_panel(window, &preferences_cell.borrow(), &controls);
    }

    // Handle interactive gamepad hotkey capture if active.
    if let Some(hotkey_action) = controls.hotkey_capture.clone()
        && let Some(sdl) = controls.sdl.as_ref()
    {
        let captured = devices.iter().find_map(|dev| {
            let dz = preferences_cell
                .borrow()
                .gamepad_mapping_for_profile(&dev.profile_key())
                .deadzone_percent;
            sdl.first_pressed_on(dev.id, dz)
                .map(|btn| (dev.clone(), btn))
        });
        if let Some((dev, button)) = captured {
            {
                let mut prefs = preferences_cell.borrow_mut();
                set_gamepad_hotkey(&mut prefs, &hotkey_action, Some(button));
                let _ = prefs.save();
            }
            controls.hotkey_capture = None;
            apply_hotkeys_to_window(window, &preferences_cell.borrow(), None);
            window.set_status_text(
                format!(
                    "Atalho '{}' atribuído a '{}' ({}).",
                    hotkey_action,
                    button.label(),
                    dev.name
                )
                .into(),
            );
            return;
        }
    }

    // Handle interactive live button capture if active (saves to the specific peripheral's profile).
    if let Some((capture_player, capture_action)) = controls.capture.clone()
        && let Some(sdl) = controls.sdl.as_ref()
    {
        let prefs_snapshot = preferences_cell.borrow();
        let source = if capture_player == 1 {
            prefs_snapshot.player1_input_source.clone()
        } else {
            prefs_snapshot.player2_input_source.clone()
        };
        let target_dev =
            resolve_player_gamepad(&source, capture_player, &devices).or_else(|| devices.first());
        let captured: Option<(GamepadDeviceInfo, GamepadButton)> = target_dev
            .and_then(|dev| {
                let dz = prefs_snapshot
                    .gamepad_mapping_for_profile(&dev.profile_key())
                    .deadzone_percent;
                sdl.first_pressed_on(dev.id, dz)
                    .map(|btn| (dev.clone(), btn))
            })
            .or_else(|| {
                devices.iter().find_map(|dev| {
                    let dz = prefs_snapshot
                        .gamepad_mapping_for_profile(&dev.profile_key())
                        .deadzone_percent;
                    sdl.first_pressed_on(dev.id, dz)
                        .map(|btn| (dev.clone(), btn))
                })
            });
        drop(prefs_snapshot);

        if let Some((dev, button)) = captured {
            {
                let mut prefs = preferences_cell.borrow_mut();
                prefs
                    .gamepad_mapping_for_profile_mut(&dev.profile_key())
                    .set_action(&capture_action, button);
                let _ = prefs.save();
            }
            controls.capture = None;
            sync_controls_panel(window, &preferences_cell.borrow(), &controls);
            window.set_status_text(
                format!(
                    "{} de '{}' mapeado para '{}'.",
                    action_display_name(&capture_action),
                    dev.name,
                    button.label()
                )
                .into(),
            );
            return;
        }
    }

    let prefs = preferences_cell.borrow();
    let p1_dev = resolve_player_gamepad(&prefs.player1_input_source, 1, &devices);
    let p2_dev = resolve_player_gamepad(&prefs.player2_input_source, 2, &devices);

    let (p1_gp, p1_pause) = p1_dev
        .and_then(|dev| {
            let mapping = prefs.gamepad_mapping_for_profile(&dev.profile_key());
            let snap = controls
                .sdl
                .as_ref()?
                .snapshot(dev.id, mapping.deadzone_percent)?;
            Some(mapping.evaluate(&snap))
        })
        .unwrap_or_default();

    let (p2_gp, p2_pause) = p2_dev
        .and_then(|dev| {
            let mapping = prefs.gamepad_mapping_for_profile(&dev.profile_key());
            let snap = controls
                .sdl
                .as_ref()?
                .snapshot(dev.id, mapping.deadzone_percent)?;
            Some(mapping.evaluate(&snap))
        })
        .unwrap_or_default();

    let sys = active_system_key(window);
    let p1_source_for_sys = match sys {
        "gg" => prefs.gg_input_source.as_str(),
        "sg1000" => prefs.sg1000_player1_input_source.as_str(),
        _ => prefs.player1_input_source.as_str(),
    };
    let p1_kb = if player1_keyboard_active(p1_source_for_sys, &devices) {
        keyboard_cell.borrow().snapshot()
    } else {
        ControllerSnapshot::default()
    };
    let (rf_b1, rf_b2) = match sys {
        "gg" => (prefs.gg_rapid_fire_b1, prefs.gg_rapid_fire_b2),
        "sg1000" => (prefs.sg1000_rapid_fire_b1, prefs.sg1000_rapid_fire_b2),
        _ => (prefs.sms_rapid_fire_b1, prefs.sms_rapid_fire_b2),
    };
    let lp_enabled =
        sys == "sms" && prefs.sms_light_phaser_enabled && window.get_rom_uses_light_phaser();
    let lp_dualsense_trigger = prefs.sms_light_phaser_dualsense_trigger;
    let lp_dualsense_mode = DualSenseTriggerMode::from_key(&prefs.sms_light_phaser_dualsense_mode);
    let lp_dualsense_strength = prefs.sms_light_phaser_dualsense_strength;
    let lp_input_mode = prefs.sms_light_phaser_input.clone();
    let lp_axis_x = GamepadAnalogAxis::from_key(&prefs.sms_light_phaser_axis_x)
        .unwrap_or(GamepadAnalogAxis::LeftX);
    let lp_axis_y = GamepadAnalogAxis::from_key(&prefs.sms_light_phaser_axis_y)
        .unwrap_or(GamepadAnalogAxis::LeftY);
    let lp_sens = prefs.sms_light_phaser_sensitivity;
    let lp_dz = prefs.sms_light_phaser_deadzone;
    let lp_cal_x = prefs.sms_light_phaser_cal_x;
    let lp_cal_y = prefs.sms_light_phaser_cal_y;
    let lp_fire_gp = prefs.sms_light_phaser_fire_gamepad;
    let crop_left = prefs.crop_left_column;
    drop(prefs);

    controls.rapid_fire_tick = controls.rapid_fire_tick.wrapping_add(1);
    let rf_pulse = (controls.rapid_fire_tick / 8).is_multiple_of(2);

    controls.last_p1_gamepad = p1_gp;
    controls.last_p2_gamepad = p2_gp;

    // Update live pad indicator in the Controls panel for the selected player.
    let mut live_p1 = p1_kb.or(p1_gp);
    if rf_b1 && live_p1.button_1 {
        live_p1.button_1 = rf_pulse;
    }
    if rf_b2 && live_p1.button_2 {
        live_p1.button_2 = rf_pulse;
    }
    let live_pad = if controls.active_player == 1 || sys == "gg" {
        live_p1
    } else {
        p2_gp
    };
    window.set_pad_live_up(live_pad.up);
    window.set_pad_live_down(live_pad.down);
    window.set_pad_live_left(live_pad.left);
    window.set_pad_live_right(live_pad.right);
    window.set_pad_live_b1(live_pad.button_1);
    window.set_pad_live_b2(live_pad.button_2);

    let combined = combine_sms_controller_input(
        live_p1,
        ControllerSnapshot::default(),
        if sys == "gg" {
            ControllerSnapshot::default()
        } else {
            p2_gp
        },
    );
    if let Some(worker) = worker {
        if combined != controls.last_sent_input {
            controls.last_sent_input = combined;
            worker.set_controller_input(combined);
        }
        let pause_now = p1_pause || p2_pause;
        if pause_now && !controls.last_pause_pressed {
            worker.console_pause();
        }
        controls.last_pause_pressed = pause_now;

        // SMS Light Phaser aiming (mouse / keyboard / analog stick) & trigger.
        let lp_state = if lp_enabled {
            let speed = 0.008 * (f32::from(lp_sens) / 100.0);
            let mut gp_trigger = false;
            match lp_input_mode.as_str() {
                "keyboard" => {
                    let kb = keyboard_cell.borrow().snapshot();
                    let dx = (if kb.right { 1.0 } else { 0.0 }) - (if kb.left { 1.0 } else { 0.0 });
                    let dy = (if kb.down { 1.0 } else { 0.0 }) - (if kb.up { 1.0 } else { 0.0 });
                    if dx != 0.0 || dy != 0.0 {
                        controls.light_phaser_norm_x =
                            (controls.light_phaser_norm_x + dx * speed).clamp(0.0, 1.0);
                        controls.light_phaser_norm_y =
                            (controls.light_phaser_norm_y + dy * speed).clamp(0.0, 1.0);
                        window.set_light_phaser_norm_x(controls.light_phaser_norm_x);
                        window.set_light_phaser_norm_y(controls.light_phaser_norm_y);
                    }
                    gp_trigger = kb.button_1;
                }
                "analog" => {
                    if let Some(sdl) = controls.sdl.as_ref()
                        && let Some(dev) = p1_dev.or_else(|| devices.first())
                        && let Some(snap) = sdl.snapshot(dev.id, lp_dz)
                    {
                        let ax = snap.axis_normalized(lp_axis_x, lp_dz);
                        let ay = snap.axis_normalized(lp_axis_y, lp_dz);
                        if ax != 0.0 || ay != 0.0 {
                            controls.light_phaser_norm_x =
                                (controls.light_phaser_norm_x + ax * speed * 1.6).clamp(0.0, 1.0);
                            controls.light_phaser_norm_y =
                                (controls.light_phaser_norm_y + ay * speed * 1.6).clamp(0.0, 1.0);
                            window.set_light_phaser_norm_x(controls.light_phaser_norm_x);
                            window.set_light_phaser_norm_y(controls.light_phaser_norm_y);
                        }
                        if let Some(btn) = lp_fire_gp {
                            gp_trigger = snap.is_pressed(btn);
                        }
                    }
                }
                "gyro" => {
                    if let Some(sdl) = controls.sdl.as_ref()
                        && let Some(dev) = p1_dev
                            .filter(|d| d.has_gyro)
                            .or_else(|| devices.iter().find(|d| d.has_gyro))
                        && let Some(snap) = sdl.snapshot(dev.id, lp_dz)
                    {
                        if snap.is_pressed(GamepadButton::RightStickPress)
                            || snap.is_pressed(GamepadButton::Back)
                        {
                            controls.light_phaser_norm_x = 0.5;
                            controls.light_phaser_norm_y = 0.5;
                            window.set_light_phaser_norm_x(0.5);
                            window.set_light_phaser_norm_y(0.5);
                        } else if let Some([pitch, yaw, _roll]) = snap.gyro_rad_per_sec {
                            // 5 ms polling tick -> high-reach rad/s integration with small noise deadband.
                            let gyro_scale = 0.0075 * (f32::from(lp_sens) / 100.0);
                            let dx = if yaw.abs() > 0.015 {
                                -yaw * gyro_scale
                            } else {
                                0.0
                            };
                            let dy = if pitch.abs() > 0.015 {
                                -pitch * gyro_scale
                            } else {
                                0.0
                            };
                            if dx != 0.0 || dy != 0.0 {
                                controls.light_phaser_norm_x =
                                    (controls.light_phaser_norm_x + dx).clamp(0.0, 1.0);
                                controls.light_phaser_norm_y =
                                    (controls.light_phaser_norm_y + dy).clamp(0.0, 1.0);
                                window.set_light_phaser_norm_x(controls.light_phaser_norm_x);
                                window.set_light_phaser_norm_y(controls.light_phaser_norm_y);
                            }
                        }
                        if let Some(btn) = lp_fire_gp {
                            gp_trigger = snap.is_pressed(btn);
                        }
                    }
                }
                _ => {}
            }
            let frame_h =
                u16::try_from(window.get_frame_source_height().clamp(144, 240)).unwrap_or(192);
            let (hx, hy) = backend::map_surface_coords_to_sms_hardware(
                controls.light_phaser_norm_x,
                controls.light_phaser_norm_y,
                crop_left,
                frame_h,
                lp_cal_x,
                lp_cal_y,
            );
            if gp_trigger {
                controls.light_phaser_trigger_hold_until =
                    Some(Instant::now() + Duration::from_millis(55));
            }
            let trigger_held = controls.light_phaser_mouse_trigger
                || gp_trigger
                || controls
                    .light_phaser_trigger_hold_until
                    .is_some_and(|until| Instant::now() < until);
            SmsLightPhaserInput {
                enabled: true,
                x: hx,
                y: hy,
                trigger: trigger_held,
            }
        } else {
            SmsLightPhaserInput::default()
        };
        if lp_state != controls.last_sent_light_phaser {
            controls.last_sent_light_phaser = lp_state;
            worker.set_light_phaser_input(lp_state);
        }
    } else {
        controls.last_sent_input = combined;
        controls.last_pause_pressed = p1_pause || p2_pause;
    }

    // Apply or clear Sony DualSense R2 adaptive gun-trigger effect cleanly on transitions.
    let desired_r2 = if worker.is_some() && lp_enabled && lp_dualsense_trigger {
        (lp_dualsense_mode, lp_dualsense_strength)
    } else {
        (DualSenseTriggerMode::Off, 0)
    };
    if desired_r2 != controls.dualsense_r2_effect_state {
        if let Some(sdl) = controls.sdl.as_ref() {
            sdl.set_dualsense_r2_trigger_effect(desired_r2.0, desired_r2.1.max(1));
        }
        controls.dualsense_r2_effect_state = desired_r2;
    }

    // Evaluate optional gamepad hotkeys from active P1 gamepad (or first connected pad).
    if let Some(sdl) = controls.sdl.as_ref()
        && let Some(hotkey_dev) = p1_dev.or_else(|| devices.first())
    {
        let prefs = preferences_cell.borrow();
        let dz = prefs
            .gamepad_mapping_for_profile(&hotkey_dev.profile_key())
            .deadzone_percent;
        let hk_modifier = prefs.gamepad_hotkey_modifier;
        let hk_buttons = [
            prefs.gamepad_hotkey_save_state,
            prefs.gamepad_hotkey_load_state,
            prefs.gamepad_hotkey_fast_forward,
            prefs.gamepad_hotkey_rewind,
            prefs.gamepad_hotkey_pause,
            prefs.gamepad_hotkey_reset,
            prefs.gamepad_hotkey_fullscreen,
        ];
        let ra_hardcore = prefs.ra_hardcore;
        drop(prefs);

        if let Some(snap) = sdl.snapshot(hotkey_dev.id, dz) {
            let mod_active = hk_modifier.is_none_or(|m| snap.is_pressed(m));
            let now: [bool; 7] = std::array::from_fn(|i| {
                mod_active && hk_buttons[i].is_some_and(|b| snap.is_pressed(b))
            });
            let prev = controls.last_gp_hotkeys;
            controls.last_gp_hotkeys = now;

            if now[0] && !prev[0] && window.get_session_ready() {
                window.invoke_command_requested("savestate.save".into());
            }
            if now[1] && !prev[1] && window.get_session_ready() && !ra_hardcore {
                window.invoke_command_requested("savestate.load".into());
            }
            if now[2] != prev[2] {
                window.invoke_fast_forward_changed(now[2]);
            }
            if now[3] != prev[3] {
                window.invoke_rewind_changed(now[3]);
            }
            if now[4] && !prev[4] && window.get_session_ready() {
                window.invoke_command_requested("session.pause".into());
            }
            if now[5] && !prev[5] && window.get_session_ready() {
                window.invoke_command_requested("session.reset".into());
            }
            if now[6] && !prev[6] {
                window.invoke_command_requested("view.fullscreen".into());
            }
        }
    }
}

fn apply_shader_to_window_and_presenter(
    window: &MainWindow,
    preferences: &Preferences,
    presenter: &mut WgpuFramePresenter,
) {
    window.set_shader_preset(preferences.shader_preset.clone().into());
    window.set_shader_ntsc_filter(preferences.shader_ntsc_filter);
    window.set_shader_curvature(preferences.shader_curvature);
    window.set_shader_intensity(i32::from(preferences.shader_intensity));
    window.set_shader_hdr_boost(preferences.shader_hdr_boost);
    window.set_shader_hdr_gain(i32::from(preferences.shader_hdr_gain));
    presenter.set_shader_config(preferences.shader_config(), Some(window));
}

fn apply_recent_roms_to_window(window: &MainWindow, preferences: &Preferences) {
    let entry = |idx: usize| -> (String, String) {
        preferences
            .recent_roms
            .get(idx)
            .map(|p| {
                let name = Path::new(p)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(p.as_str())
                    .to_owned();
                (name, p.clone())
            })
            .unwrap_or_default()
    };
    let (n0, p0) = entry(0);
    let (n1, p1) = entry(1);
    let (n2, p2) = entry(2);
    window.set_recent_rom_0_name(n0.into());
    window.set_recent_rom_0_path(p0.into());
    window.set_recent_rom_1_name(n1.into());
    window.set_recent_rom_1_path(p1.into());
    window.set_recent_rom_2_name(n2.into());
    window.set_recent_rom_2_path(p2.into());
}

fn apply_hotkeys_to_window(
    window: &MainWindow,
    preferences: &Preferences,
    capture_action: Option<&str>,
) {
    let label = |b: Option<GamepadButton>| b.map_or("Nenhum", GamepadButton::label);
    window.set_hotkey_save_state(preferences.hotkey_save_state.clone().into());
    window.set_hotkey_load_state(preferences.hotkey_load_state.clone().into());
    window.set_hotkey_pause(preferences.hotkey_pause.clone().into());
    window.set_hotkey_reset(preferences.hotkey_reset.clone().into());
    window.set_hotkey_fullscreen(preferences.hotkey_fullscreen.clone().into());
    window.set_hotkey_mod_save_state(preferences.hotkey_mod_save_state.clone().into());
    window.set_hotkey_mod_load_state(preferences.hotkey_mod_load_state.clone().into());
    window.set_hotkey_mod_fast_forward(preferences.hotkey_mod_fast_forward.clone().into());
    window.set_hotkey_mod_rewind(preferences.hotkey_mod_rewind.clone().into());
    window.set_hotkey_mod_pause(preferences.hotkey_mod_pause.clone().into());
    window.set_hotkey_mod_reset(preferences.hotkey_mod_reset.clone().into());
    window.set_hotkey_mod_fullscreen(preferences.hotkey_mod_fullscreen.clone().into());
    window.set_hotkey_gp_modifier(label(preferences.gamepad_hotkey_modifier).into());
    window.set_hotkey_gp_save_state(label(preferences.gamepad_hotkey_save_state).into());
    window.set_hotkey_gp_load_state(label(preferences.gamepad_hotkey_load_state).into());
    window.set_hotkey_gp_fast_forward(label(preferences.gamepad_hotkey_fast_forward).into());
    window.set_hotkey_gp_rewind(label(preferences.gamepad_hotkey_rewind).into());
    window.set_hotkey_gp_pause(label(preferences.gamepad_hotkey_pause).into());
    window.set_hotkey_gp_reset(label(preferences.gamepad_hotkey_reset).into());
    window.set_hotkey_gp_fullscreen(label(preferences.gamepad_hotkey_fullscreen).into());
    window.set_hotkey_gp_capture_action(capture_action.unwrap_or("").into());
}

fn set_gamepad_hotkey(preferences: &mut Preferences, action: &str, button: Option<GamepadButton>) {
    match action {
        "modifier" => preferences.gamepad_hotkey_modifier = button,
        "save_state" => preferences.gamepad_hotkey_save_state = button,
        "load_state" => preferences.gamepad_hotkey_load_state = button,
        "fast_forward" => preferences.gamepad_hotkey_fast_forward = button,
        "rewind" => preferences.gamepad_hotkey_rewind = button,
        "pause" => preferences.gamepad_hotkey_pause = button,
        "reset" => preferences.gamepad_hotkey_reset = button,
        "fullscreen" => preferences.gamepad_hotkey_fullscreen = button,
        _ => {}
    }
}

fn open_external_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn detect_supported_gpu_apis() -> (bool, bool) {
    sun_sms_presenter::detect_supported_gpu_apis()
}

fn select_graphics_backend(mode: &str) -> Result<&'static str, Box<dyn std::error::Error>> {
    match mode {
        "opengl" => slint::BackendSelector::new()
            .renderer_name("femtovg".into())
            .select()
            .map(|()| "OpenGL (Legado)")
            .map_err(|error| {
                std::io::Error::other(format!(
                    "Slint não conseguiu iniciar OpenGL (Legado): {error}"
                ))
                .into()
            }),
        "dx12" => {
            let mut settings = slint::wgpu_30::WGPUSettings::default();
            settings.backends = slint::wgpu_30::wgpu::Backends::DX12;
            if slint::BackendSelector::new()
                .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Automatic(settings))
                .select()
                .is_ok()
            {
                return Ok("WGPU 30 / DirectX 12");
            }
            select_graphics_backend("opengl")
        }
        _ => {
            let mut settings = slint::wgpu_30::WGPUSettings::default();
            settings.backends = slint::wgpu_30::wgpu::Backends::VULKAN;
            if slint::BackendSelector::new()
                .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Automatic(settings))
                .select()
                .is_ok()
            {
                return Ok("WGPU 30 / Vulkan");
            }
            let mut dx12 = slint::wgpu_30::WGPUSettings::default();
            dx12.backends = slint::wgpu_30::wgpu::Backends::DX12;
            if slint::BackendSelector::new()
                .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Automatic(dx12))
                .select()
                .is_ok()
            {
                return Ok("WGPU 30 / DirectX 12 (fallback)");
            }
            select_graphics_backend("opengl").map(|_| "OpenGL (Legado · fallback)")
        }
    }
}

fn present_desktop_frame_packet(
    window: &MainWindow,
    packet: backend::DesktopFramePacket,
    presenter: &Rc<RefCell<WgpuFramePresenter>>,
    gui_telemetry: &Rc<RefCell<GuiTelemetry>>,
    operational_log: &Rc<RefCell<Option<LogManager>>>,
    config: ObservabilityConfig,
) {
    let mut telemetry = gui_telemetry.borrow_mut();
    let mut submission_rate_hz = 0.0_f64;
    let status_message = match &packet.frame {
        SmsRuntimeCompletedFrame::Mode4(frame) => {
            let frame_index = frame.frame_index();
            let sega_scope_mode = window.get_sega_scope_mode();
            let present_eye = backend::should_present_sega_scope_frame(
                sega_scope_mode.as_str(),
                packet.sega_scope_active,
                packet.sega_scope_eye,
            );
            if packet.light_phaser_detected && !window.get_rom_uses_light_phaser() {
                window.set_rom_uses_light_phaser(true);
            }
            if packet.sega_scope_active {
                let eye_label = match packet.sega_scope_eye {
                    SegaScopeEye::Left => "Esquerdo",
                    SegaScopeEye::Right => "Direito",
                };
                window.set_sega_scope_status(
                    format!("Ativo ($FFF8-$FFFB) · último olho: {eye_label}").into(),
                );
            }
            let present_result = if present_eye {
                presenter.borrow_mut().present_sms_frame(window, frame)
            } else {
                Ok(())
            };
            match present_result {
                Ok(()) => {
                    telemetry.frames_submitted_to_presenter =
                        telemetry.frames_submitted_to_presenter.saturating_add(1);
                    let now = Instant::now();
                    if let Some(previous) = telemetry.last_submission_at {
                        let interval = now.duration_since(previous).as_secs_f64();
                        if interval > 0.0 {
                            submission_rate_hz = 1.0 / interval;
                        }
                    }
                    telemetry.last_submission_at = Some(now);
                    format!(
                        "Frame {frame_index} (Mode4) enviado ao presenter; runtime e vídeo avançaram no mesmo CHRONOS, áudio conforme a política da sessão."
                    )
                }
                Err(error) => {
                    telemetry.presenter_submission_failures =
                        telemetry.presenter_submission_failures.saturating_add(1);
                    format!("Falha ao enviar frame {frame_index} ao presenter: {error}")
                }
            }
        }
        SmsRuntimeCompletedFrame::Unconfigured {
            frame_index,
            unconfigured_lines,
            mode4_lines,
            total_lines,
        } => format!(
            "Frame {frame_index} (Unconfigured): {unconfigured_lines} linhas fora de Mode 4, \
             {mode4_lines} em Mode 4 (total {total_lines}); áudio conforme a política da sessão, sem fabricar pixels."
        ),
    };

    let total_dropped = packet
        .dropped_frames
        .saturating_add(telemetry.presenter_submission_failures);
    window.set_video_counters_text(
        format!(
            "Mode4: {} · Unconfigured: {} · linhas fora Mode4: {} (Mode4: {}, total: {})",
            packet.mode4_frames,
            packet.unconfigured_frames,
            packet.last_unconfigured_lines,
            packet.last_mode4_lines,
            packet.last_total_lines,
        )
        .into(),
    );
    window.set_fps_text(format!("{submission_rate_hz:.1} FPS").into());
    window.set_telemetry_text(
        format!(
            "SUBMIT/s {submission_rate_hz:.1} · worker slice {:.2} ms · backend frame {} ms · integrated {} ms · gerados {} (M4 {} / Uncfg {}) · submetidos {} (display=N/A) · descartados {} · PSG {}/{} · PCM accepted {} · endpoint written {} · dropped {} · underruns {} · overflows {}",
            packet.emulation_time.as_secs_f64() * 1000.0,
            format_optional_ms(packet.backend_frame_time_ns),
            format_optional_ms(packet.integrated_frame_time_ns),
            packet.produced_frames,
            packet.mode4_frames,
            packet.unconfigured_frames,
            telemetry.frames_submitted_to_presenter,
            total_dropped,
            packet.audio.psg_samples_captured,
            packet.audio.psg_samples_consumed,
            packet.audio.pcm_frames_delivered,
            packet.sink.rendered_frames,
            packet.audio.pcm_frames_dropped,
            packet.sink.underrun_frames,
            packet.sink.overflow_frames,
        )
        .into(),
    );
    window.set_audio_status(
        format!(
            "PSG → WASAPI ({:?}) · capturados {} · DSP {} · PCM aceitos {} · endpoint escritos {} · descartados {} · fila {} · underruns {} · overflows {}",
            packet.sink.status,
            packet.audio.psg_samples_captured,
            packet.audio.psg_samples_consumed,
            packet.audio.pcm_frames_delivered,
            packet.sink.rendered_frames,
            packet.audio.pcm_frames_dropped,
            packet.sink.queued_frames,
            packet.sink.underrun_frames,
            packet.sink.overflow_frames,
        )
        .into(),
    );
    window.set_status_text(status_message.into());

    telemetry.deadline_misses = packet.deadline_misses;
    let mut current_profile = packet.profile;
    current_profile.merge(&presenter.borrow().profile_snapshot());
    let current_machine = packet.machine_performance;
    let current_runtime = packet.runtime_performance;
    let current_audio = packet.audio;
    let current_sink = packet.sink;
    telemetry.latest_profile = current_profile;
    telemetry.latest_machine = current_machine;
    telemetry.latest_runtime = current_runtime;
    telemetry.latest_audio = current_audio;
    telemetry.latest_sink = current_sink;
    telemetry.latest_emulation_time = packet.emulation_time;
    telemetry.latest_backend_frame_time_ns = packet.backend_frame_time_ns;
    telemetry.latest_integrated_frame_time_ns = packet.integrated_frame_time_ns;

    let now = Instant::now();
    if let Some(previous_report) = telemetry.last_reported_at {
        let interval = now.duration_since(previous_report);
        if interval >= config.interval {
            let profile_delta = current_profile.delta_since(&telemetry.previous_profile);
            let machine_delta = delta_machine_counters(current_machine, telemetry.previous_machine);
            let runtime_delta = delta_runtime_counters(current_runtime, telemetry.previous_runtime);
            let audio_delta = delta_audio_counters(current_audio, telemetry.previous_audio);
            let sink_delta = delta_sink_stats(current_sink, telemetry.previous_sink);
            let produced_delta = packet
                .produced_frames
                .saturating_sub(telemetry.previous_produced_frames);
            let submitted_delta = telemetry
                .frames_submitted_to_presenter
                .saturating_sub(telemetry.previous_submitted_frames);
            let dropped_delta = total_dropped.saturating_sub(telemetry.previous_dropped_frames);
            let deadline_delta = telemetry
                .deadline_misses
                .saturating_sub(telemetry.previous_deadline_misses);
            if let Some(log) = operational_log.borrow().as_ref() {
                let active_machine = if window.get_is_game_gear() {
                    "GAMEGEAR"
                } else if window.get_is_sg1000() {
                    "SG1000"
                } else {
                    "SMS"
                };
                log.update_session_context(
                    1,
                    active_machine,
                    window.get_rom_path().as_str(),
                    packet.produced_frames,
                );
                let level = log.level();
                if level != MonitoringLevel::Zero {
                    let severity = if sink_delta.underrun_frames > 0 || deadline_delta > 0 {
                        LogSeverity::Warn
                    } else if level == MonitoringLevel::Full {
                        LogSeverity::Debug
                    } else {
                        LogSeverity::Info
                    };
                    let summary = operational_summary(OperationalSummaryInput {
                        config,
                        elapsed: interval,
                        profile: &profile_delta,
                        machine: machine_delta,
                        runtime: runtime_delta,
                        audio: audio_delta,
                        sink: sink_delta,
                        chronos_ticks: packet.chronos_ticks,
                        pending_psg_samples: packet.pending_psg_samples,
                        pending_bus_transaction: packet.pending_bus_transaction,
                        produced_frames: produced_delta,
                        submitted_frames: submitted_delta,
                        dropped_frames: dropped_delta,
                        deadline_misses: telemetry.deadline_misses,
                        interval_deadline_misses: deadline_delta,
                    });
                    log.record(
                        severity,
                        LogSubsystem::Session,
                        active_machine,
                        Some(packet.produced_frames),
                        Some(packet.chronos_ticks.min(u128::from(u64::MAX)) as u64),
                        "PERIODIC_SUMMARY",
                        summary,
                        format!(
                            "underruns_delta={} overflows_delta={} dropped_frames={}",
                            sink_delta.underrun_frames, sink_delta.overflow_frames, dropped_delta
                        ),
                    );
                }
                sync_diagnostics_log_ui(window, log);
            }
            telemetry.previous_profile = current_profile;
            telemetry.previous_machine = current_machine;
            telemetry.previous_runtime = current_runtime;
            telemetry.previous_audio = current_audio;
            telemetry.previous_sink = current_sink;
            telemetry.previous_produced_frames = packet.produced_frames;
            telemetry.previous_submitted_frames = telemetry.frames_submitted_to_presenter;
            telemetry.previous_dropped_frames = total_dropped;
            telemetry.previous_deadline_misses = telemetry.deadline_misses;
            telemetry.last_reported_at = Some(now);
        }
    } else {
        telemetry.last_reported_at = Some(now);
        telemetry.previous_profile = current_profile;
        telemetry.previous_machine = current_machine;
        telemetry.previous_runtime = current_runtime;
        telemetry.previous_audio = current_audio;
        telemetry.previous_sink = current_sink;
        telemetry.previous_produced_frames = packet.produced_frames;
        telemetry.previous_submitted_frames = telemetry.frames_submitted_to_presenter;
        telemetry.previous_dropped_frames = total_dropped;
        telemetry.previous_deadline_misses = telemetry.deadline_misses;
    }
}

fn sync_diagnostics_log_ui(window: &MainWindow, log: &LogManager) {
    let snap = log.status_snapshot();
    window.set_monitoring_level(snap.level.as_key().into());
    window.set_logs_directory(snap.directory.display().to_string().into());
    let worker_state = if !snap.worker_running {
        "Encerrado"
    } else if snap.level == MonitoringLevel::Zero {
        "Ativo (modo Zero — somente panic)"
    } else {
        "Ativo (assíncrono em RAM)"
    };
    window.set_logs_worker_state(worker_state.into());
    window.set_logs_ram_summary(
        format!(
            "{} / {} eventos ({} registrados)",
            snap.stored_in_ram, snap.ram_capacity, snap.total_recorded
        )
        .into(),
    );
    window.set_logs_dropped_count(snap.dropped_events as i32);
    window.set_logs_file_count(snap.sun_log_file_count as i32);
    let last_persisted = snap
        .last_persisted_path
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Em RAM (será persistido ao encerrar)".to_owned());
    window.set_logs_last_persisted(last_persisted.into());
    let last_error = snap.last_error.unwrap_or_else(|| "Nenhum erro".to_owned());
    window.set_logs_last_error(last_error.into());
}

/// Return true if either a ROM is loaded or a valid catalog BIOS is ready to boot.
fn can_start_from_state(
    window: &MainWindow,
    preferences: &Preferences,
    entries: &Arc<Mutex<Vec<SmsFirmwareScanEntry>>>,
) -> bool {
    if !window.get_rom_path().is_empty() {
        return true;
    }
    if preferences.firmware_boot_mode != "selected_firmware" {
        return false;
    }
    let console = preferences.firmware_console.as_str();
    let region = preferences.firmware_region.as_str();
    let (Some(id), Some(path)) = (
        preferences.selected_firmware(console, region),
        preferences.selected_firmware_path(console, region),
    ) else {
        return false;
    };
    entries
        .lock()
        .is_ok_and(|scanned| resolve_selected_firmware_boot_mode(id, path, &scanned).is_ok())
}

/// Return whether the selected console model is supported by the SMS runtime profiles.
#[cfg_attr(not(test), allow(dead_code))]
fn supports_current_runtime_console(console_label: &str) -> bool {
    matches!(
        console_label,
        "Master System I (SMS1)" | "Master System II (SMS2)" | "Samsung Gam*Boy II"
    )
}

fn select_media(
    window: &MainWindow,
    loaded_media: &Rc<RefCell<Option<SmsRuntimeMedia>>>,
    path: &Path,
) {
    match load_rom_with_extension_hint(path) {
        Ok((media, ext)) => {
            let display_path = media.source().to_string_lossy().into_owned();
            let size_bytes = media.size_bytes();
            let sha256 = media.sha256_hex();
            let header = media.header();
            *loaded_media.borrow_mut() = Some(media);
            let is_lp_rom = ext != "gg"
                && !matches!(ext.as_str(), "sg" | "sc")
                && backend::is_light_phaser_sms_rom(&display_path);
            window.set_rom_path(display_path.into());
            window.set_rom_uses_light_phaser(is_lp_rom);
            window.set_has_media(true);
            window.set_can_start(true);
            if ext == "gg" {
                window.set_selected_system("Game Gear".into());
                window.set_is_sg1000(false);
                window.set_is_game_gear(true);
            } else if matches!(ext.as_str(), "sg" | "sc") {
                window.set_selected_system("SG-1000".into());
                window.set_is_sg1000(true);
                window.set_is_game_gear(false);
                if window.get_active_config_section() == "firmware" {
                    window.set_active_config_section("system".into());
                }
            } else if ext == "sms"
                && (window.get_selected_system() == "SG-1000"
                    || window.get_selected_system() == "Game Gear")
            {
                window.set_selected_system("Master System · SMS1".into());
                window.set_is_sg1000(false);
                window.set_is_game_gear(false);
            }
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
                    "ROM carregada em memória: {size_bytes} bytes · SHA-256 {sha256} · {header_status}. Início requer firmware selecionado e revalidado ou bypass de compatibilidade escolhido explicitamente; mapper/I/O não admitidos continuam fail-closed."
                )
                .into(),
            );
        }
        Err(error) => window.set_status_text(format!("Seleção não alterada: {error}").into()),
    }
}

fn active_system_key(window: &MainWindow) -> &'static str {
    if window.get_is_game_gear() {
        "gg"
    } else if window.get_is_sg1000() {
        "sg1000"
    } else {
        "sms"
    }
}

/// Apply persisted logical key labels for the active system to the live Slint key-code properties.
fn apply_keyboard_mapping(window: &MainWindow, preferences: &Preferences) {
    let [up, down, left, right, b1, b2, pause] =
        preferences.keyboard_bindings_for_system(active_system_key(window));
    window.set_input_key_up(up.into());
    window.set_input_key_down(down.into());
    window.set_input_key_left(left.into());
    window.set_input_key_right(right.into());
    window.set_input_key_button_1(b1.into());
    window.set_input_key_button_2(b2.into());
    window.set_input_key_pause(pause.into());
}

fn update_aspect(window: &MainWindow, preferences: &Rc<RefCell<Preferences>>, aspect: &str) {
    window.set_aspect_ratio(aspect.into());
    preferences.borrow_mut().aspect_ratio = aspect.to_owned();
    if let Err(error) = preferences.borrow().save() {
        window.set_status_text(format!("Preferência não salva: {error}").into());
    }
}

struct RaUiState {
    manager: RaManager,
    logged_in: bool,
    username: String,
    score: u64,
    softcore_score: u64,
    game: Option<sun_retroachievements::RaGameInfo>,
    hud_expires_at: Option<Instant>,
    top_hud_expires_at: Option<Instant>,
}

impl RaUiState {
    fn new() -> Self {
        Self {
            manager: RaManager::start(),
            logged_in: false,
            username: String::new(),
            score: 0,
            softcore_score: 0,
            game: None,
            hud_expires_at: None,
            top_hud_expires_at: None,
        }
    }
}

fn enhancements_from_preferences(prefs: &Preferences) -> EmulationEnhancementsConfig {
    EmulationEnhancementsConfig {
        fast_forward_speed: prefs.fast_forward_speed,
        rewind_enabled: prefs.rewind_enabled,
        rewind_seconds: prefs.rewind_seconds,
        run_ahead_frames: prefs.run_ahead_frames,
        ra_hardcore: prefs.ra_enabled && prefs.ra_hardcore,
    }
}

fn apply_enhancements_to_window(window: &MainWindow, prefs: &Preferences) {
    window.set_save_state_slot(i32::from(prefs.save_state_slot));
    window.set_fast_forward_key(prefs.fast_forward_key.clone().into());
    window.set_fast_forward_speed(i32::from(prefs.fast_forward_speed));
    window.set_rewind_enabled(prefs.rewind_enabled);
    window.set_rewind_seconds(i32::from(prefs.rewind_seconds));
    window.set_rewind_key(prefs.rewind_key.clone().into());
    window.set_run_ahead_frames(i32::from(prefs.run_ahead_frames));
    window.set_ra_enabled(prefs.ra_enabled);
    window.set_ra_hardcore(prefs.ra_hardcore);
    window.set_ra_hud_notifications(prefs.ra_hud_notifications);
}

fn sync_ra_achievements_to_window(window: &MainWindow, ra: &RaUiState) {
    if let Some(game) = &ra.game {
        let unlocked = game
            .achievements
            .iter()
            .filter(|a| a.unlocked_softcore || a.unlocked_hardcore)
            .count();
        let total = game.achievements.len();
        window.set_ra_game_title(game.title.clone().into());
        window.set_ra_game_summary(
            format!("Suporte confirmado · {unlocked}/{total} conquistas obtidas").into(),
        );
        let rows: Vec<RaAchievementRow> = game
            .achievements
            .iter()
            .map(|a| RaAchievementRow {
                title: a.title.clone().into(),
                description: a.description.clone().into(),
                points: i32::try_from(a.points).unwrap_or(0),
                unlocked: a.unlocked_softcore || a.unlocked_hardcore,
                hardcore: a.unlocked_hardcore,
            })
            .collect();
        window.set_ra_achievements(ModelRc::new(VecModel::from(rows)));
    } else {
        window.set_ra_game_title("".into());
        window.set_ra_achievements(ModelRc::new(VecModel::from(Vec::<RaAchievementRow>::new())));
    }
}

fn show_ra_hud(
    window: &MainWindow,
    ra: &mut RaUiState,
    prefs: &Preferences,
    title: String,
    detail: String,
    is_achievement: bool,
) {
    if !prefs.ra_enabled || !prefs.ra_hud_notifications {
        return;
    }
    window.set_ra_hud_title(title.into());
    window.set_ra_hud_detail(detail.into());
    window.set_ra_hud_is_achievement(is_achievement);
    ra.hud_expires_at = Some(Instant::now() + Duration::from_secs(6));
}

fn poll_ra_events(
    window: &MainWindow,
    ra_state: &Rc<RefCell<RaUiState>>,
    preferences: &Rc<RefCell<Preferences>>,
    worker: Option<&SmsDesktopWorker>,
) {
    let now = Instant::now();
    {
        let mut ra = ra_state.borrow_mut();
        if let Some(exp) = ra.hud_expires_at
            && now >= exp
        {
            ra.hud_expires_at = None;
            window.set_ra_hud_title("".into());
            window.set_ra_hud_detail("".into());
        }
        if let Some(exp) = ra.top_hud_expires_at
            && now >= exp
        {
            ra.top_hud_expires_at = None;
            window.set_hud_notice("".into());
        }
    }

    loop {
        let next = ra_state.borrow().manager.try_recv();
        let Ok(event) = next else {
            break;
        };
        match event {
            RaEvent::LoginSucceeded {
                username,
                score,
                softcore_score,
                from_saved_credentials,
            } => {
                let mut ra = ra_state.borrow_mut();
                ra.logged_in = true;
                ra.username = username.clone();
                ra.score = score;
                ra.softcore_score = softcore_score;
                window.set_ra_logged_in(true);
                window.set_ra_username(username.clone().into());
                window.set_ra_status_text(
                    format!("Conectado · {score} pts Hardcore · {softcore_score} pts Softcore")
                        .into(),
                );
                let prefs = preferences.borrow();
                if !from_saved_credentials {
                    show_ra_hud(
                        window,
                        &mut ra,
                        &prefs,
                        format!("RetroAchievements · Bem-vindo, {username}"),
                        format!("{score} pts Hardcore · {softcore_score} pts Softcore"),
                        false,
                    );
                }
                if prefs.ra_enabled && worker.is_some() {
                    let rom_path = window.get_rom_path();
                    if !rom_path.is_empty()
                        && let Ok((loaded, _)) =
                            load_rom_with_extension_hint(Path::new(rom_path.as_str()))
                    {
                        ra.manager.identify_rom(
                            PathBuf::from(rom_path.as_str()),
                            loaded.rom_bytes().to_vec(),
                            prefs.ra_hardcore,
                        );
                    }
                }
            }
            RaEvent::LoginFailed(err) => {
                let mut ra = ra_state.borrow_mut();
                ra.logged_in = false;
                window.set_ra_logged_in(false);
                window.set_ra_status_text(format!("Falha no login: {err}").into());
            }
            RaEvent::LoggedOut => {
                let mut ra = ra_state.borrow_mut();
                ra.logged_in = false;
                ra.username.clear();
                ra.game = None;
                window.set_ra_logged_in(false);
                window.set_ra_username("".into());
                window.set_ra_status_text("Desconectado · credenciais removidas".into());
                window.set_ra_game_summary("Nenhum jogo carregado".into());
                sync_ra_achievements_to_window(window, &ra);
            }
            RaEvent::GameIdentified {
                game,
                evaluator,
                hardcore,
            } => {
                let unlocked = game
                    .achievements
                    .iter()
                    .filter(|a| a.unlocked_softcore || a.unlocked_hardcore)
                    .count();
                let total = game.achievements.len();
                let title = game.title.clone();
                let mode_tag = if hardcore { "Hardcore" } else { "Softcore" };
                if let Some(worker) = worker {
                    worker.set_ra_evaluator(Some(evaluator));
                }
                let mut ra = ra_state.borrow_mut();
                ra.game = Some(game);
                sync_ra_achievements_to_window(window, &ra);
                show_ra_hud(
                    window,
                    &mut ra,
                    &preferences.borrow(),
                    format!("RetroAchievements · {title}"),
                    format!("Suportado · {unlocked}/{total} conquistas · Modo {mode_tag}"),
                    false,
                );
            }
            RaEvent::GameUnsupported { md5 } => {
                if let Some(worker) = worker {
                    worker.set_ra_evaluator(None);
                }
                let mut ra = ra_state.borrow_mut();
                ra.game = None;
                sync_ra_achievements_to_window(window, &ra);
                window.set_ra_game_summary(
                    format!("Jogo sem suporte no RetroAchievements (MD5 {md5})").into(),
                );
                show_ra_hud(
                    window,
                    &mut ra,
                    &preferences.borrow(),
                    "RetroAchievements · Jogo sem suporte".to_owned(),
                    format!("Hash MD5 {md5} não possui conjunto de conquistas"),
                    false,
                );
            }
            RaEvent::GameLookupFailed(err) => {
                let mut ra = ra_state.borrow_mut();
                ra.game = None;
                sync_ra_achievements_to_window(window, &ra);
                window.set_ra_game_summary(format!("Falha ao consultar RA: {err}").into());
            }
            RaEvent::GameCleared => {
                let mut ra = ra_state.borrow_mut();
                ra.game = None;
                sync_ra_achievements_to_window(window, &ra);
                window.set_ra_game_summary("Nenhum jogo carregado".into());
            }
            RaEvent::AwardConfirmed {
                title,
                points,
                hardcore,
            } => {
                let mut ra = ra_state.borrow_mut();
                if hardcore {
                    ra.score = ra.score.saturating_add(u64::from(points));
                } else {
                    ra.softcore_score = ra.softcore_score.saturating_add(u64::from(points));
                }
                window.set_ra_status_text(
                    format!(
                        "Conectado · {} pts Hardcore · {} pts Softcore",
                        ra.score, ra.softcore_score
                    )
                    .into(),
                );
                window.set_status_text(
                    format!("RetroAchievements: conquista '{title}' (+{points} pts) registrada.")
                        .into(),
                );
            }
            RaEvent::AwardFailed { title, error } => {
                window.set_status_text(
                    format!("RetroAchievements: falha ao enviar '{title}': {error}").into(),
                );
            }
        }
    }
}

#[cfg(test)]
mod runtime_profile_gate_tests {
    use super::{profile_bottleneck, supports_current_runtime_console};
    use sun_performance::{ProfileMetric, ProfileRecorder, ProfileSnapshot};

    #[test]
    fn sms1_runtime_gate_does_not_depend_on_firmware_region() {
        // The region selector is intentionally absent from this predicate:
        // BIOS territory and the admitted software timing profile are distinct.
        assert!(supports_current_runtime_console("Master System I (SMS1)"));
    }

    #[test]
    fn controlled_component_cost_identifies_the_measured_bottleneck() {
        let mut recorder = ProfileRecorder::new(true);
        recorder.record_ns(ProfileMetric::Z80, 50);
        recorder.record_ns(ProfileMetric::BusMemory, 300);
        // Inclusive frame totals must not displace exclusive component costs.
        recorder.record_ns(ProfileMetric::BackendFrame, 10_000);

        let diagnosis = profile_bottleneck(&recorder.snapshot());
        assert!(diagnosis.contains("BUS/MEM"));
    }

    #[test]
    fn missing_component_spans_are_reported_as_insufficient_evidence() {
        assert_eq!(
            profile_bottleneck(&ProfileSnapshot::default()),
            "dados insuficientes"
        );
    }

    #[test]
    fn supported_and_unknown_console_models_are_classified_explicitly() {
        assert!(supports_current_runtime_console("Master System I (SMS1)"));
        assert!(supports_current_runtime_console("Master System II (SMS2)"));
        assert!(supports_current_runtime_console("Samsung Gam*Boy II"));
        assert!(!supports_current_runtime_console("Automático"));
    }
}
