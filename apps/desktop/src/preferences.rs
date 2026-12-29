use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub aspect_ratio: String,
    pub graphics_mode: String,
    pub crop_left_column: bool,
    pub sprite_limit_enabled: bool,
    /// Project-wide emulated audio processing policy; defaults to enabled.
    pub audio_enabled: bool,
    /// User-selected directory scanned explicitly by the host firmware manager.
    pub firmware_directory: String,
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
}

/// Keyboard labels accepted by the preferences parser and exposed by the GUI selectors.
pub const KEY_BINDING_OPTIONS: [&str; 31] = [
    "↑", "↓", "←", "→", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O",
    "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "Espaço",
];

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aspect_ratio: "4:3".to_owned(),
            graphics_mode: "vulkan".to_owned(),
            crop_left_column: false,
            sprite_limit_enabled: true,
            audio_enabled: true,
            firmware_directory: String::new(),
            firmware_region: "japan".to_owned(),
            firmware_console: "sms1".to_owned(),
            firmware_boot_mode: "selected_firmware".to_owned(),
            firmware_selections: BTreeMap::new(),
            keyboard_up: "↑".to_owned(),
            keyboard_down: "↓".to_owned(),
            keyboard_left: "←".to_owned(),
            keyboard_right: "→".to_owned(),
            keyboard_button_1: "Z".to_owned(),
            keyboard_button_2: "X".to_owned(),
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
            if key == "aspect_ratio" && matches!(value, "4:3" | "1:1" | "16:9") {
                preferences.aspect_ratio = value.to_owned();
            } else if key == "graphics_mode" && value == "vulkan" {
                preferences.graphics_mode = "vulkan".to_owned();
            } else if key == "crop_left_column" && matches!(value, "true" | "false") {
                preferences.crop_left_column = value == "true";
            } else if key == "sprite_limit_enabled" && matches!(value, "true" | "false") {
                preferences.sprite_limit_enabled = value == "true";
            } else if key == "audio_enabled" && matches!(value, "true" | "false") {
                preferences.audio_enabled = value == "true";
            } else if key == "firmware_directory" {
                preferences.firmware_directory = value.to_owned();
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
                    _ => {}
                }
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
            "aspect_ratio={}\ngraphics_mode={}\ncrop_left_column={}\nsprite_limit_enabled={}\naudio_enabled={}\nfirmware_directory={}\\nfirmware_region={}\nfirmware_console={}\nfirmware_boot_mode={}\nkeyboard_up={}\nkeyboard_down={}\nkeyboard_left={}\nkeyboard_right={}\nkeyboard_button_1={}\nkeyboard_button_2={}\n",
            self.aspect_ratio,
            self.graphics_mode,
            self.crop_left_column,
            self.sprite_limit_enabled,
            self.audio_enabled,
            self.firmware_directory,
            self.firmware_region,
            self.firmware_console,
            self.firmware_boot_mode,
            self.keyboard_up,
            self.keyboard_down,
            self.keyboard_left,
            self.keyboard_right,
            self.keyboard_button_1,
            self.keyboard_button_2
        );
        for (key, value) in &self.firmware_selections {
            if valid_selection_key(key) {
                contents.push_str(&format!("firmware_selection_{key}={value}\n"));
            }
        }
        fs::write(path, contents)
    }

    /// Return the current logical key name for one SMS keyboard action.
    pub fn keyboard_binding(&self, action: &str) -> Option<&str> {
        match action {
            "up" => Some(self.keyboard_up.as_str()),
            "down" => Some(self.keyboard_down.as_str()),
            "left" => Some(self.keyboard_left.as_str()),
            "right" => Some(self.keyboard_right.as_str()),
            "button1" => Some(self.keyboard_button_1.as_str()),
            "button2" => Some(self.keyboard_button_2.as_str()),
            _ => None,
        }
    }

    /// Apply one unique supported key binding; duplicate keys are rejected atomically.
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
            _ => return false,
        }
        true
    }

    /// Verify that all six actions use supported, distinct key labels.
    fn keyboard_bindings_valid(&self) -> bool {
        let bindings = [
            self.keyboard_up.as_str(),
            self.keyboard_down.as_str(),
            self.keyboard_left.as_str(),
            self.keyboard_right.as_str(),
            self.keyboard_button_1.as_str(),
            self.keyboard_button_2.as_str(),
        ];
        bindings.iter().enumerate().all(|(index, key)| {
            KEY_BINDING_OPTIONS.contains(key) && !bindings[..index].contains(key)
        })
    }

    /// Restore the default arrow-key and Z/X button layout.
    fn reset_keyboard_bindings(&mut self) {
        self.keyboard_up = "↑".to_owned();
        self.keyboard_down = "↓".to_owned();
        self.keyboard_left = "←".to_owned();
        self.keyboard_right = "→".to_owned();
        self.keyboard_button_1 = "Z".to_owned();
        self.keyboard_button_2 = "X".to_owned();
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

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn defaults_preserve_existing_video_settings_and_choose_sms1() {
        let preferences = Preferences::default();
        assert_eq!(preferences.aspect_ratio, "4:3");
        assert_eq!(preferences.graphics_mode, "vulkan");
        assert!(!preferences.crop_left_column);
        assert!(preferences.sprite_limit_enabled);
        assert!(preferences.audio_enabled);
        assert_eq!(preferences.firmware_region, "japan");
        assert_eq!(preferences.firmware_boot_mode, "selected_firmware");
        assert_eq!(preferences.firmware_console, "sms1");
        assert!(preferences.firmware_directory.is_empty());
        assert_eq!(preferences.keyboard_up, "↑");
        assert_eq!(preferences.keyboard_down, "↓");
        assert_eq!(preferences.keyboard_left, "←");
        assert_eq!(preferences.keyboard_right, "→");
        assert_eq!(preferences.keyboard_button_1, "Z");
        assert_eq!(preferences.keyboard_button_2, "X");
    }

    #[test]
    fn loads_video_and_firmware_preferences_without_losing_safe_defaults() {
        let preferences = Preferences::parse(
            "aspect_ratio=16:9\ngraphics_mode=opengl\ncrop_left_column=true\nsprite_limit_enabled=false\naudio_enabled=false\nfirmware_directory=C:\\BIOS\nfirmware_region=europe\nfirmware_console=sms2\nfirmware_boot_mode=compatibility_bypass\nfirmware_selection_sms2_europe=sms2-sonic-europe|C:\\BIOS\\sonic.sms\nunknown=value\n",
        );
        assert_eq!(preferences.aspect_ratio, "16:9");
        assert_eq!(preferences.graphics_mode, "vulkan");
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
}
