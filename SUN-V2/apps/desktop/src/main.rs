#![deny(unsafe_code)]

mod backend;
mod commands;
#[cfg(windows)]
mod gamepad;
mod input;
mod media;
mod preferences;

use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
};

use backend::BackendCapabilities;
use commands::CommandId;
use input::InputState;
use media::{RomSelection, inspect_rom};
use preferences::Preferences;
use rfd::FileDialog;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use slint::{Timer, TimerMode};

#[cfg(windows)]
use gamepad::GamepadHost;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MainWindow::new()?;
    let preferences = Rc::new(RefCell::new(Preferences::load()));
    let input = Rc::new(RefCell::new(InputState::default()));
    let current_media = Rc::new(RefCell::new(None::<RomSelection>));
    let backend = BackendCapabilities::unavailable();

    window.set_aspect_ratio(preferences.borrow().aspect_ratio.clone().into());
    window.set_show_fps(preferences.borrow().show_fps);
    window.set_recent_roms(recent_roms_model(&preferences.borrow()));
    window.set_backend_status(backend.status().into());
    window.set_session_ready(backend.sms_session);
    window.set_status_text("Interface pronta. O runtime SMS ainda não está conectado.".into());
    window.set_input_status(input.borrow().status_line().into());
    window.set_gamepad_status("Inicializando SDL3…".into());

    let weak_window = window.as_weak();
    let command_preferences = Rc::clone(&preferences);
    let command_media = Rc::clone(&current_media);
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
                    .set_title("Abrir ROM do Master System")
                    .add_filter("ROMs Sega 8-bit", &["sms", "bin", "zip"])
                    .pick_file()
                {
                    select_media(&window, &command_preferences, &command_media, path);
                }
            }
            CommandId::CloseMedia => close_media(&window, &command_media),
            CommandId::Quit => {
                if let Err(error) = slint::quit_event_loop() {
                    window.set_status_text(format!("Não foi possível encerrar: {error}").into());
                }
            }
            CommandId::CloseMenu => window.set_active_menu("none".into()),
            CommandId::SelectSms1 => {
                window.set_selected_system("Master System · SMS1".into());
                window.set_status_text("Perfil SMS1 selecionado; runtime ainda indisponível.".into());
            }
            CommandId::Aspect4x3 => update_aspect(&window, &command_preferences, "4:3"),
            CommandId::Aspect1x1 => update_aspect(&window, &command_preferences, "1:1"),
            CommandId::Aspect16x9 => update_aspect(&window, &command_preferences, "16:9"),
            CommandId::ToggleFullscreen => {
                let fullscreen = !window.window().is_fullscreen();
                window.window().set_fullscreen(fullscreen);
            }
            CommandId::ToggleFps => {
                let enabled = !window.get_show_fps();
                update_fps(&window, &command_preferences, enabled);
            }
            CommandId::EnableFps => update_fps(&window, &command_preferences, true),
            CommandId::DisableFps => update_fps(&window, &command_preferences, false),
            CommandId::Start
            | CommandId::Pause
            | CommandId::Stop
            | CommandId::Reset
            | CommandId::StepFrame => {
                let message = if command_media.borrow().is_some() {
                    "ROM preparada no host, mas não há sessão SMS executável conectada."
                } else {
                    "Nenhuma ROM selecionada e nenhum runtime SMS executável conectado."
                };
                window.set_status_text(message.into());
            }
            CommandId::OpenLibrary => window.set_current_page("library".into()),
            CommandId::OpenSettings => window.set_current_page("settings".into()),
            CommandId::OpenControls => window.set_current_page("controls".into()),
            CommandId::OpenDiagnostics => window.set_current_page("diagnostics".into()),
        }
    });

    let weak_window = window.as_weak();
    let recent_preferences = Rc::clone(&preferences);
    let recent_media = Rc::clone(&current_media);
    window.on_recent_rom_selected(move |path| {
        if let Some(window) = weak_window.upgrade() {
            select_media(
                &window,
                &recent_preferences,
                &recent_media,
                PathBuf::from(path.as_str()),
            );
        }
    });

    let weak_window = window.as_weak();
    window.on_page_requested(move |page| {
        if let Some(window) = weak_window.upgrade() {
            let page = match page.as_str() {
                "library" => "library",
                "settings" => "settings",
                "controls" => "controls",
                "diagnostics" => "diagnostics",
                _ => "library",
            };
            window.set_current_page(page.into());
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&input);
    window.on_key_pressed(move |action| {
        input_state.borrow_mut().set_keyboard(action.as_str(), true);
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&input);
    window.on_key_released(move |action| {
        input_state.borrow_mut().set_keyboard(action.as_str(), false);
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    let focus_input = Rc::clone(&input);
    window.on_focus_lost(move || {
        focus_input.borrow_mut().release_keyboard();
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(focus_input.borrow().status_line().into());
        }
    });

    #[cfg(windows)]
    let _gamepad_timer = {
        let timer = Timer::default();
        match GamepadHost::new() {
            Ok(host) => {
                let host = Rc::new(RefCell::new(host));
                let weak_window = window.as_weak();
                let input_state = Rc::clone(&input);
                let last_status = Rc::new(RefCell::new(String::new()));
                timer.start(
                    TimerMode::Repeated,
                    Duration::from_millis(16),
                    move || {
                        let sample = host.borrow_mut().poll();
                        let input_changed = input_state.borrow_mut().set_gamepads(sample.players);
                        let status_changed = {
                            let mut previous = last_status.borrow_mut();
                            if *previous == sample.status {
                                false
                            } else {
                                *previous = sample.status.clone();
                                true
                            }
                        };

                        if let Some(window) = weak_window.upgrade() {
                            if status_changed {
                                window.set_gamepad_status(sample.status.into());
                            }
                            if input_changed {
                                window.set_input_status(input_state.borrow().status_line().into());
                            }
                        }
                    },
                );
            }
            Err(error) => {
                window.set_gamepad_status(format!("SDL3 indisponível: {error}").into());
            }
        }
        timer
    };

    #[cfg(not(windows))]
    window.set_gamepad_status("Gamepad SDL3 habilitado somente no host Windows nesta versão.".into());

    window.run()?;
    Ok(())
}

fn recent_roms_model(preferences: &Preferences) -> ModelRc<SharedString> {
    let items = preferences
        .recent_roms
        .iter()
        .take(5)
        .map(|path| SharedString::from(path.as_str()))
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(items))
}

fn select_media(
    window: &MainWindow,
    preferences: &Rc<RefCell<Preferences>>,
    current_media: &Rc<RefCell<Option<RomSelection>>>,
    path: PathBuf,
) {
    match inspect_rom(&path) {
        Ok(selection) => {
            let display_path = selection.path.to_string_lossy().into_owned();
            let size_bytes = selection.size_bytes();
            *current_media.borrow_mut() = Some(selection);

            let mut preferences = preferences.borrow_mut();
            preferences.add_recent(display_path.clone());
            let save_result = preferences.save();

            window.set_rom_path(display_path.clone().into());
            window.set_media_size_text(format!("{size_bytes} bytes").into());
            window.set_has_media(true);
            window.set_recent_roms(recent_roms_model(&preferences));

            let status = match save_result {
                Ok(()) => format!(
                    "Imagem selecionada e mantida no host ({size_bytes} bytes). Execução depende do runtime SMS."
                ),
                Err(error) => format!(
                    "Imagem selecionada ({size_bytes} bytes), mas o histórico não foi salvo: {error}"
                ),
            };
            window.set_status_text(status.into());
        }
        Err(error) => window.set_status_text(error.to_string().into()),
    }
}

fn close_media(window: &MainWindow, current_media: &Rc<RefCell<Option<RomSelection>>>) {
    if current_media.borrow().is_none() {
        window.set_status_text("Não há mídia aberta.".into());
        return;
    }

    *current_media.borrow_mut() = None;
    window.set_rom_path("".into());
    window.set_media_size_text("".into());
    window.set_has_media(false);
    window.set_status_text("Mídia fechada. O histórico recente foi preservado.".into());
}

fn update_aspect(window: &MainWindow, preferences: &Rc<RefCell<Preferences>>, aspect: &str) {
    window.set_aspect_ratio(aspect.into());
    preferences.borrow_mut().aspect_ratio = aspect.to_owned();
    if let Err(error) = preferences.borrow().save() {
        window.set_status_text(format!("Preferência não salva: {error}").into());
    }
}

fn update_fps(window: &MainWindow, preferences: &Rc<RefCell<Preferences>>, enabled: bool) {
    window.set_show_fps(enabled);
    preferences.borrow_mut().show_fps = enabled;
    if let Err(error) = preferences.borrow().save() {
        window.set_status_text(format!("Preferência não salva: {error}").into());
    }
}
