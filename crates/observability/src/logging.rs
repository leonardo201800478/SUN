//! Configurable, asynchronous, RAM-first logging and diagnostics infrastructure for SUN V2.
//!
//! Architecture guarantees:
//! - Three user-facing monitoring levels: `Full`, `Basic` (default), and `Zero` (panic-only).
//! - During normal execution, accepted events stay in a bounded chronological RAM buffer
//!   owned by a dedicated worker thread — never blocking CHRONOS, Z80, or audio/video hot paths.
//! - On orderly shutdown, pending channels are drained and retained RAM events are persisted
//!   to an organized `sun-session-*.log` file in the configured log directory.
//! - A dedicated panic hook persists an emergency `sun-panic-*.log` report (message, thread,
//!   location, backtrace, SUN version, session context) even when `MonitoringLevel::Zero` is active.
//!   Limitations: hard process abort (`SIGKILL`/`TerminateProcess`), OS crash, or power loss
//!   cannot run Rust panic hooks or flush RAM buffers.

use std::{
    backtrace::Backtrace,
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    panic::PanicHookInfo,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// User-facing monitoring level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MonitoringLevel {
    /// Detailed technical collection across subsystems, metrics, and state transitions.
    Full = 0,
    /// Recommended default: lifecycle, compatibility, warnings/errors, recoveries, and summaries.
    #[default]
    Basic = 1,
    /// Near-zero instrumentation during normal execution; only fatal panics produce a report.
    Zero = 2,
}

impl MonitoringLevel {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Full,
            2 => Self::Zero,
            _ => Self::Basic,
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "full" | "total" => Some(Self::Full),
            "basic" | "basico" | "normal" => Some(Self::Basic),
            "zero" | "off" | "none" => Some(Self::Zero),
            _ => None,
        }
    }

    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Basic => "basic",
            Self::Zero => "zero",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => "Monitoramento total",
            Self::Basic => "Monitoramento básico",
            Self::Zero => "Zero monitoramento",
        }
    }

    /// Whether an event of `severity` is admitted under this monitoring level.
    pub const fn admits(self, severity: LogSeverity) -> bool {
        match self {
            Self::Full => true,
            Self::Basic => matches!(
                severity,
                LogSeverity::Info | LogSeverity::Warn | LogSeverity::Error | LogSeverity::Fatal
            ),
            Self::Zero => false,
        }
    }
}

/// Consistent severity levels for structured diagnostic events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum LogSeverity {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
    Fatal = 5,
}

impl LogSeverity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Fatal => "FATAL",
        }
    }
}

/// Subsystem owning a diagnostic event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSubsystem {
    Chronos,
    Z80,
    Bus,
    Memory,
    Mapper,
    Vdp,
    Psg,
    Fm,
    Sms,
    Sg1000,
    GameGear,
    Audio,
    Video,
    Session,
    Gui,
    Host,
    Observability,
}

impl LogSubsystem {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Chronos => "CHRONOS",
            Self::Z80 => "Z80",
            Self::Bus => "BUS",
            Self::Memory => "MEMORY",
            Self::Mapper => "MAPPER",
            Self::Vdp => "VDP",
            Self::Psg => "PSG",
            Self::Fm => "FM",
            Self::Sms => "SMS",
            Self::Sg1000 => "SG1000",
            Self::GameGear => "GAMEGEAR",
            Self::Audio => "AUDIO",
            Self::Video => "VIDEO",
            Self::Session => "SESSION",
            Self::Gui => "GUI",
            Self::Host => "HOST",
            Self::Observability => "OBSERVABILITY",
        }
    }
}

/// Compact structured event produced without formatting strings in the emulation hot path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEvent {
    pub sequence: u64,
    pub monotonic_us: u64,
    pub wall_unix_ms: u128,
    pub severity: LogSeverity,
    pub subsystem: LogSubsystem,
    pub session_id: u64,
    pub machine: &'static str,
    pub frame: Option<u64>,
    pub chronos_cycles: Option<u64>,
    pub code: &'static str,
    pub message: String,
    pub context: String,
}

/// Bounded retention and rate limits for RAM buffering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogRetentionLimits {
    pub full_ram_capacity: usize,
    pub basic_ram_capacity: usize,
    pub channel_capacity: usize,
    pub max_message_bytes: usize,
    pub max_repeated_identical: u32,
}

impl Default for LogRetentionLimits {
    fn default() -> Self {
        Self {
            full_ram_capacity: 4_096,
            basic_ram_capacity: 1_024,
            channel_capacity: 256,
            max_message_bytes: 512,
            max_repeated_identical: 8,
        }
    }
}

impl LogRetentionLimits {
    pub const fn ram_capacity_for(self, level: MonitoringLevel) -> usize {
        match level {
            MonitoringLevel::Full => self.full_ram_capacity,
            MonitoringLevel::Basic => self.basic_ram_capacity,
            MonitoringLevel::Zero => 0,
        }
    }
}

/// Lightweight session context snapshot read only if a fatal panic occurs.
#[derive(Debug, Clone, Default)]
pub struct PanicSessionContext {
    pub app_version: String,
    pub log_directory: PathBuf,
    pub active_machine: String,
    pub active_rom: String,
    pub session_id: u64,
    pub last_frame: u64,
    pub monitoring_level: MonitoringLevel,
}

/// Operational status snapshot exposed to the Diagnostics GUI at low frequency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogStatusSnapshot {
    pub level: MonitoringLevel,
    pub worker_running: bool,
    pub stored_in_ram: usize,
    pub ram_capacity: usize,
    pub dropped_events: u64,
    pub total_recorded: u64,
    pub directory: PathBuf,
    pub last_persisted_path: Option<PathBuf>,
    pub last_error: Option<String>,
    pub sun_log_file_count: usize,
}

/// Result of safely cleaning SUN-owned log files from a directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogCleanupReport {
    pub removed: usize,
    pub skipped_active: usize,
    pub skipped_external: usize,
    pub errors: usize,
}

enum WorkerCommand {
    Record(LogEvent),
    SetLevel(MonitoringLevel),
    SetDirectory(PathBuf),
    FlushNow,
    Shutdown,
}

struct SharedState {
    level: AtomicU8,
    worker_running: AtomicBool,
    stored_in_ram: AtomicUsize,
    ram_capacity: AtomicUsize,
    dropped_events: AtomicU64,
    total_recorded: AtomicU64,
    directory: Mutex<PathBuf>,
    last_persisted_path: Mutex<Option<PathBuf>>,
    last_error: Mutex<Option<String>>,
    /// Small emergency ring of recent formatted lines mirrored on flush/transition for panic reports.
    recent_tail: Mutex<VecDeque<String>>,
}

static GLOBAL_PANIC_CONTEXT: OnceLock<Mutex<PanicSessionContext>> = OnceLock::new();
static PANIC_HOOK_INSTALLED: OnceLock<()> = OnceLock::new();

fn global_panic_context() -> &'static Mutex<PanicSessionContext> {
    GLOBAL_PANIC_CONTEXT.get_or_init(|| Mutex::new(PanicSessionContext::default()))
}

/// Asynchronous RAM-first log manager backed by a dedicated worker thread.
pub struct LogManager {
    sender: SyncSender<WorkerCommand>,
    worker: Option<JoinHandle<()>>,
    shared: Arc<SharedState>,
    limits: LogRetentionLimits,
    started_at: Instant,
    next_sequence: AtomicU64,
    active_session_id: AtomicU64,
    app_version: String,
}

impl LogManager {
    pub fn start(
        directory: PathBuf,
        level: MonitoringLevel,
        app_version: impl Into<String>,
        limits: LogRetentionLimits,
    ) -> io::Result<Self> {
        let app_version = app_version.into();
        let ram_cap = limits.ram_capacity_for(level);
        let shared = Arc::new(SharedState {
            level: AtomicU8::new(level as u8),
            worker_running: AtomicBool::new(true),
            stored_in_ram: AtomicUsize::new(0),
            ram_capacity: AtomicUsize::new(ram_cap),
            dropped_events: AtomicU64::new(0),
            total_recorded: AtomicU64::new(0),
            directory: Mutex::new(directory.clone()),
            last_persisted_path: Mutex::new(None),
            last_error: Mutex::new(None),
            recent_tail: Mutex::new(VecDeque::with_capacity(64)),
        });

        if let Ok(mut ctx) = global_panic_context().lock() {
            ctx.app_version = app_version.clone();
            ctx.log_directory = directory.clone();
            ctx.monitoring_level = level;
        }

        let (sender, receiver) = mpsc::sync_channel(limits.channel_capacity.max(16));
        let worker_shared = Arc::clone(&shared);
        let worker_version = app_version.clone();
        let worker = thread::Builder::new()
            .name("sun-log-worker".to_owned())
            .spawn(move || {
                run_log_worker(
                    receiver,
                    worker_shared,
                    directory,
                    level,
                    limits,
                    worker_version,
                );
            })?;

        Ok(Self {
            sender,
            worker: Some(worker),
            shared,
            limits,
            started_at: Instant::now(),
            next_sequence: AtomicU64::new(1),
            active_session_id: AtomicU64::new(0),
            app_version,
        })
    }

    /// Install the global process panic hook once so fatal panics produce an emergency
    /// report even when `MonitoringLevel::Zero` is active.
    pub fn install_panic_hook(&self) {
        PANIC_HOOK_INSTALLED.get_or_init(|| {
            let previous = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    write_emergency_panic_report_from_hook(info);
                }));
                previous(info);
            }));
        });
    }

    pub fn level(&self) -> MonitoringLevel {
        MonitoringLevel::from_u8(self.shared.level.load(Ordering::Acquire))
    }

    pub fn set_level(&self, level: MonitoringLevel) {
        self.shared.level.store(level as u8, Ordering::Release);
        self.shared
            .ram_capacity
            .store(self.limits.ram_capacity_for(level), Ordering::Relaxed);
        if let Ok(mut ctx) = global_panic_context().lock() {
            ctx.monitoring_level = level;
        }
        let _ = self.sender.try_send(WorkerCommand::SetLevel(level));
    }

    /// Update the persistence directory without interrupting an active session or losing RAM events.
    pub fn set_directory(&self, directory: PathBuf) -> io::Result<()> {
        validate_log_directory(&directory)?;
        if let Ok(mut dir) = self.shared.directory.lock() {
            *dir = directory.clone();
        }
        if let Ok(mut ctx) = global_panic_context().lock() {
            ctx.log_directory = directory.clone();
        }
        let _ = self.sender.try_send(WorkerCommand::SetDirectory(directory));
        Ok(())
    }

    pub fn directory(&self) -> PathBuf {
        self.shared
            .directory
            .lock()
            .map(|d| d.clone())
            .unwrap_or_default()
    }

    pub fn update_session_context(&self, session_id: u64, machine: &str, rom: &str, frame: u64) {
        self.active_session_id.store(session_id, Ordering::Relaxed);
        if let Ok(mut ctx) = global_panic_context().lock() {
            ctx.session_id = session_id;
            ctx.active_machine = machine.to_owned();
            ctx.active_rom = rom.to_owned();
            ctx.last_frame = frame;
        }
    }

    /// Cheap, non-blocking event submission.
    ///
    /// In `MonitoringLevel::Zero`, returns immediately after one atomic load with
    /// zero allocations, zero channel traffic, and zero RAM retention.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        severity: LogSeverity,
        subsystem: LogSubsystem,
        machine: &'static str,
        frame: Option<u64>,
        chronos_cycles: Option<u64>,
        code: &'static str,
        message: impl Into<String>,
        context: impl Into<String>,
    ) -> bool {
        let level = self.level();
        if !level.admits(severity) {
            return false;
        }
        let mut msg = message.into();
        if msg.len() > self.limits.max_message_bytes {
            msg.truncate(self.limits.max_message_bytes);
        }
        let mut ctx = context.into();
        if ctx.len() > self.limits.max_message_bytes {
            ctx.truncate(self.limits.max_message_bytes);
        }
        let event = LogEvent {
            sequence: self.next_sequence.fetch_add(1, Ordering::Relaxed),
            monotonic_us: self
                .started_at
                .elapsed()
                .as_micros()
                .min(u128::from(u64::MAX)) as u64,
            wall_unix_ms: unix_ms_now(),
            severity,
            subsystem,
            session_id: self.active_session_id.load(Ordering::Relaxed),
            machine,
            frame,
            chronos_cycles,
            code,
            message: msg,
            context: ctx,
        };
        match self.sender.try_send(WorkerCommand::Record(event)) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.shared.dropped_events.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// Request an explicit flush of retained RAM logs to disk (non-blocking).
    pub fn request_flush(&self) {
        let _ = self.sender.try_send(WorkerCommand::FlushNow);
    }

    /// Return a low-frequency operational status snapshot for the Diagnostics UI.
    pub fn status_snapshot(&self) -> LogStatusSnapshot {
        let directory = self.directory();
        let sun_log_file_count = count_sun_log_files(&directory).unwrap_or(0);
        LogStatusSnapshot {
            level: self.level(),
            worker_running: self.shared.worker_running.load(Ordering::Acquire),
            stored_in_ram: self.shared.stored_in_ram.load(Ordering::Relaxed),
            ram_capacity: self.shared.ram_capacity.load(Ordering::Relaxed),
            dropped_events: self.shared.dropped_events.load(Ordering::Relaxed),
            total_recorded: self.shared.total_recorded.load(Ordering::Relaxed),
            directory,
            last_persisted_path: self
                .shared
                .last_persisted_path
                .lock()
                .ok()
                .and_then(|p| p.clone()),
            last_error: self.shared.last_error.lock().ok().and_then(|e| e.clone()),
            sun_log_file_count,
        }
    }

    /// Produce an explicit emergency panic report to disk (also testable directly without aborting).
    pub fn write_panic_report(
        &self,
        subsystem: &str,
        thread_name: &str,
        location: &str,
        message: &str,
    ) -> io::Result<PathBuf> {
        let ctx = PanicSessionContext {
            app_version: self.app_version.clone(),
            log_directory: self.directory(),
            active_machine: global_panic_context()
                .lock()
                .map(|c| c.active_machine.clone())
                .unwrap_or_default(),
            active_rom: global_panic_context()
                .lock()
                .map(|c| c.active_rom.clone())
                .unwrap_or_default(),
            session_id: self.active_session_id.load(Ordering::Relaxed),
            last_frame: global_panic_context()
                .lock()
                .map(|c| c.last_frame)
                .unwrap_or(0),
            monitoring_level: self.level(),
        };
        let tail = self
            .shared
            .recent_tail
            .lock()
            .map(|q| q.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        write_panic_report_file(&ctx, subsystem, thread_name, location, message, &tail)
    }

    /// Drain pending events, consolidate RAM buffers, persist to disk, and stop the worker cleanly.
    pub fn shutdown(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.sender.send(WorkerCommand::Shutdown);
            let _ = worker.join();
        }
    }
}

impl Drop for LogManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_log_worker(
    receiver: Receiver<WorkerCommand>,
    shared: Arc<SharedState>,
    mut directory: PathBuf,
    mut level: MonitoringLevel,
    limits: LogRetentionLimits,
    app_version: String,
) {
    let mut ram_buffer: VecDeque<LogEvent> =
        VecDeque::with_capacity(limits.ram_capacity_for(level));
    let mut last_signature: Option<(LogSubsystem, &'static str, String)> = None;
    let mut repeat_count: u32 = 0;

    while let Ok(cmd) = receiver.recv() {
        match cmd {
            WorkerCommand::Record(event) => {
                if !level.admits(event.severity) {
                    continue;
                }
                let sig = (event.subsystem, event.code, event.message.clone());
                if last_signature.as_ref() == Some(&sig) {
                    repeat_count = repeat_count.saturating_add(1);
                    if repeat_count > limits.max_repeated_identical {
                        shared.dropped_events.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                } else {
                    last_signature = Some(sig);
                    repeat_count = 1;
                }

                let cap = limits.ram_capacity_for(level);
                if cap == 0 {
                    continue;
                }
                if ram_buffer.len() >= cap {
                    ram_buffer.pop_front();
                    shared.dropped_events.fetch_add(1, Ordering::Relaxed);
                }
                if let Ok(mut tail) = shared.recent_tail.lock() {
                    if tail.len() >= 64 {
                        tail.pop_front();
                    }
                    tail.push_back(format_event_line(&event));
                }
                ram_buffer.push_back(event);
                shared
                    .stored_in_ram
                    .store(ram_buffer.len(), Ordering::Relaxed);
                shared.total_recorded.fetch_add(1, Ordering::Relaxed);
            }
            WorkerCommand::SetLevel(new_level) => {
                level = new_level;
                let cap = limits.ram_capacity_for(level);
                if cap == 0 {
                    ram_buffer.clear();
                    shared.stored_in_ram.store(0, Ordering::Relaxed);
                } else {
                    while ram_buffer.len() > cap {
                        ram_buffer.pop_front();
                        shared.dropped_events.fetch_add(1, Ordering::Relaxed);
                    }
                    shared
                        .stored_in_ram
                        .store(ram_buffer.len(), Ordering::Relaxed);
                }
            }
            WorkerCommand::SetDirectory(new_dir) => {
                directory = new_dir;
            }
            WorkerCommand::FlushNow => {
                if !ram_buffer.is_empty() {
                    persist_ram_buffer(&directory, &ram_buffer, &shared, level, &app_version);
                }
            }
            WorkerCommand::Shutdown => {
                if level != MonitoringLevel::Zero && !ram_buffer.is_empty() {
                    persist_ram_buffer(&directory, &ram_buffer, &shared, level, &app_version);
                }
                break;
            }
        }
    }

    shared.worker_running.store(false, Ordering::Release);
}

fn persist_ram_buffer(
    directory: &Path,
    ram_buffer: &VecDeque<LogEvent>,
    shared: &SharedState,
    level: MonitoringLevel,
    app_version: &str,
) {
    if let Err(err) = fs::create_dir_all(directory) {
        if let Ok(mut last_err) = shared.last_error.lock() {
            *last_err = Some(format!("Falha ao criar diretório de logs: {err}"));
        }
        return;
    }
    let filename = format!("sun-session-{}-{}.log", unix_ms_now(), std::process::id());
    let path = directory.join(filename);
    let result = (|| -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)?;
        let mut writer = BufWriter::new(file);
        writeln!(
            writer,
            "# SUN v{app_version} Session Log | level={} | retained={} | dropped={}",
            level.as_key(),
            ram_buffer.len(),
            shared.dropped_events.load(Ordering::Relaxed)
        )?;
        for event in ram_buffer {
            writeln!(writer, "{}", format_event_line(event))?;
        }
        writer.flush()?;
        Ok(())
    })();

    match result {
        Ok(()) => {
            if let Ok(mut p) = shared.last_persisted_path.lock() {
                *p = Some(path);
            }
            if let Ok(mut e) = shared.last_error.lock() {
                *e = None;
            }
        }
        Err(err) => {
            if let Ok(mut e) = shared.last_error.lock() {
                *e = Some(format!("Falha ao persistir log: {err}"));
            }
        }
    }
}

fn format_event_line(event: &LogEvent) -> String {
    let frame_str = event
        .frame
        .map(|f| format!(" frame={f}"))
        .unwrap_or_default();
    let cycles_str = event
        .chronos_cycles
        .map(|c| format!(" chronos={c}"))
        .unwrap_or_default();
    let ctx_str = if event.context.is_empty() {
        String::new()
    } else {
        format!(" | {}", event.context)
    };
    format!(
        "[seq={} mono_us={} wall_ms={}] [{}] [{}] [sess={} mach={}{}{}] {} — {}{}",
        event.sequence,
        event.monotonic_us,
        event.wall_unix_ms,
        event.severity.as_str(),
        event.subsystem.as_str(),
        event.session_id,
        event.machine,
        frame_str,
        cycles_str,
        event.code,
        event.message,
        ctx_str
    )
}

fn write_emergency_panic_report_from_hook(info: &PanicHookInfo<'_>) {
    let ctx = global_panic_context()
        .lock()
        .map(|c| c.clone())
        .unwrap_or_default();
    let thread_name = thread::current()
        .name()
        .unwrap_or("unnamed-thread")
        .to_owned();
    let location = info
        .location()
        .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
        .unwrap_or_else(|| "unknown".to_owned());
    let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_owned()
    };
    let _ = write_panic_report_file(&ctx, "PANIC", &thread_name, &location, &message, &[]);
}

fn write_panic_report_file(
    ctx: &PanicSessionContext,
    subsystem: &str,
    thread_name: &str,
    location: &str,
    message: &str,
    recent_tail: &[String],
) -> io::Result<PathBuf> {
    let dir = if ctx.log_directory.as_os_str().is_empty() {
        std::env::temp_dir().join("sun-logs")
    } else {
        ctx.log_directory.clone()
    };
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!(
        "sun-panic-{}-{}.log",
        unix_ms_now(),
        std::process::id()
    ));
    let mut file = File::create(&path)?;
    let backtrace = Backtrace::force_capture();
    writeln!(file, "=== SUN FATAL PANIC REPORT ===")?;
    writeln!(file, "version: {}", ctx.app_version)?;
    writeln!(file, "wall_unix_ms: {}", unix_ms_now())?;
    writeln!(file, "monitoring_level: {}", ctx.monitoring_level.as_key())?;
    writeln!(file, "subsystem: {subsystem}")?;
    writeln!(file, "thread: {thread_name}")?;
    writeln!(file, "location: {location}")?;
    writeln!(file, "message: {message}")?;
    writeln!(
        file,
        "session: id={} machine={} rom={} last_frame={}",
        ctx.session_id, ctx.active_machine, ctx.active_rom, ctx.last_frame
    )?;
    if !recent_tail.is_empty() {
        writeln!(file, "\n--- Recent RAM Events ({}) ---", recent_tail.len())?;
        for line in recent_tail {
            writeln!(file, "{line}")?;
        }
    }
    writeln!(file, "\n--- Backtrace ---\n{backtrace}")?;
    file.flush()?;
    Ok(path)
}

/// Validate that a log directory can be created and written to.
pub fn validate_log_directory(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let probe = directory.join(format!(".sun-write-probe-{}", std::process::id()));
    let mut f = File::create(&probe)?;
    f.write_all(b"ok")?;
    drop(f);
    let _ = fs::remove_file(&probe);
    Ok(())
}

/// Identify whether a filename belongs strictly to SUN's logging system.
pub fn is_sun_owned_log_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name == "runtime.log"
        || ((name.starts_with("sun-session-") || name.starts_with("sun-panic-"))
            && name.ends_with(".log"))
}

/// Count SUN-owned log files currently present in `directory`.
pub fn count_sun_log_files(directory: &Path) -> io::Result<usize> {
    if !directory.exists() {
        return Ok(0);
    }
    let mut count = 0usize;
    for entry in fs::read_dir(directory)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if path.is_file() && is_sun_owned_log_file(&path) {
            count += 1;
        }
    }
    Ok(count)
}

/// Safely delete only SUN-owned log files in `directory`, never touching external files
/// or the currently active log file.
pub fn clear_sun_log_files(
    directory: &Path,
    active_log_path: Option<&Path>,
) -> io::Result<LogCleanupReport> {
    let mut report = LogCleanupReport::default();
    if !directory.exists() {
        return Ok(report);
    }
    for entry in fs::read_dir(directory)? {
        let Ok(entry) = entry else {
            report.errors += 1;
            continue;
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if !is_sun_owned_log_file(&path) {
            report.skipped_external += 1;
            continue;
        }
        if active_log_path.is_some_and(|active| active == path) {
            report.skipped_active += 1;
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => report.removed += 1,
            Err(_) => report.errors += 1,
        }
    }
    Ok(report)
}

fn unix_ms_now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_log_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sun-obs-{tag}-{}-{}",
            std::process::id(),
            unix_ms_now()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn monitoring_levels_filter_and_zero_emits_no_operational_logs() {
        let dir = temp_log_dir("levels");
        let mut mgr = LogManager::start(
            dir.clone(),
            MonitoringLevel::Zero,
            "0.3.0-test",
            LogRetentionLimits::default(),
        )
        .unwrap();

        assert!(!mgr.record(
            LogSeverity::Info,
            LogSubsystem::Session,
            "SMS",
            Some(1),
            Some(100),
            "BOOT",
            "should not record in Zero",
            ""
        ));
        assert!(!mgr.record(
            LogSeverity::Error,
            LogSubsystem::Audio,
            "SMS",
            Some(2),
            Some(200),
            "ERR",
            "still skipped in Zero",
            ""
        ));
        mgr.shutdown();

        // Zero mode must not create any session log file on normal shutdown.
        assert_eq!(count_sun_log_files(&dir).unwrap(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_monitoring_still_produces_emergency_panic_report() {
        let dir = temp_log_dir("panic-zero");
        let mut mgr = LogManager::start(
            dir.clone(),
            MonitoringLevel::Zero,
            "0.3.0-test",
            LogRetentionLimits::default(),
        )
        .unwrap();
        mgr.update_session_context(42, "Game Gear", "Sonic.gg", 120);

        let report_path = mgr
            .write_panic_report(
                "Z80",
                "sun-gg-runtime",
                "machine.rs:42:1",
                "simulated fatal panic",
            )
            .unwrap();
        let contents = fs::read_to_string(&report_path).unwrap();
        assert!(contents.contains("SUN FATAL PANIC REPORT"));
        assert!(contents.contains("monitoring_level: zero"));
        assert!(contents.contains("simulated fatal panic"));
        assert!(contents.contains("machine=Game Gear"));
        assert!(contents.contains("Backtrace"));

        mgr.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ram_retention_chronological_order_bounded_capacity_and_shutdown_persistence() {
        let dir = temp_log_dir("ram-persist");
        let limits = LogRetentionLimits {
            full_ram_capacity: 5,
            basic_ram_capacity: 5,
            channel_capacity: 64,
            max_message_bytes: 256,
            max_repeated_identical: 8,
        };
        let mut mgr =
            LogManager::start(dir.clone(), MonitoringLevel::Full, "0.3.0-test", limits).unwrap();

        for i in 0..8 {
            assert!(mgr.record(
                LogSeverity::Debug,
                LogSubsystem::Vdp,
                "SMS",
                Some(i),
                Some(i * 59_736),
                "FRAME",
                format!("event-{i}"),
                ""
            ));
        }

        // Before shutdown: no session log file written continuously to disk.
        assert_eq!(count_sun_log_files(&dir).unwrap(), 0);

        mgr.shutdown();

        let status = mgr.status_snapshot();
        assert!(!status.worker_running);
        assert!(status.dropped_events >= 3);
        let persisted = status.last_persisted_path.expect("persisted on shutdown");
        let text = fs::read_to_string(&persisted).unwrap();
        // Only newest 5 events (event-3..event-7) retained in chronological order.
        assert!(!text.contains("event-0"));
        assert!(text.contains("event-3"));
        assert!(text.contains("event-7"));
        let pos3 = text.find("event-3").unwrap();
        let pos7 = text.find("event-7").unwrap();
        assert!(
            pos3 < pos7,
            "events must be persisted in chronological order"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_change_and_safe_cleanup_preserve_external_and_active_files() {
        let dir1 = temp_log_dir("dir1");
        let dir2 = temp_log_dir("dir2");
        let external = dir2.join("user-notes.txt");
        let old_sun = dir2.join("sun-session-1000-1.log");
        let active_sun = dir2.join("sun-session-2000-2.log");
        fs::write(&external, b"do not delete").unwrap();
        fs::write(&old_sun, b"old log").unwrap();
        fs::write(&active_sun, b"active log").unwrap();

        let mut mgr = LogManager::start(
            dir1.clone(),
            MonitoringLevel::Basic,
            "0.3.0-test",
            LogRetentionLimits::default(),
        )
        .unwrap();
        mgr.record(
            LogSeverity::Info,
            LogSubsystem::Session,
            "SG-1000",
            Some(1),
            None,
            "START",
            "session started",
            "",
        );
        mgr.set_directory(dir2.clone()).unwrap();

        let cleanup = clear_sun_log_files(&dir2, Some(&active_sun)).unwrap();
        assert_eq!(cleanup.removed, 1);
        assert_eq!(cleanup.skipped_active, 1);
        assert_eq!(cleanup.skipped_external, 1);
        assert!(external.exists());
        assert!(active_sun.exists());
        assert!(!old_sun.exists());

        mgr.shutdown();
        let persisted = mgr.status_snapshot().last_persisted_path.unwrap();
        assert_eq!(persisted.parent(), Some(dir2.as_path()));

        let _ = fs::remove_dir_all(&dir1);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn logging_overhead_comparison_zero_vs_basic_vs_full() {
        let dir = temp_log_dir("bench");
        for level in [
            MonitoringLevel::Zero,
            MonitoringLevel::Basic,
            MonitoringLevel::Full,
        ] {
            let mut mgr = LogManager::start(
                dir.clone(),
                level,
                "0.3.0-test",
                LogRetentionLimits::default(),
            )
            .unwrap();
            let started = Instant::now();
            for i in 0..10_000_u64 {
                mgr.record(
                    LogSeverity::Debug,
                    LogSubsystem::Audio,
                    "SMS",
                    Some(i),
                    Some(i * 59_736),
                    "TICK",
                    "sample",
                    "",
                );
            }
            let elapsed_us = started.elapsed().as_micros();
            if level == MonitoringLevel::Zero {
                assert_eq!(mgr.status_snapshot().total_recorded, 0);
            }
            assert!(elapsed_us < 5_000_000);
            mgr.shutdown();
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
