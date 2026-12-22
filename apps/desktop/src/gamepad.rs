use sdl3::{
    GamepadSubsystem,
    gamepad::{Axis, Button, Gamepad},
    joystick::JoystickId,
};

use crate::input::ControllerSnapshot;

// Host-side analog deadzone; this value does not represent emulated hardware timing.
const STICK_DEADZONE: i16 = 8_000;

struct OpenedGamepad {
    id: JoystickId,
    player: usize,
    name: String,
    gamepad: Gamepad,
}

pub struct GamepadPoll {
    pub players: [ControllerSnapshot; 2],
    pub status: String,
}

pub struct GamepadHost {
    _sdl: sdl3::Sdl,
    subsystem: GamepadSubsystem,
    devices: Vec<OpenedGamepad>,
    last_error: Option<String>,
}

impl GamepadHost {
    pub fn new() -> Result<Self, String> {
        let sdl = sdl3::init().map_err(|error| error.to_string())?;
        let subsystem = sdl.gamepad().map_err(|error| error.to_string())?;

        Ok(Self {
            _sdl: sdl,
            subsystem,
            devices: Vec::new(),
            last_error: None,
        })
    }

    pub fn poll(&mut self) -> GamepadPoll {
        self.subsystem.update();
        self.last_error = None;

        let ids = match self.subsystem.gamepads() {
            Ok(ids) => ids,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return self.current_sample();
            }
        };

        self.devices
            .retain(|device| device.gamepad.connected() && ids.contains(&device.id));

        for id in ids {
            if self.devices.iter().any(|device| device.id == id) {
                continue;
            }

            let Some(player) =
                (0..2).find(|slot| !self.devices.iter().any(|device| device.player == *slot))
            else {
                continue;
            };

            match self.subsystem.open(id) {
                Ok(gamepad) => {
                    let name = gamepad
                        .name()
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| "Gamepad sem nome".to_owned());
                    self.devices.push(OpenedGamepad {
                        id,
                        player,
                        name,
                        gamepad,
                    });
                }
                Err(error) => self.last_error = Some(error.to_string()),
            }
        }

        self.current_sample()
    }

    fn current_sample(&self) -> GamepadPoll {
        let mut players = [ControllerSnapshot::default(); 2];
        let mut labels = [
            "P1: não conectado".to_owned(),
            "P2: não conectado".to_owned(),
        ];

        for device in &self.devices {
            players[device.player] = read_gamepad(&device.gamepad);
            labels[device.player] = format!("P{}: {}", device.player + 1, device.name);
        }

        let mut status = labels.join(" · ");
        if let Some(error) = &self.last_error {
            status.push_str(" · SDL3: ");
            status.push_str(error);
        }

        GamepadPoll { players, status }
    }
}

fn read_gamepad(gamepad: &Gamepad) -> ControllerSnapshot {
    let axis_x = if gamepad.has_axis(Axis::LeftX) {
        gamepad.axis(Axis::LeftX)
    } else {
        0
    };
    let axis_y = if gamepad.has_axis(Axis::LeftY) {
        gamepad.axis(Axis::LeftY)
    } else {
        0
    };

    normalize_gamepad_state(
        [
            gamepad.button(Button::DPadUp),
            gamepad.button(Button::DPadDown),
            gamepad.button(Button::DPadLeft),
            gamepad.button(Button::DPadRight),
        ],
        axis_x,
        axis_y,
        gamepad.button(Button::South),
        gamepad.button(Button::East),
    )
}

fn normalize_gamepad_state(
    dpad: [bool; 4],
    axis_x: i16,
    axis_y: i16,
    south: bool,
    east: bool,
) -> ControllerSnapshot {
    ControllerSnapshot {
        up: dpad[0] || axis_y < -STICK_DEADZONE,
        down: dpad[1] || axis_y > STICK_DEADZONE,
        left: dpad[2] || axis_x < -STICK_DEADZONE,
        right: dpad[3] || axis_x > STICK_DEADZONE,
        button_1: south,
        button_2: east,
    }
}

#[cfg(test)]
mod tests {
    use super::{STICK_DEADZONE, normalize_gamepad_state};
    use crate::input::ControllerSnapshot;

    #[test]
    fn dpad_and_face_buttons_map_to_sms_controls() {
        assert_eq!(
            normalize_gamepad_state([true, false, true, false], 0, 0, true, false),
            ControllerSnapshot {
                up: true,
                left: true,
                button_1: true,
                ..ControllerSnapshot::default()
            }
        );
    }

    #[test]
    fn analog_stick_uses_host_deadzone() {
        let inside =
            normalize_gamepad_state([false; 4], STICK_DEADZONE, -STICK_DEADZONE, false, false);
        assert_eq!(inside, ControllerSnapshot::default());

        let outside = normalize_gamepad_state(
            [false; 4],
            STICK_DEADZONE + 1,
            -STICK_DEADZONE - 1,
            false,
            false,
        );
        assert!(outside.right);
        assert!(outside.up);
    }
}
