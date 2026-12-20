use std::{env, fs, io, path::PathBuf};

use crate::input::KeyboardBindings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub aspect_ratio: String,
    pub show_fps: bool,
    pub recent_roms: Vec<String>,
    pub keyboard_bindings: KeyboardBindings,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aspect_ratio: "4:3".to_owned(),
            show_fps: true,
            recent_roms: Vec::new(),
            keyboard_bindings: KeyboardBindings::default(),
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

        let mut preferences = Self::default();
        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "aspect_ratio" if matches!(value, "4:3" | "1:1" | "16:9") => {
                    preferences.aspect_ratio = value.to_owned();
                }
                "show_fps" => preferences.show_fps = value == "true",
                "recent" if !value.is_empty() => preferences.recent_roms.push(value.to_owned()),
                _ => {}
            }
        }
        preferences.recent_roms.truncate(10);
        preferences
    }

    pub fn add_recent(&mut self, path: String) {
        self.recent_roms.retain(|existing| existing != &path);
        self.recent_roms.insert(0, path);
        self.recent_roms.truncate(10);
    }

    pub fn save(&self) -> io::Result<()> {
        let Some(path) = settings_path() else {
            return Ok(());
        };
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        fs::create_dir_all(parent)?;

        let mut contents = format!(
            "aspect_ratio={}\nshow_fps={}\n",
            self.aspect_ratio, self.show_fps
        );
        for recent in &self.recent_roms {
            if !recent.contains('\n') && !recent.contains('\r') {
                contents.push_str("recent=");
                contents.push_str(recent);
                contents.push('\n');
            }
        }
        fs::write(path, contents)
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
    fn recent_roms_are_unique_and_bounded() {
        let mut preferences = Preferences::default();
        for index in 0..12 {
            preferences.add_recent(format!("rom-{index}.sms"));
        }
        preferences.add_recent("rom-11.sms".to_owned());
        assert_eq!(preferences.recent_roms.len(), 10);
        assert_eq!(preferences.recent_roms[0], "rom-11.sms");
    }

    #[test]
    fn defaults_are_explicit() {
        let preferences = Preferences::default();
        assert_eq!(preferences.aspect_ratio, "4:3");
        assert!(preferences.show_fps);
        assert!(preferences.recent_roms.is_empty());
    }
}
