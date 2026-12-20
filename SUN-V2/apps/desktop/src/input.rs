use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardBindings {
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
    pub button_1: String,
    pub button_2: String,
}

impl Default for KeyboardBindings {
    fn default() -> Self {
        Self {
            up: "ArrowUp".to_owned(),
            down: "ArrowDown".to_owned(),
            left: "ArrowLeft".to_owned(),
            right: "ArrowRight".to_owned(),
            button_1: "Z".to_owned(),
            button_2: "X".to_owned(),
        }
    }
}

impl KeyboardBindings {
    pub fn key_for(&self, action: &str) -> Option<&str> {
        match action {
            "up" => Some(&self.up),
            "down" => Some(&self.down),
            "left" => Some(&self.left),
            "right" => Some(&self.right),
            "button1" => Some(&self.button_1),
            "button2" => Some(&self.button_2),
            _ => None,
        }
    }

    pub fn set_from_config(&mut self, action: &str, raw_key: &str) {
        if self.set(action, raw_key).is_err() {
            *self = Self::default();
        }
    }

    pub fn set(&mut self, action: &str, raw_key: &str) -> Result<(), String> {
        let key = canonical_key(raw_key)?;
        for other_action in ["up", "down", "left", "right", "button1", "button2"] {
            if other_action != action
                && self
                    .key_for(other_action)
                    .is_some_and(|existing| existing.eq_ignore_ascii_case(&key))
            {
                return Err(format!("A tecla {key} já está atribuída a outra ação."));
            }
        }

        match action {
            "up" => self.up = key,
            "down" => self.down = key,
            "left" => self.left = key,
            "right" => self.right = key,
            "button1" => self.button_1 = key,
            "button2" => self.button_2 = key,
            _ => return Err(format!("Ação de teclado desconhecida: {action}")),
        }
        Ok(())
    }
}

fn canonical_key(raw_key: &str) -> Result<String, String> {
    let trimmed = if raw_key == " " {
        "Space"
    } else {
        raw_key.trim()
    };
    if trimmed.is_empty()
        || trimmed.len() > 24
        || trimmed.contains('\n')
        || trimmed.contains('\r')
        || trimmed.contains('=')
    {
        return Err("Tecla inválida para remapeamento.".to_owned());
    }

    let lower = trimmed.to_ascii_lowercase();
    let canonical = match lower.as_str() {
        "arrowup" => "ArrowUp".to_owned(),
        "arrowdown" => "ArrowDown".to_owned(),
        "arrowleft" => "ArrowLeft".to_owned(),
        "arrowright" => "ArrowRight".to_owned(),
        "space" => "Space".to_owned(),
        _ if lower.len() == 1 && lower.as_bytes()[0].is_ascii_alphanumeric() => {
            lower.to_ascii_uppercase()
        }
        _ if lower.starts_with('f')
            && lower != "f11"
            && lower[1..]
                .parse::<u8>()
                .is_ok_and(|number| (1..=12).contains(&number)) =>
        {
            lower.to_ascii_uppercase()
        }
        _ => return Err("Use uma letra, número, seta, Espaço ou tecla F1–F10/F12; F11 é reservado para tela cheia.".to_owned()),
    };
    Ok(canonical)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ControllerSnapshot {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub button_1: bool,
    pub button_2: bool,
}

impl ControllerSnapshot {
    pub fn combine(self, other: Self) -> Self {
        Self {
            up: self.up || other.up,
            down: self.down || other.down,
            left: self.left || other.left,
            right: self.right || other.right,
            button_1: self.button_1 || other.button_1,
            button_2: self.button_2 || other.button_2,
        }
    }

    fn describe(self) -> String {
        let active = [
            (self.up, "Cima"),
            (self.down, "Baixo"),
            (self.left, "Esquerda"),
            (self.right, "Direita"),
            (self.button_1, "Botão 1"),
            (self.button_2, "Botão 2"),
        ]
        .into_iter()
        .filter_map(|(pressed, label)| pressed.then_some(label))
        .collect::<Vec<_>>();

        if active.is_empty() {
            "neutro".to_owned()
        } else {
            active.join(", ")
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct KeyboardInput {
    bindings: KeyboardBindings,
    pressed: HashSet<String>,
}

impl KeyboardInput {
    fn set_key(&mut self, raw_key: &str, pressed: bool) {
        let Ok(key) = canonical_key(raw_key) else {
            return;
        };
        let key = key.to_ascii_lowercase();
        if pressed {
            self.pressed.insert(key);
        } else {
            self.pressed.remove(&key);
        }
    }

    fn release_all(&mut self) {
        self.pressed.clear();
    }

    fn rebind(&mut self, action: &str, key: &str) -> Result<(), String> {
        self.bindings.set(action, key)?;
        self.release_all();
        Ok(())
    }

    fn snapshot(&self) -> ControllerSnapshot {
        let is_pressed = |action: &str| {
            self.bindings
                .key_for(action)
                .is_some_and(|key| self.pressed.contains(&key.to_ascii_lowercase()))
        };

        ControllerSnapshot {
            up: is_pressed("up"),
            down: is_pressed("down"),
            left: is_pressed("left"),
            right: is_pressed("right"),
            button_1: is_pressed("button1"),
            button_2: is_pressed("button2"),
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InputState {
    keyboard: KeyboardInput,
    gamepads: [ControllerSnapshot; 2],
}

impl InputState {
    pub fn with_bindings(bindings: KeyboardBindings) -> Self {
        Self {
            keyboard: KeyboardInput {
                bindings,
                pressed: HashSet::new(),
            },
            gamepads: [ControllerSnapshot::default(); 2],
        }
    }

    pub fn set_key(&mut self, key: &str, pressed: bool) {
        self.keyboard.set_key(key, pressed);
    }

    pub fn release_keyboard(&mut self) {
        self.keyboard.release_all();
    }

    pub fn rebind(&mut self, action: &str, key: &str) -> Result<(), String> {
        self.keyboard.rebind(action, key)
    }

    pub fn keyboard_bindings(&self) -> &KeyboardBindings {
        &self.keyboard.bindings
    }

    pub fn set_keyboard_bindings(&mut self, bindings: KeyboardBindings) {
        self.keyboard = KeyboardInput {
            bindings,
            pressed: HashSet::new(),
        };
    }

    pub fn set_gamepads(&mut self, gamepads: [ControllerSnapshot; 2]) -> bool {
        if self.gamepads == gamepads {
            return false;
        }
        self.gamepads = gamepads;
        true
    }

    pub fn clear_gamepads(&mut self) -> bool {
        self.set_gamepads([ControllerSnapshot::default(); 2])
    }

    pub fn player_1(&self) -> ControllerSnapshot {
        self.keyboard.snapshot().combine(self.gamepads[0])
    }

    pub fn player_2(&self) -> ControllerSnapshot {
        self.gamepads[1]
    }

    pub fn status_line(&self) -> String {
        format!(
            "P1: {} | P2: {}",
            self.player_1().describe(),
            self.player_2().describe()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ControllerSnapshot, InputState, KeyboardBindings};

    #[test]
    fn simultaneous_keyboard_directions_and_buttons_are_preserved() {
        let mut input = InputState::default();
        input.set_key("ArrowUp", true);
        input.set_key("ArrowRight", true);
        input.set_key("z", true);
        assert_eq!(
            input.player_1(),
            ControllerSnapshot {
                up: true,
                right: true,
                button_1: true,
                ..ControllerSnapshot::default()
            }
        );
    }

    #[test]
    fn focus_loss_clears_all_keyboard_keys() {
        let mut input = InputState::default();
        input.set_key("ArrowLeft", true);
        input.set_key("x", true);
        input.release_keyboard();
        assert_eq!(input.player_1(), ControllerSnapshot::default());
    }

    #[test]
    fn keyboard_and_player_one_gamepad_are_or_composed() {
        let mut input = InputState::default();
        input.set_key("ArrowUp", true);
        input.set_gamepads([
            ControllerSnapshot {
                right: true,
                button_1: true,
                ..ControllerSnapshot::default()
            },
            ControllerSnapshot::default(),
        ]);

        assert_eq!(
            input.player_1(),
            ControllerSnapshot {
                up: true,
                right: true,
                button_1: true,
                ..ControllerSnapshot::default()
            }
        );
    }

    #[test]
    fn player_two_gamepad_does_not_leak_into_player_one() {
        let mut input = InputState::default();
        input.set_gamepads([
            ControllerSnapshot::default(),
            ControllerSnapshot {
                left: true,
                button_2: true,
                ..ControllerSnapshot::default()
            },
        ]);

        assert_eq!(input.player_1(), ControllerSnapshot::default());
        assert_eq!(
            input.player_2(),
            ControllerSnapshot {
                left: true,
                button_2: true,
                ..ControllerSnapshot::default()
            }
        );
    }

    #[test]
    fn focus_loss_clears_keyboard_but_preserves_gamepad_state() {
        let mut input = InputState::default();
        input.set_key("ArrowUp", true);
        let gamepad = ControllerSnapshot {
            button_1: true,
            ..ControllerSnapshot::default()
        };
        input.set_gamepads([gamepad, ControllerSnapshot::default()]);
        input.release_keyboard();
        assert_eq!(input.player_1(), gamepad);
    }

    #[test]
    fn gamepad_update_reports_only_changes() {
        let mut input = InputState::default();
        let neutral = [ControllerSnapshot::default(); 2];
        assert!(!input.set_gamepads(neutral));
        assert!(input.set_gamepads([
            ControllerSnapshot {
                up: true,
                ..ControllerSnapshot::default()
            },
            ControllerSnapshot::default(),
        ]));
    }

    #[test]
    fn keyboard_bindings_can_be_changed_and_are_case_insensitive() {
        let mut input = InputState::default();
        input.rebind("button1", "a").unwrap();
        input.set_key("A", true);
        assert!(input.player_1().button_1);
        assert_eq!(input.keyboard_bindings().button_1, "A");
    }

    #[test]
    fn duplicate_keyboard_bindings_are_rejected() {
        let mut bindings = KeyboardBindings::default();
        assert!(bindings.set("button1", "ArrowUp").is_err());
        assert_eq!(bindings.button_1, "Z");
    }

    #[test]
    fn restoring_keyboard_defaults_preserves_gamepad_snapshot() {
        let mut input = InputState::default();
        let gamepad = ControllerSnapshot {
            right: true,
            ..ControllerSnapshot::default()
        };
        input.set_gamepads([gamepad, ControllerSnapshot::default()]);
        input.rebind("button1", "A").unwrap();
        input.set_keyboard_bindings(KeyboardBindings::default());
        assert_eq!(input.player_1(), gamepad);
        assert_eq!(input.keyboard_bindings(), &KeyboardBindings::default());
    }

    #[test]
    fn reserved_fullscreen_key_cannot_be_assigned() {
        let mut bindings = KeyboardBindings::default();
        assert!(bindings.set("button1", "F11").is_err());
        assert_eq!(bindings.button_1, "Z");
    }

    #[test]
    fn space_can_be_used_as_a_binding() {
        let mut bindings = KeyboardBindings::default();
        bindings.set("button1", " ").unwrap();
        assert_eq!(bindings.button_1, "Space");
    }

    #[test]
    fn invalid_persisted_binding_resets_to_safe_defaults() {
        let mut bindings = KeyboardBindings::default();
        bindings.set_from_config("button1", "ArrowUp");
        assert_eq!(bindings, KeyboardBindings::default());
    }
}
