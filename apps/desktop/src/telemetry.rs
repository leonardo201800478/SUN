use std::{
    env, io,
    path::{Path, PathBuf},
    time::Duration,
};

pub use sun_observability::logging::{
    LogManager, LogRetentionLimits, LogSeverity, LogSubsystem, MonitoringLevel,
    clear_sun_log_files, count_sun_log_files, validate_log_directory,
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
            frame_budget: Duration::from_micros(8_000),
        }
    }
}

impl ObservabilityConfig {
    pub fn from_env() -> Self {
        Self::from_values(
            env::var("SUN_OBSERVABILITY_MODE").ok().as_deref(),
            env::var("SUN_OBSERVABILITY_INTERVAL_MS").ok().as_deref(),
            env::var("SUN_OBSERVABILITY_FRAME_BUDGET_US")
                .ok()
                .as_deref(),
        )
    }

    fn from_values(
        mode: Option<&str>,
        interval_ms: Option<&str>,
        frame_budget_us: Option<&str>,
    ) -> Self {
        let defaults = Self::default();
        let mode = match mode
            .unwrap_or("NORMAL")
            .trim()
            .to_ascii_uppercase()
            .as_str()
        {
            "PROFILE" => ProfileMode::Profile,
            "DEEP" => ProfileMode::Deep,
            _ => ProfileMode::Normal,
        };
        let interval_ms = interval_ms
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(defaults.interval.as_millis() as u64)
            .clamp(100, 60_000);
        let frame_budget_us = frame_budget_us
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

/// Resolve the default SUN logs directory, respecting an optional user override.
pub fn effective_log_directory(configured: &str) -> io::Result<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        return Ok(PathBuf::from(trimmed));
    }
    log_directory()
}

fn log_directory() -> io::Result<PathBuf> {
    if let Some(root) = env::var_os("LOCALAPPDATA").or_else(|| env::var_os("APPDATA")) {
        return Ok(PathBuf::from(root).join("SUN").join("logs"));
    }
    if let Some(root) = env::var_os("XDG_STATE_HOME") {
        return Ok(PathBuf::from(root).join("sun").join("logs"));
    }
    if let Some(home) = env::var_os("HOME") {
        return Ok(PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("sun")
            .join("logs"));
    }
    let executable = env::current_exe()?;
    let parent = executable.parent().unwrap_or_else(|| Path::new("."));
    Ok(parent.join("logs"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_normal_with_one_second_reporting_and_backend_frame_budget() {
        let config = ObservabilityConfig::from_values(None, None, None);
        assert_eq!(config.mode, ProfileMode::Normal);
        assert_eq!(config.interval, Duration::from_millis(1_000));
        assert_eq!(config.frame_budget, Duration::from_micros(8_000));
        assert_eq!(config.mode_label(), "NORMAL");
    }

    #[test]
    fn mode_interval_and_host_frame_budget_are_configurable_and_bounded() {
        let config = ObservabilityConfig::from_values(Some("deep"), Some("1"), Some("20000"));
        assert_eq!(config.mode, ProfileMode::Deep);
        assert_eq!(config.interval, Duration::from_millis(100));
        assert_eq!(config.frame_budget, Duration::from_micros(20_000));

        let invalid = ObservabilityConfig::from_values(Some("invalid"), Some("bad"), Some("0"));
        assert_eq!(invalid.mode, ProfileMode::Normal);
        assert_eq!(invalid.interval, Duration::from_millis(1_000));
        assert_eq!(invalid.frame_budget, Duration::from_micros(8_000));
    }

    #[test]
    fn effective_log_directory_respects_custom_override_and_defaults_to_logs_suffix() {
        let custom = effective_log_directory("C:/custom/sun-logs").expect("custom dir resolves");
        assert_eq!(custom, PathBuf::from("C:/custom/sun-logs"));

        let default = effective_log_directory("   ").expect("default dir resolves");
        assert_eq!(
            default.file_name().and_then(|name| name.to_str()),
            Some("logs")
        );
    }
}
