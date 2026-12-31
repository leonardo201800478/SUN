//! Safe, host-only SDL3 gamepad backend for SUN V2.
//!
//! # Integration Audit
//! - Initializes ONLY `SDL_INIT_GAMEPAD` (never `SDL_INIT_VIDEO` or `SDL_INIT_AUDIO`),
//!   so it never conflicts with Slint/Winit windowing or WASAPI audio.
//! - Enables SDL3 HIDAPI drivers (PS4 DualShock 4, PS5 DualSense, Switch, 8BitDo,
//!   Xbox, generic controllers) with background events enabled so polling works
//!   reliably while Slint owns the window focus.
//! - Polled exclusively on the host boundary; never touches CHRONOS or backend state.
//! - All `unsafe` FFI calls are confined to this crate; `apps/desktop` stays `#![deny(unsafe_code)]`.

use std::collections::BTreeMap;
use std::ffi::{CStr, CString};

use sdl3_sys::events::{SDL_Event, SDL_EventType, SDL_PollEvent};
use sdl3_sys::gamepad::{
    SDL_CloseGamepad, SDL_Gamepad, SDL_GamepadAxis, SDL_GamepadButton, SDL_GamepadHasSensor,
    SDL_GamepadType, SDL_GetGamepadAxis, SDL_GetGamepadButton, SDL_GetGamepadName,
    SDL_GetGamepadPlayerIndex, SDL_GetGamepadProduct, SDL_GetGamepadSensorData, SDL_GetGamepadType,
    SDL_GetGamepadVendor, SDL_GetGamepads, SDL_OpenGamepad, SDL_SendGamepadEffect,
    SDL_SetGamepadSensorEnabled, SDL_UpdateGamepads,
};
use sdl3_sys::hints::SDL_SetHint;
use sdl3_sys::init::{SDL_INIT_GAMEPAD, SDL_InitSubSystem, SDL_Quit, SDL_QuitSubSystem};
use sdl3_sys::joystick::SDL_JoystickID;
use sdl3_sys::sensor::SDL_SensorType;
use sdl3_sys::stdinc::SDL_free;

/// Opaque SDL3 instance identifier for a connected gamepad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GamepadId(pub u32);

/// Sony DualSense / DualSense Edge R2 adaptive trigger simulation profile.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DualSenseTriggerMode {
    #[default]
    Off,
    /// Crisp mechanical gun-trigger wall + snap break (`0x02` Section/Weapon).
    Weapon,
    /// Smooth continuous spring resistance across the full pull (`0x01` Continuous).
    Continuous,
    /// Rapid mechanical recoil/burst pulse while pulled (`0x06` Vibration).
    Vibration,
    /// Progressive bowstring tension with elastic snap-back (`0x22` Bow).
    Bow,
}

impl DualSenseTriggerMode {
    pub fn from_key(key: &str) -> Self {
        match key.trim().to_ascii_lowercase().as_str() {
            "weapon" => Self::Weapon,
            "continuous" => Self::Continuous,
            "vibration" => Self::Vibration,
            "bow" => Self::Bow,
            _ => Self::Off,
        }
    }
}

/// Metadata for one currently connected gamepad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamepadDeviceInfo {
    pub id: GamepadId,
    pub name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    /// OS/XInput player slot reported by SDL3 (`0, 1, ...`), or `-1` if unassigned.
    pub player_index: i32,
    /// Whether this gamepad exposes an SDL3 HIDAPI gyroscope (DualSense, DS4, Switch Pro, etc.).
    pub has_gyro: bool,
    /// Whether this gamepad is a Sony DualSense / DualSense Edge supporting R2 adaptive triggers.
    pub is_dualsense: bool,
}

impl GamepadDeviceInfo {
    /// Human-readable label shown in the desktop device selector.
    pub fn display_label(&self) -> String {
        format!("{} (#{})", self.name, self.id.0)
    }

    /// Stable per-peripheral profile key for persisting separate button mappings
    /// per controller model (DualSense, DualShock 4, 8BitDo M30, Ultimate 2C, etc.).
    pub fn profile_key(&self) -> String {
        if self.vendor_id != 0 || self.product_id != 0 {
            format!("vid_{:04x}_pid_{:04x}", self.vendor_id, self.product_id)
        } else {
            let slug: String = self
                .name
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() {
                        ch.to_ascii_lowercase()
                    } else {
                        '_'
                    }
                })
                .collect();
            let trimmed = slug.trim_matches('_');
            if trimmed.is_empty() {
                "generic_gamepad".to_owned()
            } else {
                format!("name_{trimmed}")
            }
        }
    }
}

/// Real-time hotplug event reported by `Sdl3GamepadHost::poll`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamepadHotplugEvent {
    Connected(GamepadDeviceInfo),
    Disconnected(GamepadDeviceInfo),
}

/// Normalized digital gamepad inputs supported for SMS remapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum GamepadButton {
    DpadUp = 0,
    DpadDown = 1,
    DpadLeft = 2,
    DpadRight = 3,
    South = 4,
    East = 5,
    West = 6,
    North = 7,
    LeftShoulder = 8,
    RightShoulder = 9,
    LeftTrigger = 10,
    RightTrigger = 11,
    Start = 12,
    Back = 13,
    Guide = 14,
    LeftStickPress = 15,
    RightStickPress = 16,
    LeftStickUp = 17,
    LeftStickDown = 18,
    LeftStickLeft = 19,
    LeftStickRight = 20,
}

impl GamepadButton {
    pub const COUNT: usize = 21;

    pub const ALL: [Self; Self::COUNT] = [
        Self::DpadUp,
        Self::DpadDown,
        Self::DpadLeft,
        Self::DpadRight,
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::Start,
        Self::Back,
        Self::Guide,
        Self::LeftStickPress,
        Self::RightStickPress,
        Self::LeftStickUp,
        Self::LeftStickDown,
        Self::LeftStickLeft,
        Self::LeftStickRight,
    ];

    /// Stable persistence key for settings.ini.
    pub const fn key(self) -> &'static str {
        match self {
            Self::DpadUp => "dpad_up",
            Self::DpadDown => "dpad_down",
            Self::DpadLeft => "dpad_left",
            Self::DpadRight => "dpad_right",
            Self::South => "south",
            Self::East => "east",
            Self::West => "west",
            Self::North => "north",
            Self::LeftShoulder => "l1",
            Self::RightShoulder => "r1",
            Self::LeftTrigger => "l2",
            Self::RightTrigger => "r2",
            Self::Start => "start",
            Self::Back => "back",
            Self::Guide => "guide",
            Self::LeftStickPress => "l3",
            Self::RightStickPress => "r3",
            Self::LeftStickUp => "ls_up",
            Self::LeftStickDown => "ls_down",
            Self::LeftStickLeft => "ls_left",
            Self::LeftStickRight => "ls_right",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|btn| btn.key() == key)
    }

    /// Friendly label displayed in the GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::DpadUp => "D-Pad ↑",
            Self::DpadDown => "D-Pad ↓",
            Self::DpadLeft => "D-Pad ←",
            Self::DpadRight => "D-Pad →",
            Self::South => "Sul (A / ✕ / B)",
            Self::East => "Leste (B / ○ / C)",
            Self::West => "Oeste (X / □ / A)",
            Self::North => "Norte (Y / △)",
            Self::LeftShoulder => "LB / L1",
            Self::RightShoulder => "RB / R1",
            Self::LeftTrigger => "LT / L2",
            Self::RightTrigger => "RT / R2",
            Self::Start => "Start / Options",
            Self::Back => "Select / Share",
            Self::Guide => "Guide / Home",
            Self::LeftStickPress => "L3",
            Self::RightStickPress => "R3",
            Self::LeftStickUp => "Analógico ↑",
            Self::LeftStickDown => "Analógico ↓",
            Self::LeftStickLeft => "Analógico ←",
            Self::LeftStickRight => "Analógico →",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|btn| btn.label() == label)
    }
}

/// Selectable analog stick axis for Light Phaser aiming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadAnalogAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

impl GamepadAnalogAxis {
    pub const fn key(self) -> &'static str {
        match self {
            Self::LeftX => "left_x",
            Self::LeftY => "left_y",
            Self::RightX => "right_x",
            Self::RightY => "right_y",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "left_x" => Some(Self::LeftX),
            "left_y" => Some(Self::LeftY),
            "right_x" => Some(Self::RightX),
            "right_y" => Some(Self::RightY),
            _ => None,
        }
    }
}

/// Digitalized snapshot of all buttons and stick/trigger directions on one gamepad,
/// plus raw 16-bit analog stick axes for analog aiming (e.g., Light Phaser).
#[derive(Debug, Clone, PartialEq)]
pub struct GamepadSnapshot {
    pub id: GamepadId,
    pub name: String,
    pressed: [bool; GamepadButton::COUNT],
    pub left_x: i16,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
    /// Gyroscope angular velocity `[pitch, yaw, roll]` in rad/s when supported and active.
    pub gyro_rad_per_sec: Option<[f32; 3]>,
}

impl GamepadSnapshot {
    #[inline]
    pub const fn is_pressed(&self, button: GamepadButton) -> bool {
        self.pressed[button as usize]
    }

    /// Return the raw 16-bit axis reading (`-32768..=32767`).
    #[inline]
    pub const fn axis_raw(&self, axis: GamepadAnalogAxis) -> i16 {
        match axis {
            GamepadAnalogAxis::LeftX => self.left_x,
            GamepadAnalogAxis::LeftY => self.left_y,
            GamepadAnalogAxis::RightX => self.right_x,
            GamepadAnalogAxis::RightY => self.right_y,
        }
    }

    /// Return normalized axis displacement in `[-1.0, 1.0]` with deadzone applied.
    pub fn axis_normalized(&self, axis: GamepadAnalogAxis, deadzone_percent: u8) -> f32 {
        normalize_axis_i16(self.axis_raw(axis), deadzone_percent)
    }

    /// Return the first currently pressed button (for interactive binding capture).
    pub fn first_pressed(&self) -> Option<GamepadButton> {
        GamepadButton::ALL
            .iter()
            .copied()
            .find(|&button| self.is_pressed(button))
    }
}

/// Normalize a raw 16-bit SDL3 axis value to `[-1.0, 1.0]` with linear deadzone rescaling.
pub fn normalize_axis_i16(raw: i16, deadzone_percent: u8) -> f32 {
    let norm = (f32::from(raw) / 32_767.0).clamp(-1.0, 1.0);
    let dz = f32::from(deadzone_percent.clamp(0, 85)) / 100.0;
    let mag = norm.abs();
    if mag <= dz || dz >= 1.0 {
        return 0.0;
    }
    ((mag - dz) / (1.0 - dz)).clamp(0.0, 1.0) * norm.signum()
}

struct OpenGamepad {
    handle: *mut SDL_Gamepad,
    info: GamepadDeviceInfo,
}

/// Host-owned SDL3 gamepad manager.
///
/// Must remain on the thread that initialized it (the desktop UI/input thread).
pub struct Sdl3GamepadHost {
    open: BTreeMap<GamepadId, OpenGamepad>,
}

impl Sdl3GamepadHost {
    /// Initialize SDL3 gamepad subsystem with HIDAPI drivers enabled and no video/audio.
    pub fn init() -> Result<Self, String> {
        let hints = [
            ("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1"),
            ("SDL_JOYSTICK_HIDAPI", "1"),
            ("SDL_JOYSTICK_HIDAPI_PS4", "1"),
            ("SDL_JOYSTICK_HIDAPI_PS5", "1"),
            ("SDL_JOYSTICK_HIDAPI_SWITCH", "1"),
            ("SDL_JOYSTICK_ENHANCED_REPORTS", "1"),
            ("SDL_AUTO_UPDATE_JOYSTICKS", "1"),
        ];
        for (name, value) in hints {
            if let (Ok(c_name), Ok(c_value)) = (CString::new(name), CString::new(value)) {
                // SAFETY: Both pointers are valid NUL-terminated C strings.
                unsafe {
                    SDL_SetHint(c_name.as_ptr(), c_value.as_ptr());
                }
            }
        }

        // SAFETY: Initializing only SDL_INIT_GAMEPAD (never video/audio).
        let ok = unsafe { SDL_InitSubSystem(SDL_INIT_GAMEPAD) };
        if !ok {
            return Err(sdl_error_string());
        }

        let mut host = Self {
            open: BTreeMap::new(),
        };
        host.scan_initial_gamepads();
        // Drain initial startup events so already-connected devices do not
        // fire synthetic hotplug connect/pause notifications on the first poll.
        let _ = host.poll();
        Ok(host)
    }

    fn scan_initial_gamepads(&mut self) {
        let mut count: core::ffi::c_int = 0;
        // SAFETY: SDL_GetGamepads allocates an array freed via SDL_free.
        let ids_ptr = unsafe { SDL_GetGamepads(&mut count) };
        if ids_ptr.is_null() {
            return;
        }
        if count > 0 {
            // SAFETY: SDL guarantees `count` valid SDL_JoystickID elements.
            let ids = unsafe { core::slice::from_raw_parts(ids_ptr, count as usize) };
            for &raw_id in ids {
                let _ = self.open_gamepad(raw_id);
            }
        }
        // SAFETY: Pointer was returned by SDL_GetGamepads.
        unsafe {
            SDL_free(ids_ptr.cast());
        }
    }

    fn open_gamepad(&mut self, raw_id: SDL_JoystickID) -> Option<GamepadDeviceInfo> {
        let id = GamepadId(raw_id.0);
        if self.open.contains_key(&id) {
            return None;
        }
        // SAFETY: raw_id is a valid SDL3 gamepad instance ID.
        let handle = unsafe { SDL_OpenGamepad(raw_id) };
        if handle.is_null() {
            return None;
        }
        // SAFETY: handle is non-null and open.
        let name = unsafe {
            let ptr = SDL_GetGamepadName(handle);
            if ptr.is_null() {
                format!("Gamepad #{}", id.0)
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        };
        // SAFETY: handle is non-null and open.
        let vendor_id = unsafe { SDL_GetGamepadVendor(handle) };
        // SAFETY: handle is non-null and open.
        let product_id = unsafe { SDL_GetGamepadProduct(handle) };
        // SAFETY: handle is non-null and open.
        let player_index = unsafe { SDL_GetGamepadPlayerIndex(handle) };
        // Enable gyroscope reporting automatically on DualSense, DualShock 4, Switch Pro, etc.
        // SAFETY: handle is non-null and open.
        let has_gyro = unsafe {
            if SDL_GamepadHasSensor(handle, SDL_SensorType::GYRO) {
                SDL_SetGamepadSensorEnabled(handle, SDL_SensorType::GYRO, true)
            } else {
                false
            }
        };
        // SAFETY: handle is non-null and open.
        let is_dualsense = unsafe { SDL_GetGamepadType(handle) == SDL_GamepadType::PS5 }
            || (vendor_id == 0x054C && matches!(product_id, 0x0CE6 | 0x0DF2));
        let info = GamepadDeviceInfo {
            id,
            name,
            vendor_id,
            product_id,
            player_index,
            has_gyro,
            is_dualsense,
        };
        self.open.insert(
            id,
            OpenGamepad {
                handle,
                info: info.clone(),
            },
        );
        Some(info)
    }

    fn close_gamepad(&mut self, raw_id: SDL_JoystickID) -> Option<GamepadDeviceInfo> {
        let id = GamepadId(raw_id.0);
        if let Some(entry) = self.open.remove(&id) {
            // SAFETY: handle was opened by SDL_OpenGamepad and is removed once.
            unsafe {
                SDL_CloseGamepad(entry.handle);
            }
            Some(entry.info)
        } else {
            None
        }
    }

    /// Poll SDL3 gamepad state and process hotplug events. Returns every
    /// connect/disconnect event observed on this poll.
    pub fn poll(&mut self) -> Vec<GamepadHotplugEvent> {
        // SAFETY: SDL_INIT_GAMEPAD is active on this thread.
        unsafe {
            SDL_UpdateGamepads();
        }
        let mut events = Vec::new();
        let mut event = core::mem::MaybeUninit::<SDL_Event>::zeroed();
        // SAFETY: Polling events for the gamepad subsystem only.
        while unsafe { SDL_PollEvent(event.as_mut_ptr()) } {
            // SAFETY: SDL_PollEvent returned true and initialized `event`.
            let event = unsafe { event.assume_init() };
            // SAFETY: Reading the common `type` field of SDL_Event union.
            let event_type = unsafe { event.r#type };
            if event_type == SDL_EventType::GAMEPAD_ADDED.0 {
                // SAFETY: Event type verified as GAMEPAD_ADDED.
                let which = unsafe { event.gdevice.which };
                if let Some(info) = self.open_gamepad(which) {
                    events.push(GamepadHotplugEvent::Connected(info));
                }
            } else if event_type == SDL_EventType::GAMEPAD_REMOVED.0 {
                // SAFETY: Event type verified as GAMEPAD_REMOVED.
                let which = unsafe { event.gdevice.which };
                if let Some(info) = self.close_gamepad(which) {
                    events.push(GamepadHotplugEvent::Disconnected(info));
                }
            }
        }
        // Refresh OS player indices in case Windows reassigned slots after hotplug.
        for entry in self.open.values_mut() {
            // SAFETY: handle is open and owned by `self`.
            entry.info.player_index = unsafe { SDL_GetGamepadPlayerIndex(entry.handle) };
        }
        events
    }

    /// Snapshot metadata for all currently connected gamepads ordered by
    /// Windows/OS player priority (lowest non-negative player index first, then ID).
    pub fn devices(&self) -> Vec<GamepadDeviceInfo> {
        let mut list: Vec<GamepadDeviceInfo> =
            self.open.values().map(|entry| entry.info.clone()).collect();
        list.sort_by_key(|info| {
            let slot = if info.player_index >= 0 {
                info.player_index
            } else {
                i32::MAX
            };
            (slot, info.id.0)
        });
        list
    }

    /// Read live button/axis state for one connected gamepad using the supplied
    /// analog deadzone percentage (clamped to 10..=85%).
    pub fn snapshot(&self, id: GamepadId, deadzone_percent: u8) -> Option<GamepadSnapshot> {
        let entry = self.open.get(&id)?;
        let handle = entry.handle;
        let threshold = ((i32::from(deadzone_percent.clamp(10, 85)) * 32_767) / 100) as i16;
        let trigger_threshold = 8_192_i16;

        let mut pressed = [false; GamepadButton::COUNT];
        let (left_x, left_y, right_x, right_y, gyro_rad_per_sec);
        // SAFETY: `handle` is an open SDL_Gamepad owned by `self`.
        unsafe {
            pressed[GamepadButton::DpadUp as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::DPAD_UP);
            pressed[GamepadButton::DpadDown as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::DPAD_DOWN);
            pressed[GamepadButton::DpadLeft as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::DPAD_LEFT);
            pressed[GamepadButton::DpadRight as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::DPAD_RIGHT);
            pressed[GamepadButton::South as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::SOUTH);
            pressed[GamepadButton::East as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::EAST);
            pressed[GamepadButton::West as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::WEST);
            pressed[GamepadButton::North as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::NORTH);
            pressed[GamepadButton::LeftShoulder as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::LEFT_SHOULDER);
            pressed[GamepadButton::RightShoulder as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::RIGHT_SHOULDER);
            pressed[GamepadButton::Start as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::START);
            pressed[GamepadButton::Back as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::BACK);
            pressed[GamepadButton::Guide as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::GUIDE);
            pressed[GamepadButton::LeftStickPress as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::LEFT_STICK);
            pressed[GamepadButton::RightStickPress as usize] =
                SDL_GetGamepadButton(handle, SDL_GamepadButton::RIGHT_STICK);

            left_x = SDL_GetGamepadAxis(handle, SDL_GamepadAxis::LEFTX);
            left_y = SDL_GetGamepadAxis(handle, SDL_GamepadAxis::LEFTY);
            right_x = SDL_GetGamepadAxis(handle, SDL_GamepadAxis::RIGHTX);
            right_y = SDL_GetGamepadAxis(handle, SDL_GamepadAxis::RIGHTY);
            let lt = SDL_GetGamepadAxis(handle, SDL_GamepadAxis::LEFT_TRIGGER);
            let rt = SDL_GetGamepadAxis(handle, SDL_GamepadAxis::RIGHT_TRIGGER);

            pressed[GamepadButton::LeftTrigger as usize] = lt >= trigger_threshold;
            pressed[GamepadButton::RightTrigger as usize] = rt >= trigger_threshold;
            pressed[GamepadButton::LeftStickLeft as usize] = left_x <= -threshold;
            pressed[GamepadButton::LeftStickRight as usize] = left_x >= threshold;
            pressed[GamepadButton::LeftStickUp as usize] = left_y <= -threshold;
            pressed[GamepadButton::LeftStickDown as usize] = left_y >= threshold;

            gyro_rad_per_sec = if entry.info.has_gyro {
                let mut data = [0.0_f32; 3];
                if SDL_GetGamepadSensorData(handle, SDL_SensorType::GYRO, data.as_mut_ptr(), 3) {
                    Some(data)
                } else {
                    None
                }
            } else {
                None
            };
        }

        Some(GamepadSnapshot {
            id,
            name: entry.info.name.clone(),
            pressed,
            left_x,
            left_y,
            right_x,
            right_y,
            gyro_rad_per_sec,
        })
    }

    /// Return the first pressed button across any connected gamepad (useful for
    /// interactive capture when a specific device is selected or auto-detected).
    pub fn first_pressed_on(&self, id: GamepadId, deadzone_percent: u8) -> Option<GamepadButton> {
        self.snapshot(id, deadzone_percent)?.first_pressed()
    }

    /// Configure or clear the R2 adaptive trigger effect on any connected Sony
    /// DualSense / DualSense Edge via SDL3's native `SDL_SendGamepadEffect`
    /// (47-byte `DS5EffectsState_t`). `strength` is clamped to `1..=8`.
    pub fn set_dualsense_r2_trigger_effect(
        &self,
        mode: DualSenseTriggerMode,
        strength: u8,
    ) -> bool {
        let mut payload = [0u8; 47];
        // ucEnableBits1 bit 2 (0x04): enable Right Trigger (R2) effect block.
        payload[0] = 0x04;
        let force = ((u16::from(strength.clamp(1, 8)) * 255) / 8) as u8;
        match mode {
            DualSenseTriggerMode::Off => {
                // Off (0x05): release R2 adaptive trigger resistance.
                payload[10] = 0x05;
            }
            DualSenseTriggerMode::Weapon => {
                // Section / Weapon snap mode (0x02): tactile wall + clean break on R2.
                payload[10] = 0x02;
                payload[11] = 0x20; // start resistance early in pull
                payload[12] = 0x68; // break/snap point mid-pull
                payload[13] = force;
            }
            DualSenseTriggerMode::Continuous => {
                // Continuous resistance mode (0x01): steady spring tension across pull.
                payload[10] = 0x01;
                payload[11] = 0x18; // start position
                payload[12] = force;
            }
            DualSenseTriggerMode::Vibration => {
                // Vibration / Recoil burst mode (0x06): rapid recoil pulse on R2.
                payload[10] = 0x06;
                payload[11] = 0x20; // start position
                payload[12] = force; // amplitude
                payload[13] = 0x1C; // ~28 Hz mechanical burst frequency
            }
            DualSenseTriggerMode::Bow => {
                // Official DualSense Bow mode (0x22): progressive bowstring draw
                // from zone 2 to zone 7 with matching elastic snap-back force (0..=7).
                let level = strength.clamp(1, 8) - 1;
                payload[10] = 0x22;
                payload[11] = (1 << 2) | (1 << 7); // start zone 2, end zone 7
                payload[12] = 0x00;
                payload[13] = (level << 3) | level; // snap-back force | draw force
            }
        }
        let mut any_sent = false;
        for entry in self.open.values() {
            if !entry.info.is_dualsense {
                continue;
            }
            // SAFETY: `entry.handle` is an open PS5 SDL_Gamepad and `payload` is 47 bytes.
            let ok = unsafe {
                SDL_SendGamepadEffect(
                    entry.handle,
                    payload.as_ptr().cast(),
                    payload.len() as core::ffi::c_int,
                )
            };
            any_sent |= ok;
        }
        any_sent
    }
}

impl Drop for Sdl3GamepadHost {
    fn drop(&mut self) {
        let _ = self.set_dualsense_r2_trigger_effect(DualSenseTriggerMode::Off, 1);
        let handles: Vec<*mut SDL_Gamepad> = core::mem::take(&mut self.open)
            .into_values()
            .map(|e| e.handle)
            .collect();
        for handle in handles {
            // SAFETY: Each handle was opened once and is closed once on Drop.
            unsafe {
                SDL_CloseGamepad(handle);
            }
        }
        // SAFETY: Matches SDL_InitSubSystem(SDL_INIT_GAMEPAD) in init().
        unsafe {
            SDL_QuitSubSystem(SDL_INIT_GAMEPAD);
            SDL_Quit();
        }
    }
}

fn sdl_error_string() -> String {
    // SAFETY: SDL_GetError returns a valid static/thread-local C string.
    unsafe {
        let ptr = sdl3_sys::error::SDL_GetError();
        if ptr.is_null() {
            "erro desconhecido SDL3".to_owned()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GamepadAnalogAxis, GamepadButton, normalize_axis_i16};

    #[test]
    fn gamepad_button_keys_and_labels_round_trip_uniquely() {
        for button in GamepadButton::ALL {
            assert_eq!(GamepadButton::from_key(button.key()), Some(button));
            assert_eq!(GamepadButton::from_label(button.label()), Some(button));
        }
    }

    #[test]
    fn analog_axis_normalization_respects_deadzone_and_endpoints() {
        assert_eq!(normalize_axis_i16(0, 20), 0.0);
        assert_eq!(normalize_axis_i16(5_000, 20), 0.0);
        assert!((normalize_axis_i16(32_767, 20) - 1.0).abs() < 1e-4);
        assert!((normalize_axis_i16(-32_768, 20) + 1.0).abs() < 1e-4);
        assert_eq!(
            GamepadAnalogAxis::from_key("left_x"),
            Some(GamepadAnalogAxis::LeftX)
        );
        assert_eq!(
            GamepadAnalogAxis::from_key("right_y"),
            Some(GamepadAnalogAxis::RightY)
        );
    }
}
