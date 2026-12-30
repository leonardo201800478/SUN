use sun_host_sdl3::{GamepadButton, GamepadSnapshot};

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
    #[inline]
    pub const fn or(self, other: Self) -> Self {
        Self {
            up: self.up || other.up,
            down: self.down || other.down,
            left: self.left || other.left,
            right: self.right || other.right,
            button_1: self.button_1 || other.button_1,
            button_2: self.button_2 || other.button_2,
        }
    }
}

impl From<ControllerSnapshot> for sun_sms_runtime::SmsControllerInput {
    fn from(snapshot: ControllerSnapshot) -> Self {
        Self {
            player1_up: snapshot.up,
            player1_down: snapshot.down,
            player1_left: snapshot.left,
            player1_right: snapshot.right,
            player1_button_1: snapshot.button_1,
            player1_button_2: snapshot.button_2,
            ..Self::default()
        }
    }
}

/// Combine Player 1 (keyboard OR gamepad) and Player 2 (gamepad) into one SMS input snapshot.
pub const fn combine_sms_controller_input(
    player1_keyboard: ControllerSnapshot,
    player1_gamepad: ControllerSnapshot,
    player2_gamepad: ControllerSnapshot,
) -> sun_sms_runtime::SmsControllerInput {
    let p1 = player1_keyboard.or(player1_gamepad);
    sun_sms_runtime::SmsControllerInput {
        player1_up: p1.up,
        player1_down: p1.down,
        player1_left: p1.left,
        player1_right: p1.right,
        player1_button_1: p1.button_1,
        player1_button_2: p1.button_2,
        player2_up: player2_gamepad.up,
        player2_down: player2_gamepad.down,
        player2_left: player2_gamepad.left,
        player2_right: player2_gamepad.right,
        player2_button_1: player2_gamepad.button_1,
        player2_button_2: player2_gamepad.button_2,
    }
}

/// Per-player gamepad mapping for the standard 2-button Sega Master System pad,
/// plus an optional console PAUSE (NMI) button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GamepadMapping {
    pub up: GamepadButton,
    pub down: GamepadButton,
    pub left: GamepadButton,
    pub right: GamepadButton,
    pub button_1: GamepadButton,
    pub button_2: GamepadButton,
    pub console_pause: GamepadButton,
    pub use_left_stick: bool,
    pub deadzone_percent: u8,
}

impl Default for GamepadMapping {
    fn default() -> Self {
        Self {
            up: GamepadButton::DpadUp,
            down: GamepadButton::DpadDown,
            left: GamepadButton::DpadLeft,
            right: GamepadButton::DpadRight,
            button_1: GamepadButton::South,
            button_2: GamepadButton::East,
            console_pause: GamepadButton::Start,
            use_left_stick: true,
            deadzone_percent: 30,
        }
    }
}

impl GamepadMapping {
    pub fn set_action(&mut self, action: &str, button: GamepadButton) -> bool {
        match action {
            "up" => self.up = button,
            "down" => self.down = button,
            "left" => self.left = button,
            "right" => self.right = button,
            "button1" => self.button_1 = button,
            "button2" => self.button_2 = button,
            "pause" => self.console_pause = button,
            _ => return false,
        }
        true
    }

    /// Evaluate the SMS pad state and console-pause level from a live SDL3 gamepad snapshot.
    pub fn evaluate(&self, snapshot: &GamepadSnapshot) -> (ControllerSnapshot, bool) {
        let up = snapshot.is_pressed(self.up)
            || (self.use_left_stick && snapshot.is_pressed(GamepadButton::LeftStickUp));
        let down = snapshot.is_pressed(self.down)
            || (self.use_left_stick && snapshot.is_pressed(GamepadButton::LeftStickDown));
        let left = snapshot.is_pressed(self.left)
            || (self.use_left_stick && snapshot.is_pressed(GamepadButton::LeftStickLeft));
        let right = snapshot.is_pressed(self.right)
            || (self.use_left_stick && snapshot.is_pressed(GamepadButton::LeftStickRight));
        let button_1 = snapshot.is_pressed(self.button_1);
        let button_2 = snapshot.is_pressed(self.button_2);
        let console_pause = snapshot.is_pressed(self.console_pause);
        (
            ControllerSnapshot {
                up,
                down,
                left,
                right,
                button_1,
                button_2,
            },
            console_pause,
        )
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardInput {
    snapshot: ControllerSnapshot,
}

impl KeyboardInput {
    /// Update one logical key and report whether the state actually changed.
    /// Repeated key-down events therefore do not flood the worker command queue.
    pub fn set(&mut self, action: &str, pressed: bool) -> bool {
        let target = match action {
            "up" => &mut self.snapshot.up,
            "down" => &mut self.snapshot.down,
            "left" => &mut self.snapshot.left,
            "right" => &mut self.snapshot.right,
            "button1" => &mut self.snapshot.button_1,
            "button2" => &mut self.snapshot.button_2,
            _ => return false,
        };
        if *target == pressed {
            return false;
        }
        *target = pressed;
        true
    }

    pub fn release_all(&mut self) {
        self.snapshot = ControllerSnapshot::default();
    }

    pub fn snapshot(self) -> ControllerSnapshot {
        self.snapshot
    }

    pub fn status_line(self) -> String {
        let snapshot = self.snapshot();
        let active = [
            (snapshot.up, "Cima"),
            (snapshot.down, "Baixo"),
            (snapshot.left, "Esquerda"),
            (snapshot.right, "Direita"),
            (snapshot.button_1, "Botão 1"),
            (snapshot.button_2, "Botão 2"),
        ]
        .into_iter()
        .filter_map(|(pressed, label)| pressed.then_some(label))
        .collect::<Vec<_>>();

        if active.is_empty() {
            "nenhuma tecla de jogo pressionada".to_owned()
        } else {
            active.join(", ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ControllerSnapshot, GamepadMapping, KeyboardInput, combine_sms_controller_input};
    use sun_host_sdl3::GamepadButton;

    #[test]
    fn repeated_key_state_does_not_emit_duplicate_transitions() {
        let mut input = KeyboardInput::default();
        assert!(input.set("up", true));
        assert!(!input.set("up", true));
        assert!(input.set("up", false));
        assert!(!input.set("unknown", true));
    }

    #[test]
    fn simultaneous_keyboard_directions_and_buttons_are_preserved() {
        let mut input = KeyboardInput::default();
        input.set("up", true);
        input.set("right", true);
        input.set("button1", true);
        assert_eq!(
            input.snapshot(),
            ControllerSnapshot {
                up: true,
                right: true,
                button_1: true,
                ..ControllerSnapshot::default()
            }
        );
    }

    #[test]
    fn keyboard_snapshot_maps_to_player_one_without_touching_player_two() {
        let snapshot = ControllerSnapshot {
            up: true,
            right: true,
            button_2: true,
            ..ControllerSnapshot::default()
        };
        let input: sun_sms_runtime::SmsControllerInput = snapshot.into();
        assert!(input.player1_up);
        assert!(input.player1_right);
        assert!(input.player1_button_2);
        assert!(!input.player1_down);
        assert!(!input.player1_left);
        assert!(!input.player1_button_1);
        assert!(!input.player2_up);
        assert!(!input.player2_down);
        assert!(!input.player2_left);
        assert!(!input.player2_right);
        assert!(!input.player2_button_1);
        assert!(!input.player2_button_2);
    }

    #[test]
    fn focus_loss_clears_all_pressed_keys() {
        let mut input = KeyboardInput::default();
        input.set("left", true);
        input.set("button2", true);
        input.release_all();
        assert_eq!(input.snapshot(), ControllerSnapshot::default());
    }

    #[test]
    fn combine_merges_p1_keyboard_and_gamepad_with_logical_or_and_keeps_p2_independent() {
        let p1_kb = ControllerSnapshot {
            up: true,
            button_1: true,
            ..ControllerSnapshot::default()
        };
        let p1_gp = ControllerSnapshot {
            right: true,
            button_2: true,
            ..ControllerSnapshot::default()
        };
        let p2_gp = ControllerSnapshot {
            down: true,
            button_1: true,
            ..ControllerSnapshot::default()
        };
        let combined = combine_sms_controller_input(p1_kb, p1_gp, p2_gp);
        assert!(combined.player1_up);
        assert!(combined.player1_right);
        assert!(combined.player1_button_1);
        assert!(combined.player1_button_2);
        assert!(!combined.player1_down);
        assert!(combined.player2_down);
        assert!(combined.player2_button_1);
        assert!(!combined.player2_up);
    }

    #[test]
    fn gamepad_mapping_updates_each_action_and_rejects_unknown() {
        let mut mapping = GamepadMapping::default();
        assert!(mapping.set_action("button1", GamepadButton::West));
        assert!(mapping.set_action("button2", GamepadButton::South));
        assert!(mapping.set_action("pause", GamepadButton::Back));
        assert!(!mapping.set_action("light_phaser", GamepadButton::South));
        assert_eq!(mapping.button_1, GamepadButton::West);
        assert_eq!(mapping.button_2, GamepadButton::South);
        assert_eq!(mapping.console_pause, GamepadButton::Back);
    }
}
