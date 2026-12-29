use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Write, BufWriter},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sun_sms_runtime::ProfileMode;

/// Host-side observability settings. These values never influence CHRONOS.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservabilityConfig {
    pub mode: ProfileMode,
    pub interval: Duration,
    pub frame_budget: Duration,
}

impl Default for ObservabilityConfig {
    fn default() -> Self {
        Self {
            mode: ProfileMode::Normal,
            interval: Duration::from_millis(1_000),
            frame_budget: Duration::from_micros(16_683),
        }
    }
}

impl ObservabilityConfig {
    pub fn from_env() -> Self {
        let defaults = Self::default();
        let mode = match env::var("SUN_OBSERVABILITY_MODE")
            .unwrap_or_else(|_| "NORMAL".to_owned())
            .trim()
            .to_ascii_uppercase()
            .as_str()
        {
            "PROFILE" => ProfileMode::Profile,
            "DEEP" => ProfileMode::Deep,
            _ => ProfileMode::Normal,
        };
        let interval_ms = env::var("SUN_OBSERVABILITY_INTERVAL_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(defaults.interval.as_millis() as u64)
            .clamp(100, 60_000);
        let frame_budget_us = env::var("SUN_OBSERVABILITY_FRAME_BUDGET_US")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(defaults.frame_budget.as_micros() as u64);
        Self {
            mode,
            interval: Duration::from_millis(interval_ms),
            frame_budget: Duration::from_micros(frame_budget_us),
        }
    }

    pub const fn mode_label(self) -> &'static str {
        match self.mode {
            ProfileMode::Normal => "NORMAL",
            ProfileMode::Profile => "PROFILE",
            ProfileMode::Deep => "DEEP PROFILE",
        }
    }
}

/// Append-only operational log. It always writes to disk; stdout is used only
/// when a console is attached. Timestamps here are host wall time, not CHRONOS.
pub struct OperationalLog {
    path: PathBuf,
    file: BufWriter<File>,
    console_attached: bool,
}

impl OperationalLog {
    pub fn open() -> io::Result<Self> {
        let directory = log_directory()?;
        fs::create_dir_all(&directory)?;
        let path = directory.join("runtime.log");
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            file: BufWriter::new(file),
            console_attached: io::stdout().is_terminal(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write_line(&mut self, message: &str) -> io::Result<()> {
        let host_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let line = format!("[host_unix_ms={host_unix_ms}] {message}");
        writeln!(self.file, "{line}")?;
        self.file.flush()?;
        if self.console_attached {
            let mut stdout = io::stdout().lock();
            writeln!(stdout, "{line}")?;
            stdout.flush()?;
        }
        Ok(())
    }
}

fn log_directory() -> io::Result<PathBuf> {
    if let Some(root) = env::var_os("LOCALAPPDATA").or_else(|| env::var_os("APPDATA")) {
        return Ok(PathBuf::from(root).join("SUN").join("logs"));
    }
    if let Some(root) = env::var_os("XDG_STATE_HOME") {
        return Ok(PathBuf::from(root).join("sun").join("logs"));
    }
    if let Some(home) = env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".local").join("state").join("sun").join("logs"));
    }
    let executable = env::current_exe()?;
    let parent = executable.parent().unwrap_or_else(|| Path::new("."));
    Ok(parent.join("logs"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_normal_with_one_second_reporting_and_ntsc_budget() {
        // Environment variables are process-global, so test only the stable
        // public defaults by checking the documented constants separately.
        let config = ObservabilityConfig::default();
        assert_eq!(config.mode, ProfileMode::Normal);
        assert_eq!(config.interval, Duration::from_millis(1_000));
        assert_eq!(config.frame_budget, Duration::from_micros(16_683));
        assert_eq!(config.mode_label(), "NORMAL");
    }

}
