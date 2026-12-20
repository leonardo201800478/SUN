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

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardInput {
    snapshot: ControllerSnapshot,
}

impl KeyboardInput {
    pub fn set(&mut self, action: &str, pressed: bool) {
        match action {
            "up" => self.snapshot.up = pressed,
            "down" => self.snapshot.down = pressed,
            "left" => self.snapshot.left = pressed,
            "right" => self.snapshot.right = pressed,
            "button1" => self.snapshot.button_1 = pressed,
            "button2" => self.snapshot.button_2 = pressed,
            _ => {}
        }
    }

    pub fn release_all(&mut self) {
        self.snapshot = ControllerSnapshot::default();
    }

    pub fn snapshot(self) -> ControllerSnapshot {
        self.snapshot
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InputState {
    keyboard: KeyboardInput,
    gamepads: [ControllerSnapshot; 2],
}

impl InputState {
    pub fn set_keyboard(&mut self, action: &str, pressed: bool) {
        self.keyboard.set(action, pressed);
    }

    pub fn release_keyboard(&mut self) {
        self.keyboard.release_all();
    }

    pub fn set_gamepads(&mut self, gamepads: [ControllerSnapshot; 2]) -> bool {
        if self.gamepads == gamepads {
            return false;
        }
        self.gamepads = gamepads;
        true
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
    use super::{ControllerSnapshot, InputState, KeyboardInput};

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
    fn focus_loss_clears_all_keyboard_keys() {
        let mut input = KeyboardInput::default();
        input.set("left", true);
        input.set("button2", true);
        input.release_all();
        assert_eq!(input.snapshot(), ControllerSnapshot::default());
    }

    #[test]
    fn keyboard_and_player_one_gamepad_are_or_composed() {
        let mut input = InputState::default();
        input.set_keyboard("up", true);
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
        input.set_keyboard("up", true);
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
}
