#![deny(unsafe_code)]

mod backend;
mod commands;
mod input;
mod media;
mod preferences;

use std::{
    cell::RefCell,
    rc::Rc,
};

use backend::BackendCapabilities;
use commands::CommandId;
use input::KeyboardInput;
use media::inspect_rom;
use preferences::Preferences;
use rfd::FileDialog;
use slint::ComponentHandle;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MainWindow::new()?;
    let preferences = Rc::new(RefCell::new(Preferences::load()));
    let keyboard = Rc::new(RefCell::new(KeyboardInput::default()));
    let backend = BackendCapabilities::unavailable();

    window.set_aspect_ratio(preferences.borrow().aspect_ratio.clone().into());
    window.set_show_fps(preferences.borrow().show_fps);
    window.set_recent_roms_text(
        if preferences.borrow().recent_roms.is_empty() {
            "Nenhuma ROM recente".to_owned()
        } else {
            preferences.borrow().recent_roms.join("\n")
        }
        .into(),
    );
    window.set_backend_status(backend.status().into());
    window.set_session_ready(backend.sms_session);
    window.set_status_text("Interface pronta. O runtime SMS ainda não está conectado.".into());
    window.set_input_status(keyboard.borrow().status_line().into());

    let weak_window = window.as_weak();
    let command_preferences = Rc::clone(&preferences);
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
                    .add_filter("ROM Sega Master System", &["sms", "bin"])
                    .pick_file()
                {
                    match inspect_rom(&path) {
                        Ok(selection) => {
                            let display_path = selection.path.to_string_lossy().into_owned();
                            let mut preferences = command_preferences.borrow_mut();
                            preferences.add_recent(display_path.clone());
                            let save_result = preferences.save();
                            window.set_rom_path(display_path.clone().into());
                            window.set_has_media(true);
                            window.set_recent_roms_text(preferences.recent_roms.join("\n").into());
                            let status = match save_result {
                                Ok(()) => format!(
                                    "ROM selecionada ({} bytes). Execução indisponível até integração do runtime SMS.",
                                    selection.size_bytes
                                ),
                                Err(error) => format!(
                                    "ROM selecionada ({} bytes), mas o histórico não foi salvo: {error}",
                                    selection.size_bytes
                                ),
                            };
                            window.set_status_text(status.into());
                        }
                        Err(error) => window.set_status_text(error.to_string().into()),
                    }
                }
            }
            CommandId::Quit => slint::quit_event_loop().unwrap_or(()),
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
                window.set_status_text(
                    "Comando bloqueado: não existe sessão SMS executável conectada.".into(),
                );
            }
            CommandId::OpenLibrary => window.set_current_page("library".into()),
            CommandId::OpenSettings => window.set_current_page("settings".into()),
            CommandId::OpenControls => window.set_current_page("controls".into()),
            CommandId::OpenDiagnostics => window.set_current_page("diagnostics".into()),
        }
    });

    let weak_window = window.as_weak();
    window.on_page_requested(move |page| {
        if let Some(window) = weak_window.upgrade() {
            let page = match page.as_str() {
                "library" | "settings" | "controls" | "diagnostics" => page,
                _ => "library".into(),
            };
            window.set_current_page(page);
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
