use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::audio_output::{
    AudioDspSettings, DesktopPcmSink, OutputConfig, PcmSink, PcmSinkStats, SmsAudioCounters,
    SmsAudioSession, SmsAudioSessionFrameError, SmsAudioSessionFrameOutcome,
    create_sms1_session_with_audio_policy,
};
use crate::sram_store;
use crate::telemetry::ObservabilityConfig;
use sun_audio_policy::AudioProcessingMode;
use sun_retroachievements::{RaRuntimeEvaluator, RaTriggeredAchievement};
use sun_sms_audio_session::SmsRuntimeSnapshotV3;
use sun_sms_firmware::{SmsFirmwareCatalog, SmsFirmwareId};
use sun_sms_runtime::{
    ProfileSnapshot, SMS1_NTSC_EXPORT, SMS1_NTSC_JAPAN, SMS1_NTSC_TICKS_PER_TSTATE,
    SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_NTSC_EXPORT, SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL,
    SmsControllerInput, SmsCpuRunStopReason, SmsDiagnosticSnapshot, SmsMachinePerformanceCounters,
    SmsPendingIoOperation, SmsRuntime, SmsRuntimeBootMode, SmsRuntimeCompletedFrame,
    SmsRuntimeMedia, SmsRuntimePerformanceCounters, SmsSoftwareProfile, SpriteLimitMode,
};

static NEXT_SESSION_OWNER: AtomicU64 = AtomicU64::new(10_000);

pub const DESKTOP_AUDIO_TAPS: usize = 32;
pub const DESKTOP_AUDIO_PHASES: usize = 64;

pub type DesktopAudioSession =
    SmsAudioSession<DesktopPcmSink, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SmsDesktopBootMode {
    SelectedFirmware { id: SmsFirmwareId, path: PathBuf },
    ExplicitCompatibilityBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub sms_session: bool,
    pub frame_output: bool,
    pub audio_output: bool,
    pub controller_input: bool,
}

impl BackendCapabilities {
    pub const fn unavailable() -> Self {
        Self {
            sms_session: false,
            frame_output: false,
            audio_output: false,
            controller_input: false,
        }
    }

    /// The SMS runtime and its desktop adapters are compiled and connected.
    /// No emulated session exists until media is selected and the worker starts.
    pub const fn integrated_idle() -> Self {
        Self {
            sms_session: false,
            frame_output: true,
            audio_output: true,
            controller_input: true,
        }
    }

    pub fn status(self) -> &'static str {
        if self.sms_session {
            "Sessão SMS ativa"
        } else if self.frame_output && self.audio_output && self.controller_input {
            "Runtime SMS1 integrado; aguardando seleção de ROM e início da sessão"
        } else {
            "Backend SMS indisponível"
        }
    }
}

impl Default for BackendCapabilities {
    fn default() -> Self {
        Self::unavailable()
    }
}

/// Structured diagnostic produced by the SMS worker without losing typed fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuredRuntimeDiagnostic {
    pub error_kind: String,
    pub detail: String,
    pub pc: Option<u16>,
    pub operation: Option<String>,
    pub port: Option<u16>,
    pub chronos_ticks: Option<u128>,
    pub frame_index: Option<u64>,
    pub scanline_index: Option<u16>,
    pub staged_psg_samples: usize,
}

impl StructuredRuntimeDiagnostic {
    pub fn from_snapshot(
        error_kind: String,
        detail: String,
        snapshot: SmsDiagnosticSnapshot,
        staged_psg_samples: usize,
    ) -> Self {
        let (operation, port) = match snapshot.operation {
            Some(SmsPendingIoOperation::IoRead { port }) => {
                (Some(format!("IN ${:02X}", port as u8)), Some(port))
            }
            Some(SmsPendingIoOperation::IoWrite { port, data }) => (
                Some(format!("OUT ${:02X} <- ${data:02X}", port as u8)),
                Some(port),
            ),
            Some(SmsPendingIoOperation::MemoryRead { address }) => {
                (Some(format!("MEM_READ ${address:04X}")), None)
            }
            Some(SmsPendingIoOperation::MemoryWrite { address, data }) => (
                Some(format!("MEM_WRITE ${address:04X} <- ${data:02X}")),
                None,
            ),
            Some(SmsPendingIoOperation::M1Fetch { address }) => {
                (Some(format!("M1_FETCH ${address:04X}")), None)
            }
            None => (None, None),
        };
        Self {
            error_kind,
            detail,
            pc: Some(snapshot.pc),
            operation,
            port,
            chronos_ticks: Some(snapshot.chronos_ticks),
            frame_index: snapshot.frame_index,
            scanline_index: snapshot.scanline_index,
            staged_psg_samples,
        }
    }

    pub fn without_snapshot(error_kind: String, detail: String) -> Self {
        Self {
            error_kind,
            detail,
            pc: None,
            operation: None,
            port: None,
            chronos_ticks: None,
            frame_index: None,
            scanline_index: None,
            staged_psg_samples: 0,
        }
    }

    pub fn pc_label(&self) -> String {
        self.pc
            .map_or_else(|| "N/D".to_owned(), |pc| format!("${pc:04X}"))
    }

    pub fn operation_label(&self) -> String {
        match (&self.operation, self.port) {
            (Some(op), Some(port)) => format!("{op} (porta ${port:04X})"),
            (Some(op), None) => op.clone(),
            (None, Some(port)) => format!("porta ${port:04X}"),
            (None, None) => "N/D".to_owned(),
        }
    }

    pub fn chronos_label(&self) -> String {
        match (self.chronos_ticks, self.frame_index, self.scanline_index) {
            (Some(ticks), Some(frame), Some(line)) => {
                format!("t={ticks} · frame {frame} · linha {line}")
            }
            (Some(ticks), None, None) => format!("t={ticks}"),
            (None, Some(frame), Some(line)) => format!("frame {frame} · linha {line}"),
            _ => "N/D".to_owned(),
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "{}: {} · PC {} · {} · {} · {} PSG staged",
            self.error_kind,
            self.detail,
            self.pc_label(),
            self.operation_label(),
            self.chronos_label(),
            self.staged_psg_samples,
        )
    }
}

/// Host-side emulation enhancements and RetroAchievements Hardcore policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmulationEnhancementsConfig {
    /// Fast Forward host pacing multiplier: `2`, `4`, or `0` (maximum uncapped).
    pub fast_forward_speed: u8,
    /// Whether the optimized Rewind ring buffer is active.
    pub rewind_enabled: bool,
    /// Rewind window in seconds (`3..=5`).
    pub rewind_seconds: u8,
    /// Speculative Run-Ahead frames (`0..=3`, `0` disables Run-Ahead).
    pub run_ahead_frames: u8,
    /// RetroAchievements Hardcore mode: blocks Save State Load, Rewind, and Fast Forward.
    pub ra_hardcore: bool,
}

impl Default for EmulationEnhancementsConfig {
    fn default() -> Self {
        Self {
            fast_forward_speed: 2,
            rewind_enabled: false,
            rewind_seconds: 4,
            run_ahead_frames: 0,
            ra_hardcore: false,
        }
    }
}

/// Typed status/error events sent from the SMS worker to the desktop GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerStatus {
    Info(String),
    HudNotice(String),
    RaAchievementUnlocked(RaTriggeredAchievement),
    ResetComplete,
    InitFailed(StructuredRuntimeDiagnostic),
    Stopped(StructuredRuntimeDiagnostic),
    RuntimeError(StructuredRuntimeDiagnostic),
    AudioError(StructuredRuntimeDiagnostic),
}

/// One completed frame outcome and the audio/video telemetry observed at its boundary.
pub struct DesktopFramePacket {
    pub frame: SmsRuntimeCompletedFrame,
    pub audio: SmsAudioCounters,
    pub sink: PcmSinkStats,
    pub emulation_time: Duration,
    pub produced_frames: u64,
    pub mode4_frames: u64,
    pub unconfigured_frames: u64,
    pub last_unconfigured_lines: u16,
    pub last_mode4_lines: u16,
    pub last_total_lines: u16,
    pub dropped_frames: u64,
    pub deadline_misses: u64,
    pub profile: ProfileSnapshot,
    pub machine_performance: SmsMachinePerformanceCounters,
    pub runtime_performance: SmsRuntimePerformanceCounters,
    pub chronos_ticks: u128,
    pub pending_psg_samples: usize,
    pub pending_bus_transaction: bool,
    pub backend_frame_time_ns: Option<u64>,
    pub integrated_frame_time_ns: Option<u64>,
}

enum WorkerCommand {
    ConsolePause,
    SetControllerInput(SmsControllerInput),
    Pause,
    Resume,
    Reset,
    StepFrame,
    Stop,
    SetVolume(f32),
    SetMuted(bool),
    SetAudioDsp(AudioDspSettings),
    SetSpriteLimitMode(SpriteLimitMode),
    SaveState(u8),
    LoadState(u8),
    SetFastForwardActive(bool),
    SetRewindActive(bool),
    SetEnhancements(EmulationEnhancementsConfig),
    SetRaEvaluator(Option<RaRuntimeEvaluator>),
    SetFrameWakeup(Arc<dyn Fn() + Send + Sync>),
}

/// Owns the worker's command and non-blocking frame/status receivers.
pub struct SmsDesktopWorker {
    commands: Sender<WorkerCommand>,
    frames: Receiver<DesktopFramePacket>,
    statuses: Receiver<WorkerStatus>,
    join: Option<JoinHandle<()>>,
    stop_requested: Arc<AtomicBool>,
}

/// Resolve the active desktop console + region selection into its SMS software profile.
pub fn resolve_desktop_profile(console: &str, region: &str) -> SmsSoftwareProfile {
    match (console, region) {
        ("sms1", "japan") => SMS1_NTSC_JAPAN,
        ("sms1", "brazil") => SMS1_PAL_M_BRAZIL,
        ("sms1", "europe") => SMS1_PAL_EUROPE,
        ("sms1", _) => SMS1_NTSC_EXPORT,
        ("sms2" | "samsung", "brazil") => SMS2_PAL_M_BRAZIL,
        ("sms2" | "samsung", "europe") => SMS2_PAL_EUROPE,
        ("sms2" | "samsung", _) => SMS2_NTSC_EXPORT,
        _ => SMS1_NTSC_JAPAN,
    }
}

impl SmsDesktopWorker {
    /// Start a session with an explicit firmware-backed or compatibility-bypass boot path.
    /// When `media` is `None`, a catalog firmware must be selected; the BIOS boots
    /// directly and launches any built-in game stored in BIOS memory.
    #[allow(clippy::too_many_arguments)]
    pub fn start_with_boot_mode(
        media: Option<SmsRuntimeMedia>,
        profile: SmsSoftwareProfile,
        sprite_limit_mode: SpriteLimitMode,
        initial_controller_input: SmsControllerInput,
        boot_mode: SmsDesktopBootMode,
        sram_directory: PathBuf,
        audio_policy: AudioProcessingMode,
        audio_dsp: AudioDspSettings,
    ) -> Result<Self, String> {
        let media_path = media.as_ref().map(|item| item.source().to_path_buf());
        let (command_tx, command_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        let stop_requested = Arc::new(AtomicBool::new(false));
        let join = thread::Builder::new()
            .name("sun-sms-runtime".to_owned())
            .spawn(move || {
                run_sms_worker(
                    media,
                    media_path,
                    profile,
                    sprite_limit_mode,
                    SmsWorkerStartupConfig {
                        initial_controller_input,
                        boot_mode,
                        sram_directory,
                        audio_policy,
                        audio_dsp,
                    },
                    command_rx,
                    frame_tx,
                    status_tx,
                );
            })
            .map_err(|error| format!("Não foi possível iniciar o worker SMS: {error}"))?;
        Ok(Self {
            commands: command_tx,
            frames: frame_rx,
            statuses: status_rx,
            join: Some(join),
            stop_requested,
        })
    }

    /// Request the console's physical PAUSE-button behavior (Z80 NMI).
    pub fn console_pause(&self) {
        let _ = self.commands.send(WorkerCommand::ConsolePause);
    }

    /// Publish the current logical joypad state to the emulated SMS ports.
    pub fn set_controller_input(&self, input: SmsControllerInput) {
        let _ = self.commands.send(WorkerCommand::SetControllerInput(input));
    }

    pub fn pause(&self) {
        let _ = self.commands.send(WorkerCommand::Pause);
    }

    pub fn resume(&self) {
        let _ = self.commands.send(WorkerCommand::Resume);
    }

    pub fn reset(&self) {
        let _ = self.commands.send(WorkerCommand::Reset);
    }

    pub fn step_frame(&self) {
        let _ = self.commands.send(WorkerCommand::StepFrame);
    }

    pub fn set_master_volume(&self, volume: f32) {
        let _ = self.commands.send(WorkerCommand::SetVolume(volume));
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = self.commands.send(WorkerCommand::SetMuted(muted));
    }

    pub fn set_audio_dsp(&self, settings: AudioDspSettings) {
        let _ = self.commands.send(WorkerCommand::SetAudioDsp(settings));
    }

    pub fn set_sprite_limit_mode(&self, mode: SpriteLimitMode) {
        let _ = self.commands.send(WorkerCommand::SetSpriteLimitMode(mode));
    }

    pub fn save_state(&self, slot: u8) {
        let _ = self.commands.send(WorkerCommand::SaveState(slot));
    }

    pub fn load_state(&self, slot: u8) {
        let _ = self.commands.send(WorkerCommand::LoadState(slot));
    }

    pub fn set_fast_forward_active(&self, active: bool) {
        let _ = self
            .commands
            .send(WorkerCommand::SetFastForwardActive(active));
    }

    pub fn set_rewind_active(&self, active: bool) {
        let _ = self.commands.send(WorkerCommand::SetRewindActive(active));
    }

    pub fn set_enhancements(&self, config: EmulationEnhancementsConfig) {
        let _ = self.commands.send(WorkerCommand::SetEnhancements(config));
    }

    pub fn set_ra_evaluator(&self, evaluator: Option<RaRuntimeEvaluator>) {
        let _ = self.commands.send(WorkerCommand::SetRaEvaluator(evaluator));
    }

    /// Register an event-driven UI wakeup callback invoked immediately when a frame is published.
    pub fn set_frame_wakeup(&self, wakeup: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.commands.send(WorkerCommand::SetFrameWakeup(wakeup));
    }

    /// Request worker shutdown. The GUI remains non-blocking; ownership can be
    /// retained until is_finished() reports completion, then join() reaps it.
    pub fn stop(&self) {
        if !self.stop_requested.swap(true, Ordering::AcqRel) {
            let _ = self.commands.send(WorkerCommand::Stop);
        }
    }

    pub fn is_stopping(&self) -> bool {
        self.stop_requested.load(Ordering::Acquire)
    }

    pub fn is_finished(&self) -> bool {
        self.join.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Join only after completion has been observed; never block an event-loop thread.
    pub fn join(&mut self) -> Result<(), String> {
        let Some(join) = self.join.take() else {
            return Ok(());
        };
        if !join.is_finished() {
            self.join = Some(join);
            return Err("SMS worker is still running; join would block the caller.".to_owned());
        }
        join.join()
            .map_err(|_| "SMS worker panicked during shutdown.".to_owned())
    }

    pub fn try_recv_frame(&self) -> Result<DesktopFramePacket, TryRecvError> {
        self.frames.try_recv()
    }

    pub fn try_recv_status(&self) -> Result<WorkerStatus, TryRecvError> {
        self.statuses.try_recv()
    }
}

impl Drop for SmsDesktopWorker {
    fn drop(&mut self) {
        self.stop();
        // Do not join here: Drop may run on Slint's event-loop thread.
        // The worker owns and drops its session/sink when it consumes Stop.
    }
}

fn create_session(
    media: Option<SmsRuntimeMedia>,
    profile: SmsSoftwareProfile,
    sprite_limit_mode: SpriteLimitMode,
    boot_mode: &SmsDesktopBootMode,
    sram_directory: &Path,
    audio_policy: AudioProcessingMode,
    audio_dsp: &AudioDspSettings,
) -> Result<DesktopAudioSession, String> {
    let owner = NEXT_SESSION_OWNER.fetch_add(1, Ordering::Relaxed);
    if owner == 0 {
        return Err("Identidade de sessão SMS esgotada.".to_owned());
    }
    let runtime_boot_mode = match boot_mode {
        SmsDesktopBootMode::ExplicitCompatibilityBypass => {
            SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass
        }
        SmsDesktopBootMode::SelectedFirmware { id, path } => {
            let catalog = SmsFirmwareCatalog::sms_default();
            let entry = catalog
                .descriptor(*id)
                .cloned()
                .ok_or_else(|| format!("Firmware SMS não existe no catálogo: {id:?}"))?;
            let image = catalog
                .load_validated(path, *id)
                .map_err(|error| format!("Firmware SMS recusado antes do boot: {error}"))?;
            SmsRuntimeBootMode::WithCatalogBios { entry, image }
        }
    };
    let sram_size = media.as_ref().map(|item| {
        sram_store::verified_battery_sram_size(item)
            .unwrap_or(sun_sms_runtime::CartridgeSramSize::KiB8)
    });
    let sram_path = media.as_ref().and_then(|item| {
        sram_size.and_then(|_| sram_store::save_path(sram_directory, item.source()))
    });
    let initial_sram = match (sram_path.as_deref(), sram_size) {
        (Some(path), Some(size)) => sram_store::load(path, size.bytes()).map_err(|error| {
            format!("Não foi possível validar SRAM {}: {error}", path.display())
        })?,
        _ => None,
    };
    let mut runtime = SmsRuntime::from_optional_media_for_profile_with_boot_mode_and_sram(
        media,
        profile,
        owner,
        runtime_boot_mode,
        sram_size,
    )
    .map_err(|error| format!("Composição do runtime SMS recusada: {error}"))?;
    if let Some(contents) = initial_sram {
        runtime
            .load_cartridge_sram(&contents)
            .map_err(|error| format!("SRAM existente incompatível com o perfil da ROM: {error}"))?;
    }
    runtime.set_sprite_limit_mode(sprite_limit_mode);
    create_sms1_session_with_audio_policy(
        runtime,
        profile,
        OutputConfig {
            ring_capacity_frames: 16_384,
            event_timeout_ms: 10,
        },
        audio_policy,
        audio_dsp,
    )
}

struct SmsWorkerStartupConfig {
    initial_controller_input: SmsControllerInput,
    boot_mode: SmsDesktopBootMode,
    audio_policy: AudioProcessingMode,
    audio_dsp: AudioDspSettings,
    sram_directory: PathBuf,
}

#[allow(clippy::too_many_arguments)]
fn run_sms_worker(
    media: Option<SmsRuntimeMedia>,
    media_path: Option<PathBuf>,
    profile: SmsSoftwareProfile,
    sprite_limit_mode: SpriteLimitMode,
    startup: SmsWorkerStartupConfig,
    commands: Receiver<WorkerCommand>,
    frames: SyncSender<DesktopFramePacket>,
    statuses: Sender<WorkerStatus>,
) {
    let SmsWorkerStartupConfig {
        initial_controller_input,
        boot_mode,
        sram_directory,
        audio_policy,
        audio_dsp,
    } = startup;
    let boot_label = match &boot_mode {
        SmsDesktopBootMode::SelectedFirmware { id, .. } => {
            let catalog = SmsFirmwareCatalog::sms_default();
            catalog
                .descriptor(*id)
                .map(|entry| {
                    format!(
                        "firmware catalogado {} · boot evidence {:?}",
                        entry.name, entry.boot_evidence
                    )
                })
                .unwrap_or_else(|| format!("firmware catalogado {id:?} · descriptor UNKNOWN"))
        }
        SmsDesktopBootMode::ExplicitCompatibilityBypass => {
            "bypass direto de compatibilidade explícito".to_owned()
        }
    };
    let observability = ObservabilityConfig::from_env();
    let sram_save_path = media
        .as_ref()
        .and_then(|item| sram_store::save_path(&sram_directory, item.source()));
    let mut session = match create_session(
        media,
        profile,
        sprite_limit_mode,
        &boot_mode,
        &sram_directory,
        audio_policy,
        &audio_dsp,
    ) {
        Ok(session) => session,
        Err(error) => {
            let _ = statuses.send(WorkerStatus::InitFailed(
                StructuredRuntimeDiagnostic::without_snapshot(
                    "SessionInitError".to_owned(),
                    format!("Falha ao inicializar sessão SMS: {error}"),
                ),
            ));
            return;
        }
    };
    session.set_controller_input(initial_controller_input);
    session.set_profile_mode(observability.mode);
    let _ = statuses.send(WorkerStatus::Info(format!(
        "{} · software-modeled · {boot_label} · /WAIT software-modeled (timing físico UNKNOWN) · identidade física UNKNOWN · {} · telemetria {} · intervalo {} ms",
        profile.id(),
        if audio_policy.is_enabled() { "PSG/WASAPI conectado" } else { "processamento de áudio totalmente desativado" },
        observability.mode_label(),
        observability.interval.as_millis(),
    )));
    run_sms_worker_loop_with_sram(
        session,
        media_path,
        sram_save_path,
        sprite_limit_mode,
        commands,
        frames,
        statuses,
        observability,
        move |session, path, mode| {
            reset_session(
                session,
                path,
                profile,
                mode,
                &boot_mode,
                &sram_directory,
                audio_policy,
                &audio_dsp,
            )
        },
    );
}

fn next_deadline_miss_count(
    current: u64,
    backend_frame_time_ns: Option<u64>,
    frame_budget: Duration,
) -> u64 {
    if backend_frame_time_ns
        .is_some_and(|elapsed_ns| u128::from(elapsed_ns) > frame_budget.as_nanos())
    {
        current.saturating_add(1)
    } else {
        current
    }
}

#[allow(clippy::too_many_arguments)]
fn run_sms_worker_loop_with_sram<S, R>(
    mut session: SmsAudioSession<S, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>,
    media_path: Option<PathBuf>,
    sram_save_path: Option<PathBuf>,
    sprite_limit_mode: SpriteLimitMode,
    commands: Receiver<WorkerCommand>,
    frames: SyncSender<DesktopFramePacket>,
    statuses: Sender<WorkerStatus>,
    observability: ObservabilityConfig,
    mut on_reset: R,
) where
    S: PcmSink,
    R: FnMut(
        &mut SmsAudioSession<S, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>,
        Option<&std::path::Path>,
        SpriteLimitMode,
    ) -> Result<(), String>,
{
    let mut sprite_limit_mode = sprite_limit_mode;
    let mut controller_input = session.runtime().machine().controller_input();
    let mut paused = false;
    let mut single_step = false;
    let mut produced_frames = 0_u64;
    let mut mode4_frames = 0_u64;
    let mut unconfigured_frames = 0_u64;
    let mut deadline_misses = 0_u64;
    let mut dropped_frames = 0_u64;
    let mut next_frame_deadline: Option<Instant> = None;

    const REWIND_CAPTURE_INTERVAL_FRAMES: u64 = 4;
    let mut enhancements = EmulationEnhancementsConfig::default();
    let mut fast_forward_active = false;
    let mut rewind_active = false;
    let mut save_states: [Option<SmsRuntimeSnapshotV3>; 10] = std::array::from_fn(|_| None);
    let mut rewind_buffer: VecDeque<SmsRuntimeSnapshotV3> = VecDeque::new();
    let mut ra_evaluator: Option<RaRuntimeEvaluator> = None;
    let mut ra_triggered: Vec<RaTriggeredAchievement> = Vec::with_capacity(4);
    let mut frame_wakeup: Option<Arc<dyn Fn() + Send + Sync>> = None;
    let mut pacing_ns_remainder: u128 = 0;
    loop {
        if paused {
            next_frame_deadline = None;
            match commands.recv() {
                Ok(WorkerCommand::ConsolePause) => {
                    session.request_console_pause();
                    let _ = statuses.send(WorkerStatus::Info(
                        "PAUSE do console recebido; borda NMI latched no Z80. O worker permanece no estado de transporte atual.".to_owned(),
                    ));
                }
                Ok(WorkerCommand::SetControllerInput(input)) => {
                    controller_input = input;
                    session.set_controller_input(input);
                }
                Ok(WorkerCommand::Pause) => {}
                Ok(WorkerCommand::Resume) => {
                    if session.staged_frame_psg_samples() > 0 {
                        let _ = statuses.send(WorkerStatus::Info(
                            "Retomada recusada: existe frame parcial retido. Use Reset para descartar explicitamente o estado parcial.".to_owned(),
                        ));
                    } else if session.is_stopped()
                        || (session.is_audio_enabled()
                            && session.sink_stats().status
                                != crate::audio_output::PcmSinkStatus::Running)
                    {
                        let _ = statuses.send(WorkerStatus::Info(
                            "Retomada recusada: a saída de áudio falhou. Use Reset para recriar a sessão WASAPI.".to_owned(),
                        ));
                    } else {
                        paused = false;
                    }
                }
                Ok(WorkerCommand::StepFrame) => {
                    if session.staged_frame_psg_samples() > 0 {
                        let _ = statuses.send(WorkerStatus::Info(
                            "Step recusado: existe frame parcial retido. Use Reset para descartar explicitamente o estado parcial.".to_owned(),
                        ));
                    } else if session.is_stopped()
                        || (session.is_audio_enabled()
                            && session.sink_stats().status
                                != crate::audio_output::PcmSinkStatus::Running)
                    {
                        let _ = statuses.send(WorkerStatus::Info(
                            "Step recusado: a saída de áudio falhou. Use Reset para recriar a sessão WASAPI.".to_owned(),
                        ));
                    } else {
                        single_step = true;
                        paused = false;
                    }
                }
                Ok(WorkerCommand::Reset) => {
                    match on_reset(&mut session, media_path.as_deref(), sprite_limit_mode) {
                        Ok(()) => {
                            session.set_profile_mode(observability.mode);
                            session.set_controller_input(controller_input);
                            paused = false;
                            produced_frames = 0;
                            mode4_frames = 0;
                            unconfigured_frames = 0;
                            dropped_frames = 0;
                            deadline_misses = 0;
                            rewind_buffer.clear();
                            rewind_active = false;
                            let _ = statuses.send(WorkerStatus::ResetComplete);
                        }
                        Err(error) => {
                            let _ = statuses.send(WorkerStatus::InitFailed(
                                StructuredRuntimeDiagnostic::without_snapshot(
                                    "ResetError".to_owned(),
                                    error,
                                ),
                            ));
                        }
                    }
                }
                Ok(WorkerCommand::SetVolume(volume)) => {
                    let _ = session.set_master_volume(volume);
                }
                Ok(WorkerCommand::SetMuted(muted)) => session.set_muted(muted),
                Ok(WorkerCommand::SetAudioDsp(dsp)) => {
                    apply_audio_dsp_to_session(&mut session, &dsp, &statuses);
                }
                Ok(WorkerCommand::SetSpriteLimitMode(mode)) => sprite_limit_mode = mode,
                Ok(WorkerCommand::SaveState(slot)) => {
                    if let Some(target) = save_states.get_mut(usize::from(slot)) {
                        match session.snapshot() {
                            Ok(snap) => {
                                *target = Some(snap);
                                let note = if enhancements.ra_hardcore {
                                    format!(
                                        "Save State salvo · Slot {slot} (carregar bloqueado em Hardcore)"
                                    )
                                } else {
                                    format!("Save State salvo · Slot {slot}")
                                };
                                let _ = statuses.send(WorkerStatus::HudNotice(note));
                            }
                            Err(err) => {
                                let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                    "Falha ao salvar Slot {slot}: {err:?}"
                                )));
                            }
                        }
                    }
                }
                Ok(WorkerCommand::LoadState(slot)) => {
                    if enhancements.ra_hardcore {
                        let _ = statuses.send(WorkerStatus::HudNotice(
                            "Save State bloqueado (RetroAchievements Hardcore)".to_owned(),
                        ));
                    } else if let Some(Some(snap)) = save_states.get(usize::from(slot)) {
                        match session.restore_snapshot(snap) {
                            Ok(()) => {
                                rewind_buffer.clear();
                                rewind_active = false;
                                let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                    "Save State carregado · Slot {slot}"
                                )));
                            }
                            Err(err) => {
                                let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                    "Falha ao carregar Slot {slot}: {err:?}"
                                )));
                            }
                        }
                    } else {
                        let _ =
                            statuses.send(WorkerStatus::HudNotice(format!("Slot {slot} vazio")));
                    }
                }
                Ok(WorkerCommand::SetFastForwardActive(active)) => {
                    if active && enhancements.ra_hardcore {
                        fast_forward_active = false;
                        let _ = statuses.send(WorkerStatus::HudNotice(
                            "Avanço Rápido bloqueado (RetroAchievements Hardcore)".to_owned(),
                        ));
                    } else {
                        fast_forward_active = active;
                    }
                }
                Ok(WorkerCommand::SetRewindActive(active)) => {
                    if active && enhancements.ra_hardcore {
                        rewind_active = false;
                        let _ = statuses.send(WorkerStatus::HudNotice(
                            "Rebobinar bloqueado (RetroAchievements Hardcore)".to_owned(),
                        ));
                    } else if active && !enhancements.rewind_enabled {
                        rewind_active = false;
                    } else {
                        rewind_active = active;
                    }
                }
                Ok(WorkerCommand::SetEnhancements(cfg)) => {
                    enhancements = cfg;
                    if enhancements.ra_hardcore || !enhancements.rewind_enabled {
                        rewind_buffer.clear();
                        rewind_active = false;
                    }
                    if enhancements.ra_hardcore {
                        fast_forward_active = false;
                    }
                }
                Ok(WorkerCommand::SetRaEvaluator(eval)) => {
                    ra_evaluator = eval;
                }
                Ok(WorkerCommand::SetFrameWakeup(wake)) => {
                    frame_wakeup = Some(wake);
                }
                Ok(WorkerCommand::Stop) | Err(_) => {
                    persist_session_sram(&session, sram_save_path.as_deref(), &statuses);
                    stop_worker_session(&mut session, &statuses);
                    break;
                }
            }
            continue;
        }

        match commands.try_recv() {
            Ok(WorkerCommand::ConsolePause) => {
                session.request_console_pause();
                let _ = statuses.send(WorkerStatus::Info(
                    "PAUSE do console: borda NMI publicada no Z80; CHRONOS segue avançando."
                        .to_owned(),
                ));
                continue;
            }
            Ok(WorkerCommand::SetControllerInput(input)) => {
                controller_input = input;
                session.set_controller_input(input);
                continue;
            }
            Ok(WorkerCommand::Pause) => {
                paused = true;
                let _ = statuses.send(WorkerStatus::Info(
                    "Sessão pausada; CHRONOS preservado.".to_owned(),
                ));
                continue;
            }
            Ok(WorkerCommand::Resume) => continue,
            Ok(WorkerCommand::StepFrame) => {
                single_step = true;
                continue;
            }
            Ok(WorkerCommand::Reset) => {
                persist_session_sram(&session, sram_save_path.as_deref(), &statuses);
                match on_reset(&mut session, media_path.as_deref(), sprite_limit_mode) {
                    Ok(()) => {
                        session.set_profile_mode(observability.mode);
                        session.set_controller_input(controller_input);
                        produced_frames = 0;
                        mode4_frames = 0;
                        unconfigured_frames = 0;
                        dropped_frames = 0;
                        deadline_misses = 0;
                        rewind_buffer.clear();
                        rewind_active = false;
                        let _ = statuses.send(WorkerStatus::ResetComplete);
                    }
                    Err(error) => {
                        paused = true;
                        let _ = statuses.send(WorkerStatus::InitFailed(
                            StructuredRuntimeDiagnostic::without_snapshot(
                                "ResetError".to_owned(),
                                error,
                            ),
                        ));
                    }
                }
                continue;
            }
            Ok(WorkerCommand::SetVolume(volume)) => {
                let _ = session.set_master_volume(volume);
                continue;
            }
            Ok(WorkerCommand::SetMuted(muted)) => {
                session.set_muted(muted);
                continue;
            }
            Ok(WorkerCommand::SetAudioDsp(dsp)) => {
                apply_audio_dsp_to_session(&mut session, &dsp, &statuses);
                continue;
            }
            Ok(WorkerCommand::SetSpriteLimitMode(mode)) => {
                sprite_limit_mode = mode;
                let _ = statuses.send(WorkerStatus::Info(
                    "Política de sprites salva; será aplicada no próximo Reset.".to_owned(),
                ));
                continue;
            }
            Ok(WorkerCommand::SaveState(slot)) => {
                if let Some(target) = save_states.get_mut(usize::from(slot)) {
                    match session.snapshot() {
                        Ok(snap) => {
                            *target = Some(snap);
                            let note = if enhancements.ra_hardcore {
                                format!(
                                    "Save State salvo · Slot {slot} (carregar bloqueado em Hardcore)"
                                )
                            } else {
                                format!("Save State salvo · Slot {slot}")
                            };
                            let _ = statuses.send(WorkerStatus::HudNotice(note));
                        }
                        Err(err) => {
                            let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                "Falha ao salvar Slot {slot}: {err:?}"
                            )));
                        }
                    }
                }
                continue;
            }
            Ok(WorkerCommand::LoadState(slot)) => {
                if enhancements.ra_hardcore {
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Save State bloqueado (RetroAchievements Hardcore)".to_owned(),
                    ));
                } else if let Some(Some(snap)) = save_states.get(usize::from(slot)) {
                    match session.restore_snapshot(snap) {
                        Ok(()) => {
                            rewind_buffer.clear();
                            rewind_active = false;
                            next_frame_deadline = None;
                            let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                "Save State carregado · Slot {slot}"
                            )));
                        }
                        Err(err) => {
                            let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                "Falha ao carregar Slot {slot}: {err:?}"
                            )));
                        }
                    }
                } else {
                    let _ = statuses.send(WorkerStatus::HudNotice(format!("Slot {slot} vazio")));
                }
                continue;
            }
            Ok(WorkerCommand::SetFastForwardActive(active)) => {
                if active && enhancements.ra_hardcore {
                    fast_forward_active = false;
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Avanço Rápido bloqueado (RetroAchievements Hardcore)".to_owned(),
                    ));
                } else {
                    fast_forward_active = active;
                    next_frame_deadline = None;
                }
                continue;
            }
            Ok(WorkerCommand::SetRewindActive(active)) => {
                if active && enhancements.ra_hardcore {
                    rewind_active = false;
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Rebobinar bloqueado (RetroAchievements Hardcore)".to_owned(),
                    ));
                } else if active && !enhancements.rewind_enabled {
                    rewind_active = false;
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Rebobinar desativado nas configurações".to_owned(),
                    ));
                } else {
                    rewind_active = active;
                    next_frame_deadline = None;
                }
                continue;
            }
            Ok(WorkerCommand::SetEnhancements(cfg)) => {
                enhancements = cfg;
                if enhancements.ra_hardcore || !enhancements.rewind_enabled {
                    rewind_buffer.clear();
                    rewind_active = false;
                }
                if enhancements.ra_hardcore {
                    fast_forward_active = false;
                }
                next_frame_deadline = None;
                continue;
            }
            Ok(WorkerCommand::SetRaEvaluator(eval)) => {
                ra_evaluator = eval;
                continue;
            }
            Ok(WorkerCommand::SetFrameWakeup(wake)) => {
                frame_wakeup = Some(wake);
                continue;
            }
            Ok(WorkerCommand::Stop) | Err(TryRecvError::Disconnected) => {
                persist_session_sram(&session, sram_save_path.as_deref(), &statuses);
                stop_worker_session(&mut session, &statuses);
                break;
            }
            Err(TryRecvError::Empty) => {}
        }

        if rewind_active && enhancements.rewind_enabled && !enhancements.ra_hardcore {
            if let Some(snap) = rewind_buffer.pop_back() {
                if session.restore_snapshot(&snap).is_ok() {
                    if let Ok(Some(preview_frame)) = session.run_speculative_frame_without_audio() {
                        let _ = session.restore_snapshot(&snap);
                        let packet = DesktopFramePacket {
                            frame: preview_frame,
                            audio: session.counters(),
                            sink: session.sink_stats(),
                            emulation_time: Duration::ZERO,
                            profile: session.profile_snapshot(),
                            machine_performance: session.machine_performance_counters(),
                            runtime_performance: session.runtime_performance_counters(),
                            chronos_ticks: session.current_time().ticks(),
                            pending_psg_samples: 0,
                            pending_bus_transaction: session.has_pending_bus_transaction(),
                            backend_frame_time_ns: None,
                            integrated_frame_time_ns: None,
                            produced_frames,
                            mode4_frames,
                            unconfigured_frames,
                            last_unconfigured_lines: 0,
                            last_mode4_lines: 192,
                            last_total_lines: 262,
                            dropped_frames,
                            deadline_misses,
                        };
                        if frames.try_send(packet).is_ok()
                            && let Some(wake) = frame_wakeup.as_ref()
                        {
                            wake();
                        }
                    }
                    thread::sleep(Duration::from_millis(45));
                    continue;
                }
            } else {
                rewind_active = false;
                next_frame_deadline = None;
            }
        }

        let frame_start_chronos_ticks = session.current_time().ticks();
        let frame_started = Instant::now();
        // Physical SMS1 /WAIT timing remains UNKNOWN; this path uses the
        // explicit sms1-ntsc-japan software-compatibility /WAIT policy
        // (WaitSource::SoftwareProfile) strictly for admitted operations.
        // R9 is sampled once per frame and retained if this frame is resumed.
        match session.run_software_modeled_frame_with_software_wait_latched_scroll() {
            Ok(SmsAudioSessionFrameOutcome::FrameComplete { frame, audio, sink }) => {
                produced_frames = produced_frames.saturating_add(1);

                // Evaluate RetroAchievements strictly against the canonical frame RAM
                // (never on speculative Run-Ahead frames).
                if let Some(eval) = ra_evaluator.as_mut() {
                    ra_triggered.clear();
                    eval.evaluate_frame(session.system_ram(), &mut ra_triggered);
                    for unlocked in ra_triggered.drain(..) {
                        let _ = statuses.send(WorkerStatus::RaAchievementUnlocked(unlocked));
                    }
                }

                // Capture optimized Rewind ring-buffer snapshots (15 snapshots/sec -> 3..5s).
                if enhancements.rewind_enabled
                    && !enhancements.ra_hardcore
                    && produced_frames.is_multiple_of(REWIND_CAPTURE_INTERVAL_FRAMES)
                    && let Ok(snap) = session.snapshot()
                {
                    let max_slots = usize::from(enhancements.rewind_seconds.clamp(3, 5)) * 15;
                    while rewind_buffer.len() >= max_slots {
                        rewind_buffer.pop_front();
                    }
                    rewind_buffer.push_back(snap);
                }

                // Run-Ahead (1..=3 frames): run speculative frames with audio disabled
                // (ADR-0014), display the speculative frame, and restore canonical state.
                let mut display_frame = frame;
                if enhancements.run_ahead_frames > 0
                    && !fast_forward_active
                    && let Ok(canonical_snap) = session.snapshot()
                {
                    let ahead = enhancements.run_ahead_frames.min(3);
                    let mut speculative = None;
                    for step_idx in 0..ahead {
                        if step_idx + 1 < ahead {
                            if !matches!(
                                session.run_speculative_frame_skip_video_without_audio(),
                                Ok(true)
                            ) {
                                speculative = None;
                                break;
                            }
                        } else {
                            match session.run_speculative_frame_without_audio() {
                                Ok(Some(spec_frame)) => speculative = Some(spec_frame),
                                _ => {
                                    speculative = None;
                                    break;
                                }
                            }
                        }
                    }
                    if session.restore_snapshot(&canonical_snap).is_ok()
                        && let Some(spec_frame) = speculative
                    {
                        display_frame = spec_frame;
                    }
                }

                let (last_unconfigured_lines, last_mode4_lines, last_total_lines) =
                    match &display_frame {
                        SmsRuntimeCompletedFrame::Mode4(mode4_frame) => {
                            mode4_frames = mode4_frames.saturating_add(1);
                            (
                                0_u16,
                                u16::try_from(mode4_frame.scanlines().len()).unwrap_or(192),
                                session
                                    .runtime()
                                    .raster_cursor()
                                    .map_or(0, |cursor| cursor.region().frame_lines()),
                            )
                        }
                        SmsRuntimeCompletedFrame::Unconfigured {
                            unconfigured_lines,
                            mode4_lines,
                            total_lines,
                            ..
                        } => {
                            unconfigured_frames = unconfigured_frames.saturating_add(1);
                            (*unconfigured_lines, *mode4_lines, *total_lines)
                        }
                    };
                let emulation_time = frame_started.elapsed();
                let backend_frame_time_ns = session.last_backend_frame_time_ns();
                deadline_misses = next_deadline_miss_count(
                    deadline_misses,
                    backend_frame_time_ns,
                    observability.frame_budget,
                );
                let packet = DesktopFramePacket {
                    frame: display_frame,
                    audio,
                    sink,
                    emulation_time,
                    profile: session.profile_snapshot(),
                    machine_performance: session.machine_performance_counters(),
                    runtime_performance: session.runtime_performance_counters(),
                    chronos_ticks: session.current_time().ticks(),
                    pending_psg_samples: session.staged_frame_psg_samples(),
                    pending_bus_transaction: session.has_pending_bus_transaction(),
                    backend_frame_time_ns,
                    integrated_frame_time_ns: session.last_integrated_frame_time_ns(),
                    produced_frames,
                    mode4_frames,
                    unconfigured_frames,
                    last_unconfigured_lines,
                    last_mode4_lines,
                    last_total_lines,
                    dropped_frames,
                    deadline_misses,
                };
                match frames.try_send(packet) {
                    Ok(()) => {
                        if let Some(wake) = frame_wakeup.as_ref() {
                            wake();
                        }
                    }
                    Err(TrySendError::Full(_dropped)) => {
                        dropped_frames = dropped_frames.saturating_add(1);
                    }
                    Err(TrySendError::Disconnected(_)) => {
                        stop_worker_session(&mut session, &statuses);
                        break;
                    }
                }
            }
            Ok(SmsAudioSessionFrameOutcome::StoppedBeforeBoundary {
                frame_index,
                scanline_index,
                collected_scanlines,
                buffered_psg_samples,
                stop_reason,
                stop_at,
                ..
            }) => {
                paused = true;
                let mut snapshot = session.runtime().diagnostic_snapshot();
                snapshot.chronos_ticks = stop_at.ticks();
                snapshot.frame_index = Some(frame_index);
                snapshot.scanline_index = Some(scanline_index);
                let error_kind = match stop_reason {
                    SmsCpuRunStopReason::BlockUnresolved { reason } => {
                        format!("BlockUnresolved::{reason:?}")
                    }
                    other => format!("StoppedBeforeBoundary::{other:?}"),
                };
                let detail = format!(
                    "{collected_scanlines}/192 linhas coletadas; estado parcial retido (use Reset para reiniciar)."
                );
                let _ = statuses.send(WorkerStatus::Stopped(
                    StructuredRuntimeDiagnostic::from_snapshot(
                        error_kind,
                        detail,
                        snapshot,
                        buffered_psg_samples,
                    ),
                ));
            }
            Err(SmsAudioSessionFrameError::Runtime(error)) => {
                paused = true;
                let snapshot = session.runtime().diagnostic_snapshot();
                let staged_samples = session.staged_frame_psg_samples();
                let _ = statuses.send(WorkerStatus::RuntimeError(
                    StructuredRuntimeDiagnostic::from_snapshot(
                        format!("RuntimeError::{error:?}"),
                        "Estado parcial preservado sem DSP/PCM ou frame publicados; use Reset para reiniciar.".to_owned(),
                        snapshot,
                        staged_samples,
                    ),
                ));
            }
            Err(SmsAudioSessionFrameError::RuntimeWithoutAudio(error)) => {
                paused = true;
                let snapshot = session.runtime().diagnostic_snapshot();
                let _ = statuses.send(WorkerStatus::RuntimeError(
                    StructuredRuntimeDiagnostic::from_snapshot(
                        format!("RuntimeError::{error:?}"),
                        "Frame interrompido no caminho sem áudio; estado parcial preservado. Use Reset para reiniciar.".to_owned(),
                        snapshot,
                        0,
                    ),
                ));
            }
            Err(SmsAudioSessionFrameError::Audio(error)) => {
                paused = true;
                let snapshot = session.runtime().diagnostic_snapshot();
                let counters = session.counters();
                let _ = statuses.send(WorkerStatus::AudioError(
                    StructuredRuntimeDiagnostic::from_snapshot(
                        format!("AudioError::{error:?}"),
                        format!(
                            "Frame retido; PCM já entregue {} frames; use Reset para recriar a sessão.",
                            counters.pcm_frames_delivered
                        ),
                        snapshot,
                        session.pending_capture_samples(),
                    ),
                ));
            }
        }
        // Host pacing only: this deadline wait never advances or feeds time into CHRONOS.
        let elapsed_chronos_ticks = session
            .current_time()
            .ticks()
            .saturating_sub(frame_start_chronos_ticks);
        let elapsed_tstates = elapsed_chronos_ticks / SMS1_NTSC_TICKS_PER_TSTATE;
        let z80_clock_hz: u128 = if session
            .runtime()
            .raster_cursor()
            .is_some_and(|cursor| cursor.region().frame_lines() == 313)
        {
            3_546_893_u128
        } else {
            3_579_545_u128
        };
        let numerator = elapsed_tstates * 1_000_000_000_u128 + pacing_ns_remainder;
        let whole_ns = numerator / z80_clock_hz;
        pacing_ns_remainder = numerator % z80_clock_hz;
        let base_host_frame_period = Duration::from_nanos(whole_ns as u64);
        let fast_forward_uncapped = fast_forward_active
            && !enhancements.ra_hardcore
            && enhancements.fast_forward_speed == 0;
        let host_frame_period = if fast_forward_active && !enhancements.ra_hardcore {
            match enhancements.fast_forward_speed {
                2 => base_host_frame_period / 2,
                4 => base_host_frame_period / 4,
                _ => Duration::ZERO,
            }
        } else {
            base_host_frame_period
        };
        if !paused && !single_step && !fast_forward_uncapped {
            let now = Instant::now();
            let deadline = match next_frame_deadline {
                Some(previous) => {
                    let target = previous + host_frame_period;
                    if now.saturating_duration_since(target) > host_frame_period * 3 {
                        now + host_frame_period
                    } else {
                        target
                    }
                }
                None => frame_started + host_frame_period,
            };
            next_frame_deadline = Some(deadline);
            pace_until_deadline(deadline);
        } else {
            next_frame_deadline = None;
        }
        if single_step {
            single_step = false;
            paused = true;
            let _ = statuses.send(WorkerStatus::Info(
                "Quadro único concluído; sessão pausada.".to_owned(),
            ));
        }
    }
}

/// Host-only hybrid deadline waiter.
///
/// On Windows, `thread::sleep` defaults to a ~15.625 ms timer tick, so calling
/// `sleep(2..15 ms)` after a frame oversleeps into ~30–40 FPS and starves the
/// WASAPI audio ring buffer. This sleeps coarsely only when more than 16 ms
/// remain and yields/spins accurately for the final window. Never touches CHRONOS.
fn pace_until_deadline(deadline: Instant) {
    const COARSE_SLEEP_THRESHOLD: Duration = Duration::from_millis(16);
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let remaining = deadline - now;
        if remaining > COARSE_SLEEP_THRESHOLD {
            thread::sleep(remaining - COARSE_SLEEP_THRESHOLD);
        } else if remaining > Duration::from_micros(500) {
            thread::yield_now();
        } else {
            std::hint::spin_loop();
        }
    }
}

fn persist_session_sram<S: PcmSink>(
    session: &SmsAudioSession<S, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>,
    path: Option<&Path>,
    statuses: &Sender<WorkerStatus>,
) {
    let (Some(path), Some(bytes)) = (path, session.runtime().cartridge_sram()) else {
        return;
    };
    // Avoid creating empty `.srm` files for ROMs that never wrote to cartridge SRAM.
    if !path.exists() && bytes.iter().all(|&b| b == 0) {
        return;
    }
    let destination = path.to_path_buf();
    let snapshot = bytes.to_vec();
    let result = thread::Builder::new()
        .name("sun-sram-persistence".to_owned())
        .spawn(move || sram_store::save_atomic(&destination, &snapshot))
        .map_err(|error| error.to_string())
        .and_then(|worker| {
            worker
                .join()
                .map_err(|_| "SRAM persistence thread panicked".to_owned())?
                .map_err(|error| error.to_string())
        });
    match result {
        Ok(()) => {
            let _ = statuses.send(WorkerStatus::Info(format!(
                "SRAM salva: {} ({} bytes)",
                path.display(),
                bytes.len()
            )));
        }
        Err(error) => {
            let _ = statuses.send(WorkerStatus::Info(format!(
                "Falha ao persistir SRAM em {}: {error}",
                path.display()
            )));
        }
    }
}

fn stop_worker_session<S: PcmSink>(
    session: &mut SmsAudioSession<S, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>,
    statuses: &Sender<WorkerStatus>,
) {
    if let Err(error) = session.stop() {
        let _ = statuses.send(WorkerStatus::AudioError(
            StructuredRuntimeDiagnostic::without_snapshot(
                "StopAudioError".to_owned(),
                format!("Falha ao encerrar a saída WASAPI da sessão SMS: {error}"),
            ),
        ));
    }
}

fn apply_audio_dsp_to_session<S: PcmSink>(
    session: &mut SmsAudioSession<S, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>,
    dsp: &AudioDspSettings,
    statuses: &Sender<WorkerStatus>,
) {
    let _ = session.set_master_volume(f32::from(dsp.volume_percent.min(100)) / 100.0);
    session.set_muted(dsp.muted);
    let fm_mode = match dsp.fm_mode.as_str() {
        "off" => crate::audio_output::FmDeviceMode::Off,
        "on" => crate::audio_output::FmDeviceMode::On,
        _ => crate::audio_output::FmDeviceMode::Auto,
    };
    session.set_fm_mode(fm_mode);
    let _ = session.set_fm_gain(f32::from(dsp.fm_gain_percent.clamp(50, 200)) / 100.0);
    session.set_transfer(dsp.build_transfer());
    if let Some(output_rate) = session.output_rate() {
        let sample_rate_hz = u32::try_from(output_rate.numerator()).unwrap_or(48_000);
        match dsp.build_analog_stage(sample_rate_hz) {
            Ok(stage) => {
                if let Err(error) = session.set_analog_stage(stage) {
                    let _ = statuses.send(WorkerStatus::Info(format!(
                        "Não foi possível aplicar filtro analógico DSP: {error}"
                    )));
                }
            }
            Err(error) => {
                let _ = statuses.send(WorkerStatus::Info(error));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn reset_session(
    session: &mut DesktopAudioSession,
    media_path: Option<&std::path::Path>,
    profile: SmsSoftwareProfile,
    sprite_limit_mode: SpriteLimitMode,
    boot_mode: &SmsDesktopBootMode,
    sram_directory: &Path,
    audio_policy: AudioProcessingMode,
    audio_dsp: &AudioDspSettings,
) -> Result<(), String> {
    session.stop().map_err(|error| {
        format!("Reset bloqueado: não foi possível encerrar a saída WASAPI anterior: {error}")
    })?;
    let media = media_path
        .map(|path| {
            SmsRuntimeMedia::read_file(path)
                .map_err(|error| format!("Reset não conseguiu recarregar a mídia: {error}"))
        })
        .transpose()?;
    *session = create_session(
        media,
        profile,
        sprite_limit_mode,
        boot_mode,
        sram_directory,
        audio_policy,
        audio_dsp,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BackendCapabilities, NEXT_SESSION_OWNER, next_deadline_miss_count};

    #[test]
    fn deadline_miss_counter_uses_strict_backend_frame_budget_and_is_cumulative() {
        let budget = std::time::Duration::from_micros(8_000);
        assert_eq!(next_deadline_miss_count(0, None, budget), 0);
        assert_eq!(next_deadline_miss_count(0, Some(8_000_000), budget), 0);
        assert_eq!(next_deadline_miss_count(0, Some(8_000_001), budget), 1);
        assert_eq!(next_deadline_miss_count(1, Some(9_000_000), budget), 2);
    }
    use crate::ObservabilityConfig;

    #[test]
    fn selected_firmware_is_revalidated_before_runtime_or_audio_host_creation() {
        use super::{SmsDesktopBootMode, create_session};
        use std::path::{Path, PathBuf};
        use sun_sms_firmware::SmsFirmwareId;
        use sun_sms_runtime::{SMS1_NTSC_JAPAN, SmsRuntimeMedia, SpriteLimitMode};

        let media = SmsRuntimeMedia::from_bytes("firmware-boot-test.sms", vec![0; 0x8000])
            .expect("synthetic cartridge fixture is valid");
        let boot_mode = SmsDesktopBootMode::SelectedFirmware {
            id: SmsFirmwareId::JapanV21,
            path: PathBuf::from("missing-sms1-japan-bios.bin"),
        };
        let error = match create_session(
            Some(media),
            SMS1_NTSC_JAPAN,
            SpriteLimitMode::HardwareLimit,
            &boot_mode,
            Path::new("test-saves"),
            sun_audio_policy::AudioProcessingMode::Enabled,
            &crate::audio_output::AudioDspSettings::default(),
        ) {
            Ok(_) => panic!("missing selected firmware must fail closed"),
            Err(error) => error,
        };
        assert!(error.contains("Firmware SMS recusado antes do boot"));
    }

    #[test]
    fn integrated_runtime_is_not_misreported_as_an_active_session() {
        let capabilities = BackendCapabilities::integrated_idle();
        assert!(!capabilities.sms_session);
        assert!(capabilities.frame_output);
        assert!(capabilities.audio_output);
        assert!(capabilities.controller_input);
        assert!(capabilities.status().contains("Runtime SMS1 integrado"));
        assert!(!capabilities.status().contains("indisponível"));
    }

    #[test]
    fn unavailable_backend_is_reported_only_when_adapters_are_missing() {
        let capabilities = BackendCapabilities::unavailable();
        assert!(!capabilities.sms_session);
        assert!(!capabilities.frame_output);
        assert!(!capabilities.audio_output);
        assert!(!capabilities.controller_input);
        assert_eq!(capabilities.status(), "Backend SMS indisponível");
    }

    #[test]
    fn session_owner_identity_is_monotonic() {
        let first = NEXT_SESSION_OWNER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let second = NEXT_SESSION_OWNER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(second > first);
    }
    #[test]
    fn stop_is_idempotent_and_worker_can_be_joined_after_exit() {
        use super::{SmsDesktopWorker, WorkerCommand};
        use std::sync::{Arc, atomic::AtomicBool, mpsc};

        let (commands, receiver) = mpsc::channel();
        let (frames_tx, frames) = mpsc::sync_channel(1);
        let (statuses_tx, statuses) = mpsc::channel();
        let join = std::thread::spawn(move || {
            assert!(matches!(receiver.recv(), Ok(WorkerCommand::Stop)));
            assert!(receiver.try_recv().is_err());
        });
        let mut worker = SmsDesktopWorker {
            commands,
            frames,
            statuses,
            join: Some(join),
            stop_requested: Arc::new(AtomicBool::new(false)),
        };

        worker.stop();
        worker.stop();
        assert!(worker.is_stopping());
        while !worker.is_finished() {
            std::thread::yield_now();
        }
        assert!(worker.join().is_ok());
        assert!(worker.is_finished());
        drop((frames_tx, statuses_tx));
    }

    struct FakeTestSink {
        status: crate::audio_output::PcmSinkStatus,
        samples: usize,
    }

    impl FakeTestSink {
        fn running() -> Self {
            Self {
                status: crate::audio_output::PcmSinkStatus::Running,
                samples: 0,
            }
        }
    }

    impl crate::audio_output::PcmSink for FakeTestSink {
        type Error = &'static str;

        fn output_rate(&self) -> crate::audio_output::RationalRate {
            crate::audio_output::RationalRate::new(1, 1).unwrap()
        }

        fn try_submit(
            &mut self,
            samples: &[f32],
        ) -> Result<crate::audio_output::PcmWriteReport, Self::Error> {
            self.samples = self.samples.saturating_add(samples.len());
            Ok(crate::audio_output::PcmWriteReport {
                accepted_frames: samples.len(),
                dropped_frames: 0,
            })
        }

        fn stats(&self) -> crate::audio_output::PcmSinkStats {
            crate::audio_output::PcmSinkStats {
                status: self.status,
                ..crate::audio_output::PcmSinkStats::default()
            }
        }

        fn set_master_volume(&mut self, volume: f32) -> bool {
            volume.is_finite() && (0.0..=1.0).contains(&volume)
        }

        fn set_muted(&mut self, _muted: bool) {}

        fn stop(&mut self) -> Result<(), Self::Error> {
            self.status = crate::audio_output::PcmSinkStatus::Stopped;
            Ok(())
        }
    }

    fn make_test_worker_session(
        owner: u64,
        rom: Vec<u8>,
    ) -> crate::audio_output::SmsAudioSession<
        FakeTestSink,
        { super::DESKTOP_AUDIO_TAPS },
        { super::DESKTOP_AUDIO_PHASES },
    > {
        let media = sun_sms_runtime::SmsRuntimeMedia::from_bytes("worker-test.sms", rom).unwrap();
        let runtime = sun_sms_runtime::SmsRuntime::from_media_for_profile_with_boot_mode(
            media,
            sun_sms_runtime::SMS1_NTSC_JAPAN,
            owner,
            sun_sms_runtime::SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
        )
        .unwrap();
        let config = crate::audio_output::SmsAudioSessionConfig {
            source_rate: crate::audio_output::RationalRate::new(1, 1).unwrap(),
            coefficients: [[1.0; super::DESKTOP_AUDIO_TAPS]; super::DESKTOP_AUDIO_PHASES],
            transfer: crate::audio_output::PsgOutputTransfer::ares_v148_master_system(),
            analog_stage: None,
            capture_capacity: 1024,
            pcm_capacity: 4096,
        };
        crate::audio_output::SmsAudioSession::new(runtime, FakeTestSink::running(), config).unwrap()
    }

    #[test]
    fn worker_applies_controller_input_while_paused_without_advancing_chronos() {
        use super::{WorkerCommand, WorkerStatus, run_sms_worker_loop_with_sram};
        use std::sync::mpsc;
        use sun_sms_runtime::SmsControllerInput;

        let mut loop_rom = vec![0u8; 0x8000];
        loop_rom[..2].copy_from_slice(&[0x18, 0xFE]);
        let session = make_test_worker_session(11_003, loop_rom);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        let input = SmsControllerInput {
            player1_up: true,
            player1_button_1: true,
            ..SmsControllerInput::default()
        };
        cmd_tx.send(WorkerCommand::Pause).unwrap();
        cmd_tx
            .send(WorkerCommand::SetControllerInput(input))
            .unwrap();
        cmd_tx.send(WorkerCommand::Reset).unwrap();
        cmd_tx.send(WorkerCommand::Reset).unwrap();
        cmd_tx.send(WorkerCommand::Stop).unwrap();

        let handle = std::thread::spawn(move || {
            let mut reset_count = 0_u8;
            run_sms_worker_loop_with_sram(
                session,
                Some(std::path::PathBuf::from("worker-input.sms")),
                None,
                sun_sms_runtime::SpriteLimitMode::HardwareLimit,
                cmd_rx,
                frame_tx,
                status_tx,
                ObservabilityConfig::default(),
                move |session, _, _| {
                    assert_eq!(
                        session.runtime().machine().controller_input(),
                        input,
                        "controller state must be present before and after session recreation"
                    );
                    assert_eq!(
                        session.current_time().ticks(),
                        0,
                        "input publication while transport-paused must not advance CHRONOS"
                    );
                    if reset_count == 0 {
                        let mut reset_rom = vec![0u8; 0x8000];
                        reset_rom[..2].copy_from_slice(&[0x18, 0xFE]);
                        *session = make_test_worker_session(11_005, reset_rom);
                    }
                    reset_count = reset_count.saturating_add(1);
                    Ok(())
                },
            );
        });
        handle.join().unwrap();
        assert!(frame_rx.try_recv().is_err());
        let statuses = status_rx.try_iter().collect::<Vec<_>>();
        assert_eq!(
            statuses
                .iter()
                .filter(|status| matches!(status, WorkerStatus::ResetComplete))
                .count(),
            2
        );
    }

    #[test]
    fn worker_applies_controller_input_from_running_command_queue() {
        use super::{WorkerCommand, WorkerStatus, run_sms_worker_loop_with_sram};
        use std::sync::mpsc;
        use sun_sms_runtime::SmsControllerInput;

        let mut loop_rom = vec![0u8; 0x8000];
        loop_rom[..2].copy_from_slice(&[0x18, 0xFE]);
        let session = make_test_worker_session(11_004, loop_rom);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        let input = SmsControllerInput {
            player1_right: true,
            player1_button_2: true,
            ..SmsControllerInput::default()
        };
        cmd_tx
            .send(WorkerCommand::SetControllerInput(input))
            .unwrap();
        cmd_tx.send(WorkerCommand::Pause).unwrap();
        cmd_tx.send(WorkerCommand::Reset).unwrap();
        cmd_tx.send(WorkerCommand::Stop).unwrap();

        let handle = std::thread::spawn(move || {
            run_sms_worker_loop_with_sram(
                session,
                Some(std::path::PathBuf::from("worker-input-running.sms")),
                None,
                sun_sms_runtime::SpriteLimitMode::HardwareLimit,
                cmd_rx,
                frame_tx,
                status_tx,
                ObservabilityConfig::default(),
                move |session, _, _| {
                    assert_eq!(session.runtime().machine().controller_input(), input);
                    assert_eq!(session.current_time().ticks(), 0);
                    Ok(())
                },
            );
        });
        handle.join().unwrap();
        assert!(frame_rx.try_recv().is_err());
        let statuses = status_rx.try_iter().collect::<Vec<_>>();
        assert!(
            statuses
                .iter()
                .any(|status| matches!(status, WorkerStatus::ResetComplete))
        );
    }

    #[test]
    fn worker_loop_passes_wait_observation_and_completes_unconfigured_frame_or_reports_real_block()
    {
        use super::{WorkerCommand, WorkerStatus, run_sms_worker_loop_with_sram};
        use std::sync::mpsc;

        // 1) Valid ROM (JR -2) with zeroed VDP registers must complete Frame 0 as Unconfigured,
        //    never stopping with WaitObservationMissing.
        let mut loop_rom = vec![0u8; 0x8000];
        loop_rom[..2].copy_from_slice(&[0x18, 0xFE]);
        let session = make_test_worker_session(11_001, loop_rom);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        cmd_tx.send(WorkerCommand::StepFrame).unwrap();
        let handle = std::thread::spawn(move || {
            run_sms_worker_loop_with_sram(
                session,
                Some(std::path::PathBuf::from("worker-test.sms")),
                None,
                sun_sms_runtime::SpriteLimitMode::HardwareLimit,
                cmd_rx,
                frame_tx,
                status_tx,
                ObservabilityConfig::default(),
                |_, _, _| Ok(()),
            );
        });
        let packet = frame_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect(
                "worker must emit completed Frame 0 instead of stopping on WaitObservationMissing",
            );
        cmd_tx.send(WorkerCommand::Stop).unwrap();
        handle.join().unwrap();
        assert_eq!(packet.unconfigured_frames, 1);
        assert_eq!(packet.mode4_frames, 0);
        assert_eq!(packet.last_unconfigured_lines, 192);
        assert_eq!(packet.last_total_lines, 262);
        assert_eq!(packet.runtime_performance.scanlines_dispatched, 262);
        assert_eq!(packet.runtime_performance.unconfigured_scanlines, 192);
        assert_eq!(packet.runtime_performance.vdp_scanlines_rendered, 0);
        assert_eq!(packet.runtime_performance.frames_completed, 1);
        assert_eq!(packet.deadline_misses, 0);
        assert!(packet.audio.psg_samples_captured > 0);
        while let Ok(status) = status_rx.try_recv() {
            if let WorkerStatus::Stopped(diag) = status {
                panic!("unexpected stop diagnostic on valid ROM: {diag:?}");
            }
        }

        // 2) Unadmitted $7F HCounter read must report IoReadAuthorizationMissing, not WaitObservationMissing.
        let mut hcounter_rom = vec![0u8; 0x8000];
        hcounter_rom[..2].copy_from_slice(&[0xDB, 0x7F]);
        let hcounter_session = make_test_worker_session(11_002, hcounter_rom);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (frame_tx, _frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            run_sms_worker_loop_with_sram(
                hcounter_session,
                Some(std::path::PathBuf::from("worker-hcounter.sms")),
                None,
                sun_sms_runtime::SpriteLimitMode::HardwareLimit,
                cmd_rx,
                frame_tx,
                status_tx,
                ObservabilityConfig::default(),
                |_, _, _| Ok(()),
            );
        });
        let mut saw_real_block = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if let Ok(WorkerStatus::Stopped(diag)) =
                status_rx.recv_timeout(std::time::Duration::from_millis(100))
            {
                saw_real_block = Some(diag);
                break;
            }
        }
        cmd_tx.send(WorkerCommand::Stop).unwrap();
        handle.join().unwrap();
        let diag = saw_real_block.expect("expected structured stop diagnostic for IN A, ($7F)");
        assert!(
            diag.error_kind.contains("IoReadAuthorizationMissing"),
            "expected IoReadAuthorizationMissing, got {diag:?}"
        );
        assert!(!diag.error_kind.contains("WaitObservationMissing"));
        assert_eq!(diag.pc, Some(0x0002));
        assert_eq!(diag.port, Some(0x007F));
    }
}
