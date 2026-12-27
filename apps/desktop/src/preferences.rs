use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub aspect_ratio: String,
    pub graphics_mode: String,
    pub crop_left_column: bool,
    pub sprite_limit_enabled: bool,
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
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aspect_ratio: "4:3".to_owned(),
            graphics_mode: "vulkan".to_owned(),
            crop_left_column: false,
            sprite_limit_enabled: true,
            firmware_directory: String::new(),
            firmware_region: "japan".to_owned(),
            firmware_console: "sms1".to_owned(),
            firmware_boot_mode: "selected_firmware".to_owned(),
            firmware_selections: BTreeMap::new(),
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
            } else if key == "graphics_mode" && matches!(value, "vulkan" | "opengl") {
                preferences.graphics_mode = value.to_owned();
            } else if key == "crop_left_column" && matches!(value, "true" | "false") {
                preferences.crop_left_column = value == "true";
            } else if key == "sprite_limit_enabled" && matches!(value, "true" | "false") {
                preferences.sprite_limit_enabled = value == "true";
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
            }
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
            "aspect_ratio={}\ngraphics_mode={}\ncrop_left_column={}\nsprite_limit_enabled={}\nfirmware_directory={}\nfirmware_region={}\nfirmware_console={}\nfirmware_boot_mode={}\n",
            self.aspect_ratio,
            self.graphics_mode,
            self.crop_left_column,
            self.sprite_limit_enabled,
            self.firmware_directory,
            self.firmware_region,
            self.firmware_console,
            self.firmware_boot_mode
        );
        for (key, value) in &self.firmware_selections {
            if valid_selection_key(key) {
                contents.push_str(&format!("firmware_selection_{key}={value}\n"));
            }
        }
        fs::write(path, contents)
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
        assert_eq!(preferences.firmware_region, "japan");
        assert_eq!(preferences.firmware_boot_mode, "selected_firmware");
        assert_eq!(preferences.firmware_console, "sms1");
        assert!(preferences.firmware_directory.is_empty());
    }

    #[test]
    fn loads_video_and_firmware_preferences_without_losing_safe_defaults() {
        let preferences = Preferences::parse(
            "aspect_ratio=16:9\ngraphics_mode=opengl\ncrop_left_column=true\nsprite_limit_enabled=false\nfirmware_directory=C:\\BIOS\nfirmware_region=europe\nfirmware_console=sms2\nfirmware_boot_mode=compatibility_bypass\nfirmware_selection_sms2_europe=sms2-sonic-europe|C:\\BIOS\\sonic.sms\nunknown=value\n",
        );
        assert_eq!(preferences.aspect_ratio, "16:9");
        assert_eq!(preferences.graphics_mode, "opengl");
        assert!(preferences.crop_left_column);
        assert!(!preferences.sprite_limit_enabled);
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
