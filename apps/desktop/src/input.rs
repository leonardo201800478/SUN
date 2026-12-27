#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ControllerSnapshot {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub button_1: bool,
    pub button_2: bool,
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
    use super::{ControllerSnapshot, KeyboardInput};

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
}
