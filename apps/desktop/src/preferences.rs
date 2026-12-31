use crate::audio_output::AudioDspSettings;
use crate::input::GamepadMapping;
use std::{collections::BTreeMap, env, fs, io, path::PathBuf};
use sun_host_sdl3::GamepadButton;
use sun_sms_firmware::{SmsFirmwareId, SmsFirmwareScanEntry, SmsFirmwareScanStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub aspect_ratio: String,
    pub graphics_mode: String,
    pub crop_left_column: bool,
    pub sprite_limit_enabled: bool,
    pub integer_scale: bool,
    pub pixel_filter: String,
    pub show_fps: bool,
    /// Single-pass/2-pass WGSL post-processing shader preset, NTSC composite, CRT curvature, and HDR boost.
    pub shader_preset: String,
    pub shader_ntsc_filter: bool,
    pub shader_curvature: bool,
    pub shader_intensity: u8,
    pub shader_hdr_boost: bool,
    pub shader_hdr_gain: u8,
    /// Host frame sync mode: "auto", "vrr" (G-Sync/FreeSync), or "vsync".
    pub sync_mode: String,
    /// Last 3 opened ROM paths (most recent first).
    pub recent_roms: Vec<String>,
    /// Project-wide emulated audio processing policy; defaults to enabled.
    pub audio_enabled: bool,
    /// Host-side audio DSP and conditioning preferences.
    pub audio_volume: u8,
    pub audio_muted: bool,
    pub audio_fm_mode: String,
    pub audio_fm_gain_percent: u16,
    pub audio_transfer_curve: String,
    pub audio_channel_enabled: [bool; 4],
    pub audio_high_pass_enabled: bool,
    pub audio_high_pass_hz: u32,
    pub audio_low_pass_enabled: bool,
    pub audio_low_pass_hz: u32,
    pub audio_soft_clip_enabled: bool,
    pub audio_soft_clip_knee_hundredths: u32,
    /// User-selected directory scanned explicitly by the host firmware manager.
    pub firmware_directory: String,
    /// User-selected ROM library directory for Master System; empty keeps the native dialog default.
    pub roms_directory: String,
    /// User-selected ROM library directory for SG-1000; empty keeps the native dialog default.
    pub sg1000_roms_directory: String,
    /// User-selected ROM library directory for Game Gear; empty keeps the native dialog default.
    pub gg_roms_directory: String,
    /// Game Gear hardware region bit (`"export"` or `"japan"`).
    pub gg_region: String,
    /// Optional 1 KiB Game Gear boot BIOS path and enable toggle (disabled by default).
    pub gg_bios_enabled: bool,
    pub gg_bios_path: String,
    /// Observability & diagnostics settings: `"full"`, `"basic"` (default), or `"zero"`.
    pub monitoring_level: String,
    /// User-selected directory for SUN session/panic logs; empty uses default `SUN/logs`.
    pub logs_directory: String,
    /// User-selected persistent save-state directory (reserved for the snapshot file service).
    pub save_state_directory: String,
    /// User-selected cartridge SRAM directory (reserved for battery-backed persistence).
    pub sram_directory: String,
    /// User-selected controller profile directory (reserved for external profile storage).
    pub controls_directory: String,
    /// User-selected shader directory (reserved for the graphics pipeline).
    pub shaders_directory: String,
    /// Software region used to filter firmware choices; this is not video timing.
    pub firmware_region: String,
    /// SMS hardware variant used to filter firmware choices.
    pub firmware_console: String,
    /// Runtime boot path: catalog firmware by default; compatibility bypass requires explicit opt-in.
    pub firmware_boot_mode: String,
    /// Stable descriptor IDs and selected file paths keyed by "<console>_<region>".
    pub firmware_selections: BTreeMap<String, String>,
    /// Logical Slint key names for the six SMS1 keyboard actions.
    pub keyboard_up: String,
    pub keyboard_down: String,
    pub keyboard_left: String,
    pub keyboard_right: String,
    pub keyboard_button_1: String,
    pub keyboard_button_2: String,
    pub keyboard_pause: String,
    /// Per-player input source selection: "Automático", "Teclado", "Desativado", or gamepad label.
    pub player1_input_source: String,
    pub player2_input_source: String,
    /// Per-player SDL3 gamepad fallback mappings for standard SMS controllers.
    pub player1_gamepad: GamepadMapping,
    pub player2_gamepad: GamepadMapping,
    /// Separate persisted mappings per distinct physical peripheral (`profile_key` -> mapping).
    pub gamepad_profiles: BTreeMap<String, GamepadMapping>,
    /// SMS SegaScope 3-D Glasses presentation policy (`"auto"`, `"left"`, `"right"`).
    pub sms_sega_scope_mode: String,
    /// SMS Light Phaser peripheral settings (Port 1 optical gun).
    pub sms_light_phaser_enabled: bool,
    pub sms_light_phaser_input: String,
    pub sms_light_phaser_axis_x: String,
    pub sms_light_phaser_axis_y: String,
    pub sms_light_phaser_sensitivity: u16,
    pub sms_light_phaser_deadzone: u8,
    pub sms_light_phaser_cal_x: i16,
    pub sms_light_phaser_cal_y: i16,
    pub sms_light_phaser_show_crosshair: bool,
    pub sms_light_phaser_crosshair_size: u8,
    pub sms_light_phaser_dualsense_trigger: bool,
    pub sms_light_phaser_dualsense_mode: String,
    pub sms_light_phaser_dualsense_strength: u8,
    pub sms_light_phaser_fire_key: String,
    pub sms_light_phaser_fire_gamepad: Option<GamepadButton>,
    pub sms_rapid_fire_b1: bool,
    pub sms_rapid_fire_b2: bool,
    /// Independent SG-1000 control settings (never overwritten by SMS or Game Gear).
    pub sg1000_player1_input_source: String,
    pub sg1000_player2_input_source: String,
    pub sg1000_keyboard_up: String,
    pub sg1000_keyboard_down: String,
    pub sg1000_keyboard_left: String,
    pub sg1000_keyboard_right: String,
    pub sg1000_keyboard_button_1: String,
    pub sg1000_keyboard_button_2: String,
    pub sg1000_keyboard_pause: String,
    pub sg1000_rapid_fire_b1: bool,
    pub sg1000_rapid_fire_b2: bool,
    /// Independent Game Gear control settings (1-player built-in pad + START).
    pub gg_input_source: String,
    pub gg_keyboard_up: String,
    pub gg_keyboard_down: String,
    pub gg_keyboard_left: String,
    pub gg_keyboard_right: String,
    pub gg_keyboard_button_1: String,
    pub gg_keyboard_button_2: String,
    pub gg_keyboard_start: String,
    pub gg_rapid_fire_b1: bool,
    pub gg_rapid_fire_b2: bool,
    /// Emulation enhancements & RetroAchievements settings.
    pub save_state_slot: u8,
    pub fast_forward_key: String,
    pub fast_forward_speed: u8,
    pub rewind_enabled: bool,
    pub rewind_seconds: u8,
    pub rewind_key: String,
    pub run_ahead_frames: u8,
    pub ra_enabled: bool,
    pub ra_hardcore: bool,
    pub ra_hud_notifications: bool,
    /// Customizable emulator hotkeys (keyboard modifier + key, plus gamepad modifier + button).
    pub hotkey_save_state: String,
    pub hotkey_load_state: String,
    pub hotkey_pause: String,
    pub hotkey_reset: String,
    pub hotkey_fullscreen: String,
    pub hotkey_mod_save_state: String,
    pub hotkey_mod_load_state: String,
    pub hotkey_mod_fast_forward: String,
    pub hotkey_mod_rewind: String,
    pub hotkey_mod_pause: String,
    pub hotkey_mod_reset: String,
    pub hotkey_mod_fullscreen: String,
    pub gamepad_hotkey_modifier: Option<GamepadButton>,
    pub gamepad_hotkey_save_state: Option<GamepadButton>,
    pub gamepad_hotkey_load_state: Option<GamepadButton>,
    pub gamepad_hotkey_fast_forward: Option<GamepadButton>,
    pub gamepad_hotkey_rewind: Option<GamepadButton>,
    pub gamepad_hotkey_pause: Option<GamepadButton>,
    pub gamepad_hotkey_reset: Option<GamepadButton>,
    pub gamepad_hotkey_fullscreen: Option<GamepadButton>,
}

/// Keyboard labels accepted by the preferences parser and exposed by the GUI selectors.
pub const KEY_BINDING_OPTIONS: [&str; 31] = [
    "↑", "↓", "←", "→", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O",
    "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "Espaço",
];

/// Keyboard labels accepted for emulator hotkeys (adds Function keys and Tab).
pub const HOTKEY_BINDING_OPTIONS: [&str; 44] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Tab", "Espaço",
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "↑", "↓", "←", "→",
];

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aspect_ratio: "4:3".to_owned(),
            graphics_mode: "opengl".to_owned(),
            crop_left_column: false,
            sprite_limit_enabled: true,
            integer_scale: false,
            pixel_filter: "nearest".to_owned(),
            show_fps: true,
            shader_preset: "none".to_owned(),
            shader_ntsc_filter: true,
            shader_curvature: true,
            shader_intensity: 65,
            shader_hdr_boost: false,
            shader_hdr_gain: 130,
            sync_mode: "auto".to_owned(),
            recent_roms: Vec::new(),
            audio_enabled: true,
            audio_volume: 85,
            audio_muted: false,
            audio_fm_mode: "auto".to_owned(),
            audio_fm_gain_percent: 100,
            audio_transfer_curve: "ares_v148".to_owned(),
            audio_channel_enabled: [true; 4],
            audio_high_pass_enabled: true,
            audio_high_pass_hz: 35,
            audio_low_pass_enabled: false,
            audio_low_pass_hz: 7_500,
            audio_soft_clip_enabled: false,
            audio_soft_clip_knee_hundredths: 100,
            firmware_directory: String::new(),
            roms_directory: String::new(),
            sg1000_roms_directory: String::new(),
            gg_roms_directory: String::new(),
            gg_region: "export".to_owned(),
            gg_bios_enabled: false,
            gg_bios_path: String::new(),
            monitoring_level: "basic".to_owned(),
            logs_directory: String::new(),
            save_state_directory: String::new(),
            sram_directory: String::new(),
            controls_directory: String::new(),
            shaders_directory: String::new(),
            firmware_region: "auto".to_owned(),
            firmware_console: "sms1".to_owned(),
            firmware_boot_mode: "compatibility_bypass".to_owned(),
            firmware_selections: BTreeMap::new(),
            keyboard_up: "↑".to_owned(),
            keyboard_down: "↓".to_owned(),
            keyboard_left: "←".to_owned(),
            keyboard_right: "→".to_owned(),
            keyboard_button_1: "Z".to_owned(),
            keyboard_button_2: "X".to_owned(),
            keyboard_pause: "Espaço".to_owned(),
            player1_input_source: "Automático".to_owned(),
            player2_input_source: "Automático".to_owned(),
            player1_gamepad: GamepadMapping::default(),
            player2_gamepad: GamepadMapping::default(),
            gamepad_profiles: BTreeMap::new(),
            sms_sega_scope_mode: "auto".to_owned(),
            sms_light_phaser_enabled: false,
            sms_light_phaser_input: "mouse".to_owned(),
            sms_light_phaser_axis_x: "left_x".to_owned(),
            sms_light_phaser_axis_y: "left_y".to_owned(),
            sms_light_phaser_sensitivity: 100,
            sms_light_phaser_deadzone: 15,
            sms_light_phaser_cal_x: 0,
            sms_light_phaser_cal_y: 0,
            sms_light_phaser_show_crosshair: true,
            sms_light_phaser_crosshair_size: 24,
            sms_light_phaser_dualsense_trigger: false,
            sms_light_phaser_dualsense_mode: "weapon".to_owned(),
            sms_light_phaser_dualsense_strength: 6,
            sms_light_phaser_fire_key: "Z".to_owned(),
            sms_light_phaser_fire_gamepad: Some(GamepadButton::RightTrigger),
            sms_rapid_fire_b1: false,
            sms_rapid_fire_b2: false,
            sg1000_player1_input_source: "Automático".to_owned(),
            sg1000_player2_input_source: "Automático".to_owned(),
            sg1000_keyboard_up: "↑".to_owned(),
            sg1000_keyboard_down: "↓".to_owned(),
            sg1000_keyboard_left: "←".to_owned(),
            sg1000_keyboard_right: "→".to_owned(),
            sg1000_keyboard_button_1: "Z".to_owned(),
            sg1000_keyboard_button_2: "X".to_owned(),
            sg1000_keyboard_pause: "Espaço".to_owned(),
            sg1000_rapid_fire_b1: false,
            sg1000_rapid_fire_b2: false,
            gg_input_source: "Automático".to_owned(),
            gg_keyboard_up: "↑".to_owned(),
            gg_keyboard_down: "↓".to_owned(),
            gg_keyboard_left: "←".to_owned(),
            gg_keyboard_right: "→".to_owned(),
            gg_keyboard_button_1: "Z".to_owned(),
            gg_keyboard_button_2: "X".to_owned(),
            gg_keyboard_start: "Espaço".to_owned(),
            gg_rapid_fire_b1: false,
            gg_rapid_fire_b2: false,
            save_state_slot: 0,
            fast_forward_key: "L".to_owned(),
            fast_forward_speed: 2,
            rewind_enabled: false,
            rewind_seconds: 4,
            rewind_key: "K".to_owned(),
            run_ahead_frames: 0,
            ra_enabled: true,
            ra_hardcore: false,
            ra_hud_notifications: true,
            hotkey_save_state: "F5".to_owned(),
            hotkey_load_state: "F7".to_owned(),
            hotkey_pause: "P".to_owned(),
            hotkey_reset: "F8".to_owned(),
            hotkey_fullscreen: "F11".to_owned(),
            hotkey_mod_save_state: "Nenhum".to_owned(),
            hotkey_mod_load_state: "Nenhum".to_owned(),
            hotkey_mod_fast_forward: "Nenhum".to_owned(),
            hotkey_mod_rewind: "Nenhum".to_owned(),
            hotkey_mod_pause: "Nenhum".to_owned(),
            hotkey_mod_reset: "Nenhum".to_owned(),
            hotkey_mod_fullscreen: "Nenhum".to_owned(),
            gamepad_hotkey_modifier: None,
            gamepad_hotkey_save_state: None,
            gamepad_hotkey_load_state: None,
            gamepad_hotkey_fast_forward: None,
            gamepad_hotkey_rewind: None,
            gamepad_hotkey_pause: None,
            gamepad_hotkey_reset: None,
            gamepad_hotkey_fullscreen: None,
        }
    }
}

impl Preferences {
    /// Load desktop preferences, falling back to safe defaults on any read error.
    pub fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&contents)
    }

    /// Parse known settings and ignore unknown keys for forward compatibility.
    fn parse(contents: &str) -> Self {
        let mut preferences = Self::default();
        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key == "aspect_ratio" && matches!(value, "4:3" | "native" | "real" | "1:1" | "16:9")
            {
                preferences.aspect_ratio = value.to_owned();
            } else if key == "graphics_mode" && matches!(value, "vulkan" | "dx12" | "opengl") {
                preferences.graphics_mode = value.to_owned();
            } else if key == "crop_left_column" && matches!(value, "true" | "false") {
                preferences.crop_left_column = value == "true";
            } else if key == "sprite_limit_enabled" && matches!(value, "true" | "false") {
                preferences.sprite_limit_enabled = value == "true";
            } else if key == "integer_scale" && matches!(value, "true" | "false") {
                preferences.integer_scale = value == "true";
            } else if key == "pixel_filter" && matches!(value, "nearest" | "linear") {
                preferences.pixel_filter = value.to_owned();
            } else if key == "show_fps" && matches!(value, "true" | "false") {
                preferences.show_fps = value == "true";
            } else if key == "audio_enabled" && matches!(value, "true" | "false") {
                preferences.audio_enabled = value == "true";
            } else if key == "audio_volume" {
                if let Ok(vol) = value.parse::<u8>()
                    && vol <= 100
                {
                    preferences.audio_volume = vol;
                }
            } else if key == "audio_muted" && matches!(value, "true" | "false") {
                preferences.audio_muted = value == "true";
            } else if key == "audio_fm_mode" && matches!(value, "off" | "auto" | "on") {
                preferences.audio_fm_mode = value.to_owned();
            } else if key == "audio_fm_gain_percent" {
                if let Ok(parsed) = value.parse::<u16>()
                    && (50..=200).contains(&parsed)
                {
                    preferences.audio_fm_gain_percent = parsed;
                }
            } else if key == "audio_transfer_curve"
                && matches!(
                    value,
                    "ares_v148" | "sn76489_2db_unipolar" | "sn76489_2db_bipolar"
                )
            {
                preferences.audio_transfer_curve = value.to_owned();
            } else if key == "audio_channel_0" && matches!(value, "true" | "false") {
                preferences.audio_channel_enabled[0] = value == "true";
            } else if key == "audio_channel_1" && matches!(value, "true" | "false") {
                preferences.audio_channel_enabled[1] = value == "true";
            } else if key == "audio_channel_2" && matches!(value, "true" | "false") {
                preferences.audio_channel_enabled[2] = value == "true";
            } else if key == "audio_channel_3" && matches!(value, "true" | "false") {
                preferences.audio_channel_enabled[3] = value == "true";
            } else if key == "audio_high_pass_enabled" && matches!(value, "true" | "false") {
                preferences.audio_high_pass_enabled = value == "true";
            } else if key == "audio_high_pass_hz" {
                if let Ok(hz) = value.parse::<u32>()
                    && matches!(hz, 20 | 35 | 60 | 90)
                {
                    preferences.audio_high_pass_hz = hz;
                }
            } else if key == "audio_low_pass_enabled" && matches!(value, "true" | "false") {
                preferences.audio_low_pass_enabled = value == "true";
            } else if key == "audio_low_pass_hz" {
                if let Ok(hz) = value.parse::<u32>()
                    && matches!(hz, 4_000 | 6_000 | 7_500 | 10_000 | 14_000)
                {
                    preferences.audio_low_pass_hz = hz;
                }
            } else if key == "audio_soft_clip_enabled" && matches!(value, "true" | "false") {
                preferences.audio_soft_clip_enabled = value == "true";
            } else if key == "audio_soft_clip_knee_hundredths" {
                if let Ok(knee) = value.parse::<u32>()
                    && matches!(knee, 75 | 100 | 150 | 200)
                {
                    preferences.audio_soft_clip_knee_hundredths = knee;
                }
            } else if key == "firmware_directory" {
                preferences.firmware_directory = value.to_owned();
            } else if key == "roms_directory" {
                preferences.roms_directory = value.to_owned();
            } else if key == "sg1000_roms_directory" {
                preferences.sg1000_roms_directory = value.to_owned();
            } else if key == "gg_roms_directory" {
                preferences.gg_roms_directory = value.to_owned();
            } else if key == "gg_region" && matches!(value, "export" | "japan") {
                preferences.gg_region = value.to_owned();
            } else if key == "gg_bios_enabled" && matches!(value, "true" | "false") {
                preferences.gg_bios_enabled = value == "true";
            } else if key == "gg_bios_path" {
                preferences.gg_bios_path = value.to_owned();
            } else if key == "monitoring_level" && matches!(value, "full" | "basic" | "zero") {
                preferences.monitoring_level = value.to_owned();
            } else if key == "logs_directory" {
                preferences.logs_directory = value.to_owned();
            } else if key == "sms_sega_scope_mode" && matches!(value, "auto" | "left" | "right") {
                preferences.sms_sega_scope_mode = value.to_owned();
            } else if key == "sms_light_phaser_enabled" && matches!(value, "true" | "false") {
                preferences.sms_light_phaser_enabled = value == "true";
            } else if key == "sms_light_phaser_input"
                && matches!(value, "mouse" | "keyboard" | "analog" | "gyro")
            {
                preferences.sms_light_phaser_input = value.to_owned();
            } else if key == "sms_light_phaser_axis_x" && matches!(value, "left_x" | "right_x") {
                preferences.sms_light_phaser_axis_x = value.to_owned();
            } else if key == "sms_light_phaser_axis_y" && matches!(value, "left_y" | "right_y") {
                preferences.sms_light_phaser_axis_y = value.to_owned();
            } else if key == "sms_light_phaser_sensitivity" {
                if let Ok(v) = value.parse::<u16>()
                    && (10..=500).contains(&v)
                {
                    preferences.sms_light_phaser_sensitivity = v;
                }
            } else if key == "sms_light_phaser_deadzone" {
                if let Ok(v) = value.parse::<u8>()
                    && (5..=50).contains(&v)
                {
                    preferences.sms_light_phaser_deadzone = v;
                }
            } else if key == "sms_light_phaser_cal_x" {
                if let Ok(v) = value.parse::<i16>()
                    && (-32..=32).contains(&v)
                {
                    preferences.sms_light_phaser_cal_x = v;
                }
            } else if key == "sms_light_phaser_cal_y" {
                if let Ok(v) = value.parse::<i16>()
                    && (-32..=32).contains(&v)
                {
                    preferences.sms_light_phaser_cal_y = v;
                }
            } else if key == "sms_light_phaser_show_crosshair" && matches!(value, "true" | "false")
            {
                preferences.sms_light_phaser_show_crosshair = value == "true";
            } else if key == "sms_light_phaser_crosshair_size" {
                if let Ok(v) = value.parse::<u8>()
                    && (12..=48).contains(&v)
                {
                    preferences.sms_light_phaser_crosshair_size = v;
                }
            } else if key == "sms_light_phaser_dualsense_trigger"
                && matches!(value, "true" | "false")
            {
                preferences.sms_light_phaser_dualsense_trigger = value == "true";
            } else if key == "sms_light_phaser_dualsense_mode"
                && matches!(value, "weapon" | "continuous" | "vibration" | "bow")
            {
                preferences.sms_light_phaser_dualsense_mode = value.to_owned();
            } else if key == "sms_light_phaser_dualsense_strength" {
                if let Ok(v) = value.parse::<u8>()
                    && (1..=8).contains(&v)
                {
                    preferences.sms_light_phaser_dualsense_strength = v;
                }
            } else if key == "sms_light_phaser_fire_key" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sms_light_phaser_fire_key = value.to_owned();
            } else if key == "sms_light_phaser_fire_gamepad" {
                preferences.sms_light_phaser_fire_gamepad = GamepadButton::from_key(value);
            } else if key == "sms_rapid_fire_b1" && matches!(value, "true" | "false") {
                preferences.sms_rapid_fire_b1 = value == "true";
            } else if key == "sms_rapid_fire_b2" && matches!(value, "true" | "false") {
                preferences.sms_rapid_fire_b2 = value == "true";
            } else if key == "sg1000_player1_input_source" && !value.is_empty() {
                preferences.sg1000_player1_input_source = value.to_owned();
            } else if key == "sg1000_player2_input_source" && !value.is_empty() {
                preferences.sg1000_player2_input_source = value.to_owned();
            } else if key == "sg1000_keyboard_up" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_up = value.to_owned();
            } else if key == "sg1000_keyboard_down" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_down = value.to_owned();
            } else if key == "sg1000_keyboard_left" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_left = value.to_owned();
            } else if key == "sg1000_keyboard_right" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_right = value.to_owned();
            } else if key == "sg1000_keyboard_button_1" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_button_1 = value.to_owned();
            } else if key == "sg1000_keyboard_button_2" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_button_2 = value.to_owned();
            } else if key == "sg1000_keyboard_pause" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.sg1000_keyboard_pause = value.to_owned();
            } else if key == "sg1000_rapid_fire_b1" && matches!(value, "true" | "false") {
                preferences.sg1000_rapid_fire_b1 = value == "true";
            } else if key == "sg1000_rapid_fire_b2" && matches!(value, "true" | "false") {
                preferences.sg1000_rapid_fire_b2 = value == "true";
            } else if key == "gg_input_source" && !value.is_empty() {
                preferences.gg_input_source = value.to_owned();
            } else if key == "gg_keyboard_up" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_up = value.to_owned();
            } else if key == "gg_keyboard_down" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_down = value.to_owned();
            } else if key == "gg_keyboard_left" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_left = value.to_owned();
            } else if key == "gg_keyboard_right" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_right = value.to_owned();
            } else if key == "gg_keyboard_button_1" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_button_1 = value.to_owned();
            } else if key == "gg_keyboard_button_2" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_button_2 = value.to_owned();
            } else if key == "gg_keyboard_start" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.gg_keyboard_start = value.to_owned();
            } else if key == "gg_rapid_fire_b1" && matches!(value, "true" | "false") {
                preferences.gg_rapid_fire_b1 = value == "true";
            } else if key == "gg_rapid_fire_b2" && matches!(value, "true" | "false") {
                preferences.gg_rapid_fire_b2 = value == "true";
            } else if key == "save_state_directory" {
                preferences.save_state_directory = value.to_owned();
            } else if key == "sram_directory" {
                preferences.sram_directory = value.to_owned();
            } else if key == "controls_directory" {
                preferences.controls_directory = value.to_owned();
            } else if key == "shaders_directory" {
                preferences.shaders_directory = value.to_owned();
            } else if key == "firmware_region"
                && matches!(
                    value,
                    "auto" | "brazil" | "usa" | "europe" | "japan" | "korea"
                )
            {
                preferences.firmware_region = value.to_owned();
            } else if key == "firmware_console" && matches!(value, "sms1" | "sms2" | "samsung") {
                preferences.firmware_console = value.to_owned();
            } else if key == "firmware_boot_mode"
                && matches!(value, "selected_firmware" | "compatibility_bypass")
            {
                preferences.firmware_boot_mode = value.to_owned();
            } else if let Some(selection_key) = key.strip_prefix("firmware_selection_")
                && valid_selection_key(selection_key)
                && !value.trim().is_empty()
            {
                preferences
                    .firmware_selections
                    .insert(selection_key.to_owned(), value.to_owned());
            } else if let Some(binding) = key.strip_prefix("keyboard_") {
                match binding {
                    "up" => preferences.keyboard_up = value.to_owned(),
                    "down" => preferences.keyboard_down = value.to_owned(),
                    "left" => preferences.keyboard_left = value.to_owned(),
                    "right" => preferences.keyboard_right = value.to_owned(),
                    "button_1" => preferences.keyboard_button_1 = value.to_owned(),
                    "button_2" => preferences.keyboard_button_2 = value.to_owned(),
                    "pause" => preferences.keyboard_pause = value.to_owned(),
                    _ => {}
                }
            } else if key == "player1_input_source" && !value.trim().is_empty() {
                preferences.player1_input_source = value.to_owned();
            } else if key == "player2_input_source" && !value.trim().is_empty() {
                preferences.player2_input_source = value.to_owned();
            } else if let Some(field) = key.strip_prefix("player1_gamepad_") {
                parse_gamepad_mapping_field(&mut preferences.player1_gamepad, field, value);
            } else if let Some(field) = key.strip_prefix("player2_gamepad_") {
                parse_gamepad_mapping_field(&mut preferences.player2_gamepad, field, value);
            } else if let Some(rest) = key.strip_prefix("gamepad_profile.")
                && let Some((profile_key, field)) = rest.rsplit_once('.')
                && !profile_key.is_empty()
            {
                let entry = preferences
                    .gamepad_profiles
                    .entry(profile_key.to_owned())
                    .or_default();
                parse_gamepad_mapping_field(entry, field, value);
            } else if key == "save_state_slot" {
                if let Ok(slot) = value.parse::<u8>()
                    && slot <= 9
                {
                    preferences.save_state_slot = slot;
                }
            } else if key == "fast_forward_key" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.fast_forward_key = value.to_owned();
            } else if key == "fast_forward_speed" {
                if let Ok(speed) = value.parse::<u8>()
                    && matches!(speed, 0 | 2 | 4)
                {
                    preferences.fast_forward_speed = speed;
                }
            } else if key == "rewind_enabled" && matches!(value, "true" | "false") {
                preferences.rewind_enabled = value == "true";
            } else if key == "rewind_seconds" {
                if let Ok(sec) = value.parse::<u8>()
                    && (3..=5).contains(&sec)
                {
                    preferences.rewind_seconds = sec;
                }
            } else if key == "rewind_key" && KEY_BINDING_OPTIONS.contains(&value) {
                preferences.rewind_key = value.to_owned();
            } else if key == "run_ahead_frames" {
                if let Ok(frames) = value.parse::<u8>()
                    && frames <= 3
                {
                    preferences.run_ahead_frames = frames;
                }
            } else if key == "ra_enabled" && matches!(value, "true" | "false") {
                preferences.ra_enabled = value == "true";
            } else if key == "ra_hardcore" && matches!(value, "true" | "false") {
                preferences.ra_hardcore = value == "true";
            } else if key == "ra_hud_notifications" && matches!(value, "true" | "false") {
                preferences.ra_hud_notifications = value == "true";
            } else if key == "shader_preset" {
                let normalized = sun_sms_presenter::ShaderPreset::from_id(value).as_id();
                preferences.shader_preset = normalized.to_owned();
            } else if key == "shader_ntsc_filter" && matches!(value, "true" | "false") {
                preferences.shader_ntsc_filter = value == "true";
            } else if key == "shader_curvature" && matches!(value, "true" | "false") {
                preferences.shader_curvature = value == "true";
            } else if key == "sync_mode" && matches!(value, "auto" | "vrr" | "vsync") {
                preferences.sync_mode = value.to_owned();
            } else if key == "shader_intensity" {
                if let Ok(v) = value.parse::<u8>()
                    && (10..=100).contains(&v)
                {
                    preferences.shader_intensity = v;
                }
            } else if key == "shader_hdr_boost" && matches!(value, "true" | "false") {
                preferences.shader_hdr_boost = value == "true";
            } else if key == "shader_hdr_gain" {
                if let Ok(v) = value.parse::<u8>()
                    && (100..=160).contains(&v)
                {
                    preferences.shader_hdr_gain = v;
                }
            } else if matches!(key, "recent_rom_0" | "recent_rom_1" | "recent_rom_2")
                && !value.is_empty()
                && !preferences.recent_roms.iter().any(|p| p == value)
                && preferences.recent_roms.len() < 3
            {
                preferences.recent_roms.push(value.to_owned());
            } else if key == "hotkey_save_state" && HOTKEY_BINDING_OPTIONS.contains(&value) {
                preferences.hotkey_save_state = value.to_owned();
            } else if key == "hotkey_load_state" && HOTKEY_BINDING_OPTIONS.contains(&value) {
                preferences.hotkey_load_state = value.to_owned();
            } else if key == "hotkey_pause" && HOTKEY_BINDING_OPTIONS.contains(&value) {
                preferences.hotkey_pause = value.to_owned();
            } else if key == "hotkey_reset" && HOTKEY_BINDING_OPTIONS.contains(&value) {
                preferences.hotkey_reset = value.to_owned();
            } else if key == "hotkey_fullscreen" && HOTKEY_BINDING_OPTIONS.contains(&value) {
                preferences.hotkey_fullscreen = value.to_owned();
            } else if key == "hotkey_mod_save_state"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_save_state = value.to_owned();
            } else if key == "hotkey_mod_load_state"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_load_state = value.to_owned();
            } else if key == "hotkey_mod_fast_forward"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_fast_forward = value.to_owned();
            } else if key == "hotkey_mod_rewind"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_rewind = value.to_owned();
            } else if key == "hotkey_mod_pause"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_pause = value.to_owned();
            } else if key == "hotkey_mod_reset"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_reset = value.to_owned();
            } else if key == "hotkey_mod_fullscreen"
                && matches!(value, "Nenhum" | "Ctrl" | "Alt" | "Shift")
            {
                preferences.hotkey_mod_fullscreen = value.to_owned();
            } else if key == "gamepad_hotkey_modifier" {
                preferences.gamepad_hotkey_modifier = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_save_state" {
                preferences.gamepad_hotkey_save_state = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_load_state" {
                preferences.gamepad_hotkey_load_state = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_fast_forward" {
                preferences.gamepad_hotkey_fast_forward = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_rewind" {
                preferences.gamepad_hotkey_rewind = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_pause" {
                preferences.gamepad_hotkey_pause = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_reset" {
                preferences.gamepad_hotkey_reset = GamepadButton::from_key(value);
            } else if key == "gamepad_hotkey_fullscreen" {
                preferences.gamepad_hotkey_fullscreen = GamepadButton::from_key(value);
            }
        }
        if !preferences.keyboard_bindings_valid() {
            preferences.reset_keyboard_bindings();
        }
        preferences
    }

    /// Persist all host preferences. Firmware paths and selections never enter the runtime.
    pub fn save(&self) -> io::Result<()> {
        let Some(path) = settings_path() else {
            return Ok(());
        };
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        fs::create_dir_all(parent)?;
        let mut contents = format!(
            "aspect_ratio={}\ngraphics_mode={}\ncrop_left_column={}\nsprite_limit_enabled={}\ninteger_scale={}\npixel_filter={}\nshow_fps={}\naudio_enabled={}\naudio_volume={}\naudio_muted={}\naudio_fm_mode={}\naudio_fm_gain_percent={}\naudio_transfer_curve={}\naudio_channel_0={}\naudio_channel_1={}\naudio_channel_2={}\naudio_channel_3={}\naudio_high_pass_enabled={}\naudio_high_pass_hz={}\naudio_low_pass_enabled={}\naudio_low_pass_hz={}\naudio_soft_clip_enabled={}\naudio_soft_clip_knee_hundredths={}\nfirmware_directory={}\nroms_directory={}\nsg1000_roms_directory={}\ngg_roms_directory={}\ngg_region={}\nsave_state_directory={}\nsram_directory={}\ncontrols_directory={}\nshaders_directory={}\nfirmware_region={}\nfirmware_console={}\nfirmware_boot_mode={}\nkeyboard_up={}\nkeyboard_down={}\nkeyboard_left={}\nkeyboard_right={}\nkeyboard_button_1={}\nkeyboard_button_2={}\nkeyboard_pause={}\n",
            self.aspect_ratio,
            self.graphics_mode,
            self.crop_left_column,
            self.sprite_limit_enabled,
            self.integer_scale,
            self.pixel_filter,
            self.show_fps,
            self.audio_enabled,
            self.audio_volume,
            self.audio_muted,
            self.audio_fm_mode,
            self.audio_fm_gain_percent,
            self.audio_transfer_curve,
            self.audio_channel_enabled[0],
            self.audio_channel_enabled[1],
            self.audio_channel_enabled[2],
            self.audio_channel_enabled[3],
            self.audio_high_pass_enabled,
            self.audio_high_pass_hz,
            self.audio_low_pass_enabled,
            self.audio_low_pass_hz,
            self.audio_soft_clip_enabled,
            self.audio_soft_clip_knee_hundredths,
            self.firmware_directory,
            self.roms_directory,
            self.sg1000_roms_directory,
            self.gg_roms_directory,
            self.gg_region,
            self.save_state_directory,
            self.sram_directory,
            self.controls_directory,
            self.shaders_directory,
            self.firmware_region,
            self.firmware_console,
            self.firmware_boot_mode,
            self.keyboard_up,
            self.keyboard_down,
            self.keyboard_left,
            self.keyboard_right,
            self.keyboard_button_1,
            self.keyboard_button_2,
            self.keyboard_pause
        );
        contents.push_str(&format!(
            "gg_bios_enabled={}\ngg_bios_path={}\nmonitoring_level={}\nlogs_directory={}\n",
            self.gg_bios_enabled, self.gg_bios_path, self.monitoring_level, self.logs_directory
        ));
        contents.push_str(&format!(
            "sms_sega_scope_mode={}\nsms_light_phaser_enabled={}\nsms_light_phaser_input={}\nsms_light_phaser_axis_x={}\nsms_light_phaser_axis_y={}\nsms_light_phaser_sensitivity={}\nsms_light_phaser_deadzone={}\nsms_light_phaser_cal_x={}\nsms_light_phaser_cal_y={}\nsms_light_phaser_show_crosshair={}\nsms_light_phaser_crosshair_size={}\nsms_light_phaser_dualsense_trigger={}\nsms_light_phaser_dualsense_mode={}\nsms_light_phaser_dualsense_strength={}\nsms_light_phaser_fire_key={}\nsms_light_phaser_fire_gamepad={}\nsms_rapid_fire_b1={}\nsms_rapid_fire_b2={}\n",
            self.sms_sega_scope_mode,
            self.sms_light_phaser_enabled,
            self.sms_light_phaser_input,
            self.sms_light_phaser_axis_x,
            self.sms_light_phaser_axis_y,
            self.sms_light_phaser_sensitivity,
            self.sms_light_phaser_deadzone,
            self.sms_light_phaser_cal_x,
            self.sms_light_phaser_cal_y,
            self.sms_light_phaser_show_crosshair,
            self.sms_light_phaser_crosshair_size,
            self.sms_light_phaser_dualsense_trigger,
            self.sms_light_phaser_dualsense_mode,
            self.sms_light_phaser_dualsense_strength,
            self.sms_light_phaser_fire_key,
            self.sms_light_phaser_fire_gamepad
                .map(|b| b.key())
                .unwrap_or("none"),
            self.sms_rapid_fire_b1,
            self.sms_rapid_fire_b2,
        ));
        contents.push_str(&format!(
            "sg1000_player1_input_source={}\nsg1000_player2_input_source={}\nsg1000_keyboard_up={}\nsg1000_keyboard_down={}\nsg1000_keyboard_left={}\nsg1000_keyboard_right={}\nsg1000_keyboard_button_1={}\nsg1000_keyboard_button_2={}\nsg1000_keyboard_pause={}\nsg1000_rapid_fire_b1={}\nsg1000_rapid_fire_b2={}\n",
            self.sg1000_player1_input_source,
            self.sg1000_player2_input_source,
            self.sg1000_keyboard_up,
            self.sg1000_keyboard_down,
            self.sg1000_keyboard_left,
            self.sg1000_keyboard_right,
            self.sg1000_keyboard_button_1,
            self.sg1000_keyboard_button_2,
            self.sg1000_keyboard_pause,
            self.sg1000_rapid_fire_b1,
            self.sg1000_rapid_fire_b2,
        ));
        contents.push_str(&format!(
            "gg_input_source={}\ngg_keyboard_up={}\ngg_keyboard_down={}\ngg_keyboard_left={}\ngg_keyboard_right={}\ngg_keyboard_button_1={}\ngg_keyboard_button_2={}\ngg_keyboard_start={}\ngg_rapid_fire_b1={}\ngg_rapid_fire_b2={}\n",
            self.gg_input_source,
            self.gg_keyboard_up,
            self.gg_keyboard_down,
            self.gg_keyboard_left,
            self.gg_keyboard_right,
            self.gg_keyboard_button_1,
            self.gg_keyboard_button_2,
            self.gg_keyboard_start,
            self.gg_rapid_fire_b1,
            self.gg_rapid_fire_b2,
        ));
        for (key, value) in &self.firmware_selections {
            if valid_selection_key(key) {
                contents.push_str(&format!("firmware_selection_{key}={value}\n"));
            }
        }
        contents.push_str(&format!(
            "player1_input_source={}\nplayer2_input_source={}\n",
            self.player1_input_source, self.player2_input_source
        ));
        write_gamepad_mapping_fields(&mut contents, "player1_gamepad", &self.player1_gamepad);
        write_gamepad_mapping_fields(&mut contents, "player2_gamepad", &self.player2_gamepad);
        for (profile_key, mapping) in &self.gamepad_profiles {
            write_gamepad_profile_fields(&mut contents, profile_key, mapping);
        }
        contents.push_str(&format!(
            "save_state_slot={}\nfast_forward_key={}\nfast_forward_speed={}\nrewind_enabled={}\nrewind_seconds={}\nrewind_key={}\nrun_ahead_frames={}\nra_enabled={}\nra_hardcore={}\nra_hud_notifications={}\n",
            self.save_state_slot,
            self.fast_forward_key,
            self.fast_forward_speed,
            self.rewind_enabled,
            self.rewind_seconds,
            self.rewind_key,
            self.run_ahead_frames,
            self.ra_enabled,
            self.ra_hardcore,
            self.ra_hud_notifications
        ));
        contents.push_str(&format!(
            "shader_preset={}\nshader_ntsc_filter={}\nshader_curvature={}\nshader_intensity={}\nshader_hdr_boost={}\nshader_hdr_gain={}\nsync_mode={}\n",
            self.shader_preset,
            self.shader_ntsc_filter,
            self.shader_curvature,
            self.shader_intensity,
            self.shader_hdr_boost,
            self.shader_hdr_gain,
            self.sync_mode,
        ));
        for (idx, rom) in self.recent_roms.iter().take(3).enumerate() {
            contents.push_str(&format!("recent_rom_{idx}={rom}\n"));
        }
        contents.push_str(&format!(
            "hotkey_save_state={}\nhotkey_load_state={}\nhotkey_pause={}\nhotkey_reset={}\nhotkey_fullscreen={}\nhotkey_mod_save_state={}\nhotkey_mod_load_state={}\nhotkey_mod_fast_forward={}\nhotkey_mod_rewind={}\nhotkey_mod_pause={}\nhotkey_mod_reset={}\nhotkey_mod_fullscreen={}\n",
            self.hotkey_save_state,
            self.hotkey_load_state,
            self.hotkey_pause,
            self.hotkey_reset,
            self.hotkey_fullscreen,
            self.hotkey_mod_save_state,
            self.hotkey_mod_load_state,
            self.hotkey_mod_fast_forward,
            self.hotkey_mod_rewind,
            self.hotkey_mod_pause,
            self.hotkey_mod_reset,
            self.hotkey_mod_fullscreen,
        ));
        let gp_opt = |b: Option<GamepadButton>| b.map_or("", GamepadButton::key);
        contents.push_str(&format!(
            "gamepad_hotkey_modifier={}\ngamepad_hotkey_save_state={}\ngamepad_hotkey_load_state={}\ngamepad_hotkey_fast_forward={}\ngamepad_hotkey_rewind={}\ngamepad_hotkey_pause={}\ngamepad_hotkey_reset={}\ngamepad_hotkey_fullscreen={}\n",
            gp_opt(self.gamepad_hotkey_modifier),
            gp_opt(self.gamepad_hotkey_save_state),
            gp_opt(self.gamepad_hotkey_load_state),
            gp_opt(self.gamepad_hotkey_fast_forward),
            gp_opt(self.gamepad_hotkey_rewind),
            gp_opt(self.gamepad_hotkey_pause),
            gp_opt(self.gamepad_hotkey_reset),
            gp_opt(self.gamepad_hotkey_fullscreen),
        ));
        fs::write(path, contents)
    }

    /// Record a ROM path in the 3-item recent history (most recent first, deduplicated).
    pub fn push_recent_rom(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_roms.retain(|existing| existing != trimmed);
        self.recent_roms.insert(0, trimmed.to_owned());
        self.recent_roms.truncate(3);
    }

    /// Build the live GPU post-processing shader configuration from persisted preferences.
    pub fn shader_config(&self) -> sun_sms_presenter::ShaderConfig {
        sun_sms_presenter::ShaderConfig {
            preset: sun_sms_presenter::ShaderPreset::from_id(&self.shader_preset),
            ntsc_filter: self.shader_ntsc_filter,
            curvature: self.shader_curvature,
            hdr_boost: self.shader_hdr_boost,
            hdr_gain_percent: self.shader_hdr_gain,
            intensity_percent: self.shader_intensity,
        }
    }

    /// Reset all keyboard and gamepad emulator hotkeys to their defaults.
    pub fn reset_hotkeys_to_defaults(&mut self) {
        self.hotkey_save_state = "F5".to_owned();
        self.hotkey_load_state = "F7".to_owned();
        self.hotkey_pause = "P".to_owned();
        self.hotkey_reset = "F8".to_owned();
        self.hotkey_fullscreen = "F11".to_owned();
        self.fast_forward_key = "L".to_owned();
        self.rewind_key = "K".to_owned();
        self.hotkey_mod_save_state = "Nenhum".to_owned();
        self.hotkey_mod_load_state = "Nenhum".to_owned();
        self.hotkey_mod_fast_forward = "Nenhum".to_owned();
        self.hotkey_mod_rewind = "Nenhum".to_owned();
        self.hotkey_mod_pause = "Nenhum".to_owned();
        self.hotkey_mod_reset = "Nenhum".to_owned();
        self.hotkey_mod_fullscreen = "Nenhum".to_owned();
        self.gamepad_hotkey_modifier = None;
        self.gamepad_hotkey_save_state = None;
        self.gamepad_hotkey_load_state = None;
        self.gamepad_hotkey_fast_forward = None;
        self.gamepad_hotkey_rewind = None;
        self.gamepad_hotkey_pause = None;
        self.gamepad_hotkey_reset = None;
        self.gamepad_hotkey_fullscreen = None;
    }

    /// Reset a single configuration panel section back to SUN defaults.
    pub fn reset_section_to_defaults(&mut self, section: &str) {
        let d = Self::default();
        match section {
            "video" => {
                self.aspect_ratio = d.aspect_ratio;
                self.graphics_mode = d.graphics_mode;
                self.crop_left_column = d.crop_left_column;
                self.sprite_limit_enabled = d.sprite_limit_enabled;
                self.integer_scale = d.integer_scale;
                self.pixel_filter = d.pixel_filter;
                self.show_fps = d.show_fps;
                self.shader_preset = d.shader_preset;
                self.shader_ntsc_filter = d.shader_ntsc_filter;
                self.shader_curvature = d.shader_curvature;
                self.shader_intensity = d.shader_intensity;
                self.shader_hdr_boost = d.shader_hdr_boost;
                self.shader_hdr_gain = d.shader_hdr_gain;
                self.sync_mode = d.sync_mode;
            }
            "audio" => {
                self.audio_enabled = d.audio_enabled;
                self.audio_volume = d.audio_volume;
                self.audio_muted = d.audio_muted;
                self.audio_fm_mode = d.audio_fm_mode;
                self.audio_fm_gain_percent = d.audio_fm_gain_percent;
                self.audio_transfer_curve = d.audio_transfer_curve;
                self.audio_channel_enabled = d.audio_channel_enabled;
                self.audio_high_pass_enabled = d.audio_high_pass_enabled;
                self.audio_high_pass_hz = d.audio_high_pass_hz;
                self.audio_low_pass_enabled = d.audio_low_pass_enabled;
                self.audio_low_pass_hz = d.audio_low_pass_hz;
                self.audio_soft_clip_enabled = d.audio_soft_clip_enabled;
                self.audio_soft_clip_knee_hundredths = d.audio_soft_clip_knee_hundredths;
            }
            "controls" => {
                self.player1_input_source = d.player1_input_source;
                self.player2_input_source = d.player2_input_source;
                self.player1_gamepad = d.player1_gamepad;
                self.player2_gamepad = d.player2_gamepad;
                self.reset_keyboard_bindings();
            }
            "firmware" => {
                self.firmware_region = d.firmware_region;
                self.firmware_console = d.firmware_console;
                self.firmware_boot_mode = d.firmware_boot_mode;
            }
            "directories" => {
                self.firmware_directory = d.firmware_directory;
                self.roms_directory = d.roms_directory;
                self.sg1000_roms_directory = d.sg1000_roms_directory;
                self.gg_roms_directory = d.gg_roms_directory;
                self.save_state_directory = d.save_state_directory;
                self.sram_directory = d.sram_directory;
                self.controls_directory = d.controls_directory;
                self.shaders_directory = d.shaders_directory;
            }
            "enhancements" => {
                self.save_state_slot = d.save_state_slot;
                self.fast_forward_speed = d.fast_forward_speed;
                self.rewind_enabled = d.rewind_enabled;
                self.rewind_seconds = d.rewind_seconds;
                self.run_ahead_frames = d.run_ahead_frames;
            }
            "hotkeys" => {
                self.reset_hotkeys_to_defaults();
            }
            "retroachievements" => {
                self.ra_enabled = d.ra_enabled;
                self.ra_hardcore = d.ra_hardcore;
                self.ra_hud_notifications = d.ra_hud_notifications;
            }
            _ => {}
        }
    }

    /// Return the persisted mapping for a specific physical peripheral, or default if new.
    pub fn gamepad_mapping_for_profile(&self, profile_key: &str) -> GamepadMapping {
        self.gamepad_profiles
            .get(profile_key)
            .copied()
            .unwrap_or_default()
    }

    /// Return a mutable mapping for a specific physical peripheral, inserting default if new.
    pub fn gamepad_mapping_for_profile_mut(&mut self, profile_key: &str) -> &mut GamepadMapping {
        self.gamepad_profiles
            .entry(profile_key.to_owned())
            .or_default()
    }

    /// Reset a specific peripheral's mapping back to defaults.
    pub fn reset_gamepad_profile(&mut self, profile_key: &str) {
        self.gamepad_profiles
            .insert(profile_key.to_owned(), GamepadMapping::default());
    }

    /// Snapshot the current persisted host audio DSP preferences.
    pub fn audio_dsp_settings(&self) -> AudioDspSettings {
        AudioDspSettings {
            volume_percent: self.audio_volume,
            muted: self.audio_muted,
            fm_mode: self.audio_fm_mode.clone(),
            fm_gain_percent: self.audio_fm_gain_percent,
            transfer_curve: self.audio_transfer_curve.clone(),
            channel_enabled: self.audio_channel_enabled,
            high_pass_enabled: self.audio_high_pass_enabled,
            high_pass_hz: self.audio_high_pass_hz,
            low_pass_enabled: self.audio_low_pass_enabled,
            low_pass_hz: self.audio_low_pass_hz,
            soft_clip_enabled: self.audio_soft_clip_enabled,
            soft_clip_knee_hundredths: self.audio_soft_clip_knee_hundredths,
        }
    }

    /// Apply one named audio DSP preset without changing master volume, mute, or channel mutes.
    pub fn apply_audio_dsp_preset(&mut self, preset: &str) -> bool {
        match preset {
            "neutral" => {
                self.audio_transfer_curve = "ares_v148".to_owned();
                self.audio_high_pass_enabled = false;
                self.audio_low_pass_enabled = false;
                self.audio_soft_clip_enabled = false;
                true
            }
            "console_rc" => {
                self.audio_transfer_curve = "sn76489_2db_unipolar".to_owned();
                self.audio_high_pass_enabled = true;
                self.audio_high_pass_hz = 35;
                self.audio_low_pass_enabled = true;
                self.audio_low_pass_hz = 7_500;
                self.audio_soft_clip_enabled = true;
                self.audio_soft_clip_knee_hundredths = 100;
                true
            }
            "crisp" => {
                self.audio_transfer_curve = "sn76489_2db_bipolar".to_owned();
                self.audio_high_pass_enabled = true;
                self.audio_high_pass_hz = 20;
                self.audio_low_pass_enabled = false;
                self.audio_soft_clip_enabled = false;
                true
            }
            _ => false,
        }
    }

    /// Return the current logical key name for one SMS/SG-1000 keyboard action.
    #[cfg(test)]
    pub fn keyboard_binding(&self, action: &str) -> Option<&str> {
        match action {
            "up" => Some(self.keyboard_up.as_str()),
            "down" => Some(self.keyboard_down.as_str()),
            "left" => Some(self.keyboard_left.as_str()),
            "right" => Some(self.keyboard_right.as_str()),
            "button1" => Some(self.keyboard_button_1.as_str()),
            "button2" => Some(self.keyboard_button_2.as_str()),
            "pause" => Some(self.keyboard_pause.as_str()),
            _ => None,
        }
    }

    /// Apply one unique supported key binding; duplicate keys are rejected atomically.
    #[cfg(test)]
    pub fn set_keyboard_binding(&mut self, action: &str, key: &str) -> bool {
        if !KEY_BINDING_OPTIONS.contains(&key) || self.keyboard_binding(action).is_none() {
            return false;
        }
        let bindings = [
            ("up", self.keyboard_up.as_str()),
            ("down", self.keyboard_down.as_str()),
            ("left", self.keyboard_left.as_str()),
            ("right", self.keyboard_right.as_str()),
            ("button1", self.keyboard_button_1.as_str()),
            ("button2", self.keyboard_button_2.as_str()),
            ("pause", self.keyboard_pause.as_str()),
        ];
        if bindings
            .iter()
            .any(|(other_action, other_key)| *other_action != action && *other_key == key)
        {
            return false;
        }
        match action {
            "up" => self.keyboard_up = key.to_owned(),
            "down" => self.keyboard_down = key.to_owned(),
            "left" => self.keyboard_left = key.to_owned(),
            "right" => self.keyboard_right = key.to_owned(),
            "button1" => self.keyboard_button_1 = key.to_owned(),
            "button2" => self.keyboard_button_2 = key.to_owned(),
            "pause" => self.keyboard_pause = key.to_owned(),
            _ => return false,
        }
        true
    }

    /// Return `[up, down, left, right, button1, button2, pause_or_start]` for the active system.
    pub fn keyboard_bindings_for_system(&self, system: &str) -> [&str; 7] {
        match system {
            "sg1000" => [
                self.sg1000_keyboard_up.as_str(),
                self.sg1000_keyboard_down.as_str(),
                self.sg1000_keyboard_left.as_str(),
                self.sg1000_keyboard_right.as_str(),
                self.sg1000_keyboard_button_1.as_str(),
                self.sg1000_keyboard_button_2.as_str(),
                self.sg1000_keyboard_pause.as_str(),
            ],
            "gg" => [
                self.gg_keyboard_up.as_str(),
                self.gg_keyboard_down.as_str(),
                self.gg_keyboard_left.as_str(),
                self.gg_keyboard_right.as_str(),
                self.gg_keyboard_button_1.as_str(),
                self.gg_keyboard_button_2.as_str(),
                self.gg_keyboard_start.as_str(),
            ],
            _ => [
                self.keyboard_up.as_str(),
                self.keyboard_down.as_str(),
                self.keyboard_left.as_str(),
                self.keyboard_right.as_str(),
                self.keyboard_button_1.as_str(),
                self.keyboard_button_2.as_str(),
                self.keyboard_pause.as_str(),
            ],
        }
    }

    /// Update one keyboard binding strictly for the selected system without
    /// modifying the other systems' persisted bindings.
    pub fn set_keyboard_binding_for_system(
        &mut self,
        system: &str,
        action: &str,
        key: &str,
    ) -> bool {
        if !KEY_BINDING_OPTIONS.contains(&key)
            || !matches!(
                action,
                "up" | "down" | "left" | "right" | "button1" | "button2" | "pause"
            )
        {
            return false;
        }
        let current = self.keyboard_bindings_for_system(system);
        let actions = ["up", "down", "left", "right", "button1", "button2", "pause"];
        if actions
            .iter()
            .zip(current.iter())
            .any(|(other_action, other_key)| *other_action != action && *other_key == key)
        {
            return false;
        }
        match system {
            "sg1000" => match action {
                "up" => self.sg1000_keyboard_up = key.to_owned(),
                "down" => self.sg1000_keyboard_down = key.to_owned(),
                "left" => self.sg1000_keyboard_left = key.to_owned(),
                "right" => self.sg1000_keyboard_right = key.to_owned(),
                "button1" => self.sg1000_keyboard_button_1 = key.to_owned(),
                "button2" => self.sg1000_keyboard_button_2 = key.to_owned(),
                "pause" => self.sg1000_keyboard_pause = key.to_owned(),
                _ => return false,
            },
            "gg" => match action {
                "up" => self.gg_keyboard_up = key.to_owned(),
                "down" => self.gg_keyboard_down = key.to_owned(),
                "left" => self.gg_keyboard_left = key.to_owned(),
                "right" => self.gg_keyboard_right = key.to_owned(),
                "button1" => self.gg_keyboard_button_1 = key.to_owned(),
                "button2" => self.gg_keyboard_button_2 = key.to_owned(),
                "pause" => self.gg_keyboard_start = key.to_owned(),
                _ => return false,
            },
            _ => match action {
                "up" => self.keyboard_up = key.to_owned(),
                "down" => self.keyboard_down = key.to_owned(),
                "left" => self.keyboard_left = key.to_owned(),
                "right" => self.keyboard_right = key.to_owned(),
                "button1" => self.keyboard_button_1 = key.to_owned(),
                "button2" => self.keyboard_button_2 = key.to_owned(),
                "pause" => self.keyboard_pause = key.to_owned(),
                _ => return false,
            },
        }
        true
    }

    /// Verify that all seven actions use supported, distinct key labels.
    fn keyboard_bindings_valid(&self) -> bool {
        let bindings = [
            self.keyboard_up.as_str(),
            self.keyboard_down.as_str(),
            self.keyboard_left.as_str(),
            self.keyboard_right.as_str(),
            self.keyboard_button_1.as_str(),
            self.keyboard_button_2.as_str(),
            self.keyboard_pause.as_str(),
        ];
        bindings.iter().enumerate().all(|(index, key)| {
            KEY_BINDING_OPTIONS.contains(key) && !bindings[..index].contains(key)
        })
    }

    /// Restore the default arrow-key, Z/X and Space (PAUSE NMI) layout.
    fn reset_keyboard_bindings(&mut self) {
        self.keyboard_up = "↑".to_owned();
        self.keyboard_down = "↓".to_owned();
        self.keyboard_left = "←".to_owned();
        self.keyboard_right = "→".to_owned();
        self.keyboard_button_1 = "Z".to_owned();
        self.keyboard_button_2 = "X".to_owned();
        self.keyboard_pause = "Espaço".to_owned();
    }

    /// Update one managed directory. Empty values restore the application default.
    pub fn set_directory(&mut self, key: &str, path: String) -> bool {
        let target = match key {
            "roms" => &mut self.roms_directory,
            "sg1000_roms" => &mut self.sg1000_roms_directory,
            "gg_roms" => &mut self.gg_roms_directory,
            "bios" => &mut self.firmware_directory,
            "save_states" => &mut self.save_state_directory,
            "sram" => &mut self.sram_directory,
            "controls" => &mut self.controls_directory,
            "shaders" => &mut self.shaders_directory,
            _ => return false,
        };
        *target = path;
        true
    }

    /// Return the persisted firmware descriptor ID for one model/region pair.
    pub fn selected_firmware(&self, console: &str, region: &str) -> Option<&str> {
        self.firmware_selections
            .get(&format!("{console}_{region}"))
            .map(|value| value.split_once('|').map_or(value.as_str(), |(id, _)| id))
    }

    /// Return the exact persisted firmware path for one model/region pair.
    pub fn selected_firmware_path(&self, console: &str, region: &str) -> Option<&str> {
        self.firmware_selections
            .get(&format!("{console}_{region}"))
            .and_then(|value| value.split_once('|').map(|(_, path)| path))
            .filter(|path| !path.is_empty())
    }

    /// Persist the selected descriptor ID and exact scanned file path for one model/region pair.
    pub fn set_selected_firmware(&mut self, console: &str, region: &str, id: String, path: String) {
        let key = format!("{console}_{region}");
        if valid_selection_key(&key) {
            self.firmware_selections.insert(key, format!("{id}|{path}"));
        }
    }
}

/// Accept only the fifteen explicit SMS1/SMS2/Samsung × territory selection slots.
fn valid_selection_key(key: &str) -> bool {
    let Some((console, region)) = key.split_once('_') else {
        return false;
    };
    matches!(console, "sms1" | "sms2" | "samsung")
        && matches!(region, "brazil" | "usa" | "europe" | "japan" | "korea")
}

/// Resolve the platform-specific SUN preferences path.
fn settings_path() -> Option<PathBuf> {
    if let Some(app_data) = env::var_os("APPDATA") {
        return Some(
            PathBuf::from(app_data)
                .join("SUN Emulator V2")
                .join("preferences.ini"),
        );
    }
    if let Some(config_home) = env::var_os("XDG_CONFIG_HOME") {
        return Some(
            PathBuf::from(config_home)
                .join("sun-emulator-v2")
                .join("preferences.ini"),
        );
    }
    env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("sun-emulator-v2")
            .join("preferences.ini")
    })
}

/// Resolve the platform-specific root for writable SUN user data.
pub(crate) fn default_data_root() -> Option<PathBuf> {
    if let Some(app_data) = env::var_os("APPDATA") {
        return Some(PathBuf::from(app_data).join("SUN Emulator V2"));
    }
    if let Some(local_data) = env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(local_data).join("SUN Emulator V2"));
    }
    if let Some(data_home) = env::var_os("XDG_DATA_HOME") {
        return Some(PathBuf::from(data_home).join("sun-emulator-v2"));
    }
    env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("sun-emulator-v2")
    })
}

/// Create the default host-side directory tree under the OS user data root.
pub fn ensure_default_directories() -> io::Result<()> {
    let Some(root) = default_data_root() else {
        return Ok(());
    };
    for name in [
        "ROMs",
        "BIOS",
        "Save States",
        "Saves",
        "Controls",
        "Shaders",
    ] {
        fs::create_dir_all(root.join(name))?;
    }
    Ok(())
}

fn firmware_scan_cache_path() -> Option<PathBuf> {
    settings_path().and_then(|path| path.parent().map(|dir| dir.join("firmware_scan.ini")))
}

/// Persist the host firmware scan result for the active directory.
pub fn save_firmware_scan_cache(
    directory: &str,
    entries: &[SmsFirmwareScanEntry],
) -> io::Result<()> {
    let Some(path) = firmware_scan_cache_path() else {
        return Ok(());
    };
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent)?;
    fs::write(path, serialize_firmware_scan_cache(directory, entries))
}

/// Load the persisted firmware scan cache if it matches the active directory.
pub fn load_firmware_scan_cache(directory: &str) -> Vec<SmsFirmwareScanEntry> {
    if directory.trim().is_empty() {
        return Vec::new();
    }
    let Some(path) = firmware_scan_cache_path() else {
        return Vec::new();
    };
    let Ok(contents) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_firmware_scan_cache(&contents, directory)
}

/// Remove any stale persisted firmware scan cache.
pub fn clear_firmware_scan_cache() {
    if let Some(path) = firmware_scan_cache_path() {
        let _ = fs::remove_file(path);
    }
}

fn parse_gamepad_mapping_field(mapping: &mut GamepadMapping, field: &str, value: &str) {
    match field {
        "up" | "down" | "left" | "right" | "button1" | "button2" | "pause" => {
            if let Some(button) = GamepadButton::from_key(value) {
                mapping.set_action(field, button);
            }
        }
        "use_left_stick" if matches!(value, "true" | "false") => {
            mapping.use_left_stick = value == "true";
        }
        "deadzone" => {
            if let Ok(pct) = value.parse::<u8>()
                && (10..=80).contains(&pct)
            {
                mapping.deadzone_percent = pct;
            }
        }
        _ => {}
    }
}

fn write_gamepad_mapping_fields(out: &mut String, prefix: &str, mapping: &GamepadMapping) {
    out.push_str(&format!(
        "{prefix}_up={}\n{prefix}_down={}\n{prefix}_left={}\n{prefix}_right={}\n{prefix}_button1={}\n{prefix}_button2={}\n{prefix}_pause={}\n{prefix}_use_left_stick={}\n{prefix}_deadzone={}\n",
        mapping.up.key(),
        mapping.down.key(),
        mapping.left.key(),
        mapping.right.key(),
        mapping.button_1.key(),
        mapping.button_2.key(),
        mapping.console_pause.key(),
        mapping.use_left_stick,
        mapping.deadzone_percent,
    ));
}

fn write_gamepad_profile_fields(out: &mut String, profile_key: &str, mapping: &GamepadMapping) {
    out.push_str(&format!(
        "gamepad_profile.{profile_key}.up={}\ngamepad_profile.{profile_key}.down={}\ngamepad_profile.{profile_key}.left={}\ngamepad_profile.{profile_key}.right={}\ngamepad_profile.{profile_key}.button1={}\ngamepad_profile.{profile_key}.button2={}\ngamepad_profile.{profile_key}.pause={}\ngamepad_profile.{profile_key}.use_left_stick={}\ngamepad_profile.{profile_key}.deadzone={}\n",
        mapping.up.key(),
        mapping.down.key(),
        mapping.left.key(),
        mapping.right.key(),
        mapping.button_1.key(),
        mapping.button_2.key(),
        mapping.console_pause.key(),
        mapping.use_left_stick,
        mapping.deadzone_percent,
    ));
}

fn serialize_firmware_scan_cache(directory: &str, entries: &[SmsFirmwareScanEntry]) -> String {
    let mut out = format!("directory={directory}\n");
    for entry in entries {
        let status = match &entry.status {
            SmsFirmwareScanStatus::Identified => "identified",
            SmsFirmwareScanStatus::DuplicateHash => "duplicate",
            SmsFirmwareScanStatus::UnknownContent => "unknown",
            SmsFirmwareScanStatus::UnsupportedSize => "unsupported_size",
            SmsFirmwareScanStatus::ReadError(_) => "read_error",
        };
        let id = entry.firmware_id.map(firmware_id_key).unwrap_or("");
        let sha256 = entry
            .sha256
            .map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
            .unwrap_or_default();
        let path = entry.path.to_string_lossy().replace(['\r', '\n'], "");
        out.push_str(&format!(
            "entry={status}|{id}|{}|{sha256}|{path}\n",
            entry.size_bytes
        ));
    }
    out
}

fn parse_firmware_scan_cache(
    contents: &str,
    expected_directory: &str,
) -> Vec<SmsFirmwareScanEntry> {
    let mut directory_matches = false;
    let mut entries = Vec::new();
    for line in contents.lines() {
        if let Some(dir) = line.strip_prefix("directory=") {
            directory_matches = dir == expected_directory;
            continue;
        }
        if !directory_matches {
            continue;
        }
        let Some(rest) = line.strip_prefix("entry=") else {
            continue;
        };
        let mut parts = rest.splitn(5, '|');
        let (Some(status_raw), Some(id_raw), Some(size_raw), Some(sha_raw), Some(path_raw)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let Ok(size_bytes) = size_raw.parse::<u64>() else {
            continue;
        };
        let status = match status_raw {
            "identified" => SmsFirmwareScanStatus::Identified,
            "duplicate" => SmsFirmwareScanStatus::DuplicateHash,
            "unknown" => SmsFirmwareScanStatus::UnknownContent,
            "unsupported_size" => SmsFirmwareScanStatus::UnsupportedSize,
            "read_error" => SmsFirmwareScanStatus::ReadError("cached read error".to_owned()),
            _ => continue,
        };
        let firmware_id = if id_raw.is_empty() {
            None
        } else {
            parse_firmware_id_key(id_raw)
        };
        let sha256 = parse_sha256_hex(sha_raw);
        if path_raw.is_empty() {
            continue;
        }
        entries.push(SmsFirmwareScanEntry {
            path: PathBuf::from(path_raw),
            size_bytes,
            sha256,
            firmware_id,
            status,
        });
    }
    if directory_matches {
        entries
    } else {
        Vec::new()
    }
}

fn firmware_id_key(id: SmsFirmwareId) -> &'static str {
    match id {
        SmsFirmwareId::JapanV21 => "JapanV21",
        SmsFirmwareId::ExportUsEuV13 => "ExportUsEuV13",
        SmsFirmwareId::PrototypeM404 => "PrototypeM404",
        SmsFirmwareId::PrototypeV10 => "PrototypeV10",
        SmsFirmwareId::EuropeV20RegionUnknown => "EuropeV20RegionUnknown",
        SmsFirmwareId::AlexKiddUsEuBrazil1990 => "AlexKiddUsEuBrazil1990",
        SmsFirmwareId::HangOnUsEuV34 => "HangOnUsEuV34",
        SmsFirmwareId::HangOnSafariHuntUsEuBrazilV24 => "HangOnSafariHuntUsEuBrazilV24",
        SmsFirmwareId::MissileDefense3dUsEuV44 => "MissileDefense3dUsEuV44",
        SmsFirmwareId::SamsungGamBoyIiKoreaAlexKidd => "SamsungGamBoyIiKoreaAlexKidd",
        SmsFirmwareId::SonicEurope => "SonicEurope",
        SmsFirmwareId::StoreDisplayUnitUsa => "StoreDisplayUnitUsa",
        SmsFirmwareId::Unclassified128KiBFirmwareVariant => "Unclassified128KiBFirmwareVariant",
    }
}

fn parse_firmware_id_key(raw: &str) -> Option<SmsFirmwareId> {
    match raw {
        "JapanV21" => Some(SmsFirmwareId::JapanV21),
        "ExportUsEuV13" => Some(SmsFirmwareId::ExportUsEuV13),
        "PrototypeM404" => Some(SmsFirmwareId::PrototypeM404),
        "PrototypeV10" => Some(SmsFirmwareId::PrototypeV10),
        "EuropeV20RegionUnknown" => Some(SmsFirmwareId::EuropeV20RegionUnknown),
        "AlexKiddUsEuBrazil1990" => Some(SmsFirmwareId::AlexKiddUsEuBrazil1990),
        "HangOnUsEuV34" => Some(SmsFirmwareId::HangOnUsEuV34),
        "HangOnSafariHuntUsEuBrazilV24" => Some(SmsFirmwareId::HangOnSafariHuntUsEuBrazilV24),
        "MissileDefense3dUsEuV44" => Some(SmsFirmwareId::MissileDefense3dUsEuV44),
        "SamsungGamBoyIiKoreaAlexKidd" => Some(SmsFirmwareId::SamsungGamBoyIiKoreaAlexKidd),
        "SonicEurope" => Some(SmsFirmwareId::SonicEurope),
        "StoreDisplayUnitUsa" => Some(SmsFirmwareId::StoreDisplayUnitUsa),
        "Unclassified128KiBFirmwareVariant" => {
            Some(SmsFirmwareId::Unclassified128KiBFirmwareVariant)
        }
        _ => None,
    }
}

fn parse_sha256_hex(raw: &str) -> Option<[u8; 32]> {
    if raw.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&raw[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn defaults_preserve_existing_video_settings_and_choose_sms1() {
        let preferences = Preferences::default();
        assert_eq!(preferences.aspect_ratio, "4:3");
        assert_eq!(preferences.graphics_mode, "opengl");
        assert!(!preferences.crop_left_column);
        assert!(preferences.sprite_limit_enabled);
        assert!(preferences.audio_enabled);
        assert_eq!(preferences.firmware_region, "auto");
        assert_eq!(preferences.firmware_boot_mode, "compatibility_bypass");
        assert_eq!(preferences.firmware_console, "sms1");
        assert!(preferences.firmware_directory.is_empty());
        assert!(preferences.roms_directory.is_empty());
        assert!(preferences.save_state_directory.is_empty());
        assert!(preferences.sram_directory.is_empty());
        assert!(preferences.controls_directory.is_empty());
        assert!(preferences.shaders_directory.is_empty());
        assert_eq!(preferences.keyboard_up, "↑");
        assert_eq!(preferences.keyboard_down, "↓");
        assert_eq!(preferences.keyboard_left, "←");
        assert_eq!(preferences.keyboard_right, "→");
        assert_eq!(preferences.keyboard_button_1, "Z");
        assert_eq!(preferences.keyboard_button_2, "X");
    }

    #[test]
    fn directory_preferences_parse_and_update_by_stable_key() {
        let mut preferences = Preferences::parse(concat!(
            "roms_directory=D:\\ROMs\n",
            "save_state_directory=D:\\States\n",
            "sram_directory=D:\\Saves\n",
            "controls_directory=D:\\Controls\n",
            "shaders_directory=D:\\Shaders\n",
            "firmware_directory=D:\\BIOS\n",
        ));
        assert_eq!(preferences.roms_directory, r"D:\ROMs");
        assert_eq!(preferences.firmware_directory, r"D:\BIOS");
        assert_eq!(preferences.save_state_directory, r"D:\States");
        assert_eq!(preferences.sram_directory, r"D:\Saves");
        assert_eq!(preferences.controls_directory, r"D:\Controls");
        assert_eq!(preferences.shaders_directory, r"D:\Shaders");
        assert!(preferences.set_directory("sram", String::new()));
        assert!(preferences.sram_directory.is_empty());
        assert!(!preferences.set_directory("unknown", "ignored".to_owned()));
    }

    #[test]
    fn loads_video_and_firmware_preferences_without_losing_safe_defaults() {
        let preferences = Preferences::parse(
            "aspect_ratio=16:9\ngraphics_mode=opengl\ncrop_left_column=true\nsprite_limit_enabled=false\naudio_enabled=false\nfirmware_directory=C:\\BIOS\nfirmware_region=europe\nfirmware_console=sms2\nfirmware_boot_mode=compatibility_bypass\nfirmware_selection_sms2_europe=sms2-sonic-europe|C:\\BIOS\\sonic.sms\nunknown=value\n",
        );
        assert_eq!(preferences.aspect_ratio, "16:9");
        assert_eq!(preferences.graphics_mode, "opengl");
        assert_eq!(
            Preferences::parse("graphics_mode=dx12\n").graphics_mode,
            "dx12"
        );
        assert_eq!(
            Preferences::parse("graphics_mode=unknown_backend\n").graphics_mode,
            "opengl"
        );
        assert!(preferences.crop_left_column);
        assert!(!preferences.sprite_limit_enabled);
        assert!(!preferences.audio_enabled);
        assert_eq!(preferences.firmware_directory, "C:\\BIOS");
        assert_eq!(preferences.firmware_region, "europe");
        assert_eq!(preferences.firmware_console, "sms2");
        assert_eq!(preferences.firmware_boot_mode, "compatibility_bypass");
        assert_eq!(
            preferences.selected_firmware_path("sms2", "europe"),
            Some(r"C:\BIOS\sonic.sms")
        );
        assert_eq!(
            preferences.selected_firmware("sms2", "europe"),
            Some("sms2-sonic-europe")
        );
    }

    #[test]
    fn parses_unique_keyboard_bindings_and_rejects_duplicate_or_unknown_keys() {
        let preferences = Preferences::parse(
            "keyboard_up=W\nkeyboard_down=S\nkeyboard_left=A\nkeyboard_right=D\nkeyboard_button_1=J\nkeyboard_button_2=K\n",
        );
        assert_eq!(preferences.keyboard_up, "W");
        assert_eq!(preferences.keyboard_down, "S");
        assert_eq!(preferences.keyboard_left, "A");
        assert_eq!(preferences.keyboard_right, "D");
        assert_eq!(preferences.keyboard_button_1, "J");
        assert_eq!(preferences.keyboard_button_2, "K");

        let duplicate = Preferences::parse("keyboard_up=W\nkeyboard_down=W\n");
        assert_eq!(duplicate, Preferences::default());

        let unsupported = Preferences::parse("keyboard_up=F11\n");
        assert_eq!(unsupported, Preferences::default());
    }

    #[test]
    fn keyboard_binding_updates_are_unique_and_atomic() {
        let mut preferences = Preferences::default();
        assert!(preferences.set_keyboard_binding("up", "W"));
        assert_eq!(preferences.keyboard_binding("up"), Some("W"));
        assert!(!preferences.set_keyboard_binding("down", "W"));
        assert!(!preferences.set_keyboard_binding("button1", "F11"));
        assert_eq!(preferences.keyboard_binding("down"), Some("↓"));
    }

    #[test]
    fn saves_selections_independently_for_each_region_and_console() {
        let mut preferences = Preferences::default();
        preferences.set_selected_firmware(
            "sms1",
            "usa",
            "sms-export-v1.3".to_owned(),
            "C:\\BIOS\\usa.sms".to_owned(),
        );
        preferences.set_selected_firmware(
            "sms2",
            "europe",
            "sms2-sonic-europe".to_owned(),
            "C:\\BIOS\\sonic.sms".to_owned(),
        );
        assert_eq!(
            preferences.selected_firmware("sms1", "usa"),
            Some("sms-export-v1.3")
        );
        assert_eq!(
            preferences.selected_firmware("sms2", "europe"),
            Some("sms2-sonic-europe")
        );
        assert_eq!(
            preferences.selected_firmware_path("sms1", "usa"),
            Some(r"C:\BIOS\usa.sms")
        );
        assert_eq!(
            preferences.selected_firmware_path("sms2", "europe"),
            Some(r"C:\BIOS\sonic.sms")
        );
        assert_eq!(preferences.selected_firmware("sms1", "europe"), None);
    }

    #[test]
    fn video_presentation_preferences_round_trip_and_reject_invalid_values() {
        let parsed = Preferences::parse(
            "aspect_ratio=native\ninteger_scale=true\npixel_filter=linear\nshow_fps=false\n",
        );
        assert_eq!(parsed.aspect_ratio, "native");
        assert!(parsed.integer_scale);
        assert_eq!(parsed.pixel_filter, "linear");
        assert!(!parsed.show_fps);

        let invalid = Preferences::parse(
            "aspect_ratio=21:9\ninteger_scale=maybe\npixel_filter=crt\nshow_fps=2\n",
        );
        assert_eq!(invalid.aspect_ratio, "4:3");
        assert!(!invalid.integer_scale);
        assert_eq!(invalid.pixel_filter, "nearest");
        assert!(invalid.show_fps);
    }

    #[test]
    fn firmware_scan_cache_round_trips_and_invalidates_on_directory_change() {
        use super::{parse_firmware_scan_cache, serialize_firmware_scan_cache};
        use std::path::PathBuf;
        use sun_sms_firmware::{SmsFirmwareId, SmsFirmwareScanEntry, SmsFirmwareScanStatus};

        let entries = vec![
            SmsFirmwareScanEntry {
                path: PathBuf::from(r"C:\BIOS\alex-kidd.sms"),
                size_bytes: 131_072,
                sha256: Some([0xAB; 32]),
                firmware_id: Some(SmsFirmwareId::AlexKiddUsEuBrazil1990),
                status: SmsFirmwareScanStatus::Identified,
            },
            SmsFirmwareScanEntry {
                path: PathBuf::from(r"C:\BIOS\unknown.bin"),
                size_bytes: 8_192,
                sha256: None,
                firmware_id: None,
                status: SmsFirmwareScanStatus::UnknownContent,
            },
        ];

        let serialized = serialize_firmware_scan_cache(r"C:\BIOS", &entries);
        let restored = parse_firmware_scan_cache(&serialized, r"C:\BIOS");
        assert_eq!(restored, entries);

        let mismatched = parse_firmware_scan_cache(&serialized, r"D:\OTHER");
        assert!(mismatched.is_empty());
    }

    #[test]
    fn per_system_controls_and_special_peripherals_persist_independently_and_validate() {
        use sun_host_sdl3::GamepadButton;
        let raw = "\
sms_sega_scope_mode=left
sms_light_phaser_enabled=true
sms_light_phaser_input=analog
sms_light_phaser_axis_x=right_x
sms_light_phaser_axis_y=right_y
sms_light_phaser_sensitivity=145
sms_light_phaser_deadzone=22
sms_light_phaser_cal_x=-6
sms_light_phaser_cal_y=9
sms_light_phaser_show_crosshair=false
sms_light_phaser_fire_key=C
sms_light_phaser_fire_gamepad=south
sms_rapid_fire_b1=true
sg1000_player1_input_source=Teclado
sg1000_keyboard_button_1=A
sg1000_rapid_fire_b2=true
gg_input_source=Teclado
gg_keyboard_start=Q
gg_rapid_fire_b1=true
";
        let parsed = Preferences::parse(raw);
        assert_eq!(parsed.sms_sega_scope_mode, "left");
        assert!(parsed.sms_light_phaser_enabled);
        assert_eq!(parsed.sms_light_phaser_input, "analog");
        assert_eq!(parsed.sms_light_phaser_axis_x, "right_x");
        assert_eq!(parsed.sms_light_phaser_axis_y, "right_y");
        assert_eq!(parsed.sms_light_phaser_sensitivity, 145);
        assert_eq!(parsed.sms_light_phaser_deadzone, 22);
        assert_eq!(parsed.sms_light_phaser_cal_x, -6);
        assert_eq!(parsed.sms_light_phaser_cal_y, 9);
        assert!(!parsed.sms_light_phaser_show_crosshair);
        assert_eq!(parsed.sms_light_phaser_fire_key, "C");
        assert_eq!(
            parsed.sms_light_phaser_fire_gamepad,
            Some(GamepadButton::South)
        );
        assert!(parsed.sms_rapid_fire_b1);
        // SG-1000 and Game Gear stayed completely isolated from SMS and each other.
        assert_eq!(parsed.sg1000_player1_input_source, "Teclado");
        assert_eq!(parsed.sg1000_keyboard_button_1, "A");
        assert!(parsed.sg1000_rapid_fire_b2);
        assert_eq!(parsed.keyboard_button_1, "Z");
        assert_eq!(parsed.gg_keyboard_start, "Q");
        assert_eq!(parsed.keyboard_pause, "Espaço");
        assert!(parsed.gg_rapid_fire_b1);

        // Invalid values fall back to safe defaults.
        let invalid = Preferences::parse(
            "sms_sega_scope_mode=bogus\nsms_light_phaser_sensitivity=999\nsms_light_phaser_crosshair_size=2\nsms_light_phaser_cal_x=999\n",
        );
        assert_eq!(invalid.sms_sega_scope_mode, "auto");
        assert_eq!(invalid.sms_light_phaser_sensitivity, 100);
        assert_eq!(invalid.sms_light_phaser_crosshair_size, 24);
        assert_eq!(invalid.sms_light_phaser_cal_x, 0);
    }
}
