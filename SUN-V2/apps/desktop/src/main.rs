#![deny(unsafe_code)]

mod backend;
mod commands;
#[cfg(windows)]
mod gamepad;
mod input;
mod media;
mod preferences;

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

use backend::BackendCapabilities;
use commands::CommandId;
use input::{InputState, KeyboardBindings};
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
    let initial_bindings = preferences.borrow().keyboard_bindings.clone();
    let input = Rc::new(RefCell::new(InputState::with_bindings(initial_bindings.clone())));
    let capture_action = Rc::new(RefCell::new(None::<String>));
    let window_focused = Rc::new(Cell::new(false));
    let current_media = Rc::new(RefCell::new(None::<RomSelection>));
    let backend = BackendCapabilities::unavailable();

    window.set_aspect_ratio(preferences.borrow().aspect_ratio.clone().into());
    window.set_show_fps(preferences.borrow().show_fps);
    window.set_recent_roms(recent_roms_model(&preferences.borrow()));
    window.set_backend_status(backend.status().into());
    window.set_session_ready(backend.sms_session);
    window.set_status_text("Interface pronta. O runtime SMS ainda não está conectado.".into());
    window.set_input_status(input.borrow().status_line().into());
    set_keyboard_labels(&window, &initial_bindings);
    window.set_capture_prompt("Selecione uma ação e pressione a nova tecla. Esc cancela.".into());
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
    let page_capture = Rc::clone(&capture_action);
    window.on_page_requested(move |page| {
        let capture_cancelled = page_capture.borrow_mut().take().is_some();
        if let Some(window) = weak_window.upgrade() {
            if capture_cancelled {
                window.set_capture_prompt("Captura cancelada ao sair da página de controles.".into());
            }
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
    let capture_state = Rc::clone(&capture_action);
    window.on_capture_key_requested(move |action| {
        *capture_state.borrow_mut() = Some(action.to_string());
        if let Some(window) = weak_window.upgrade() {
            window.set_capture_prompt(
                format!("Pressione a nova tecla para {action}. Esc cancela.").into(),
            );
            window.set_status_text(format!("Aguardando tecla para {action}.").into());
        }
    });

    let weak_window = window.as_weak();
    let reset_capture = Rc::clone(&capture_action);
    let reset_input = Rc::clone(&input);
    let reset_preferences = Rc::clone(&preferences);
    window.on_restore_keyboard_defaults_requested(move || {
        *reset_capture.borrow_mut() = None;
        let bindings = KeyboardBindings::default();
        reset_input
            .borrow_mut()
            .set_keyboard_bindings(bindings.clone());
        let mut preferences = reset_preferences.borrow_mut();
        preferences.keyboard_bindings = bindings.clone();
        let save_result = preferences.save();

        if let Some(window) = weak_window.upgrade() {
            set_keyboard_labels(&window, &bindings);
            window.set_capture_prompt("Padrões restaurados. Selecione uma ação para remapear.".into());
            window.set_input_status(reset_input.borrow().status_line().into());
            let status = match save_result {
                Ok(()) => "Mapeamento padrão restaurado e salvo.",
                Err(_) => "Mapeamento padrão restaurado em memória, mas não foi possível salvar.",
            };
            window.set_status_text(status.into());
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&input);
    let capture_state = Rc::clone(&capture_action);
    let key_preferences = Rc::clone(&preferences);
    window.on_key_pressed(move |raw_key| {
        let key = raw_key.to_string();
        let pending_action = capture_state.borrow().clone();
        if let Some(action) = pending_action {
            if key.eq_ignore_ascii_case("Escape") {
                *capture_state.borrow_mut() = None;
                if let Some(window) = weak_window.upgrade() {
                    window.set_capture_prompt("Captura cancelada. Selecione outra ação para remapear.".into());
                    window.set_status_text("Remapeamento cancelado.".into());
                }
                return;
            }

            let result = input_state.borrow_mut().rebind(&action, &key);
            match result {
                Ok(()) => {
                    *capture_state.borrow_mut() = None;
                    let bindings = input_state.borrow().keyboard_bindings().clone();
                    let mut preferences = key_preferences.borrow_mut();
                    preferences.keyboard_bindings = bindings.clone();
                    let save_result = preferences.save();

                    if let Some(window) = weak_window.upgrade() {
                        set_keyboard_labels(&window, &bindings);
                        window.set_capture_prompt("Remapeamento salvo. Selecione outra ação para alterar.".into());
                        window.set_input_status(input_state.borrow().status_line().into());
                        let status = match save_result {
                            Ok(()) => format!("{action} agora usa {key}."),
                            Err(error) => format!("{action} usa {key}, mas a preferência não foi salva: {error}"),
                        };
                        window.set_status_text(status.into());
                    }
                }
                Err(error) => {
                    if let Some(window) = weak_window.upgrade() {
                        window.set_capture_prompt(format!("{error} Tente outra tecla; Esc cancela.").into());
                        window.set_status_text(error.into());
                    }
                }
            }
            return;
        }

        if key.eq_ignore_ascii_case("Escape") {
            if let Some(window) = weak_window.upgrade() {
                window.set_active_menu("none".into());
            }
            return;
        }

        input_state.borrow_mut().set_key(&key, true);
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    let input_state = Rc::clone(&input);
    let capture_state = Rc::clone(&capture_action);
    window.on_key_released(move |raw_key| {
        if capture_state.borrow().is_some() {
            return;
        }
        input_state.borrow_mut().set_key(raw_key.as_str(), false);
        if let Some(window) = weak_window.upgrade() {
            window.set_input_status(input_state.borrow().status_line().into());
        }
    });

    let weak_window = window.as_weak();
    let focus_input = Rc::clone(&input);
    let focus_capture = Rc::clone(&capture_action);
    let focus_state = Rc::clone(&window_focused);
    window.on_focus_lost(move || {
        focus_state.set(false);
        focus_input.borrow_mut().release_keyboard();
        focus_input.borrow_mut().clear_gamepads();
        let was_capturing = focus_capture.borrow_mut().take().is_some();
        if let Some(window) = weak_window.upgrade() {
            if was_capturing {
                window.set_capture_prompt("Captura cancelada após perda de foco.".into());
            }
            window.set_input_status(focus_input.borrow().status_line().into());
            window.set_gamepad_status("Entradas suspensas enquanto a janela está sem foco.".into());
        }
    });

    let focus_state = Rc::clone(&window_focused);
    window.on_focus_gained(move || {
        focus_state.set(true);
    });

    #[cfg(windows)]
    let _gamepad_timer = {
        let timer = Timer::default();
        match GamepadHost::new() {
            Ok(host) => {
                let host = Rc::new(RefCell::new(host));
                let weak_window = window.as_weak();
                let input_state = Rc::clone(&input);
                let window_focused = Rc::clone(&window_focused);
                let last_status = Rc::new(RefCell::new(String::new()));
                timer.start(
                    TimerMode::Repeated,
                    Duration::from_millis(16),
                    move || {
                        if !window_focused.get() {
                            let input_changed = input_state.borrow_mut().clear_gamepads();
                            if input_changed {
                                if let Some(window) = weak_window.upgrade() {
                                    window.set_input_status(input_state.borrow().status_line().into());
                                }
                            }
                            return;
                        }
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

fn set_keyboard_labels(window: &MainWindow, bindings: &KeyboardBindings) {
    window.set_key_up(bindings.up.clone().into());
    window.set_key_down(bindings.down.clone().into());
    window.set_key_left(bindings.left.clone().into());
    window.set_key_right(bindings.right.clone().into());
    window.set_key_button_1(bindings.button_1.clone().into());
    window.set_key_button_2(bindings.button_2.clone().into());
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
