#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ControllerSnapshot {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub button_1: bool,
    pub button_2: bool,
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
    fn focus_loss_clears_all_pressed_keys() {
        let mut input = KeyboardInput::default();
        input.set("left", true);
        input.set("button2", true);
        input.release_all();
        assert_eq!(input.snapshot(), ControllerSnapshot::default());
    }
}
