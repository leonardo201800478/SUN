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
    AudioDspSettings, DesktopPcmSink, OutputConfig, PcmSink, PcmSinkStats, PsgDigitalFrame,
    SmsAudioCounters, SmsAudioSession, SmsAudioSessionFrameError, SmsAudioSessionFrameOutcome,
    create_desktop_pcm_sink, create_sg1000_psg_pipeline, create_sms1_session_with_audio_policy,
};
use crate::sram_store;
use crate::telemetry::ObservabilityConfig;
use sun_audio_policy::AudioProcessingMode;
use sun_gg_machine::{
    GG_LCD_HEIGHT, GG_NOMINAL_FPS_NUM_DEN, GG_Z80_CLOCK_HZ, GgRegion, GgSession, GgSnapshotV1,
};
use sun_retroachievements::{RaRuntimeEvaluator, RaTriggeredAchievement};
use sun_sg1000_machine::{Sg1000Session, Sg1000SnapshotV1, Sg1000VideoStandard};
use sun_sms_audio_session::SmsRuntimeSnapshotV3;
use sun_sms_firmware::{SmsFirmwareCatalog, SmsFirmwareId};
use sun_sms_runtime::{
    ProfileSnapshot, SMS1_NTSC_EXPORT, SMS1_NTSC_JAPAN, SMS1_NTSC_TICKS_PER_TSTATE,
    SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_NTSC_EXPORT, SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL,
    SegaScopeEye, SmsControllerInput, SmsCpuRunStopReason, SmsDiagnosticSnapshot,
    SmsLightPhaserInput, SmsMachinePerformanceCounters, SmsPendingIoOperation, SmsRuntime,
    SmsRuntimeBootMode, SmsRuntimeCompletedFrame, SmsRuntimeMedia, SmsRuntimePerformanceCounters,
    SmsSoftwareProfile, SpriteLimitMode,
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
    pub sega_scope_active: bool,
    pub sega_scope_eye: SegaScopeEye,
    pub light_phaser_detected: bool,
}

/// Identify known Master System Light Phaser ROMs from their filename/title
/// so the visual crosshair is only shown for games that actually require the
/// Light Phaser (never on regular SMS games, SG-1000, or Game Gear).
pub fn is_light_phaser_sms_rom(rom_path: &str) -> bool {
    let lower = rom_path.to_ascii_lowercase();
    const PATTERNS: [&str; 15] = [
        "safari hunt",
        "gangster town",
        "space gun",
        "rescue mission",
        "operation wolf",
        "missile defense 3-d",
        "missile defense 3d",
        "marksman shooting",
        "trap shooting",
        "shooting gallery",
        "laser ghost",
        "rambo iii",
        "rambo 3",
        "wanted",
        "light phaser",
    ];
    if PATTERNS.iter().any(|p| lower.contains(p)) {
        return true;
    }
    lower.contains("assault city") && lower.contains("phaser")
}

/// Presentation-only SegaScope 3-D Glasses eye filter policy.
///
/// Never mutates hardware shutter state or VDP/CHRONOS timing: simply decides
/// whether a completed frame should overwrite the displayed texture.
pub fn should_present_sega_scope_frame(mode: &str, active: bool, eye: SegaScopeEye) -> bool {
    if !active {
        return true;
    }
    match mode {
        "left" => eye == SegaScopeEye::Left,
        "right" => eye == SegaScopeEye::Right,
        _ => true,
    }
}

/// Convert normalized `[0.0, 1.0]` pointer coordinates inside the rendered
/// `VideoSurface` image area into SMS Mode 4 hardware display coordinates,
/// respecting `crop_left_column`, active display height (192/224/240), and
/// user calibration offsets (`cal_x`, `cal_y` in `-32..=32`).
pub fn map_surface_coords_to_sms_hardware(
    norm_x: f32,
    norm_y: f32,
    crop_left_column: bool,
    frame_height: u16,
    cal_x: i16,
    cal_y: i16,
) -> (u16, u16) {
    let clamped_x = norm_x.clamp(0.0, 1.0);
    let clamped_y = norm_y.clamp(0.0, 1.0);
    let height = frame_height.clamp(144, 240);
    let base_x = if crop_left_column {
        8.0 + clamped_x * 247.0
    } else {
        clamped_x * 255.0
    };
    let base_y = clamped_y * f32::from(height.saturating_sub(1));
    let x = (base_x.round() as i32 + i32::from(cal_x)).clamp(0, 255) as u16;
    let y = (base_y.round() as i32 + i32::from(cal_y)).clamp(0, i32::from(height.saturating_sub(1)))
        as u16;
    (x, y)
}

enum WorkerCommand {
    ConsolePause,
    SetControllerInput(SmsControllerInput),
    SetLightPhaserInput(SmsLightPhaserInput),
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

/// Inspect parenthesized/bracketed territory tags in a ROM filename to detect
/// strictly European/PAL-50Hz releases (including `(Europe)`, `(Europe, Brazil)`,
/// `(Australia)`, `(UK)`, `(France)`, `(Germany)`, `(Spain)`, `(Italy)`, `(PAL)`, `(E)`).
///
/// Multi-region NTSC+PAL titles such as `(USA, Europe)` or `(World)` return `false`
/// so they remain 60 Hz NTSC in Auto mode unless the user explicitly selects Europe.
pub fn is_europe_pal_rom_name(name: &str) -> bool {
    let mut has_pal_region = false;
    let mut has_ntsc_region = false;
    for group in name.split(['(', '[']).skip(1) {
        let Some(content) = group.split([')', ']']).next() else {
            continue;
        };
        for token in content.split(',') {
            let t = token.trim().to_ascii_lowercase();
            match t.as_str() {
                "europe" | "australia" | "uk" | "france" | "germany" | "spain" | "italy"
                | "netherlands" | "sweden" | "pal" | "50hz" | "e" => {
                    has_pal_region = true;
                }
                "usa" | "world" | "japan" | "ntsc" | "60hz" | "u" | "w" | "j" => {
                    has_ntsc_region = true;
                }
                _ => {}
            }
        }
    }
    has_pal_region && !has_ntsc_region
}

fn detect_auto_rom_region(media: &SmsRuntimeMedia) -> Option<&'static str> {
    let file_name = media
        .source()
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if is_europe_pal_rom_name(file_name) {
        return Some("europe");
    }
    let mut has_japan = false;
    let mut has_brazil = false;
    let mut has_export = false;
    for group in file_name.split(['(', '[']).skip(1) {
        let Some(content) = group.split([')', ']']).next() else {
            continue;
        };
        for token in content.split(',') {
            let t = token.trim().to_ascii_lowercase();
            match t.as_str() {
                "japan" | "j" => has_japan = true,
                "brazil" | "br" => has_brazil = true,
                "usa" | "world" | "europe" | "u" | "w" | "e" => has_export = true,
                _ => {}
            }
        }
    }
    if has_japan && !has_export {
        return Some("japan");
    }
    if has_brazil && !has_export {
        return Some("brazil");
    }
    if let Some(header) = media.header()
        && let Some(&region_and_size) = media.rom_bytes().get(header.offset() + 15)
        && (region_and_size >> 4) == 0x3
    {
        return Some("japan");
    }
    None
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

/// Resolve the active SMS software profile considering the loaded ROM.
///
/// European PAL-only ROMs always execute in PAL 50 Hz (`SMS1_PAL_EUROPE` /
/// `SMS2_PAL_EUROPE`) so 50 Hz-only timing/raster titles never glitch in NTSC 60 Hz.
/// In `"auto"` mode, Japanese and Brazilian ROMs also select their matching profile.
pub fn resolve_desktop_profile_for_media(
    console: &str,
    region: &str,
    media: Option<&SmsRuntimeMedia>,
) -> SmsSoftwareProfile {
    if let Some(rom) = media {
        let file_name = rom
            .source()
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if is_europe_pal_rom_name(file_name) {
            return resolve_desktop_profile(console, "europe");
        }
        if region == "auto"
            && let Some(detected) = detect_auto_rom_region(rom)
        {
            return resolve_desktop_profile(console, detected);
        }
    }
    resolve_desktop_profile(console, region)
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

    /// Spawn a dedicated SG-1000 runtime worker using the shared Z80, CHRONOS, TMS9918A VDP, and SN76489 PSG.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_sg1000(
        media: SmsRuntimeMedia,
        standard: Sg1000VideoStandard,
        sprite_limit_mode: SpriteLimitMode,
        initial_controller_input: SmsControllerInput,
        audio_policy: AudioProcessingMode,
        audio_dsp: AudioDspSettings,
    ) -> Result<Self, String> {
        let (command_tx, command_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        let stop_requested = Arc::new(AtomicBool::new(false));
        let join = thread::Builder::new()
            .name("sun-sg1000-runtime".to_owned())
            .spawn(move || {
                run_sg1000_worker(
                    media,
                    standard,
                    sprite_limit_mode,
                    initial_controller_input,
                    audio_policy,
                    audio_dsp,
                    command_rx,
                    frame_tx,
                    status_tx,
                );
            })
            .map_err(|error| format!("Não foi possível iniciar o worker SG-1000: {error}"))?;
        Ok(Self {
            commands: command_tx,
            frames: frame_rx,
            statuses: status_rx,
            join: Some(join),
            stop_requested,
        })
    }

    /// Spawn a dedicated Sega Game Gear runtime worker (Z80 + CHRONOS + VDP 315-5377 160×144 12-bit CRAM + true stereo SN76489 PSG).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_game_gear(
        media: SmsRuntimeMedia,
        bios: Option<Vec<u8>>,
        region: GgRegion,
        sprite_limit_mode: SpriteLimitMode,
        initial_controller_input: SmsControllerInput,
        sram_directory: PathBuf,
        audio_policy: AudioProcessingMode,
        audio_dsp: AudioDspSettings,
    ) -> Result<Self, String> {
        let (command_tx, command_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        let stop_requested = Arc::new(AtomicBool::new(false));
        let join = thread::Builder::new()
            .name("sun-gg-runtime".to_owned())
            .spawn(move || {
                run_gg_worker(
                    media,
                    bios,
                    region,
                    sprite_limit_mode,
                    initial_controller_input,
                    sram_directory,
                    audio_policy,
                    audio_dsp,
                    command_rx,
                    frame_tx,
                    status_tx,
                );
            })
            .map_err(|error| format!("Não foi possível iniciar o worker Game Gear: {error}"))?;
        Ok(Self {
            commands: command_tx,
            frames: frame_rx,
            statuses: status_rx,
            join: Some(join),
            stop_requested,
        })
    }

    /// Request the console's physical PAUSE-button behavior (Z80 NMI) or Game Gear START pulse.
    pub fn console_pause(&self) {
        let _ = self.commands.send(WorkerCommand::ConsolePause);
    }

    /// Publish the current logical joypad state to the emulated SMS ports.
    pub fn set_controller_input(&self, input: SmsControllerInput) {
        let _ = self.commands.send(WorkerCommand::SetControllerInput(input));
    }

    /// Publish the current Light Phaser aim/trigger state (SMS Port 1 only).
    pub fn set_light_phaser_input(&self, input: SmsLightPhaserInput) {
        let _ = self
            .commands
            .send(WorkerCommand::SetLightPhaserInput(input));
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

    /// Queue live DSP settings for the active session.
    /// Returns false when the worker has already stopped and cannot accept updates.
    pub fn set_audio_dsp(&self, settings: AudioDspSettings) -> bool {
        self.commands
            .send(WorkerCommand::SetAudioDsp(settings))
            .is_ok()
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
fn run_sg1000_worker(
    media: SmsRuntimeMedia,
    standard: Sg1000VideoStandard,
    mut sprite_limit_mode: SpriteLimitMode,
    initial_controller_input: SmsControllerInput,
    audio_policy: AudioProcessingMode,
    mut audio_dsp: AudioDspSettings,
    commands: Receiver<WorkerCommand>,
    frames: SyncSender<DesktopFramePacket>,
    statuses: Sender<WorkerStatus>,
) {
    let sg_diag = |kind: &str, detail: String| StructuredRuntimeDiagnostic {
        error_kind: kind.to_owned(),
        detail,
        pc: None,
        operation: None,
        port: None,
        chronos_ticks: None,
        frame_index: None,
        scanline_index: None,
        staged_psg_samples: 0,
    };
    let rom_bytes = media.rom_bytes().to_vec();
    let mut session =
        match Sg1000Session::new(rom_bytes.clone(), standard, audio_policy, sprite_limit_mode) {
            Ok(s) => s,
            Err(error) => {
                let _ = statuses.send(WorkerStatus::InitFailed(sg_diag("Sg1000InitError", error)));
                return;
            }
        };
    session.set_controller_input(initial_controller_input);

    let mut sink = match create_desktop_pcm_sink(audio_policy, &audio_dsp) {
        Ok(s) => s,
        Err(error) => {
            let _ = statuses.send(WorkerStatus::InitFailed(sg_diag(
                "Sg1000AudioInitError",
                error,
            )));
            return;
        }
    };
    if audio_policy.is_enabled() {
        let _ = sink.try_submit(&[0.0_f32; 1024]);
    }

    let _ = statuses.send(WorkerStatus::Info(format!(
        "SG-1000 em execução · {} · {}",
        standard.label(),
        session.mapper().display_name()
    )));

    let mut paused = false;
    let mut step_once = false;
    let mut produced_frames = 0_u64;
    let mut dropped_frames = 0_u64;
    let mut save_states: Vec<Option<Sg1000SnapshotV1>> = vec![None; 10];
    let mut rewind_buffer: VecDeque<Sg1000SnapshotV1> = VecDeque::new();
    let mut enhancements = EmulationEnhancementsConfig::default();
    let mut fast_forward_active = false;
    let mut rewind_active = false;
    let mut ra_evaluator: Option<RaRuntimeEvaluator> = None;
    let mut frame_wakeup: Option<Arc<dyn Fn() + Send + Sync>> = None;
    let mut next_frame_deadline: Option<Instant> = None;
    let mut pacing_ns_remainder: u128 = 0;
    const SG_CAPTURE_CAPACITY: usize = 1024;
    const SG_PCM_CAPACITY: usize = 4096;
    let z80_clock_hz = match standard {
        Sg1000VideoStandard::Ntsc60 => 3_579_545_u64,
        Sg1000VideoStandard::Pal50 => 3_546_893_u64,
    };
    let mut sg_pipeline = if audio_policy.is_enabled() {
        match create_sg1000_psg_pipeline(
            z80_clock_hz,
            sink.output_rate(),
            &audio_dsp,
            SG_CAPTURE_CAPACITY,
            SG_PCM_CAPACITY,
        ) {
            Ok(pipeline) => Some(pipeline),
            Err(err) => {
                let _ = statuses.send(WorkerStatus::InitFailed(sg_diag(
                    "Sg1000AudioPipelineInitError",
                    err,
                )));
                return;
            }
        }
    } else {
        None
    };
    let mut digital_scratch: Vec<PsgDigitalFrame> = Vec::with_capacity(SG_CAPTURE_CAPACITY);
    let mut pcm_scratch: Vec<f32> = vec![0.0_f32; SG_PCM_CAPACITY];
    let mut total_pcm_produced: u64 = 0;
    let mut total_pcm_accepted: u64 = 0;
    let mut total_pcm_dropped: u64 = 0;

    let (fps_num, fps_den) = standard.nominal_fps_num_den();
    let frame_period_num_ns: u128 = u128::from(fps_den) * 1_000_000_000_u128;
    let frame_period_den: u128 = u128::from(fps_num);

    'worker: loop {
        loop {
            let cmd = if paused && !step_once {
                match commands.recv() {
                    Ok(c) => Ok(c),
                    Err(_) => break 'worker,
                }
            } else {
                commands.try_recv()
            };
            match cmd {
                Ok(WorkerCommand::Stop) => break 'worker,
                Ok(WorkerCommand::Pause) => {
                    paused = true;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::Info("SG-1000 pausado.".to_owned()));
                }
                Ok(WorkerCommand::Resume) => {
                    paused = false;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::Info("SG-1000 em execução.".to_owned()));
                }
                Ok(WorkerCommand::StepFrame) => {
                    paused = true;
                    step_once = true;
                    break;
                }
                Ok(WorkerCommand::Reset) => {
                    match Sg1000Session::new(
                        rom_bytes.clone(),
                        standard,
                        audio_policy,
                        sprite_limit_mode,
                    ) {
                        Ok(new_session) => {
                            session = new_session;
                            session.set_controller_input(initial_controller_input);
                            rewind_buffer.clear();
                            next_frame_deadline = None;
                            let _ = statuses.send(WorkerStatus::ResetComplete);
                        }
                        Err(err) => {
                            let _ = statuses
                                .send(WorkerStatus::RuntimeError(sg_diag("Sg1000ResetError", err)));
                            break 'worker;
                        }
                    }
                }
                Ok(WorkerCommand::ConsolePause) => {
                    session.request_console_pause();
                }
                Ok(WorkerCommand::SetControllerInput(input)) => {
                    session.set_controller_input(input);
                }
                Ok(WorkerCommand::SetLightPhaserInput(_)) => {}
                Ok(WorkerCommand::SetVolume(vol)) => {
                    audio_dsp.volume_percent = (vol.clamp(0.0, 1.0) * 100.0).round() as u8;
                    let _ = sink.set_master_volume(vol.clamp(0.0, 1.0));
                }
                Ok(WorkerCommand::SetMuted(muted)) => {
                    audio_dsp.muted = muted;
                    sink.set_muted(muted);
                }
                Ok(WorkerCommand::SetAudioDsp(dsp)) => {
                    audio_dsp = dsp;
                    let _ = sink
                        .set_master_volume(f32::from(audio_dsp.volume_percent.min(100)) / 100.0);
                    sink.set_muted(audio_dsp.muted);
                    if audio_policy.is_enabled()
                        && let Ok(rebuilt) = create_sg1000_psg_pipeline(
                            z80_clock_hz,
                            sink.output_rate(),
                            &audio_dsp,
                            SG_CAPTURE_CAPACITY,
                            SG_PCM_CAPACITY,
                        )
                    {
                        sg_pipeline = Some(rebuilt);
                    }
                }
                Ok(WorkerCommand::SetSpriteLimitMode(mode)) => {
                    sprite_limit_mode = mode;
                    session.set_sprite_limit_mode(mode);
                }
                Ok(WorkerCommand::SaveState(slot)) => {
                    if let Some(entry) = save_states.get_mut(usize::from(slot)) {
                        *entry = Some(session.snapshot());
                        let _ = statuses.send(WorkerStatus::HudNotice(format!(
                            "Save State salvo · Slot {slot}"
                        )));
                    }
                }
                Ok(WorkerCommand::LoadState(slot)) => {
                    if enhancements.ra_hardcore {
                        let _ = statuses.send(WorkerStatus::HudNotice(
                            "Save State bloqueado (RetroAchievements Hardcore)".to_owned(),
                        ));
                    } else if let Some(Some(snap)) = save_states.get(usize::from(slot)) {
                        if session.restore_snapshot(snap).is_ok() {
                            rewind_buffer.clear();
                            next_frame_deadline = None;
                            let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                "Save State carregado · Slot {slot}"
                            )));
                        }
                    } else {
                        let _ =
                            statuses.send(WorkerStatus::HudNotice(format!("Slot {slot} vazio")));
                    }
                }
                Ok(WorkerCommand::SetFastForwardActive(active)) => {
                    fast_forward_active = active && !enhancements.ra_hardcore;
                    if fast_forward_active {
                        rewind_active = false;
                    }
                    next_frame_deadline = None;
                }
                Ok(WorkerCommand::SetRewindActive(active)) => {
                    rewind_active = requested_rewind_active(
                        active,
                        enhancements.rewind_enabled,
                        enhancements.ra_hardcore,
                        &mut fast_forward_active,
                    );
                    next_frame_deadline = None;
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
                }
                Ok(WorkerCommand::SetRaEvaluator(eval)) => {
                    ra_evaluator = eval;
                }
                Ok(WorkerCommand::SetFrameWakeup(wake)) => {
                    frame_wakeup = Some(wake);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'worker,
            }
        }

        if paused && !step_once {
            continue;
        }
        let was_step_once = step_once;
        step_once = false;

        let frame_started = Instant::now();

        if rewind_active {
            match restore_and_consume_latest_rewind_snapshot(&mut rewind_buffer, |snapshot| {
                session.restore_snapshot(snapshot)
            }) {
                Ok(true) => {}
                Ok(false) => {
                    rewind_active = false;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Rebobinagem chegou ao início do histórico disponível.".to_owned(),
                    ));
                    continue;
                }
                Err(error) => {
                    rewind_active = false;
                    paused = true;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::RuntimeError(sg_diag(
                        "Sg1000RewindRestoreError",
                        format!("Não foi possível restaurar o snapshot de rebobinagem: {error:?}"),
                    )));
                    continue;
                }
            }
        } else if enhancements.rewind_enabled && !enhancements.ra_hardcore {
            let max_frames = usize::from(enhancements.rewind_seconds.clamp(3, 5)) * 60;
            if rewind_buffer.len() >= max_frames {
                rewind_buffer.pop_front();
            }
            rewind_buffer.push_back(session.snapshot());
        }

        let out = match session.step_frame() {
            Ok(o) => o,
            Err(err) => {
                let _ = statuses.send(WorkerStatus::RuntimeError(sg_diag(
                    "Sg1000RuntimeError",
                    err,
                )));
                break 'worker;
            }
        };

        if let Some(eval) = ra_evaluator.as_mut() {
            let mut ram_8k = [0u8; 8192];
            let src_ram = session.system_ram();
            let copy_len = src_ram.len().min(ram_8k.len());
            ram_8k[..copy_len].copy_from_slice(&src_ram[..copy_len]);
            let mut triggered = Vec::new();
            eval.evaluate_frame(&ram_8k, &mut triggered);
            for ach in triggered {
                let _ = statuses.send(WorkerStatus::RaAchievementUnlocked(ach));
            }
        }

        // Convert CHRONOS-captured SN76489 samples through the shared 32-tap 64-phase
        // anti-alias polyphase FIR + transfer curve + analog conditioning stage.
        if audio_policy.is_enabled()
            && !out.psg_samples.is_empty()
            && !fast_forward_active
            && let Some(pipeline) = sg_pipeline.as_mut()
        {
            for chunk in out.psg_samples.chunks(SG_CAPTURE_CAPACITY) {
                digital_scratch.clear();
                digital_scratch.extend(chunk.iter().map(|sample| sample.output));
                if let Ok(report) = pipeline.process_into(&digital_scratch, &mut pcm_scratch)
                    && report.output_frames > 0
                {
                    let submitted = report.output_frames as u64;
                    total_pcm_produced = total_pcm_produced.saturating_add(submitted);
                    match sink.try_submit(&pcm_scratch[..report.output_frames]) {
                        Ok(write) => {
                            total_pcm_accepted =
                                total_pcm_accepted.saturating_add(write.accepted_frames as u64);
                            total_pcm_dropped =
                                total_pcm_dropped.saturating_add(write.dropped_frames as u64);
                        }
                        Err(_) => {
                            total_pcm_dropped = total_pcm_dropped.saturating_add(submitted);
                        }
                    }
                }
            }
        }

        // Optional Run-Ahead (0..=3 frames) with intermediate RGB8 video skip.
        let mut display_frame = out.frame;
        let ahead = enhancements.run_ahead_frames.min(3);
        if ahead > 0 && !fast_forward_active && !rewind_active {
            let canonical_snap = session.snapshot();
            let mut speculative = None;
            for step_idx in 0..ahead {
                if step_idx + 1 < ahead {
                    if session
                        .run_speculative_frame_skip_video_without_audio()
                        .is_err()
                    {
                        break;
                    }
                } else if let Ok(spec) = session.run_speculative_frame_without_audio() {
                    speculative = Some(spec);
                }
            }
            if session.restore_snapshot(&canonical_snap).is_ok()
                && let Some(spec_frame) = speculative
            {
                display_frame = spec_frame;
            }
        }

        produced_frames = produced_frames.saturating_add(1);
        let emulation_time = frame_started.elapsed();
        let sg_counters = session.counters();
        let machine_perf = SmsMachinePerformanceCounters {
            z80_instructions_completed: sg_counters.z80_instructions_completed,
            z80_tstates_completed: sg_counters.z80_tstates_completed,
            psg_input_clocks_advanced: sg_counters.psg_input_clocks_advanced,
            ..SmsMachinePerformanceCounters::default()
        };
        let runtime_perf = SmsRuntimePerformanceCounters {
            frames_completed: sg_counters.frames_completed,
            scanlines_dispatched: sg_counters.scanlines_dispatched,
            vdp_scanlines_rendered: sg_counters.frames_completed.saturating_mul(192),
            ..SmsRuntimePerformanceCounters::default()
        };

        let packet = DesktopFramePacket {
            frame: SmsRuntimeCompletedFrame::Mode4(display_frame),
            audio: SmsAudioCounters {
                psg_samples_captured: sg_counters.psg_samples_captured,
                psg_samples_consumed: sg_counters.psg_samples_captured,
                pcm_frames_produced: total_pcm_produced,
                pcm_frames_delivered: total_pcm_accepted,
                pcm_frames_dropped: total_pcm_dropped,
            },
            sink: sink.stats(),
            emulation_time,
            profile: ProfileSnapshot::default(),
            machine_performance: machine_perf,
            runtime_performance: runtime_perf,
            chronos_ticks: sg_counters.z80_tstates_completed.saturating_mul(3) as u128,
            pending_psg_samples: 0,
            pending_bus_transaction: false,
            backend_frame_time_ns: None,
            integrated_frame_time_ns: None,
            produced_frames,
            mode4_frames: produced_frames,
            unconfigured_frames: 0,
            last_unconfigured_lines: 0,
            last_mode4_lines: 192,
            last_total_lines: standard.total_scanlines(),
            dropped_frames,
            deadline_misses: 0,
            sega_scope_active: false,
            sega_scope_eye: SegaScopeEye::Right,
            light_phaser_detected: false,
        };
        match frames.try_send(packet) {
            Ok(()) => {
                if let Some(wake) = frame_wakeup.as_ref() {
                    wake();
                }
            }
            Err(TrySendError::Full(_)) => {
                dropped_frames = dropped_frames.saturating_add(1);
            }
            Err(TrySendError::Disconnected(_)) => break 'worker,
        }

        if was_step_once {
            continue;
        }
        let total_num = frame_period_num_ns + pacing_ns_remainder;
        let frame_ns = (total_num / frame_period_den) as u64;
        pacing_ns_remainder = total_num % frame_period_den;
        let base_period = Duration::from_nanos(frame_ns);
        let fast_forward_uncapped = fast_forward_active
            && !enhancements.ra_hardcore
            && enhancements.fast_forward_speed == 0;
        let host_frame_period = if fast_forward_active && !enhancements.ra_hardcore {
            match enhancements.fast_forward_speed {
                2 => base_period / 2,
                4 => base_period / 4,
                _ => Duration::ZERO,
            }
        } else {
            base_period
        };
        if !paused && !fast_forward_uncapped {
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
    }

    let _ = sink.stop();
    let _ = statuses.send(WorkerStatus::Stopped(sg_diag(
        "Stopped",
        "Sessão SG-1000 encerrada.".to_owned(),
    )));
}

#[allow(clippy::too_many_arguments)]
fn run_gg_worker(
    media: SmsRuntimeMedia,
    bios: Option<Vec<u8>>,
    region: GgRegion,
    mut sprite_limit_mode: SpriteLimitMode,
    initial_controller_input: SmsControllerInput,
    sram_directory: PathBuf,
    audio_policy: AudioProcessingMode,
    mut audio_dsp: AudioDspSettings,
    commands: Receiver<WorkerCommand>,
    frames: SyncSender<DesktopFramePacket>,
    statuses: Sender<WorkerStatus>,
) {
    let gg_diag = |kind: &str, msg: String| {
        StructuredRuntimeDiagnostic::without_snapshot(kind.to_owned(), msg)
    };
    let sram_save_path = sram_store::save_path(&sram_directory, media.source());
    let rom_bytes = media.rom_bytes().to_vec();
    let mut session = match GgSession::new_with_bios(
        rom_bytes.clone(),
        bios.clone(),
        region,
        audio_policy,
        sprite_limit_mode,
    ) {
        Ok(s) => s,
        Err(error) => {
            let _ = statuses.send(WorkerStatus::InitFailed(gg_diag("GgInitError", error)));
            return;
        }
    };
    if let Some(ref path) = sram_save_path
        && let Ok(Some(bytes)) = sram_store::load(path, 0x8000)
    {
        let _ = session.load_cartridge_sram(&bytes);
    }
    session.set_controller_input(initial_controller_input);

    let mut sink = match create_desktop_pcm_sink(audio_policy, &audio_dsp) {
        Ok(s) => s,
        Err(error) => {
            let _ = statuses.send(WorkerStatus::InitFailed(gg_diag("GgAudioInitError", error)));
            return;
        }
    };
    if audio_policy.is_enabled() {
        let _ = sink.try_submit(&[0.0_f32; 1024]);
    }

    let _ = statuses.send(WorkerStatus::Info(format!(
        "Game Gear em execução · {} · Mapper {}",
        region.label(),
        session.mapper_label()
    )));

    let mut paused = false;
    let mut step_once = false;
    let mut produced_frames = 0_u64;
    let mut dropped_frames = 0_u64;
    let mut save_states: Vec<Option<GgSnapshotV1>> = vec![None; 10];
    let mut rewind_buffer: VecDeque<GgSnapshotV1> = VecDeque::new();
    let mut enhancements = EmulationEnhancementsConfig::default();
    let mut fast_forward_active = false;
    let mut rewind_active = false;
    let mut ra_evaluator: Option<RaRuntimeEvaluator> = None;
    let mut frame_wakeup: Option<Arc<dyn Fn() + Send + Sync>> = None;
    let mut next_frame_deadline: Option<Instant> = None;
    let mut pacing_ns_remainder: u128 = 0;
    let mut start_pulse_frames: u8 = 0;

    const GG_CAPTURE_CAPACITY: usize = 1024;
    const GG_PCM_CAPACITY: usize = 4096;
    let mut gg_pipelines = if audio_policy.is_enabled() {
        let left = create_sg1000_psg_pipeline(
            GG_Z80_CLOCK_HZ,
            sink.output_rate(),
            &audio_dsp,
            GG_CAPTURE_CAPACITY,
            GG_PCM_CAPACITY,
        );
        let right = create_sg1000_psg_pipeline(
            GG_Z80_CLOCK_HZ,
            sink.output_rate(),
            &audio_dsp,
            GG_CAPTURE_CAPACITY,
            GG_PCM_CAPACITY,
        );
        match (left, right) {
            (Ok(l), Ok(r)) => Some((l, r)),
            (Err(err), _) | (_, Err(err)) => {
                let _ = statuses.send(WorkerStatus::InitFailed(gg_diag(
                    "GgAudioPipelineInitError",
                    err,
                )));
                return;
            }
        }
    } else {
        None
    };
    let mut digital_left: Vec<PsgDigitalFrame> = Vec::with_capacity(GG_CAPTURE_CAPACITY);
    let mut digital_right: Vec<PsgDigitalFrame> = Vec::with_capacity(GG_CAPTURE_CAPACITY);
    let mut pcm_left: Vec<f32> = vec![0.0_f32; GG_PCM_CAPACITY];
    let mut pcm_right: Vec<f32> = vec![0.0_f32; GG_PCM_CAPACITY];
    let mut stereo_scratch: Vec<[f32; 2]> = Vec::with_capacity(GG_PCM_CAPACITY);
    let mut total_pcm_produced: u64 = 0;
    let mut total_pcm_accepted: u64 = 0;
    let mut total_pcm_dropped: u64 = 0;

    let (fps_num, fps_den) = GG_NOMINAL_FPS_NUM_DEN;
    let frame_period_num_ns: u128 = u128::from(fps_den) * 1_000_000_000_u128;
    let frame_period_den: u128 = u128::from(fps_num);

    let persist_gg_sram = |sess: &GgSession, path: Option<&Path>| {
        if let (Some(p), Some(sram)) = (path, sess.cartridge_sram())
            && sram.iter().any(|&b| b != 0 && b != 0xFF)
        {
            let _ = sram_store::save_atomic(p, sram);
        }
    };

    'worker: loop {
        loop {
            let cmd = if paused && !step_once {
                match commands.recv() {
                    Ok(c) => Ok(c),
                    Err(_) => break 'worker,
                }
            } else {
                commands.try_recv()
            };
            match cmd {
                Ok(WorkerCommand::Stop) => break 'worker,
                Ok(WorkerCommand::Pause) => {
                    paused = true;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::Info("Game Gear pausado.".to_owned()));
                }
                Ok(WorkerCommand::Resume) => {
                    paused = false;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::Info("Game Gear em execução.".to_owned()));
                }
                Ok(WorkerCommand::StepFrame) => {
                    paused = true;
                    step_once = true;
                    break;
                }
                Ok(WorkerCommand::Reset) => {
                    persist_gg_sram(&session, sram_save_path.as_deref());
                    match GgSession::new_with_bios(
                        rom_bytes.clone(),
                        bios.clone(),
                        region,
                        audio_policy,
                        sprite_limit_mode,
                    ) {
                        Ok(mut new_session) => {
                            if let Some(ref path) = sram_save_path
                                && let Ok(Some(bytes)) = sram_store::load(path, 0x8000)
                            {
                                let _ = new_session.load_cartridge_sram(&bytes);
                            }
                            session = new_session;
                            session.set_controller_input(initial_controller_input);
                            start_pulse_frames = 0;
                            rewind_buffer.clear();
                            next_frame_deadline = None;
                            let _ = statuses.send(WorkerStatus::ResetComplete);
                        }
                        Err(err) => {
                            let _ = statuses
                                .send(WorkerStatus::RuntimeError(gg_diag("GgResetError", err)));
                            break 'worker;
                        }
                    }
                }
                Ok(WorkerCommand::ConsolePause) => {
                    // Game Gear physical START button (Port $00 bit 7 active low) pulsed for 6 frames.
                    start_pulse_frames = 6;
                    session.set_start_pressed(true);
                }
                Ok(WorkerCommand::SetControllerInput(input)) => {
                    session.set_controller_input(input);
                }
                Ok(WorkerCommand::SetLightPhaserInput(_)) => {}
                Ok(WorkerCommand::SetVolume(vol)) => {
                    audio_dsp.volume_percent = (vol.clamp(0.0, 1.0) * 100.0).round() as u8;
                    let _ = sink.set_master_volume(vol.clamp(0.0, 1.0));
                }
                Ok(WorkerCommand::SetMuted(muted)) => {
                    audio_dsp.muted = muted;
                    sink.set_muted(muted);
                }
                Ok(WorkerCommand::SetAudioDsp(dsp)) => {
                    audio_dsp = dsp;
                    let _ = sink
                        .set_master_volume(f32::from(audio_dsp.volume_percent.min(100)) / 100.0);
                    sink.set_muted(audio_dsp.muted);
                    if audio_policy.is_enabled()
                        && let (Ok(l), Ok(r)) = (
                            create_sg1000_psg_pipeline(
                                GG_Z80_CLOCK_HZ,
                                sink.output_rate(),
                                &audio_dsp,
                                GG_CAPTURE_CAPACITY,
                                GG_PCM_CAPACITY,
                            ),
                            create_sg1000_psg_pipeline(
                                GG_Z80_CLOCK_HZ,
                                sink.output_rate(),
                                &audio_dsp,
                                GG_CAPTURE_CAPACITY,
                                GG_PCM_CAPACITY,
                            ),
                        )
                    {
                        gg_pipelines = Some((l, r));
                    }
                }
                Ok(WorkerCommand::SetSpriteLimitMode(mode)) => {
                    sprite_limit_mode = mode;
                    session.set_sprite_limit_mode(mode);
                }
                Ok(WorkerCommand::SaveState(slot)) => {
                    if let Some(entry) = save_states.get_mut(usize::from(slot)) {
                        *entry = Some(session.snapshot());
                        let _ = statuses.send(WorkerStatus::HudNotice(format!(
                            "Save State salvo · Slot {slot}"
                        )));
                    }
                }
                Ok(WorkerCommand::LoadState(slot)) => {
                    if enhancements.ra_hardcore {
                        let _ = statuses.send(WorkerStatus::HudNotice(
                            "Save State bloqueado (RetroAchievements Hardcore)".to_owned(),
                        ));
                    } else if let Some(Some(snap)) = save_states.get(usize::from(slot)) {
                        if session.restore_snapshot(snap).is_ok() {
                            rewind_buffer.clear();
                            next_frame_deadline = None;
                            let _ = statuses.send(WorkerStatus::HudNotice(format!(
                                "Save State carregado · Slot {slot}"
                            )));
                        }
                    } else {
                        let _ =
                            statuses.send(WorkerStatus::HudNotice(format!("Slot {slot} vazio")));
                    }
                }
                Ok(WorkerCommand::SetFastForwardActive(active)) => {
                    fast_forward_active = active && !enhancements.ra_hardcore;
                    if fast_forward_active {
                        rewind_active = false;
                    }
                    next_frame_deadline = None;
                }
                Ok(WorkerCommand::SetRewindActive(active)) => {
                    rewind_active = requested_rewind_active(
                        active,
                        enhancements.rewind_enabled,
                        enhancements.ra_hardcore,
                        &mut fast_forward_active,
                    );
                    next_frame_deadline = None;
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
                }
                Ok(WorkerCommand::SetRaEvaluator(eval)) => {
                    ra_evaluator = eval;
                }
                Ok(WorkerCommand::SetFrameWakeup(wake)) => {
                    frame_wakeup = Some(wake);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'worker,
            }
        }

        if paused && !step_once {
            continue;
        }
        let was_step_once = step_once;
        step_once = false;

        let frame_started = Instant::now();

        if rewind_active {
            match restore_and_consume_latest_rewind_snapshot(&mut rewind_buffer, |snapshot| {
                session.restore_snapshot(snapshot)
            }) {
                Ok(true) => {}
                Ok(false) => {
                    rewind_active = false;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Rebobinagem chegou ao início do histórico disponível.".to_owned(),
                    ));
                    continue;
                }
                Err(error) => {
                    rewind_active = false;
                    paused = true;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::RuntimeError(gg_diag(
                        "GgRewindRestoreError",
                        format!("Não foi possível restaurar o snapshot de rebobinagem: {error:?}"),
                    )));
                    continue;
                }
            }
        } else if enhancements.rewind_enabled && !enhancements.ra_hardcore {
            let max_frames = usize::from(enhancements.rewind_seconds.clamp(3, 5)) * 60;
            if rewind_buffer.len() >= max_frames {
                rewind_buffer.pop_front();
            }
            rewind_buffer.push_back(session.snapshot());
        }

        let out = match session.step_frame() {
            Ok(o) => o,
            Err(err) => {
                let _ = statuses.send(WorkerStatus::RuntimeError(gg_diag("GgRuntimeError", err)));
                break 'worker;
            }
        };

        if start_pulse_frames > 0 {
            start_pulse_frames -= 1;
            if start_pulse_frames == 0 {
                session.set_start_pressed(false);
            }
        }

        if let Some(eval) = ra_evaluator.as_mut() {
            let mut ram_8k = [0u8; 8192];
            let src_ram = session.system_ram();
            let copy_len = src_ram.len().min(ram_8k.len());
            ram_8k[..copy_len].copy_from_slice(&src_ram[..copy_len]);
            let mut triggered = Vec::new();
            eval.evaluate_frame(&ram_8k, &mut triggered);
            for ach in triggered {
                let _ = statuses.send(WorkerStatus::RaAchievementUnlocked(ach));
            }
        }

        if audio_policy.is_enabled()
            && !out.psg_samples.is_empty()
            && !fast_forward_active
            && let Some((pipe_l, pipe_r)) = gg_pipelines.as_mut()
        {
            for chunk in out.psg_samples.chunks(GG_CAPTURE_CAPACITY) {
                digital_left.clear();
                digital_right.clear();
                for sample in chunk {
                    // Port $06 stereo panning mask: bits 7..4 = Left ch 3..0, bits 3..0 = Right ch 3..0.
                    let pan = sample.fm_audio_control;
                    let mut left = sample.output;
                    let mut right = sample.output;
                    for ch in 0..4 {
                        if (pan & (1 << (ch + 4))) == 0 {
                            left.attenuation[ch] = 15;
                        }
                        if (pan & (1 << ch)) == 0 {
                            right.attenuation[ch] = 15;
                        }
                    }
                    digital_left.push(left);
                    digital_right.push(right);
                }
                if let (Ok(rep_l), Ok(rep_r)) = (
                    pipe_l.process_into(&digital_left, &mut pcm_left),
                    pipe_r.process_into(&digital_right, &mut pcm_right),
                ) {
                    let count = rep_l.output_frames.min(rep_r.output_frames);
                    if count > 0 {
                        stereo_scratch.clear();
                        stereo_scratch.extend(
                            pcm_left[..count]
                                .iter()
                                .copied()
                                .zip(pcm_right[..count].iter().copied())
                                .map(|(l, r)| [l, r]),
                        );
                        let submitted = count as u64;
                        total_pcm_produced = total_pcm_produced.saturating_add(submitted);
                        match sink.try_submit_stereo(&stereo_scratch) {
                            Ok(write) => {
                                total_pcm_accepted =
                                    total_pcm_accepted.saturating_add(write.accepted_frames as u64);
                                total_pcm_dropped =
                                    total_pcm_dropped.saturating_add(write.dropped_frames as u64);
                            }
                            Err(_) => {
                                total_pcm_dropped = total_pcm_dropped.saturating_add(submitted);
                            }
                        }
                    }
                }
            }
        }

        let mut display_frame = out.frame;
        let ahead = enhancements.run_ahead_frames.min(3);
        if ahead > 0 && !fast_forward_active && !rewind_active {
            let canonical_snap = session.snapshot();
            let mut speculative = None;
            for step_idx in 0..ahead {
                if step_idx + 1 < ahead {
                    if session
                        .run_speculative_frame_skip_video_without_audio()
                        .is_err()
                    {
                        break;
                    }
                } else if let Ok(spec) = session.run_speculative_frame_without_audio() {
                    speculative = Some(spec);
                }
            }
            if session.restore_snapshot(&canonical_snap).is_ok()
                && let Some(spec_frame) = speculative
            {
                display_frame = spec_frame;
            }
        }

        produced_frames = produced_frames.saturating_add(1);
        let emulation_time = frame_started.elapsed();
        let gg_counters = session.counters();
        let machine_perf = SmsMachinePerformanceCounters {
            z80_instructions_completed: gg_counters.z80_instructions_completed,
            z80_tstates_completed: gg_counters.z80_tstates_completed,
            psg_input_clocks_advanced: gg_counters.psg_input_clocks_advanced,
            ..SmsMachinePerformanceCounters::default()
        };
        let runtime_perf = SmsRuntimePerformanceCounters {
            frames_completed: gg_counters.frames_completed,
            scanlines_dispatched: gg_counters.scanlines_dispatched,
            vdp_scanlines_rendered: gg_counters
                .frames_completed
                .saturating_mul(GG_LCD_HEIGHT as u64),
            ..SmsRuntimePerformanceCounters::default()
        };

        let packet = DesktopFramePacket {
            frame: SmsRuntimeCompletedFrame::Mode4(display_frame),
            audio: SmsAudioCounters {
                psg_samples_captured: gg_counters.psg_samples_captured,
                psg_samples_consumed: gg_counters.psg_samples_captured,
                pcm_frames_produced: total_pcm_produced,
                pcm_frames_delivered: total_pcm_accepted,
                pcm_frames_dropped: total_pcm_dropped,
            },
            sink: sink.stats(),
            emulation_time,
            profile: ProfileSnapshot::default(),
            machine_performance: machine_perf,
            runtime_performance: runtime_perf,
            chronos_ticks: gg_counters.z80_tstates_completed.saturating_mul(3) as u128,
            pending_psg_samples: 0,
            pending_bus_transaction: false,
            backend_frame_time_ns: None,
            integrated_frame_time_ns: None,
            produced_frames,
            mode4_frames: produced_frames,
            unconfigured_frames: 0,
            last_unconfigured_lines: 0,
            last_mode4_lines: GG_LCD_HEIGHT as u16,
            last_total_lines: 262,
            dropped_frames,
            deadline_misses: 0,
            sega_scope_active: false,
            sega_scope_eye: SegaScopeEye::Right,
            light_phaser_detected: false,
        };
        match frames.try_send(packet) {
            Ok(()) => {
                if let Some(wake) = frame_wakeup.as_ref() {
                    wake();
                }
            }
            Err(TrySendError::Full(_)) => {
                dropped_frames = dropped_frames.saturating_add(1);
            }
            Err(TrySendError::Disconnected(_)) => break 'worker,
        }

        if was_step_once {
            continue;
        }
        let total_num = frame_period_num_ns + pacing_ns_remainder;
        let frame_ns = (total_num / frame_period_den) as u64;
        pacing_ns_remainder = total_num % frame_period_den;
        let base_period = Duration::from_nanos(frame_ns);
        let fast_forward_uncapped = fast_forward_active
            && !enhancements.ra_hardcore
            && enhancements.fast_forward_speed == 0;
        let host_frame_period = if fast_forward_active && !enhancements.ra_hardcore {
            match enhancements.fast_forward_speed {
                2 => base_period / 2,
                4 => base_period / 4,
                _ => Duration::ZERO,
            }
        } else {
            base_period
        };
        if !paused && !fast_forward_uncapped {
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
    }

    persist_gg_sram(&session, sram_save_path.as_deref());
    let _ = sink.stop();
    let _ = statuses.send(WorkerStatus::Stopped(gg_diag(
        "Stopped",
        "Sessão Game Gear encerrada.".to_owned(),
    )));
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

/// Restore the newest rewind snapshot and consume it only after success.
fn restore_and_consume_latest_rewind_snapshot<T, E>(
    history: &mut VecDeque<T>,
    restore: impl FnOnce(&T) -> Result<(), E>,
) -> Result<bool, E> {
    let Some(snapshot) = history.back() else {
        return Ok(false);
    };
    restore(snapshot)?;
    let _ = history.pop_back();
    Ok(true)
}

/// Keep rewind and fast-forward mutually exclusive and reject rewind when
/// disabled or prohibited by RetroAchievements Hardcore.
fn requested_rewind_active(
    requested: bool,
    enabled: bool,
    ra_hardcore: bool,
    fast_forward_active: &mut bool,
) -> bool {
    let active = requested && enabled && !ra_hardcore;
    if active {
        *fast_forward_active = false;
    }
    active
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
                Ok(WorkerCommand::SetLightPhaserInput(input)) => {
                    session.set_light_phaser_input(input);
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
            Ok(WorkerCommand::SetLightPhaserInput(input)) => {
                session.set_light_phaser_input(input);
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
                    if fast_forward_active {
                        rewind_active = false;
                    }
                }
                next_frame_deadline = None;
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
                    if rewind_active {
                        fast_forward_active = false;
                    }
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
            let preview_result = restore_and_consume_latest_rewind_snapshot(
                &mut rewind_buffer,
                |snapshot| {
                    session.restore_snapshot(snapshot).map_err(|error| {
                        (
                            true,
                            format!("falha ao restaurar snapshot: {error:?}"),
                        )
                    })?;

                    let preview = session.run_speculative_frame_without_audio();
                    session.restore_snapshot(snapshot).map_err(|error| {
                        (
                            true,
                            format!("falha ao restaurar estado após preview: {error:?}"),
                        )
                    })?;

                    let preview_frame = preview
                        .map_err(|error| (false, format!("falha ao gerar preview: {error:?}")))?
                        .ok_or_else(|| {
                            (
                                false,
                                "o frame de preview não foi concluído".to_owned(),
                            )
                        })?;
                    Ok(preview_frame)
                },
            );

            match preview_result {
                Ok(Some(preview_frame)) => {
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
                        sega_scope_active: session.is_sega_scope_active(),
                        sega_scope_eye: session.sega_scope_eye(),
                        light_phaser_detected: session.light_phaser_h_counter_reads() > 0,
                    };
                    if frames.try_send(packet).is_ok()
                        && let Some(wake) = frame_wakeup.as_ref()
                    {
                        wake();
                    }
                }
                Ok(None) => {
                    rewind_active = false;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::HudNotice(
                        "Rebobinagem chegou ao início do histórico disponível.".to_owned(),
                    ));
                }
                Err((restore_failed, error)) => {
                    rewind_active = false;
                    paused = restore_failed;
                    next_frame_deadline = None;
                    let _ = statuses.send(WorkerStatus::HudNotice(format!(
                        "Rebobinagem interrompida: {error}.{}",
                        if restore_failed {
                            " A sessão foi pausada; use Reset se necessário."
                        } else {
                            ""
                        }
                    )));
                }
            }
            thread::sleep(Duration::from_millis(45));
            continue;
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
                    sega_scope_active: session.is_sega_scope_active(),
                    sega_scope_eye: session.sega_scope_eye(),
                    light_phaser_detected: session.light_phaser_h_counter_reads() > 0,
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
    let _ = session.set_fm_gain(f32::from(dsp.fm_gain_percent.clamp(0, 200)) / 100.0);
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
    fn rewind_snapshot_is_consumed_only_after_successful_restore() {
        let mut history = std::collections::VecDeque::from([10_u8, 20_u8]);
        let failed = super::restore_and_consume_latest_rewind_snapshot(
            &mut history,
            |_| Err("restore failed"),
        );
        assert_eq!(failed, Err("restore failed"));
        assert_eq!(history.len(), 2);
        assert_eq!(history.back(), Some(&20));

        let restored = super::restore_and_consume_latest_rewind_snapshot(
            &mut history,
            |snapshot| {
                assert_eq!(*snapshot, 20);
                Ok::<(), &'static str>(())
            },
        );
        assert_eq!(restored, Ok(true));
        assert_eq!(history.len(), 1);
        assert_eq!(history.back(), Some(&10));

        let empty = super::restore_and_consume_latest_rewind_snapshot(
            &mut std::collections::VecDeque::<u8>::new(),
            |_| Ok::<(), &'static str>(()),
        );
        assert_eq!(empty, Ok(false));
    }

    #[test]
    fn rewind_activation_is_mutually_exclusive_with_fast_forward() {
        let mut fast_forward_active = true;
        assert!(super::requested_rewind_active(true, true, false, &mut fast_forward_active));
        assert!(!fast_forward_active);

        let mut fast_forward_active = true;
        assert!(!super::requested_rewind_active(true, false, false, &mut fast_forward_active));
        assert!(fast_forward_active);

        let mut fast_forward_active = true;
        assert!(!super::requested_rewind_active(true, true, true, &mut fast_forward_active));
        assert!(fast_forward_active);
    }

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

        // 2) Low-port window read ($00) is admitted since the SMS I/O read
        // window slice: `IN A, ($00)` samples the open-bus byte on SMS1
        // profiles (or $FF on SMS2) and the frame completes — it must never
        // stop with IoReadDecodeUnresolved/WaitObservationMissing. This is
        // the exact instruction that blocked the TV Colosso ROM in the GUI.
        let mut low_port_rom = vec![0u8; 0x8000];
        low_port_rom[..2].copy_from_slice(&[0xDB, 0x00]);
        let low_port_session = make_test_worker_session(11_002, low_port_rom);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
        let (status_tx, status_rx) = mpsc::channel();
        cmd_tx.send(WorkerCommand::StepFrame).unwrap();
        let handle = std::thread::spawn(move || {
            run_sms_worker_loop_with_sram(
                low_port_session,
                Some(std::path::PathBuf::from("worker-low-port-read.sms")),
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
            .expect("IN A, ($00) must complete Frame 0 after low-port read admission");
        cmd_tx.send(WorkerCommand::Stop).unwrap();
        handle.join().unwrap();
        assert_eq!(packet.runtime_performance.frames_completed, 1);
        while let Ok(status) = status_rx.try_recv() {
            if let WorkerStatus::Stopped(diag) = status {
                panic!("unexpected stop diagnostic for admitted IN A, ($00): {diag:?}");
            }
        }
    }

    #[test]
    fn europe_pal_roms_always_resolve_to_pal_50hz_profile() {
        use super::{
            SMS1_NTSC_EXPORT, SMS1_NTSC_JAPAN, SMS1_PAL_EUROPE, SMS2_PAL_EUROPE, SmsRuntimeMedia,
            resolve_desktop_profile_for_media,
        };
        let rom_bytes = vec![0x00u8; 0x8000];
        let euro = SmsRuntimeMedia::from_bytes(
            "Cosmic Spacehead (Europe) (En,Fr,De,Es).sms",
            rom_bytes.clone(),
        )
        .unwrap();
        let euro_br = SmsRuntimeMedia::from_bytes(
            "Sonic the Hedgehog 2 (Europe, Brazil).sms",
            rom_bytes.clone(),
        )
        .unwrap();
        let usa_euro = SmsRuntimeMedia::from_bytes(
            "Alex Kidd in Miracle World (USA, Europe, Brazil).sms",
            rom_bytes.clone(),
        )
        .unwrap();
        let japan = SmsRuntimeMedia::from_bytes("Kenseiden (Japan).sms", rom_bytes).unwrap();

        for region in ["auto", "usa", "japan", "brazil", "europe"] {
            assert_eq!(
                resolve_desktop_profile_for_media("sms1", region, Some(&euro)),
                SMS1_PAL_EUROPE
            );
            assert_eq!(
                resolve_desktop_profile_for_media("sms2", region, Some(&euro)),
                SMS2_PAL_EUROPE
            );
            assert_eq!(
                resolve_desktop_profile_for_media("sms1", region, Some(&euro_br)),
                SMS1_PAL_EUROPE
            );
        }

        // Multi-region NTSC+PAL titles remain 60 Hz in Auto, but honor explicit Europe.
        assert_eq!(
            resolve_desktop_profile_for_media("sms1", "auto", Some(&usa_euro)),
            SMS1_NTSC_EXPORT
        );
        assert_eq!(
            resolve_desktop_profile_for_media("sms1", "europe", Some(&usa_euro)),
            SMS1_PAL_EUROPE
        );

        // Japan-only titles auto-select SMS1 NTSC Japan.
        assert_eq!(
            resolve_desktop_profile_for_media("sms1", "auto", Some(&japan)),
            SMS1_NTSC_JAPAN
        );
    }

    #[test]
    #[ignore = "requires local Game Gear ROM directory via SUN_GG_TEST_DIR; never commit ROMs"]
    fn gg_local_rom_batch_probe() {
        use std::path::PathBuf;
        use sun_audio_policy::AudioProcessingMode;
        use sun_gg_machine::{GG_LCD_WIDTH, GgRegion, GgSession};
        use sun_sms_runtime::SpriteLimitMode;

        let dir = PathBuf::from(
            std::env::var("SUN_GG_TEST_DIR").expect("set SUN_GG_TEST_DIR to local GG ROMs folder"),
        );
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("read GG dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "gg" | "zip"))
            })
            .collect();
        files.sort();
        let total = files.len();
        let mut booted = 0usize;
        let mut non_black = 0usize;
        let mut failures: Vec<String> = Vec::new();
        for path in files.iter().take(60) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("?")
                .to_owned();
            let loaded = match crate::media::load_rom_with_extension_hint(path) {
                Ok((media, _)) => media,
                Err(e) => {
                    failures.push(format!("{name}: load error: {e}"));
                    continue;
                }
            };
            let mut session = match GgSession::new(
                loaded.rom_bytes().to_vec(),
                GgRegion::Export,
                AudioProcessingMode::Enabled,
                SpriteLimitMode::HardwareLimit,
            ) {
                Ok(s) => s,
                Err(e) => {
                    failures.push(format!("{name}: init error: {e}"));
                    continue;
                }
            };
            let mut saw_color = false;
            let mut err_msg = None;
            for _ in 0..90 {
                match session.step_frame() {
                    Ok(out) => {
                        if !saw_color {
                            'px: for line in out.frame.scanlines() {
                                for px in &line.pixels[..GG_LCD_WIDTH] {
                                    if px.red != 0 || px.green != 0 || px.blue != 0 {
                                        saw_color = true;
                                        break 'px;
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        err_msg = Some(e);
                        break;
                    }
                }
            }
            if let Some(e) = err_msg {
                failures.push(format!("{name}: runtime error: {e}"));
            } else {
                booted += 1;
                if saw_color {
                    non_black += 1;
                } else {
                    let snap = session.snapshot();
                    let regs = snap.bridge.cpu().registers;
                    eprintln!(
                        "  BLACK: {name} | mapper={} | PC=${:04X} SP=${:04X} A=${:02X} BC=${:04X} | VDP R0=${:02X} R1=${:02X} R7=${:02X} cram={} vram={}",
                        session.mapper_label(),
                        regs.pc,
                        regs.sp,
                        regs.a,
                        regs.bc,
                        snap.vdp.registers[0],
                        snap.vdp.registers[1],
                        snap.vdp.registers[7],
                        snap.gg_cram.cram().iter().filter(|&&b| b != 0).count(),
                        snap.vdp.vram.iter().filter(|&&b| b != 0).count(),
                    );
                }
            }
        }
        eprintln!(
            "GG batch probe (first 60 of {total}): booted={booted}, non_black={non_black}, failures={}",
            failures.len()
        );
        for f in failures.iter().take(20) {
            eprintln!("  FAIL: {f}");
        }
        assert!(failures.is_empty(), "GG batch probe had failures");
    }

    #[test]
    fn sega_scope_presentation_policy_filters_only_when_active() {
        use super::{SegaScopeEye, should_present_sega_scope_frame};
        assert!(should_present_sega_scope_frame(
            "left",
            false,
            SegaScopeEye::Right
        ));
        assert!(should_present_sega_scope_frame(
            "right",
            false,
            SegaScopeEye::Left
        ));
        assert!(should_present_sega_scope_frame(
            "auto",
            true,
            SegaScopeEye::Left
        ));
        assert!(should_present_sega_scope_frame(
            "auto",
            true,
            SegaScopeEye::Right
        ));
        assert!(should_present_sega_scope_frame(
            "left",
            true,
            SegaScopeEye::Left
        ));
        assert!(!should_present_sega_scope_frame(
            "left",
            true,
            SegaScopeEye::Right
        ));
        assert!(should_present_sega_scope_frame(
            "right",
            true,
            SegaScopeEye::Right
        ));
        assert!(!should_present_sega_scope_frame(
            "right",
            true,
            SegaScopeEye::Left
        ));
    }

    #[test]
    fn light_phaser_coordinate_mapping_handles_resolutions_crop_and_calibration() {
        use super::map_surface_coords_to_sms_hardware;
        assert_eq!(
            map_surface_coords_to_sms_hardware(0.0, 0.0, false, 192, 0, 0),
            (0, 0)
        );
        assert_eq!(
            map_surface_coords_to_sms_hardware(1.0, 1.0, false, 192, 0, 0),
            (255, 191)
        );
        assert_eq!(
            map_surface_coords_to_sms_hardware(1.0, 1.0, false, 224, 0, 0),
            (255, 223)
        );
        assert_eq!(
            map_surface_coords_to_sms_hardware(1.0, 1.0, false, 240, 0, 0),
            (255, 239)
        );
        // Left-column crop shifts X=0.0 to hardware pixel 8.
        assert_eq!(
            map_surface_coords_to_sms_hardware(0.0, 0.5, true, 192, 0, 0),
            (8, 96)
        );
        // Calibration offsets shift and clamp safely within display bounds.
        assert_eq!(
            map_surface_coords_to_sms_hardware(0.5, 0.5, false, 192, 10, -6),
            (138, 90)
        );
        assert_eq!(
            map_surface_coords_to_sms_hardware(0.0, 0.0, false, 192, -32, -32),
            (0, 0)
        );
    }

    #[test]
    fn light_phaser_rom_detection_matches_only_light_phaser_titles() {
        use super::is_light_phaser_sms_rom;
        assert!(is_light_phaser_sms_rom("C:\\ROMS\\Safari Hunt (USA).sms"));
        assert!(is_light_phaser_sms_rom("Gangster Town (USA, Europe).sms"));
        assert!(is_light_phaser_sms_rom("Operation Wolf (Europe).sms"));
        assert!(is_light_phaser_sms_rom("Rescue Mission (USA, Europe).sms"));
        assert!(is_light_phaser_sms_rom(
            "Assault City (Europe) (Light Phaser).sms"
        ));
        assert!(!is_light_phaser_sms_rom(
            "Assault City (Europe) (Joypad).sms"
        ));
        assert!(!is_light_phaser_sms_rom("Sonic The Hedgehog (USA).sms"));
        assert!(!is_light_phaser_sms_rom("Phantasy Star (USA).sms"));
    }
}
