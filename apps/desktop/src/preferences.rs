use std::{env, fs, io, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub aspect_ratio: String,
    pub graphics_mode: String,
    pub crop_left_column: bool,
    pub sprite_limit_enabled: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aspect_ratio: "4:3".to_owned(),
            graphics_mode: "vulkan".to_owned(),
            crop_left_column: false,
            sprite_limit_enabled: true,
        }
    }
}

impl Preferences {
    pub fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&contents)
    }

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
            }
        }
        preferences
    }

    /// Convert the desktop toggle into the SMS renderer policy.
    pub fn sms_sprite_limit_mode(&self) -> sun_sms_runtime::SpriteLimitMode {
        if self.sprite_limit_enabled {
            sun_sms_runtime::SpriteLimitMode::HardwareLimit
        } else {
            sun_sms_runtime::SpriteLimitMode::UnlockedCompatibility
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = settings_path() else {
            return Ok(());
        };
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        fs::create_dir_all(parent)?;
        fs::write(
            path,
            format!(
                "aspect_ratio={}\ngraphics_mode={}\ncrop_left_column={}\nsprite_limit_enabled={}\n",
                self.aspect_ratio,
                self.graphics_mode,
                self.crop_left_column,
                self.sprite_limit_enabled
            ),
        )
    }
}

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
    fn defaults_preserve_original_sms_aspect_ratio() {
        assert_eq!(Preferences::default().aspect_ratio, "4:3");
        assert_eq!(Preferences::default().graphics_mode, "vulkan");
        assert!(!Preferences::default().crop_left_column);
        assert!(Preferences::default().sprite_limit_enabled);
        assert_eq!(
            Preferences::default().sms_sprite_limit_mode(),
            sun_sms_runtime::SpriteLimitMode::HardwareLimit
        );
    }

    #[test]
    fn loads_sms_video_preferences_and_preserves_safe_defaults() {
        let preferences = Preferences::parse(
            "aspect_ratio=16:9\ngraphics_mode=opengl\ncrop_left_column=true\nsprite_limit_enabled=false\n",
        );

        assert_eq!(preferences.aspect_ratio, "16:9");
        assert_eq!(preferences.graphics_mode, "opengl");
        assert!(preferences.crop_left_column);
        assert!(!preferences.sprite_limit_enabled);
        assert_eq!(
            preferences.sms_sprite_limit_mode(),
            sun_sms_runtime::SpriteLimitMode::UnlockedCompatibility
        );
    }
}
