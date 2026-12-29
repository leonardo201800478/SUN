use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, IsTerminal, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sun_sms_runtime::ProfileMode;

const LOG_QUEUE_CAPACITY: usize = 4;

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

enum LogCommand {
    Line(String),
    Shutdown,
}

/// Host-owned operational log. The UI submits bounded, low-frequency summaries
/// to a dedicated writer thread; no emulation or presentation hot path performs
/// file I/O. The file is flushed once per accepted summary.
pub struct OperationalLog {
    path: PathBuf,
    sender: SyncSender<LogCommand>,
    writer: Option<JoinHandle<()>>,
    dropped_lines: Arc<AtomicU64>,
}

impl OperationalLog {
    pub fn open() -> io::Result<Self> {
        let directory = log_directory()?;
        Self::open_at(&directory, io::stdout().is_terminal())
    }

    fn open_at(directory: &Path, console_attached: bool) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        let path = directory.join("runtime.log");
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let (sender, receiver) = mpsc::sync_channel(LOG_QUEUE_CAPACITY);
        let dropped_lines = Arc::new(AtomicU64::new(0));
        let writer_dropped_lines = Arc::clone(&dropped_lines);
        let writer = thread::Builder::new()
            .name("sun-operational-log".to_owned())
            .spawn(move || {
                run_log_writer(file, receiver, console_attached, writer_dropped_lines);
            })?;
        Ok(Self {
            path,
            sender,
            writer: Some(writer),
            dropped_lines,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Queue a host timestamped line without blocking the GUI or machine worker.
    pub fn write_line(&self, message: &str) -> io::Result<()> {
        let host_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let line = format!("[host_unix_ms={host_unix_ms}] {message}");
        match self.sender.try_send(LogCommand::Line(line)) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.dropped_lines.fetch_add(1, Ordering::Relaxed);
                Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "operational log queue is full; summary dropped",
                ))
            }
            Err(TrySendError::Disconnected(_)) => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "operational log writer has stopped",
            )),
        }
    }

    /// Drain accepted lines and stop the writer at an orderly host boundary.
    pub fn shutdown(&mut self) {
        if let Some(writer) = self.writer.take() {
            let _ = self.sender.send(LogCommand::Shutdown);
            let _ = writer.join();
        }
    }
}

impl Drop for OperationalLog {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_log_writer(
    file: File,
    receiver: Receiver<LogCommand>,
    console_attached: bool,
    dropped_lines: Arc<AtomicU64>,
) {
    let mut writer = BufWriter::new(file);
    while let Ok(command) = receiver.recv() {
        match command {
            LogCommand::Line(line) => {
                if write_dropped_notice(&mut writer, console_attached, &dropped_lines).is_err() {
                    break;
                }
                if writeln!(writer, "{line}").is_err() || writer.flush().is_err() {
                    break;
                }
                if console_attached {
                    let mut stdout = io::stdout().lock();
                    if writeln!(stdout, "{line}").is_err() || stdout.flush().is_err() {
                        break;
                    }
                }
            }
            LogCommand::Shutdown => {
                let _ = write_dropped_notice(&mut writer, console_attached, &dropped_lines);
                break;
            }
        }
    }
    let _ = writer.flush();
}

fn write_dropped_notice(
    writer: &mut BufWriter<File>,
    console_attached: bool,
    dropped_lines: &AtomicU64,
) -> io::Result<()> {
    let dropped = dropped_lines.swap(0, Ordering::Relaxed);
    if dropped == 0 {
        return Ok(());
    }
    let notice = format!("[host_log_dropped={dropped}] prior summaries were not queued");
    writeln!(writer, "{notice}")?;
    if console_attached {
        let _ = writeln!(io::stdout().lock(), "{notice}");
    }
    Ok(())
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
    fn operational_log_directory_has_a_stable_logs_suffix() {
        assert_eq!(
            log_directory()
                .expect("log directory resolves")
                .file_name()
                .and_then(|name| name.to_str()),
            Some("logs")
        );
    }

    #[test]
    fn operational_log_queue_is_bounded_and_reports_dropped_summaries() {
        let directory = env::temp_dir().join(format!(
            "sun-operational-log-bounded-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("host clock is after epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&directory).expect("temporary log directory");
        let path = directory.join("runtime.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("log file opens");
        let (sender, receiver) = mpsc::sync_channel(LOG_QUEUE_CAPACITY);
        let dropped_lines = Arc::new(AtomicU64::new(0));
        let writer_dropped_lines = Arc::clone(&dropped_lines);
        let (release_tx, release_rx) = mpsc::channel();
        let writer = thread::spawn(move || {
            release_rx.recv().expect("writer release signal");
            run_log_writer(file, receiver, false, writer_dropped_lines);
        });
        let mut log = OperationalLog {
            path: path.clone(),
            sender,
            writer: Some(writer),
            dropped_lines,
        };

        for index in 0..LOG_QUEUE_CAPACITY {
            log.write_line(&format!("queued-{index}"))
                .expect("bounded queue accepts capacity");
        }
        let error = log
            .write_line("overflow")
            .expect_err("queue must reject one item beyond capacity");
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);

        release_tx.send(()).expect("release writer");
        log.shutdown();
        let contents = fs::read_to_string(&path).expect("log contents readable");
        assert!(contents.contains("[host_log_dropped=1]"));
        assert!(contents.contains("queued-0"));
        assert!(contents.contains("queued-3"));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn operational_log_flushes_final_drop_count_on_shutdown() {
        let directory = env::temp_dir().join(format!(
            "sun-operational-log-final-drop-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("host clock is after epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&directory).expect("temporary log directory");
        let path = directory.join("runtime.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("log file opens");
        let dropped_lines = Arc::new(AtomicU64::new(3));
        let (sender, receiver) = mpsc::sync_channel(1);
        sender.send(LogCommand::Shutdown).expect("shutdown queues");

        run_log_writer(file, receiver, false, dropped_lines);

        let contents = fs::read_to_string(&path).expect("log contents readable");
        assert!(contents.contains("[host_log_dropped=3]"));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn operational_log_flushes_queued_summary_on_shutdown() {
        let directory = env::temp_dir().join(format!(
            "sun-operational-log-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("host clock is after epoch")
                .as_nanos()
        ));
        let mut log = OperationalLog::open_at(&directory, false).expect("log opens");
        let path = log.path().to_owned();
        log.write_line("telemetry test").expect("summary queues");
        log.shutdown();

        let contents = fs::read_to_string(&path).expect("log file is readable after shutdown");
        assert!(contents.contains("telemetry test"));
        let _ = fs::remove_dir_all(directory);
    }
}
