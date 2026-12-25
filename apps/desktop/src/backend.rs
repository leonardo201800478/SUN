use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender, TryRecvError, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::audio_output::{
    OutputConfig, PcmSinkStats, SmsAudioCounters, SmsAudioSession, SmsAudioSessionFrameError,
    SmsAudioSessionFrameOutcome, WasapiPcmSink, create_sms1_software_audio_session,
};
use sun_sms_runtime::{
    SMS1_NTSC_JAPAN, SMS1_NTSC_TICKS_PER_TSTATE, SmsCpuRunStopReason, SmsDiagnosticSnapshot,
    SmsPendingIoOperation, SmsRuntime, SmsRuntimeBootMode, SmsRuntimeCompletedFrame,
    SmsRuntimeMedia, SpriteLimitMode,
};

static NEXT_SESSION_OWNER: AtomicU64 = AtomicU64::new(10_000);

pub const DESKTOP_AUDIO_TAPS: usize = 32;
pub const DESKTOP_AUDIO_PHASES: usize = 64;

pub type DesktopAudioSession =
    SmsAudioSession<WasapiPcmSink, DESKTOP_AUDIO_TAPS, DESKTOP_AUDIO_PHASES>;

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

    pub fn status(self) -> &'static str {
        if self.sms_session {
            "Backend SMS disponível"
        } else {
            "Backend SMS não conectado — comandos de execução desabilitados"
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

/// Typed status/error events sent from the SMS worker to the desktop GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerStatus {
    Info(String),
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
}

enum WorkerCommand {
    Pause,
    Resume,
    Reset,
    StepFrame,
    Stop,
    SetVolume(f32),
    SetMuted(bool),
    SetSpriteLimitMode(SpriteLimitMode),
}

/// Owns the worker's command and non-blocking frame/status receivers.
pub struct SmsDesktopWorker {
    commands: Sender<WorkerCommand>,
    frames: Receiver<DesktopFramePacket>,
    statuses: Receiver<WorkerStatus>,
    join: Option<JoinHandle<()>>,
    stop_requested: Arc<AtomicBool>,
}

impl SmsDesktopWorker {
    /// Start one SMS1 software-modeled compatibility session on a worker thread.
    pub fn start(
        media: SmsRuntimeMedia,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<Self, String> {
        let media_path = media.source().to_path_buf();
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
                    sprite_limit_mode,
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

    pub fn set_sprite_limit_mode(&self, mode: SpriteLimitMode) {
        let _ = self.commands.send(WorkerCommand::SetSpriteLimitMode(mode));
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
    media: SmsRuntimeMedia,
    sprite_limit_mode: SpriteLimitMode,
) -> Result<DesktopAudioSession, String> {
    let owner = NEXT_SESSION_OWNER.fetch_add(1, Ordering::Relaxed);
    if owner == 0 {
        return Err("Identidade de sessão SMS esgotada.".to_owned());
    }
    let mut runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
        media,
        SMS1_NTSC_JAPAN,
        owner,
        SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
    )
    .map_err(|error| format!("Composição do runtime SMS1 recusada: {error}"))?;
    runtime.set_sprite_limit_mode(sprite_limit_mode);
    create_sms1_software_audio_session(
        runtime,
        OutputConfig {
            ring_capacity_frames: 4096,
            event_timeout_ms: 10,
        },
    )
}

fn run_sms_worker(
    media: SmsRuntimeMedia,
    media_path: PathBuf,
    sprite_limit_mode: SpriteLimitMode,
    commands: Receiver<WorkerCommand>,
    frames: SyncSender<DesktopFramePacket>,
    statuses: Sender<WorkerStatus>,
) {
    let mut session = match create_session(media, sprite_limit_mode) {
        Ok(session) => session,
        Err(error) => {
            let _ = statuses.send(WorkerStatus::InitFailed(
                StructuredRuntimeDiagnostic::without_snapshot(
                    "SessionInitError".to_owned(),
                    format!("Falha ao inicializar sessão SMS1: {error}"),
                ),
            ));
            return;
        }
    };
    let _ = statuses.send(WorkerStatus::Info(
        "SMS1 NTSC · software-modeled · bypass direto de compatibilidade explícito · identidade física UNKNOWN · PSG/WASAPI conectado"
            .to_owned(),
    ));

    let mut sprite_limit_mode = sprite_limit_mode;
    let mut paused = false;
    let mut single_step = false;
    let mut produced_frames = 0_u64;
    let mut mode4_frames = 0_u64;
    let mut unconfigured_frames = 0_u64;
    let mut last_total_lines = 0_u16;
    let mut dropped_frames = 0_u64;
    loop {
        if paused {
            match commands.recv() {
                Ok(WorkerCommand::Pause) => {}
                Ok(WorkerCommand::Resume) => {
                    if session.staged_frame_psg_samples() > 0 {
                        let _ = statuses.send(WorkerStatus::Info(
                            "Retomada recusada: existe frame parcial retido. Use Reset para descartar explicitamente o estado parcial.".to_owned(),
                        ));
                    } else if session.is_stopped()
                        || session.sink_stats().status
                            != crate::audio_output::PcmSinkStatus::Running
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
                        || session.sink_stats().status
                            != crate::audio_output::PcmSinkStatus::Running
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
                    match reset_session(&mut session, &media_path, sprite_limit_mode) {
                        Ok(()) => {
                            paused = false;
                            produced_frames = 0;
                            mode4_frames = 0;
                            unconfigured_frames = 0;
                            last_total_lines = 0;
                            dropped_frames = 0;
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
                Ok(WorkerCommand::SetSpriteLimitMode(mode)) => sprite_limit_mode = mode,
                Ok(WorkerCommand::Stop) | Err(_) => {
                    stop_worker_session(&mut session, &statuses);
                    break;
                }
            }
            continue;
        }

        match commands.try_recv() {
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
                match reset_session(&mut session, &media_path, sprite_limit_mode) {
                    Ok(()) => {
                        produced_frames = 0;
                        mode4_frames = 0;
                        unconfigured_frames = 0;
                        last_total_lines = 0;
                        dropped_frames = 0;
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
            Ok(WorkerCommand::SetSpriteLimitMode(mode)) => {
                sprite_limit_mode = mode;
                let _ = statuses.send(WorkerStatus::Info(
                    "Política de sprites salva; será aplicada no próximo Reset.".to_owned(),
                ));
                continue;
            }
            Ok(WorkerCommand::Stop) | Err(TryRecvError::Disconnected) => {
                stop_worker_session(&mut session, &statuses);
                break;
            }
            Err(TryRecvError::Empty) => {}
        }

        let frame_start_chronos_ticks = session.current_time().ticks();
        let frame_started = Instant::now();
        match session.run_software_modeled_frame_with_audio(0, |_| None) {
            Ok(SmsAudioSessionFrameOutcome::FrameComplete { frame, audio, sink }) => {
                produced_frames = produced_frames.saturating_add(1);
                let (last_unconfigured_lines, last_mode4_lines) = match &frame {
                    SmsRuntimeCompletedFrame::Mode4(_) => {
                        mode4_frames = mode4_frames.saturating_add(1);
                        (0_u16, 192_u16)
                    }
                    SmsRuntimeCompletedFrame::Unconfigured {
                        unconfigured_lines,
                        mode4_lines,
                        total_lines,
                        ..
                    } => {
                        unconfigured_frames = unconfigured_frames.saturating_add(1);
                        last_total_lines = *total_lines;
                        (*unconfigured_lines, *mode4_lines)
                    }
                };
                let packet = DesktopFramePacket {
                    frame,
                    audio,
                    sink,
                    emulation_time: frame_started.elapsed(),
                    produced_frames,
                    mode4_frames,
                    unconfigured_frames,
                    last_unconfigured_lines,
                    last_mode4_lines,
                    last_total_lines,
                    dropped_frames,
                };
                match frames.try_send(packet) {
                    Ok(()) => {}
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
        // Host pacing only: this sleep never advances or feeds time into CHRONOS.
        let frame_elapsed = frame_started.elapsed();
        let elapsed_chronos_ticks = session
            .current_time()
            .ticks()
            .saturating_sub(frame_start_chronos_ticks);
        let elapsed_tstates = elapsed_chronos_ticks / SMS1_NTSC_TICKS_PER_TSTATE;
        let host_frame_period =
            Duration::from_nanos((elapsed_tstates * 1_000_000_000_u128 / 3_579_545_u128) as u64);
        if !paused && frame_elapsed < host_frame_period {
            thread::sleep(host_frame_period - frame_elapsed);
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

fn stop_worker_session(session: &mut DesktopAudioSession, statuses: &Sender<WorkerStatus>) {
    if let Err(error) = session.stop() {
        let _ = statuses.send(WorkerStatus::AudioError(
            StructuredRuntimeDiagnostic::without_snapshot(
                "StopAudioError".to_owned(),
                format!("Falha ao encerrar a saída WASAPI da sessão SMS: {error}"),
            ),
        ));
    }
}

fn reset_session(
    session: &mut DesktopAudioSession,
    media_path: &std::path::Path,
    sprite_limit_mode: SpriteLimitMode,
) -> Result<(), String> {
    session.stop().map_err(|error| {
        format!("Reset bloqueado: não foi possível encerrar a saída WASAPI anterior: {error}")
    })?;
    let media = SmsRuntimeMedia::read_file(media_path)
        .map_err(|error| format!("Reset não conseguiu recarregar a mídia: {error}"))?;
    *session = create_session(media, sprite_limit_mode)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BackendCapabilities, NEXT_SESSION_OWNER};

    #[test]
    fn backend_starts_fail_closed_until_a_runtime_is_connected() {
        let capabilities = BackendCapabilities::unavailable();
        assert!(!capabilities.sms_session);
        assert!(!capabilities.frame_output);
        assert!(!capabilities.audio_output);
        assert!(!capabilities.controller_input);
        assert!(capabilities.status().contains("não conectado"));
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
}
