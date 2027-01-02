#![forbid(unsafe_code)]

//! Headless SMS runtime shell for SUN V2.
//!
//! This crate owns the coarse-grained runtime session around the V2 machine.
//! The admitted SMS1 software-modeled raster driver generates integer line
//! boundaries which CHRONOS selects and commits. Reset requests use an explicit
//! software-compatibility policy; this crate does not infer physical reset contents
//! or raster phase, own bus permissions, or perform host presentation.

mod media;
pub use media::{SmsRuntimeMedia, SmsRuntimeMediaError};

mod session;
#[cfg(test)]
mod software_raster_tests;
pub use session::{
    BiosBuildError, SMS1_NTSC_LINES_PER_FRAME, SMS1_NTSC_PIXELS_PER_LINE,
    SMS1_NTSC_TICKS_PER_FRAME, SMS1_NTSC_TICKS_PER_LINE, SMS1_NTSC_TICKS_PER_PIXEL,
    SMS1_NTSC_TICKS_PER_TSTATE, SMS1_NTSC_TSTATES_PER_FRAME, SMS1_NTSC_TSTATES_PER_LINE,
    SMS1_PAL_LINES_PER_FRAME, SMS1_PAL_TICKS_PER_FRAME, SMS1_PAL_TSTATES_PER_FRAME,
    SmsCartridgeMapping, SmsRuntimeBootMode, SmsRuntimeSessionConfig, SmsRuntimeSessionError,
    build_bios_rom,
};

use std::time::Instant;

use sun_chronos_coordinator::AdvanceConstraints;
use sun_chronos_time::MachineTime;
pub use sun_sms_machine::VdpRasterDispatchError;
mod snapshot;
pub use snapshot::{SMS_RUNTIME_SNAPSHOT_VERSION, SmsRuntimeSnapshotError, SmsRuntimeSnapshotV3};

pub use sun_sms_machine::SmsVdpBoundaryRunOutcome;
pub use sun_sms_machine::{
    DeviceModelIdentity, ProfileMetric, ProfileMode, ProfileSnapshot, SMS1_NTSC_EXPORT,
    SMS1_NTSC_JAPAN, SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_NTSC_EXPORT, SMS2_PAL_EUROPE,
    SMS2_PAL_M_BRAZIL, SegaScopeEye, SmsControllerInput, SmsLightPhaserInput, SmsMachine,
    SmsMachineContext, SmsMachineContextAuthority, SmsMachinePerformanceCounters,
    SmsSoftwareProfile, SmsVdpRasterCursor,
};
pub use sun_sms_machine::{
    FmDeviceMode, FmUsageObservation, SmsPsgCaptureRunError, SmsPsgCaptureRunReport,
    SmsPsgCaptureSample,
};
pub use sun_sms_machine::{SmsCpuRunReport, SmsCpuRunStopReason, WaitSampleInput};
use sun_sms_machine::{SmsMachineError, SmsVdpBoundaryRunError, SmsVdpLineBoundary};
pub use sun_sms_machine::{SmsVdpBoundaryCaptureRunError, SmsVdpBoundaryCaptureRunOutcome};
pub use sun_sms_memory::{CartridgeError, CartridgeSramSize};
pub use sun_sms_vdp::SpriteLimitMode;
use sun_sms_vdp::{
    DisplayHeight, VDP_MODE4_STATIC_FRAME_LINES, VdpRenderBlockReason, VdpRenderError,
    VdpRgbScanline, VdpRgbStaticFrame, sms1_cram_palette_to_rgb,
};
use sun_z80_chronos_bridge::Z80BridgeResetReceipt;
use sun_z80_core::Z80Action;

/// Cheap cumulative counters for the software-modeled SMS raster runtime.
/// These counters are host diagnostics and are excluded from runtime snapshots.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SmsRuntimePerformanceCounters {
    pub scanlines_dispatched: u64,
    pub vdp_scanlines_rendered: u64,
    pub unconfigured_scanlines: u64,
    pub frames_completed: u64,
}

/// One SMS runtime session. The machine remains the sole owner of CPU, memory,
/// VDP and PSG state; this wrapper exposes only coarse-grained runtime actions.
/// Result of advancing to one supplied CHRONOS boundary and rendering that line.
///
/// The RGB line is a stable-state line sample taken after the boundary dispatch.
/// It does not model pixel-clock fetches or writes within the scanline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeLineOutcome {
    Dispatched {
        boundary: SmsVdpBoundaryRunOutcome,
        scanline: Box<VdpRgbScanline>,
    },
    StoppedBeforeBoundary {
        boundary: SmsVdpBoundaryRunOutcome,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeLineError {
    Boundary(SmsVdpBoundaryRunError),
    /// The boundary was already dispatched; rendering then failed. The machine
    /// has advanced and the caller must not retry this boundary.
    RenderAfterDispatch {
        boundary: Box<SmsVdpBoundaryRunOutcome>,
        error: VdpRenderError,
    },
}

impl core::fmt::Display for SmsRuntimeLineError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeLineError {}

#[derive(Debug)]
pub struct SmsRuntime {
    machine: SmsMachine,
    context_authority: Option<SmsMachineContextAuthority>,
    sprite_limit_mode: SpriteLimitMode,
    frame_assembler: Option<SmsRuntimeFrameAssembler>,
    pending_completed_frame: Option<SmsRuntimeFrame>,
    performance_counters: SmsRuntimePerformanceCounters,
}

/// Failure while asserting the CPU RESET input through the composed SMS runtime.
#[derive(Debug)]
pub enum SmsRuntimeResetError {
    ContextAuthorityUnavailable,
    Machine(SmsMachineError),
}

impl core::fmt::Display for SmsRuntimeResetError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeResetError {}

/// Pending Z80 bus/instruction operation reported in structured diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsPendingIoOperation {
    IoRead { port: u16 },
    IoWrite { port: u16, data: u8 },
    MemoryRead { address: u16 },
    MemoryWrite { address: u16, data: u8 },
    M1Fetch { address: u16 },
}

/// Read-only CPU/CHRONOS snapshot captured when reporting a runtime stop or error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsDiagnosticSnapshot {
    pub pc: u16,
    pub operation: Option<SmsPendingIoOperation>,
    pub chronos_ticks: u128,
    pub frame_index: Option<u64>,
    pub scanline_index: Option<u16>,
}

impl SmsRuntime {
    /// Attach an explicitly positioned external VDP boundary stream to a machine.
    ///
    /// The cursor supplies the first frame/line. No raster origin, line period,
    /// VDP/Z80 ratio or phase is inferred here.
    pub fn new(
        machine: SmsMachine,
        raster_cursor: SmsVdpRasterCursor,
    ) -> Result<Self, VdpRasterDispatchError> {
        Self::new_internal(machine, raster_cursor, None)
    }

    /// Compose a runtime while retaining the context authority needed for
    /// generation-fenced CPU RESET. Use the same authority that created the
    /// machine's move-only context.
    pub fn new_with_context_authority(
        machine: SmsMachine,
        raster_cursor: SmsVdpRasterCursor,
        authority: SmsMachineContextAuthority,
    ) -> Result<Self, VdpRasterDispatchError> {
        Self::new_internal(machine, raster_cursor, Some(authority))
    }

    fn new_internal(
        mut machine: SmsMachine,
        raster_cursor: SmsVdpRasterCursor,
        context_authority: Option<SmsMachineContextAuthority>,
    ) -> Result<Self, VdpRasterDispatchError> {
        machine.configure_vdp_raster(raster_cursor)?;
        Ok(Self {
            machine,
            context_authority,
            sprite_limit_mode: SpriteLimitMode::HardwareLimit,
            frame_assembler: None,
            pending_completed_frame: None,
            performance_counters: SmsRuntimePerformanceCounters::default(),
        })
    }

    /// Selects the visual sprite-line compatibility policy for subsequent renders.
    ///
    /// HardwareLimit is the default. UnlockedCompatibility composes all
    /// intersecting SAT entries but preserves the overflow observation.
    pub fn set_sprite_limit_mode(&mut self, mode: SpriteLimitMode) {
        self.sprite_limit_mode = mode;
    }

    /// Publish host controller state to the emulated SMS input ports.
    ///
    /// The update is instantaneous in the software compatibility model and
    /// does not advance CHRONOS or execute a CPU T-state.
    pub fn set_controller_input(&mut self, input: SmsControllerInput) {
        self.machine.set_controller_input(input);
    }

    /// Publish host Light Phaser aim/trigger state to the emulated SMS machine.
    pub fn set_light_phaser_input(&mut self, input: SmsLightPhaserInput) {
        self.machine.set_light_phaser_input(input);
    }

    pub const fn light_phaser_input(&self) -> SmsLightPhaserInput {
        self.machine.light_phaser_input()
    }

    /// Current SegaScope 3-D Glasses hardware shutter eye (`$FFF8-$FFFB` bit 0).
    pub const fn sega_scope_eye(&self) -> SegaScopeEye {
        self.machine.sega_scope_eye()
    }

    /// Total `$FFF8-$FFFB` shutter writes observed since boot/restore.
    pub const fn sega_scope_shutter_writes(&self) -> u64 {
        self.machine.sega_scope_shutter_writes()
    }

    /// Whether the running software has driven the SegaScope 3-D shutter register.
    pub const fn is_sega_scope_active(&self) -> bool {
        self.machine.sega_scope_shutter_writes() > 0
    }

    pub const fn light_phaser_h_counter_reads(&self) -> u64 {
        self.machine.light_phaser_h_counter_reads()
    }

    /// Current sprite-line compatibility policy.
    pub const fn sprite_limit_mode(&self) -> SpriteLimitMode {
        self.sprite_limit_mode
    }

    /// Publish one console PAUSE press as an NMI edge at the current CHRONOS boundary.
    ///
    /// The request only updates the Z80 input latch; it does not advance CHRONOS,
    /// pause the runtime worker, or acknowledge/service the interrupt immediately.
    pub fn request_console_pause(&mut self) {
        self.machine.request_console_pause();
    }

    /// Assert the CPU RESET input without reconstructing the full runtime session.
    ///
    /// The runtime must have been composed with its originating context authority.
    /// CHRONOS time and peripheral state are preserved; the reset-hold T-states
    /// advance only when the caller continues stepping the runtime.
    pub fn reset_cpu(&mut self) -> Result<Z80BridgeResetReceipt, SmsRuntimeResetError> {
        let authority = self
            .context_authority
            .as_mut()
            .ok_or(SmsRuntimeResetError::ContextAuthorityUnavailable)?;
        self.machine
            .reset_cpu(authority)
            .map_err(SmsRuntimeResetError::Machine)
    }

    /// Configure host profiling without changing machine state or CHRONOS time.
    pub fn set_profile_mode(&mut self, mode: ProfileMode) {
        self.machine.set_profile_mode(mode);
    }

    pub const fn profile_mode(&self) -> ProfileMode {
        self.machine.profile_mode()
    }

    pub const fn profile_enabled(&self) -> bool {
        self.machine.profile_enabled()
    }

    pub fn profile_snapshot(&self) -> ProfileSnapshot {
        self.machine.profile_snapshot()
    }

    pub fn record_profile_work(&mut self, metric: ProfileMetric, elapsed_ns: u64, work_units: u64) {
        self.machine
            .record_profile_work(metric, elapsed_ns, work_units);
    }

    pub const fn machine_performance_counters(&self) -> SmsMachinePerformanceCounters {
        self.machine.performance_counters()
    }

    pub fn has_pending_bus_transaction(&self) -> bool {
        self.machine.has_pending_bus_transaction()
    }

    pub const fn performance_counters(&self) -> SmsRuntimePerformanceCounters {
        self.performance_counters
    }

    /// Current CHRONOS common time owned by the composed SMS machine.
    pub const fn current_time(&self) -> MachineTime {
        self.machine.current_time()
    }

    /// Run the integrated Z80/PSG path for a caller-bounded interval.
    ///
    /// The caller must supply CHRONOS constraints already expressed in the
    /// machine's common timeline and explicit WAIT observations when requested
    /// by the Z80 action stream. This method does not derive clock ratios,
    /// deadlines, frame cadence, or physical timing. CPU and PSG state advance
    /// only through the existing SmsMachine/CHRONOS grant path.
    pub fn run_sms_until<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        wait_sample_provider: F,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.machine
            .run_sms_until(constraints, max_tstates, wait_sample_provider)
    }

    /// Advance CPU and machine state according to the shared audio policy.
    /// Disabled omits PSG synthesis clocks while retaining the same CHRONOS path.
    pub fn run_sms_until_with_audio_policy<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        audio_policy: sun_audio_policy::AudioProcessingMode,
        wait_sample_provider: F,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.machine.run_sms_until_with_audio_policy(
            constraints,
            max_tstates,
            audio_policy,
            wait_sample_provider,
        )
    }

    /// Run the same serial machine path and capture each committed digital PSG
    /// /16 tick into caller-owned storage.
    ///
    /// The output contains logical channel levels and attenuation codes only.
    /// It is not PCM and does not imply a sample rate, electrical transfer,
    /// resampling ratio, or host timing. If the buffer fills, the machine stops
    /// before the next sample-producing T-state and can resume with remaining
    /// storage. An error reports any samples already written for committed PSG
    /// edges, so callers can account for partial output without guessing.
    pub fn run_sms_until_with_psg_capture<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        output: &mut [SmsPsgCaptureSample],
        wait_sample_provider: F,
    ) -> Result<SmsPsgCaptureRunReport, SmsPsgCaptureRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.machine.run_sms_until_with_psg_capture(
            constraints,
            max_tstates,
            output,
            wait_sample_provider,
        )
    }

    /// Configure the virtual YM2413 (OPLL) FM device mode (`Off`, `Auto`, `On`).
    pub fn set_fm_mode(&mut self, mode: FmDeviceMode) {
        self.machine.set_fm_mode(mode);
    }

    pub const fn fm_mode(&self) -> FmDeviceMode {
        self.machine.fm_mode()
    }

    pub const fn fm_usage_observation(&self) -> FmUsageObservation {
        self.machine.fm_usage_observation()
    }

    /// Enable or disable the optional Japanese YM2413 (OPLL) FM Sound Unit.
    pub fn set_ym2413_enabled(&mut self, enabled: bool) {
        self.machine.set_ym2413_enabled(enabled);
    }

    /// Return whether the optional YM2413 FM Sound Unit is attached.
    pub const fn ym2413_enabled(&self) -> bool {
        self.machine.ym2413_enabled()
    }

    /// Return the current `$F2` FM audio routing register value.
    pub const fn fm_audio_control(&self) -> u8 {
        self.machine.fm_audio_control()
    }

    /// Read-only view of the 8 KiB SMS System RAM (`$C000-$DFFF`).
    pub const fn system_ram(&self) -> &[u8; 8192] {
        self.machine.memory().system_ram()
    }

    /// Current caller-supplied raster position, if configured.
    pub const fn raster_cursor(&self) -> Option<SmsVdpRasterCursor> {
        self.machine.vdp_raster_cursor()
    }

    /// Read-only diagnostic snapshot of CPU PC, pending operation and CHRONOS position.
    pub fn diagnostic_snapshot(&self) -> SmsDiagnosticSnapshot {
        let cpu = self.machine.bridge().cpu();
        let operation = match cpu.next_action() {
            Ok(Z80Action::IoRead(pins)) => Some(SmsPendingIoOperation::IoRead {
                port: pins.port_address,
            }),
            Ok(Z80Action::IoWrite(pins)) => Some(SmsPendingIoOperation::IoWrite {
                port: pins.port_address,
                data: pins.data,
            }),
            Ok(Z80Action::MemoryRead(pins)) => Some(SmsPendingIoOperation::MemoryRead {
                address: pins.address,
            }),
            Ok(Z80Action::MemoryWrite(pins)) => Some(SmsPendingIoOperation::MemoryWrite {
                address: pins.address,
                data: pins.data,
            }),
            Ok(Z80Action::M1(pins)) => Some(SmsPendingIoOperation::M1Fetch {
                address: pins.address,
            }),
            _ => None,
        };
        let position = self
            .machine
            .vdp_raster_cursor()
            .map(SmsVdpRasterCursor::next_position);
        SmsDiagnosticSnapshot {
            pc: cpu.registers().pc,
            operation,
            chronos_ticks: self.machine.current_time().ticks(),
            frame_index: position.map(|(frame, _)| frame),
            scanline_index: position.map(|(_, line)| line),
        }
    }

    /// Advance serially to one caller-supplied VDP line boundary.
    ///
    /// The supplied timestamp must already be in the machine's common timeline.
    /// CPU and PSG progress only through the existing CHRONOS path. The VDP
    /// transition is dispatched only after CHRONOS selects and reaches the
    /// exact external boundary. A budget/horizon stop is resumable by passing
    /// the same boundary again. Production I/O, mapper writes and unresolved
    /// PSG modes retain the machine's existing fail-closed behavior.
    pub fn run_to_line_boundary<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryRunOutcome, SmsVdpBoundaryRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let outcome = self.machine.run_until_vdp_line_boundary(
            boundary,
            safe_horizon,
            max_tstates,
            wait_sample_provider,
        )?;
        if matches!(&outcome, SmsVdpBoundaryRunOutcome::Dispatched { .. }) {
            self.performance_counters.scanlines_dispatched = self
                .performance_counters
                .scanlines_dispatched
                .saturating_add(1);
        }
        Ok(outcome)
    }

    /// Advance to one caller-supplied CHRONOS line boundary and render the
    /// corresponding SMS1 Mode 4 scanline from the resulting VDP state.
    ///
    /// The boundary timestamp and line identity remain caller-owned; this method
    /// does not derive a line period, raster phase, or reset epoch. Rendering is
    /// a stable-state sample after dispatch, not pixel-clock-accurate rasterization.
    /// The current renderer supports only the 192-line SMS1 Mode 4 profile and
    /// returns an explicit unresolved error for unsupported display modes.
    pub fn run_to_line_boundary_and_render_rgb8<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        latched_vertical_scroll: u8,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeLineOutcome, SmsRuntimeLineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_to_line_boundary_and_render_rgb8_with_sprite_limit(
            boundary,
            safe_horizon,
            max_tstates,
            latched_vertical_scroll,
            self.sprite_limit_mode,
            wait_sample_provider,
        )
    }

    /// Same boundary-driven render path with an explicit SMS sprite-limit policy.
    pub fn run_to_line_boundary_and_render_rgb8_with_sprite_limit<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeLineOutcome, SmsRuntimeLineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let outcome = self
            .run_to_line_boundary(boundary, safe_horizon, max_tstates, wait_sample_provider)
            .map_err(SmsRuntimeLineError::Boundary)?;

        match outcome {
            SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { .. } => {
                Ok(SmsRuntimeLineOutcome::StoppedBeforeBoundary { boundary: outcome })
            }
            SmsVdpBoundaryRunOutcome::Dispatched { .. } => {
                let display_height = self
                    .raster_cursor()
                    .ok_or(SmsRuntimeLineError::Boundary(
                        SmsVdpBoundaryRunError::Raster(VdpRasterDispatchError::NotConfigured),
                    ))?
                    .display_height();
                let render_started = self.machine.profile_enabled().then(Instant::now);
                let rendered = Self::render_mode4_rgb8_scanline(
                    &mut self.machine,
                    boundary.position().1,
                    display_height,
                    latched_vertical_scroll,
                    sprite_limit_mode,
                );
                if let Some(started) = render_started {
                    self.machine.record_profile_work(
                        ProfileMetric::Vdp,
                        u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                        1,
                    );
                }
                let scanline =
                    rendered.map_err(|error| SmsRuntimeLineError::RenderAfterDispatch {
                        boundary: Box::new(outcome),
                        error,
                    })?;
                self.performance_counters.vdp_scanlines_rendered = self
                    .performance_counters
                    .vdp_scanlines_rendered
                    .saturating_add(1);
                Ok(SmsRuntimeLineOutcome::Dispatched {
                    boundary: outcome,
                    scanline: Box::new(scanline),
                })
            }
        }
    }

    /// Convert one already-dispatched Mode 4 line into RGB8 without allocating.
    ///
    /// The caller supplies the explicit raster line and display profile. This
    /// helper only samples the current VDP state; it does not advance time or
    /// infer pixel/raster timing.
    fn render_mode4_rgb8_scanline(
        machine: &mut SmsMachine,
        scanline_index: u16,
        display_height: sun_sms_vdp::DisplayHeight,
        latched_vertical_scroll: u8,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<VdpRgbScanline, VdpRenderError> {
        let composed = match machine.vdp().render_mode4_scanline_with_sprite_limit(
            scanline_index,
            display_height,
            latched_vertical_scroll,
            sprite_limit_mode,
        ) {
            Ok(composed) => composed,
            Err(VdpRenderError::BlockUnresolved(VdpRenderBlockReason::Mode4NotEnabled)) => {
                if let Some(tms_line) = machine
                    .vdp()
                    .render_tms9918a_rgb8_scanline(scanline_index, sprite_limit_mode)
                {
                    machine.latch_vdp_sprite_flags(
                        tms_line.sprite_collision,
                        tms_line.sprite_overflow,
                        tms_line.sprite_overflow_index,
                    );
                    machine.evaluate_light_phaser_scanline(scanline_index, &tms_line.pixels);
                    return Ok(tms_line);
                }
                return Err(VdpRenderError::BlockUnresolved(
                    VdpRenderBlockReason::Mode4NotEnabled,
                ));
            }
            Err(error) => return Err(error),
        };
        machine.latch_vdp_sprite_scanline_status(&composed);
        let palette = sms1_cram_palette_to_rgb(machine.vdp().cram());
        let pixels = core::array::from_fn(|x| palette[usize::from(composed.palette_indices[x])]);
        machine.evaluate_light_phaser_scanline(scanline_index, &pixels);
        Ok(VdpRgbScanline {
            pixels,
            backdrop: composed.backdrop,
            sprite_indices: composed.sprite_indices,
            sprite_collision: composed.sprite_collision,
            sprite_overflow: composed.sprite_overflow,
            sprite_overflow_index: composed.sprite_overflow_index,
            sprites_on_line: composed.sprites_on_line,
        })
    }

    /// Render a stable snapshot of the current VDP state as SMS1 Mode 4 RGB8.
    ///
    /// This is intentionally named "stable": it is not a raster-produced frame,
    /// does not replay writes across scanlines, and does not publish to a host.
    /// The caller must provide the 192 vertical-scroll latch values explicitly.
    pub fn render_stable_mode4_frame_rgb8(
        &self,
        latched_vertical_scroll_by_line: &[u8; VDP_MODE4_STATIC_FRAME_LINES],
    ) -> Result<VdpRgbStaticFrame, VdpRenderError> {
        self.render_stable_mode4_frame_rgb8_with_sprite_limit(
            latched_vertical_scroll_by_line,
            self.sprite_limit_mode,
        )
    }

    /// Render a stable frame with an explicit sprite-limit compatibility policy.
    pub fn render_stable_mode4_frame_rgb8_with_sprite_limit(
        &self,
        latched_vertical_scroll_by_line: &[u8; VDP_MODE4_STATIC_FRAME_LINES],
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<VdpRgbStaticFrame, VdpRenderError> {
        let frame = self
            .machine
            .vdp()
            .render_mode4_static_frame_with_sprite_limit(
                latched_vertical_scroll_by_line,
                sprite_limit_mode,
            )?;
        Ok(frame.convert_to_rgb8(self.machine.vdp().cram()))
    }

    /// Borrow the machine for read-only diagnostics and device-state inspection.
    pub const fn machine(&self) -> &SmsMachine {
        &self.machine
    }

    /// Return ownership to the caller without changing machine state.
    pub fn into_machine(self) -> SmsMachine {
        self.machine
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SmsPsgCaptureSample, SmsRuntime, SmsRuntimeFrameAssembler, SmsRuntimeFrameAssemblyError,
        SmsRuntimeFrameStepError, SmsRuntimeFrameStepOutcome, SmsRuntimeLineError,
        SmsRuntimeLineOutcome, SmsRuntimeResetError,
    };
    use sun_chronos_coordinator::TemporalIdentity;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
    use sun_sms_machine::{
        DeviceModelIdentity, SMS1_NTSC_JAPAN, SmsMachine, SmsMachineContextAuthority,
        SmsVdpBoundaryRunOutcome, SmsVdpLineBoundary, SmsVdpRasterCursor,
    };
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
    use sun_sms_psg::PsgDigitalOutput;
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{
        CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES, VdpRegion,
        VdpRenderError,
    };
    use sun_z80_core::Z80Registers;

    fn sms1_runtime_machine_and_authority() -> (SmsMachine, SmsMachineContextAuthority) {
        let vdp_initial_state = SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
            registers: [0x16, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            vram: Box::new([0; VRAM_BYTES]),
            cram: [0; CRAM_BYTES],
            address: 0,
            code: 0,
            read_buffer: 0,
            control_pending: false,
            first_control_byte: 0,
            frame_interrupt_pending: false,
            line_interrupt_pending: false,
            sprite_overflow: false,
            sprite_collision: false,
            line_counter: 0,
        };
        sms1_runtime_machine_and_authority_with_vdp(vdp_initial_state)
    }

    fn sms1_runtime_machine_and_authority_with_vdp(
        vdp_initial_state: SmsVdpInitialState,
    ) -> (SmsMachine, SmsMachineContextAuthority) {
        let mut authority = SmsMachineContextAuthority::new(9).unwrap();
        let profile = SMS1_NTSC_JAPAN.profile_identity().unwrap();
        let context = authority
            .next_context(
                profile,
                DeviceModelIdentity::new(
                    SMS1_NTSC_JAPAN.id(),
                    SMS1_NTSC_JAPAN.revision(),
                    SMS1_NTSC_JAPAN.contract_revision(),
                )
                .unwrap(),
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap(),
            )
            .unwrap();
        let clock = ClockDomain::new(ClockRatio::new(1, 1).unwrap(), MachineTime::ZERO);
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x4000]).unwrap(),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let vdp = SmsVdp::new(vdp_initial_state).unwrap();
        let psg = SmsPsg::new(SmsPsgSnapshotV1 {
            tone_periods: [2; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [2; 3],
            tone_outputs: [false; 3],
            noise_counter: 16,
            noise_counter_output: false,
            lfsr: 0x8000,
            noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
        })
        .unwrap();
        (
            SmsMachine::new(context, clock, Z80Registers::default(), memory, vdp, psg),
            authority,
        )
    }

    fn synthetic_machine() -> SmsMachine {
        let mut authority = SmsMachineContextAuthority::new(9).unwrap();
        let context = authority
            .next_context(
                ProfileIdentity::new("sms1-runtime-test", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-runtime-test-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms1-runtime-test", DeviceRevision::Exact(1)).unwrap(),
            )
            .unwrap();
        let clock = ClockDomain::new(ClockRatio::new(1, 1).unwrap(), MachineTime::ZERO);
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x4000]).unwrap(),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
            registers: [0x16, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            vram: Box::new([0; VRAM_BYTES]),
            cram: [0; CRAM_BYTES],
            address: 0,
            code: 0,
            read_buffer: 0,
            control_pending: false,
            first_control_byte: 0,
            frame_interrupt_pending: false,
            line_interrupt_pending: false,
            sprite_overflow: false,
            sprite_collision: false,
            line_counter: 0,
        })
        .unwrap();
        let psg = SmsPsg::new(SmsPsgSnapshotV1 {
            tone_periods: [2; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [2; 3],
            tone_outputs: [false; 3],
            noise_counter: 16,
            noise_counter_output: false,
            lfsr: 0x8000,
            noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
        })
        .unwrap();
        SmsMachine::new(context, clock, Z80Registers::default(), memory, vdp, psg)
    }

    #[test]
    fn runtime_latches_sprite_collision_and_overflow_into_vdp_status() {
        let mut vdp_state = SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
            registers: [0x16, 0x40, 0, 0, 0, 0xFF, 0xFB, 0, 0, 0, 0xFF],
            vram: Box::new([0; VRAM_BYTES]),
            cram: [0; CRAM_BYTES],
            address: 0,
            code: 0,
            read_buffer: 0,
            control_pending: false,
            first_control_byte: 0,
            frame_interrupt_pending: false,
            line_interrupt_pending: false,
            sprite_overflow: false,
            sprite_collision: false,
            line_counter: 0xFF,
        };
        // Nine sprites intersect line 0 at the same X coordinate and use an
        // opaque tile. The ninth entry sets overflow; overlapping opaque
        // pixels among the first eight set collision.
        for index in 0..9 {
            vdp_state.vram[0x3F00 + index] = 0xFF;
            vdp_state.vram[0x3F80 + index * 2] = 0;
            vdp_state.vram[0x3F81 + index * 2] = 0;
        }
        vdp_state.vram[0x3F09] = 0xD0;
        vdp_state.vram[0] = 0xFF;

        let (machine, _) = sms1_runtime_machine_and_authority_with_vdp(vdp_state);
        let identity = TemporalIdentity {
            owner: 9,
            id: 7,
            generation: 1,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(machine, cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();

        let outcome = runtime
            .run_to_line_boundary_and_render_rgb8(boundary, MachineTime::ZERO, 8, 0, |_| None)
            .unwrap();
        let scanline = match outcome {
            super::SmsRuntimeLineOutcome::Dispatched { scanline, .. } => scanline,
            other => panic!("expected one dispatched scanline, got {other:?}"),
        };
        assert!(scanline.sprite_collision);
        assert!(scanline.sprite_overflow);
        assert_eq!(scanline.sprite_overflow_index, Some(8));
        let status = runtime.machine().vdp().snapshot();
        assert!(status.sprite_collision);
        assert!(status.sprite_overflow);
        assert_eq!(status.sprite_overflow_index, 8);
    }

    #[test]
    fn runtime_retains_context_authority_for_cpu_reset() {
        let (machine, authority) = sms1_runtime_machine_and_authority();
        let cursor = SmsVdpRasterCursor::new(
            TemporalIdentity {
                owner: 9,
                id: 1,
                generation: 1,
            },
            VdpRegion::Ntsc,
            DisplayHeight::Lines192,
            0,
            0,
        )
        .unwrap();
        let mut runtime =
            SmsRuntime::new_with_context_authority(machine, cursor, authority).unwrap();

        let first = runtime.reset_cpu().unwrap();
        assert_eq!(first.old_generation, 1);
        assert_eq!(first.new_generation, 2);
        assert_eq!(first.reset_hold_tstates, 3);
        assert_eq!(runtime.machine().context().generation(), 2);
        assert_eq!(runtime.current_time(), MachineTime::ZERO);

        let second = runtime.reset_cpu().unwrap();
        assert_eq!(second.old_generation, 2);
        assert_eq!(second.new_generation, 3);
        assert_eq!(runtime.machine().context().generation(), 3);
        assert_eq!(runtime.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn runtime_without_context_authority_fails_closed_on_cpu_reset() {
        let cursor = SmsVdpRasterCursor::new(
            TemporalIdentity {
                owner: 41,
                id: 7,
                generation: 2,
            },
            VdpRegion::Ntsc,
            DisplayHeight::Lines192,
            0,
            0,
        )
        .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();

        assert!(matches!(
            runtime.reset_cpu(),
            Err(SmsRuntimeResetError::ContextAuthorityUnavailable)
        ));
        assert_eq!(runtime.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn runtime_attaches_the_explicit_raster_cursor_without_advancing_time() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 3, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();

        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(runtime.raster_cursor(), Some(cursor));
        assert_eq!(runtime.machine().context().generation(), 1);
        assert_eq!(
            runtime.sprite_limit_mode(),
            super::SpriteLimitMode::HardwareLimit
        );

        runtime.set_sprite_limit_mode(super::SpriteLimitMode::UnlockedCompatibility);
        assert_eq!(
            runtime.sprite_limit_mode(),
            super::SpriteLimitMode::UnlockedCompatibility
        );
    }

    #[test]
    fn runtime_forwards_bounded_z80_psg_execution_through_chronos() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::{SmsVdpRasterCursor, WaitSampleInput};
        use sun_sms_vdp::{DisplayHeight, VdpRegion};
        use sun_z80_core::Z80Action;

        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();

        let report = runtime
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(4)),
                4,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 4);
        assert_eq!(report.end_time, MachineTime::from_ticks(4));
        assert_eq!(runtime.current_time(), MachineTime::from_ticks(4));
        assert_eq!(runtime.machine().psg().input_divider_phase(), 4);
    }

    #[test]
    fn runtime_captures_only_committed_psg_divider_ticks_and_resumes_on_full_buffer() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::{SmsCpuRunStopReason, SmsVdpRasterCursor, WaitSampleInput};
        use sun_sms_vdp::{DisplayHeight, VdpRegion};
        use sun_z80_core::Z80Action;

        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let mut no_capacity = [];

        let stopped = runtime
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(16)),
                16,
                &mut no_capacity,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(stopped.samples_written, 0);
        assert_eq!(stopped.run.tstates_completed, 15);
        assert_eq!(
            stopped.run.stop_reason,
            SmsCpuRunStopReason::PsgCaptureBufferFull {
                at: MachineTime::from_ticks(15)
            }
        );
        assert_eq!(runtime.current_time(), MachineTime::from_ticks(15));
        assert_eq!(runtime.machine().psg().input_divider_phase(), 15);

        let mut captured = [SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
        )];
        let resumed = runtime
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(16)),
                1,
                &mut captured,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(resumed.samples_written, 1);
        assert_eq!(resumed.run.tstates_completed, 1);
        assert_eq!(runtime.current_time(), MachineTime::from_ticks(16));
        assert_eq!(runtime.machine().psg().input_divider_phase(), 0);
        assert_eq!(captured[0].at, MachineTime::from_ticks(16));
        assert_eq!(captured[0].output, runtime.machine().psg().digital_output());

        let blocked_again = runtime
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(32)),
                16,
                &mut no_capacity,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();
        assert_eq!(blocked_again.samples_written, 0);
        assert_eq!(blocked_again.run.tstates_completed, 15);
        assert_eq!(
            blocked_again.run.stop_reason,
            SmsCpuRunStopReason::PsgCaptureBufferFull {
                at: MachineTime::from_ticks(31)
            }
        );
        assert_eq!(runtime.current_time(), MachineTime::from_ticks(31));
        assert_eq!(runtime.machine().psg().input_divider_phase(), 15);

        let mut second_capture = [SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
        )];
        let resumed_again = runtime
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(32)),
                1,
                &mut second_capture,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();
        assert_eq!(resumed_again.samples_written, 1);
        assert_eq!(runtime.current_time(), MachineTime::from_ticks(32));
        assert_eq!(runtime.machine().psg().input_divider_phase(), 0);
        assert_eq!(second_capture[0].at, MachineTime::from_ticks(32));
        assert_eq!(
            second_capture[0].output,
            runtime.machine().psg().digital_output()
        );
    }

    #[test]
    fn runtime_psg_capture_includes_a_chronos_committed_endpoint_edge() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::{AdvanceConstraints, OwnedDeadline};
        use sun_sms_machine::{SmsCpuRunStopReason, SmsVdpRasterCursor, WaitSampleInput};
        use sun_sms_vdp::{DisplayHeight, VdpRegion};
        use sun_z80_core::Z80Action;

        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let mut captured = [SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
        )];
        let constraints =
            AdvanceConstraints::new(MachineTime::from_ticks(20)).with_deadline(OwnedDeadline {
                identity: TemporalIdentity {
                    owner: 7,
                    id: 1,
                    generation: 3,
                },
                at: MachineTime::from_ticks(16),
            });

        let report = runtime
            .run_sms_until_with_psg_capture(constraints, 16, &mut captured, |action| match action {
                Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                _ => None,
            })
            .unwrap();

        assert_eq!(report.samples_written, 1);
        assert_eq!(report.run.tstates_completed, 15);
        assert!(matches!(
            report.run.stop_reason,
            SmsCpuRunStopReason::TemporalEndpoint { at, .. }
                if at == MachineTime::from_ticks(16)
        ));
        assert_eq!(report.run.end_time, MachineTime::from_ticks(16));
        assert_eq!(captured[0].at, MachineTime::from_ticks(16));
        assert_eq!(runtime.machine().psg().input_divider_phase(), 0);
        assert_eq!(captured[0].output, runtime.machine().psg().digital_output());
    }

    #[test]
    fn runtime_psg_capture_is_chunk_invariant_across_caller_partitions() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::{SmsVdpRasterCursor, WaitSampleInput};
        use sun_sms_vdp::{DisplayHeight, VdpRegion};
        use sun_z80_core::Z80Action;

        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut whole = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let mut split = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let empty = SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
        );
        let mut whole_samples = [empty; 4];
        let mut split_samples = [empty; 4];

        let whole_report = whole
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(64)),
                64,
                &mut whole_samples,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();
        assert_eq!(whole_report.samples_written, 4);

        for index in 0..4 {
            let end = (index as u128 + 1) * 16;
            let report = split
                .run_sms_until_with_psg_capture(
                    AdvanceConstraints::new(MachineTime::from_ticks(end)),
                    16,
                    &mut split_samples[index..index + 1],
                    |action| match action {
                        Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: false,
                        }),
                        _ => None,
                    },
                )
                .unwrap();
            assert_eq!(report.samples_written, 1);
        }

        assert_eq!(whole_samples, split_samples);
        assert_eq!(whole.current_time(), split.current_time());
        assert_eq!(
            whole.machine().psg().input_divider_phase(),
            split.machine().psg().input_divider_phase()
        );
        assert_eq!(
            whole.machine().psg().digital_output(),
            split.machine().psg().digital_output()
        );
    }

    #[test]
    fn runtime_forwards_the_exact_external_boundary_to_machine_dispatch() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();

        let outcome = runtime
            .run_to_line_boundary(boundary, MachineTime::ZERO, 8, |_| None)
            .unwrap();

        assert!(matches!(
            outcome,
            sun_sms_machine::SmsVdpBoundaryRunOutcome::Dispatched { .. }
        ));
        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 1));
        let counters = runtime.performance_counters();
        assert_eq!(counters.scanlines_dispatched, 1);
        assert_eq!(counters.vdp_scanlines_rendered, 0);
        assert_eq!(counters.unconfigured_scanlines, 0);
        assert_eq!(counters.frames_completed, 0);
    }

    #[test]
    fn runtime_renders_rgb8_only_after_the_exact_line_boundary_dispatch() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();

        let outcome = runtime
            .run_to_line_boundary_and_render_rgb8(boundary, MachineTime::ZERO, 8, 0, |_| None)
            .unwrap();

        let SmsRuntimeLineOutcome::Dispatched { scanline, .. } = outcome else {
            panic!("the exact external boundary should dispatch");
        };
        assert_eq!(scanline.pixels.len(), 256);
        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 1));
    }

    #[test]
    fn runtime_does_not_render_when_chronos_stops_before_the_line_boundary() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity, MachineTime::from_ticks(1), 0, 0).unwrap();

        let outcome = runtime
            .run_to_line_boundary_and_render_rgb8(boundary, MachineTime::ZERO, 0, 0, |_| None)
            .unwrap();

        assert!(matches!(
            outcome,
            SmsRuntimeLineOutcome::StoppedBeforeBoundary { .. }
        ));
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 0));
    }

    #[test]
    fn runtime_keeps_unsupported_display_rendering_explicitly_blocked() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Pal, DisplayHeight::Lines224, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();

        let result =
            runtime
                .run_to_line_boundary_and_render_rgb8(boundary, MachineTime::ZERO, 8, 0, |_| None);

        assert!(matches!(
            result,
            Err(SmsRuntimeLineError::RenderAfterDispatch {
                boundary,
                error: VdpRenderError::BlockUnresolved(
                    sun_sms_vdp::VdpRenderBlockReason::UnsupportedDisplayHeight
                )
            }) if matches!(
                boundary.as_ref(),
                sun_sms_machine::SmsVdpBoundaryRunOutcome::Dispatched { .. }
            )
        ));
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 1));
    }

    #[test]
    fn render_failure_after_dispatch_poisoned_frame_assembler_and_cannot_be_retried() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Pal, DisplayHeight::Lines224, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let first = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first).unwrap();

        let result = runtime.run_to_line_boundary_render_and_assemble(
            &mut assembler,
            first,
            MachineTime::ZERO,
            8,
            0,
            |_| None,
        );

        assert!(matches!(
            result,
            Err(SmsRuntimeFrameStepError::Line(
                SmsRuntimeLineError::RenderAfterDispatch {
                    boundary,
                    error: VdpRenderError::BlockUnresolved(
                        sun_sms_vdp::VdpRenderBlockReason::UnsupportedDisplayHeight
                    ),
                }
            )) if matches!(boundary.as_ref(), SmsVdpBoundaryRunOutcome::Dispatched { .. })
        ));
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 1));
        assert_eq!(assembler.collected_scanlines(), 0);
        assert_eq!(assembler.next_position(), None);

        assert_eq!(
            runtime.run_to_line_boundary_render_and_assemble(
                &mut assembler,
                first,
                MachineTime::ZERO,
                8,
                0,
                |_| None,
            ),
            Err(SmsRuntimeFrameStepError::Assembly(
                SmsRuntimeFrameAssemblyError::SessionPoisonedAfterDispatchFailure
            ))
        );
    }

    #[test]
    fn runtime_rejects_unsupported_raster_configuration_before_owning_machine() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let unsupported =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines240, 3, 0);
        assert!(unsupported.is_err());
    }

    #[test]
    fn integrated_frame_step_keeps_assembler_unchanged_when_chronos_stops() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let first = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();
        let future = SmsVdpLineBoundary::new(identity, MachineTime::from_ticks(1), 0, 0).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first).unwrap();

        let outcome = runtime
            .run_to_line_boundary_render_and_assemble(
                &mut assembler,
                future,
                MachineTime::ZERO,
                0,
                0,
                |_| None,
            )
            .unwrap();

        assert!(matches!(
            outcome,
            SmsRuntimeFrameStepOutcome::StoppedBeforeBoundary {
                collected_scanlines: 0,
                ..
            }
        ));
        assert_eq!(assembler.collected_scanlines(), 0);
        assert_eq!(assembler.next_position(), Some((0, 0)));
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 0));
    }

    #[test]
    fn integrated_frame_step_accepts_a_line_only_after_chronos_dispatch() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let first = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first).unwrap();

        let outcome = runtime
            .run_to_line_boundary_render_and_assemble(
                &mut assembler,
                first,
                MachineTime::ZERO,
                8,
                0,
                |_| None,
            )
            .unwrap();

        assert!(matches!(
            outcome,
            SmsRuntimeFrameStepOutcome::FrameIncomplete {
                collected_scanlines: 1,
                ..
            }
        ));
        assert_eq!(assembler.collected_scanlines(), 1);
        assert_eq!(assembler.next_position(), Some((0, 1)));
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 1));
    }

    #[test]
    fn out_of_order_frame_boundary_is_rejected_before_machine_advance() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let first = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();
        let wrong = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 1).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first).unwrap();

        let result = runtime.run_to_line_boundary_render_and_assemble(
            &mut assembler,
            wrong,
            MachineTime::ZERO,
            8,
            0,
            |_| None,
        );

        assert!(matches!(
            result,
            Err(SmsRuntimeFrameStepError::Assembly(
                SmsRuntimeFrameAssemblyError::OutOfOrderBoundary {
                    expected_frame: 0,
                    expected_scanline: 0,
                    actual_frame: 0,
                    actual_scanline: 1,
                }
            ))
        ));
        assert_eq!(assembler.collected_scanlines(), 0);
        assert_eq!(assembler.next_position(), Some((0, 0)));
        assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 0));
    }
}

/// A completed 192-line SMS1 Mode 4 frame assembled from dispatched scanlines.
///
/// This is a backend-owned frame value. It does not publish to a window,
/// schedule raster events, or claim pixel-clock-accurate rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsRuntimeFrame {
    frame_index: u64,
    scanlines: Box<[VdpRgbScanline]>,
}

impl SmsRuntimeFrame {
    /// Construct a completed RGB8 frame from ordered scanlines (shared by SMS and SG-1000 runtimes).
    pub fn from_scanlines(frame_index: u64, scanlines: Box<[VdpRgbScanline]>) -> Self {
        Self {
            frame_index,
            scanlines,
        }
    }

    pub const fn frame_index(&self) -> u64 {
        self.frame_index
    }

    /// The complete 192-line active display in display order.
    pub fn scanlines(&self) -> &[VdpRgbScanline] {
        &self.scanlines
    }

    pub fn scanline(&self, index: usize) -> Option<&VdpRgbScanline> {
        self.scanlines.get(index)
    }
}

/// Completed result of one software-modeled raster frame.
///
/// A `Mode4` frame is produced only when every active scanline (0..192) rendered
/// in SMS1 Mode 4. If any active scanline ran outside Mode 4 (`Mode4NotEnabled`
/// or `Mode4M3ClearUnresolved`), no pixel frame is fabricated; the frame finishes
/// cleanly as `Unconfigured` with line counts so PSG audio still publishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeCompletedFrame {
    Mode4(SmsRuntimeFrame),
    Unconfigured {
        frame_index: u64,
        unconfigured_lines: u16,
        mode4_lines: u16,
        total_lines: u16,
    },
}

/// Incremental assembler for one explicitly identified SMS1 Mode 4 raster stream.
///
/// The first expected boundary is supplied by the owner. Only successfully
/// dispatched active-display lines are accepted; stopped boundaries do not
/// change assembler state. Vertical-blank lines are intentionally not passed
/// to this assembler. No line cadence, frame cadence, or timestamp is inferred.
#[derive(Debug)]
pub struct SmsRuntimeFrameAssembler {
    temporal_identity: (u64, u64, u64),
    next_frame_index: Option<u64>,
    next_scanline_index: u16,
    expected_display_height: DisplayHeight,
    scanlines: Vec<VdpRgbScanline>,
    mode4_lines: u16,
    unconfigured_lines: u16,
    poisoned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsRuntimeFrameAssemblyError {
    FirstBoundaryMustBeActiveLineZero,
    TemporalIdentityMismatch,
    OutOfOrderBoundary {
        expected_frame: u64,
        expected_scanline: u16,
        actual_frame: u64,
        actual_scanline: u16,
    },
    FrameIndexExhausted,
    /// A line boundary was dispatched but its scanline could not be rendered.
    /// Continuing would make the frame assembler diverge from the machine.
    SessionPoisonedAfterDispatchFailure,
}

impl core::fmt::Display for SmsRuntimeFrameAssemblyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeFrameAssemblyError {}

impl SmsRuntimeFrameAssembler {
    /// Start at an explicit line-zero boundary; this does not schedule it.
    pub fn new(first_boundary: SmsVdpLineBoundary) -> Result<Self, SmsRuntimeFrameAssemblyError> {
        let (frame_index, scanline_index) = first_boundary.position();
        if scanline_index != 0 {
            return Err(SmsRuntimeFrameAssemblyError::FirstBoundaryMustBeActiveLineZero);
        }
        let identity = first_boundary.identity();
        Ok(Self {
            temporal_identity: (identity.owner, identity.id, identity.generation),
            next_frame_index: Some(frame_index),
            next_scanline_index: 0,
            expected_display_height: DisplayHeight::Lines192,
            scanlines: Vec::with_capacity(VDP_MODE4_STATIC_FRAME_LINES),
            mode4_lines: 0,
            unconfigured_lines: 0,
            poisoned: false,
        })
    }

    pub const fn expected_display_height(&self) -> DisplayHeight {
        self.expected_display_height
    }

    fn set_expected_display_height(&mut self, height: DisplayHeight) {
        if self.next_scanline_index == 0 {
            self.expected_display_height = height;
        }
    }

    /// Recycles a completed frame's backing allocation for the next frame.
    ///
    /// Call after presentation/consumption, before accepting the next active line.
    /// If the assembler has already started another frame or is poisoned, the
    /// original frame is returned unchanged.
    pub fn recycle_frame(&mut self, frame: SmsRuntimeFrame) -> Result<(), SmsRuntimeFrame> {
        if self.poisoned || !self.scanlines.is_empty() || self.scanlines.capacity() != 0 {
            return Err(frame);
        }
        let mut scanlines = frame.scanlines.into_vec();
        scanlines.clear();
        self.scanlines = scanlines;
        Ok(())
    }

    /// Number of active scanlines accepted for the current incomplete frame.
    pub fn collected_scanlines(&self) -> usize {
        self.scanlines.len()
    }

    /// Number of active scanlines rendered in Mode 4 in the current frame.
    pub const fn mode4_lines(&self) -> u16 {
        self.mode4_lines
    }

    /// Number of active scanlines observed outside Mode 4 in the current frame.
    pub const fn unconfigured_lines(&self) -> u16 {
        self.unconfigured_lines
    }

    /// The next active line required by this assembler, if the frame index has
    /// not been exhausted. A completed frame starts the next frame at line zero.
    pub const fn next_position(&self) -> Option<(u64, u16)> {
        if self.poisoned {
            return None;
        }
        match self.next_frame_index {
            Some(frame_index) => Some((frame_index, self.next_scanline_index)),
            None => None,
        }
    }

    fn validate_boundary(
        &self,
        boundary: SmsVdpLineBoundary,
    ) -> Result<u64, SmsRuntimeFrameAssemblyError> {
        if self.poisoned {
            return Err(SmsRuntimeFrameAssemblyError::SessionPoisonedAfterDispatchFailure);
        }
        let identity = boundary.identity();
        if (identity.owner, identity.id, identity.generation) != self.temporal_identity {
            return Err(SmsRuntimeFrameAssemblyError::TemporalIdentityMismatch);
        }

        let Some(expected_frame) = self.next_frame_index else {
            return Err(SmsRuntimeFrameAssemblyError::FrameIndexExhausted);
        };
        let (actual_frame, actual_scanline) = boundary.position();
        if (actual_frame, actual_scanline) != (expected_frame, self.next_scanline_index)
            || actual_scanline >= self.expected_display_height.lines()
        {
            return Err(SmsRuntimeFrameAssemblyError::OutOfOrderBoundary {
                expected_frame,
                expected_scanline: self.next_scanline_index,
                actual_frame,
                actual_scanline,
            });
        }
        Ok(expected_frame)
    }

    /// Accept one already-rendered scanline after its exact CHRONOS dispatch.
    ///
    /// This is private so external callers cannot forge a dispatched line.
    /// Production input flows through SmsRuntime::run_to_line_boundary_render_and_assemble.
    /// Validation occurs before mutation, so rejected lines cannot corrupt partial state.
    fn poison_after_dispatch_failure(&mut self) {
        self.poisoned = true;
    }

    fn accept_dispatched_line(
        &mut self,
        boundary: SmsVdpLineBoundary,
        scanline: VdpRgbScanline,
    ) -> Result<Option<SmsRuntimeFrame>, SmsRuntimeFrameAssemblyError> {
        let expected_frame = self.validate_boundary(boundary)?;
        if self.unconfigured_lines > 0 {
            self.mode4_lines = self.mode4_lines.saturating_add(1);
            self.next_scanline_index = self.next_scanline_index.saturating_add(1);
            return Ok(None);
        }
        let expected_lines = usize::from(self.expected_display_height.lines());
        if self.scanlines.capacity() < expected_lines {
            self.scanlines
                .reserve(expected_lines - self.scanlines.len());
        }
        self.scanlines.push(scanline);
        self.mode4_lines = self.mode4_lines.saturating_add(1);
        if self.scanlines.len() < expected_lines {
            self.next_scanline_index += 1;
            return Ok(None);
        }

        let completed = SmsRuntimeFrame {
            frame_index: expected_frame,
            scanlines: core::mem::take(&mut self.scanlines).into_boxed_slice(),
        };
        self.next_frame_index = expected_frame.checked_add(1);
        self.next_scanline_index = 0;
        self.mode4_lines = 0;
        self.unconfigured_lines = 0;
        Ok(Some(completed))
    }

    fn accept_unconfigured_line(
        &mut self,
        boundary: SmsVdpLineBoundary,
    ) -> Result<(), SmsRuntimeFrameAssemblyError> {
        let _expected_frame = self.validate_boundary(boundary)?;
        if self.unconfigured_lines == 0 {
            self.scanlines.clear();
        }
        self.unconfigured_lines = self.unconfigured_lines.saturating_add(1);
        self.next_scanline_index = self.next_scanline_index.saturating_add(1);
        Ok(())
    }

    fn accept_unconfigured_mode4_line(
        &mut self,
        boundary: SmsVdpLineBoundary,
    ) -> Result<(), SmsRuntimeFrameAssemblyError> {
        let _expected_frame = self.validate_boundary(boundary)?;
        self.mode4_lines = self.mode4_lines.saturating_add(1);
        self.next_scanline_index = self.next_scanline_index.saturating_add(1);
        Ok(())
    }

    fn complete_unconfigured_frame(
        &mut self,
        expected_frame: u64,
        total_lines: u16,
    ) -> Result<SmsRuntimeCompletedFrame, SmsRuntimeFrameAssemblyError> {
        if self.poisoned {
            return Err(SmsRuntimeFrameAssemblyError::SessionPoisonedAfterDispatchFailure);
        }
        let Some(current_frame) = self.next_frame_index else {
            return Err(SmsRuntimeFrameAssemblyError::FrameIndexExhausted);
        };
        if current_frame != expected_frame {
            return Err(SmsRuntimeFrameAssemblyError::OutOfOrderBoundary {
                expected_frame: current_frame,
                expected_scanline: self.next_scanline_index,
                actual_frame: expected_frame,
                actual_scanline: 0,
            });
        }
        let unconfigured_lines = self.unconfigured_lines;
        let mode4_lines = self.mode4_lines;
        self.scanlines.clear();
        self.mode4_lines = 0;
        self.unconfigured_lines = 0;
        self.next_frame_index = expected_frame.checked_add(1);
        self.next_scanline_index = 0;
        Ok(SmsRuntimeCompletedFrame::Unconfigured {
            frame_index: expected_frame,
            unconfigured_lines,
            mode4_lines,
            total_lines,
        })
    }

    fn skip_speculative_frame(
        &mut self,
        expected_frame: u64,
    ) -> Result<(), SmsRuntimeFrameAssemblyError> {
        if self.poisoned {
            return Err(SmsRuntimeFrameAssemblyError::SessionPoisonedAfterDispatchFailure);
        }
        let Some(current_frame) = self.next_frame_index else {
            return Err(SmsRuntimeFrameAssemblyError::FrameIndexExhausted);
        };
        if current_frame != expected_frame {
            return Err(SmsRuntimeFrameAssemblyError::OutOfOrderBoundary {
                expected_frame: current_frame,
                expected_scanline: self.next_scanline_index,
                actual_frame: expected_frame,
                actual_scanline: 0,
            });
        }
        self.scanlines.clear();
        self.mode4_lines = 0;
        self.unconfigured_lines = 0;
        self.next_frame_index = expected_frame.checked_add(1);
        self.next_scanline_index = 0;
        Ok(())
    }
}

#[cfg(test)]
mod frame_assembly_tests {
    use super::{
        SmsRuntimeFrameAssembler, SmsRuntimeFrameAssemblyError, VDP_MODE4_STATIC_FRAME_LINES,
    };
    use sun_chronos_coordinator::TemporalIdentity;
    use sun_chronos_time::MachineTime;
    use sun_sms_machine::SmsVdpLineBoundary;
    use sun_sms_vdp::{Sms1RgbColor, VdpRgbScanline};

    fn identity() -> TemporalIdentity {
        TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        }
    }

    fn boundary(frame: u64, line: u16) -> SmsVdpLineBoundary {
        SmsVdpLineBoundary::new(
            identity(),
            MachineTime::from_ticks(u128::from(line)),
            frame,
            line,
        )
        .unwrap()
    }

    fn scanline(value: u8) -> VdpRgbScanline {
        VdpRgbScanline {
            pixels: [Sms1RgbColor {
                red: value,
                green: value,
                blue: value,
            }; 256],
            backdrop: [false; 256],
            sprite_indices: [u8::MAX; 256],
            sprite_collision: false,
            sprite_overflow: false,
            sprite_overflow_index: None,
            sprites_on_line: 0,
        }
    }

    #[test]
    fn frame_is_not_returned_until_all_192_active_lines_are_accepted() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(12, 0)).unwrap();

        for line in 0..192 {
            let completed = assembler
                .accept_dispatched_line(boundary(12, line), scanline(u8::try_from(line).unwrap()))
                .unwrap();
            if line < 191 {
                assert!(completed.is_none());
                assert_eq!(assembler.collected_scanlines(), usize::from(line + 1));
            } else {
                let frame = completed.expect("the 192nd active line completes the frame");
                assert_eq!(frame.frame_index(), 12);
                assert_eq!(frame.scanlines().len(), 192);
                assert_eq!(frame.scanline(0).unwrap().pixels[0].red, 0);
                assert_eq!(frame.scanline(191).unwrap().pixels[0].red, 191);
                assert_eq!(assembler.collected_scanlines(), 0);
                assert_eq!(assembler.next_position(), Some((13, 0)));
            }
        }
    }

    #[test]
    fn completed_frame_buffer_is_recycled_and_reused() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(12, 0)).unwrap();
        let mut first = None;
        for line in 0..192 {
            if let Some(frame) = assembler
                .accept_dispatched_line(boundary(12, line), scanline(1))
                .unwrap()
            {
                first = Some(frame);
            }
        }
        let first = first.unwrap();
        let allocation = first.scanlines.as_ptr();
        assert_eq!(assembler.scanlines.capacity(), 0);

        assembler.recycle_frame(first).unwrap();
        assert_eq!(assembler.scanlines.as_ptr(), allocation);
        assert_eq!(assembler.scanlines.capacity(), VDP_MODE4_STATIC_FRAME_LINES);
        assert_eq!(assembler.collected_scanlines(), 0);

        let mut second = None;
        for line in 0..192 {
            if let Some(frame) = assembler
                .accept_dispatched_line(boundary(13, line), scanline(2))
                .unwrap()
            {
                second = Some(frame);
            }
        }
        let second = second.unwrap();
        assert_eq!(second.scanlines().len(), VDP_MODE4_STATIC_FRAME_LINES);
        assert_eq!(second.scanlines.as_ptr(), allocation);
    }

    #[test]
    fn frame_cannot_be_recycled_after_the_next_frame_has_started() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(12, 0)).unwrap();
        let mut completed = None;
        for line in 0..192 {
            if let Some(frame) = assembler
                .accept_dispatched_line(boundary(12, line), scanline(1))
                .unwrap()
            {
                completed = Some(frame);
            }
        }
        let frame = completed.unwrap();
        assembler
            .accept_dispatched_line(boundary(13, 0), scanline(2))
            .unwrap();
        let returned = assembler.recycle_frame(frame).unwrap_err();
        assert_eq!(returned.frame_index(), 12);
        assert_eq!(assembler.collected_scanlines(), 1);
    }

    #[test]
    fn out_of_order_line_is_rejected_without_changing_partial_frame() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(3, 0)).unwrap();
        assembler
            .accept_dispatched_line(boundary(3, 0), scanline(1))
            .unwrap();

        assert_eq!(
            assembler.accept_dispatched_line(boundary(3, 2), scanline(2)),
            Err(SmsRuntimeFrameAssemblyError::OutOfOrderBoundary {
                expected_frame: 3,
                expected_scanline: 1,
                actual_frame: 3,
                actual_scanline: 2,
            })
        );
        assert_eq!(assembler.collected_scanlines(), 1);
        assert_eq!(assembler.next_position(), Some((3, 1)));
    }

    #[test]
    fn temporal_identity_change_is_rejected_without_mutation() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(3, 0)).unwrap();
        let foreign = SmsVdpLineBoundary::new(
            TemporalIdentity {
                owner: 41,
                id: 8,
                generation: 2,
            },
            MachineTime::from_ticks(1),
            3,
            0,
        )
        .unwrap();

        assert_eq!(
            assembler.accept_dispatched_line(foreign, scanline(1)),
            Err(SmsRuntimeFrameAssemblyError::TemporalIdentityMismatch)
        );
        assert_eq!(assembler.collected_scanlines(), 0);
        assert_eq!(assembler.next_position(), Some((3, 0)));
    }

    #[test]
    fn next_frame_starts_at_line_zero_after_complete_publication() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(7, 0)).unwrap();
        for line in 0..192 {
            let _ = assembler
                .accept_dispatched_line(boundary(7, line), scanline(0))
                .unwrap();
        }

        assert!(
            assembler
                .accept_dispatched_line(boundary(8, 0), scanline(1))
                .unwrap()
                .is_none()
        );
        assert_eq!(assembler.collected_scanlines(), 1);
        assert_eq!(assembler.next_position(), Some((8, 1)));
    }

    #[test]
    fn assembler_requires_a_line_zero_start_boundary() {
        assert_eq!(
            SmsRuntimeFrameAssembler::new(boundary(2, 1)).err(),
            Some(SmsRuntimeFrameAssemblyError::FirstBoundaryMustBeActiveLineZero)
        );
    }

    #[test]
    fn frame_index_exhaustion_is_reported_without_accepting_an_extra_line() {
        let mut assembler = SmsRuntimeFrameAssembler::new(boundary(u64::MAX, 0)).unwrap();

        for line in 0..192 {
            let completed = assembler
                .accept_dispatched_line(
                    boundary(u64::MAX, line),
                    scanline(u8::try_from(line).unwrap()),
                )
                .unwrap();
            if line < 191 {
                assert!(completed.is_none());
            } else {
                assert_eq!(completed.unwrap().frame_index(), u64::MAX);
            }
        }

        assert_eq!(assembler.collected_scanlines(), 0);
        assert_eq!(assembler.next_position(), None);
        assert_eq!(
            assembler.accept_dispatched_line(boundary(u64::MAX, 0), scanline(0xEE),),
            Err(SmsRuntimeFrameAssemblyError::FrameIndexExhausted)
        );
        assert_eq!(assembler.collected_scanlines(), 0);
        assert_eq!(assembler.next_position(), None);
    }
}

/// Result of one CHRONOS boundary step integrated with incremental frame assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeFrameStepOutcome {
    StoppedBeforeBoundary {
        boundary: SmsVdpBoundaryRunOutcome,
        collected_scanlines: usize,
    },
    FrameIncomplete {
        boundary: SmsVdpBoundaryRunOutcome,
        collected_scanlines: usize,
    },
    FrameComplete {
        boundary: SmsVdpBoundaryRunOutcome,
        frame: SmsRuntimeFrame,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeFrameStepError {
    Line(SmsRuntimeLineError),
    Assembly(SmsRuntimeFrameAssemblyError),
}

/// Outcome of advancing one complete software-modeled NTSC/PAL raster frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeSoftwareFrameOutcome {
    FrameComplete {
        frame: SmsRuntimeFrame,
    },
    StoppedBeforeBoundary {
        boundary: Box<SmsVdpBoundaryRunOutcome>,
        frame_index: u64,
        scanline_index: u16,
        collected_scanlines: usize,
    },
}

/// Complete frame result for execution under the project-wide audio policy.
/// Unlike the legacy frame API, this preserves both Mode 4 and unconfigured outcomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeSoftwareFramePolicyOutcome {
    FrameComplete {
        frame: SmsRuntimeCompletedFrame,
    },
    StoppedBeforeBoundary {
        boundary: Box<SmsVdpBoundaryRunOutcome>,
        frame_index: u64,
        scanline_index: u16,
        collected_scanlines: usize,
    },
}

/// Errors from the autonomous software-modeled raster path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeSoftwareFrameError {
    Raster(VdpRasterDispatchError),
    Boundary(SmsVdpBoundaryRunError),
    Assembly(SmsRuntimeFrameAssemblyError),
    Line(SmsRuntimeLineError),
    SoftwareRasterNotEnabled,
    FrameNotCompleted,
}

/// Result of a software-modeled frame advance that also captures its PSG timeline.
#[derive(Debug)]
pub enum SmsRuntimeSoftwareFrameCaptureOutcome {
    FrameComplete {
        frame: SmsRuntimeCompletedFrame,
        samples_written: usize,
    },
    StoppedBeforeBoundary {
        boundary: Box<SmsVdpBoundaryCaptureRunOutcome>,
        frame_index: u64,
        scanline_index: u16,
        collected_scanlines: usize,
        samples_written: usize,
    },
}

/// Errors from the unified frame/raster/PSG capture path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsRuntimeSoftwareFrameCaptureError {
    Raster(VdpRasterDispatchError),
    Boundary(SmsVdpBoundaryCaptureRunError),
    Assembly(SmsRuntimeFrameAssemblyError),
    RenderAfterDispatch {
        boundary: Box<SmsVdpBoundaryCaptureRunOutcome>,
        error: VdpRenderError,
    },
    CaptureBufferStalled,
    SoftwareRasterNotEnabled,
    FrameNotCompleted,
}

impl core::fmt::Display for SmsRuntimeSoftwareFrameCaptureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeSoftwareFrameCaptureError {}

impl core::fmt::Display for SmsRuntimeSoftwareFrameError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeSoftwareFrameError {}

impl core::fmt::Display for SmsRuntimeFrameStepError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeFrameStepError {}

impl SmsRuntime {
    /// Enable the autonomous integer raster source for the already selected SMS1 cursor.
    ///
    /// The cursor's explicit region selects NTSC (262) or PAL (313) lines. The
    /// machine publishes each next boundary to CHRONOS; callers no longer need
    /// to construct or pass line timestamps manually.
    pub fn enable_software_modeled_raster(&mut self) -> Result<(), SmsRuntimeSoftwareFrameError> {
        self.machine
            .enable_software_modeled_raster()
            .map_err(SmsRuntimeSoftwareFrameError::Raster)?;
        let first_boundary = self
            .machine
            .next_software_modeled_line_boundary()
            .map_err(SmsRuntimeSoftwareFrameError::Raster)?;
        let assembler = SmsRuntimeFrameAssembler::new(first_boundary)
            .map_err(SmsRuntimeSoftwareFrameError::Assembly)?;
        self.frame_assembler = Some(assembler);
        self.pending_completed_frame = None;
        Ok(())
    }

    /// Return a completed frame's scanline allocation to the active assembler.
    ///
    /// The frame must have been returned by this runtime and the assembler must
    /// be between completed frames. Rejected frames are returned unchanged so
    /// callers retain ownership and may drop or pool them explicitly.
    ///
    /// This is a host-side ownership transfer only: it does not advance CHRONOS,
    /// alter raster position, or modify emulated machine state.
    pub fn recycle_completed_frame(
        &mut self,
        frame: SmsRuntimeFrame,
    ) -> Result<(), SmsRuntimeFrame> {
        if self.pending_completed_frame.is_some() {
            return Err(frame);
        }
        let Some(assembler) = self.frame_assembler.as_mut() else {
            return Err(frame);
        };
        assembler.recycle_frame(frame)
    }

    /// Run one complete software-modeled raster frame under CHRONOS.
    ///
    /// Active lines 0..191 are rendered and assembled; the remaining NTSC/PAL
    /// lines are dispatched without rendering. A stop before a boundary keeps
    /// the cursor, timestamp and partial frame intact so the same call can resume.
    /// This is a software compatibility schedule, not physical H-counter or
    /// sub-scanline pixel timing.
    pub fn run_software_modeled_frame<F>(
        &mut self,
        latched_vertical_scroll: u8,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeSoftwareFrameOutcome, SmsRuntimeSoftwareFrameError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        const MAX_TSTATES_PER_LINE: u64 = 229;
        let mut wait_sample_provider = wait_sample_provider;
        let assembler = self
            .frame_assembler
            .as_mut()
            .ok_or(SmsRuntimeSoftwareFrameError::SoftwareRasterNotEnabled)?;

        let start_cursor =
            self.machine
                .vdp_raster_cursor()
                .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                    VdpRasterDispatchError::NotConfigured,
                ))?;
        let target_frame = start_cursor.next_position().0;
        let mut frame_display_height = assembler.expected_display_height();
        loop {
            let cursor =
                self.machine
                    .vdp_raster_cursor()
                    .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                        VdpRasterDispatchError::NotConfigured,
                    ))?;
            let (frame_index, scanline_index) = cursor.next_position();
            if frame_index != target_frame {
                break;
            }

            let boundary = self
                .machine
                .next_software_modeled_line_boundary()
                .map_err(SmsRuntimeSoftwareFrameError::Raster)?;
            if scanline_index < frame_display_height.lines() {
                assembler
                    .validate_boundary(boundary)
                    .map_err(SmsRuntimeSoftwareFrameError::Assembly)?;
            }
            let outcome = self
                .machine
                .run_until_vdp_line_boundary(
                    boundary,
                    boundary.at(),
                    MAX_TSTATES_PER_LINE,
                    &mut wait_sample_provider,
                )
                .map_err(SmsRuntimeSoftwareFrameError::Boundary)?;

            match outcome {
                stopped @ SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { .. } => {
                    return Ok(SmsRuntimeSoftwareFrameOutcome::StoppedBeforeBoundary {
                        boundary: Box::new(stopped),
                        frame_index,
                        scanline_index,
                        collected_scanlines: assembler.collected_scanlines(),
                    });
                }
                dispatched @ SmsVdpBoundaryRunOutcome::Dispatched { .. } => {
                    self.performance_counters.scanlines_dispatched = self
                        .performance_counters
                        .scanlines_dispatched
                        .saturating_add(1);
                    if scanline_index == 0 {
                        frame_display_height = self.machine.active_vdp_display_height();
                        assembler.set_expected_display_height(frame_display_height);
                    }
                    if scanline_index == frame_display_height.lines() {
                        self.machine.clear_light_phaser_th();
                    }
                    if scanline_index < frame_display_height.lines() {
                        let render_started = self.machine.profile_enabled().then(Instant::now);
                        let scanline_result = Self::render_mode4_rgb8_scanline(
                            &mut self.machine,
                            scanline_index,
                            frame_display_height,
                            latched_vertical_scroll,
                            self.sprite_limit_mode,
                        );
                        if let Some(started) = render_started {
                            self.machine.record_profile_work(
                                ProfileMetric::Vdp,
                                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                                1,
                            );
                        }
                        let scanline = match scanline_result {
                            Ok(scanline) => scanline,
                            Err(error) => {
                                assembler.poison_after_dispatch_failure();
                                return Err(SmsRuntimeSoftwareFrameError::Line(
                                    SmsRuntimeLineError::RenderAfterDispatch {
                                        boundary: Box::new(dispatched),
                                        error,
                                    },
                                ));
                            }
                        };
                        self.performance_counters.vdp_scanlines_rendered = self
                            .performance_counters
                            .vdp_scanlines_rendered
                            .saturating_add(1);
                        if let Some(frame) = assembler
                            .accept_dispatched_line(boundary, scanline)
                            .map_err(SmsRuntimeSoftwareFrameError::Assembly)?
                        {
                            self.pending_completed_frame = Some(frame);
                        }
                    }
                }
            }

            let next =
                self.machine
                    .vdp_raster_cursor()
                    .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                        VdpRasterDispatchError::NotConfigured,
                    ))?;
            if next.next_position().0 != target_frame {
                break;
            }
        }

        if let Some(frame) = self.pending_completed_frame.take() {
            self.performance_counters.frames_completed =
                self.performance_counters.frames_completed.saturating_add(1);
            return Ok(SmsRuntimeSoftwareFrameOutcome::FrameComplete { frame });
        }
        Err(SmsRuntimeSoftwareFrameError::FrameNotCompleted)
    }

    /// Advance one intermediate speculative Run-Ahead frame without audio or RGB8 scanline rendering.
    ///
    /// CHRONOS, CPU, memory, and VDP raster/IRQ timing advance identically to a full frame,
    /// while skipping pixel composition for frames whose image is immediately discarded.
    pub fn run_speculative_frame_skip_video_without_audio(
        &mut self,
    ) -> Result<bool, SmsRuntimeSoftwareFrameError> {
        const MAX_TSTATES_PER_LINE: u64 = 229;
        if self.frame_assembler.is_none() {
            return Err(SmsRuntimeSoftwareFrameError::SoftwareRasterNotEnabled);
        }

        let start_cursor =
            self.machine
                .vdp_raster_cursor()
                .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                    VdpRasterDispatchError::NotConfigured,
                ))?;
        let target_frame = start_cursor.next_position().0;

        loop {
            let cursor =
                self.machine
                    .vdp_raster_cursor()
                    .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                        VdpRasterDispatchError::NotConfigured,
                    ))?;
            let (frame_index, _) = cursor.next_position();
            if frame_index != target_frame {
                break;
            }

            let boundary = self
                .machine
                .next_software_modeled_line_boundary()
                .map_err(SmsRuntimeSoftwareFrameError::Raster)?;
            let outcome = self
                .machine
                .run_until_vdp_line_boundary_with_audio_policy_and_software_wait(
                    boundary,
                    boundary.at(),
                    MAX_TSTATES_PER_LINE,
                    sun_audio_policy::AudioProcessingMode::Disabled,
                )
                .map_err(SmsRuntimeSoftwareFrameError::Boundary)?;
            match outcome {
                SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { .. } => return Ok(false),
                SmsVdpBoundaryRunOutcome::Dispatched { .. } => {
                    self.performance_counters.scanlines_dispatched = self
                        .performance_counters
                        .scanlines_dispatched
                        .saturating_add(1);
                }
            }

            let next =
                self.machine
                    .vdp_raster_cursor()
                    .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                        VdpRasterDispatchError::NotConfigured,
                    ))?;
            if next.next_position().0 != target_frame {
                break;
            }
        }

        self.pending_completed_frame = None;
        if let Some(assembler) = self.frame_assembler.as_mut() {
            assembler
                .skip_speculative_frame(target_frame)
                .map_err(SmsRuntimeSoftwareFrameError::Assembly)?;
        }
        Ok(true)
    }

    /// Run one complete raster frame while applying the shared audio-processing policy.
    pub fn run_software_modeled_frame_with_audio_policy<F>(
        &mut self,
        latched_vertical_scroll: u8,
        audio_policy: sun_audio_policy::AudioProcessingMode,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeSoftwareFramePolicyOutcome, SmsRuntimeSoftwareFrameError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_software_modeled_frame_with_audio_policy_mode::<F, false>(
            latched_vertical_scroll,
            audio_policy,
            wait_sample_provider,
        )
    }

    fn run_software_modeled_frame_with_audio_policy_mode<F, const SOFTWARE_WAIT: bool>(
        &mut self,
        latched_vertical_scroll: u8,
        audio_policy: sun_audio_policy::AudioProcessingMode,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeSoftwareFramePolicyOutcome, SmsRuntimeSoftwareFrameError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        const MAX_TSTATES_PER_LINE: u64 = 229;
        let mut wait_sample_provider = wait_sample_provider;
        let assembler = self
            .frame_assembler
            .as_mut()
            .ok_or(SmsRuntimeSoftwareFrameError::SoftwareRasterNotEnabled)?;

        let start_cursor =
            self.machine
                .vdp_raster_cursor()
                .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                    VdpRasterDispatchError::NotConfigured,
                ))?;
        let target_frame = start_cursor.next_position().0;
        let mut frame_display_height = assembler.expected_display_height();
        loop {
            let cursor =
                self.machine
                    .vdp_raster_cursor()
                    .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                        VdpRasterDispatchError::NotConfigured,
                    ))?;
            let (frame_index, scanline_index) = cursor.next_position();
            if frame_index != target_frame {
                break;
            }

            let boundary = self
                .machine
                .next_software_modeled_line_boundary()
                .map_err(SmsRuntimeSoftwareFrameError::Raster)?;
            if scanline_index < frame_display_height.lines() {
                assembler
                    .validate_boundary(boundary)
                    .map_err(SmsRuntimeSoftwareFrameError::Assembly)?;
            }
            let boundary_result = if SOFTWARE_WAIT {
                self.machine
                    .run_until_vdp_line_boundary_with_audio_policy_and_software_wait(
                        boundary,
                        boundary.at(),
                        MAX_TSTATES_PER_LINE,
                        audio_policy,
                    )
            } else {
                self.machine.run_until_vdp_line_boundary_with_audio_policy(
                    boundary,
                    boundary.at(),
                    MAX_TSTATES_PER_LINE,
                    audio_policy,
                    &mut wait_sample_provider,
                )
            };
            let outcome = boundary_result.map_err(SmsRuntimeSoftwareFrameError::Boundary)?;

            match outcome {
                stopped @ SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { .. } => {
                    return Ok(
                        SmsRuntimeSoftwareFramePolicyOutcome::StoppedBeforeBoundary {
                            boundary: Box::new(stopped),
                            frame_index,
                            scanline_index,
                            collected_scanlines: assembler.collected_scanlines(),
                        },
                    );
                }
                dispatched @ SmsVdpBoundaryRunOutcome::Dispatched { .. } => {
                    self.performance_counters.scanlines_dispatched = self
                        .performance_counters
                        .scanlines_dispatched
                        .saturating_add(1);
                    if scanline_index == 0 {
                        frame_display_height = self.machine.active_vdp_display_height();
                        assembler.set_expected_display_height(frame_display_height);
                    }
                    if scanline_index == frame_display_height.lines() {
                        self.machine.clear_light_phaser_th();
                    }
                    if scanline_index < frame_display_height.lines() {
                        let render_started = self.machine.profile_enabled().then(Instant::now);
                        let rendered = Self::render_mode4_rgb8_scanline(
                            &mut self.machine,
                            scanline_index,
                            frame_display_height,
                            latched_vertical_scroll,
                            self.sprite_limit_mode,
                        );
                        if let Some(started) = render_started {
                            self.machine.record_profile_work(
                                ProfileMetric::Vdp,
                                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                                1,
                            );
                        }
                        let scanline_result = rendered.map(|scanline| {
                            self.performance_counters.vdp_scanlines_rendered = self
                                .performance_counters
                                .vdp_scanlines_rendered
                                .saturating_add(1);
                            if assembler.unconfigured_lines() > 0 {
                                None
                            } else {
                                Some(scanline)
                            }
                        });
                        match scanline_result {
                            Ok(Some(scanline)) => {
                                match assembler.accept_dispatched_line(boundary, scanline) {
                                    Ok(Some(frame)) => self.pending_completed_frame = Some(frame),
                                    Ok(None) => {}
                                    Err(error) => {
                                        assembler.poison_after_dispatch_failure();
                                        return Err(SmsRuntimeSoftwareFrameError::Assembly(error));
                                    }
                                }
                            }
                            Ok(None) => {
                                if let Err(error) =
                                    assembler.accept_unconfigured_mode4_line(boundary)
                                {
                                    assembler.poison_after_dispatch_failure();
                                    return Err(SmsRuntimeSoftwareFrameError::Assembly(error));
                                }
                            }
                            Err(VdpRenderError::BlockUnresolved(
                                VdpRenderBlockReason::Mode4NotEnabled
                                | VdpRenderBlockReason::Mode4M3ClearUnresolved
                                | VdpRenderBlockReason::InvalidModeCombination,
                            )) => {
                                self.performance_counters.unconfigured_scanlines = self
                                    .performance_counters
                                    .unconfigured_scanlines
                                    .saturating_add(1);
                                if let Err(error) = assembler.accept_unconfigured_line(boundary) {
                                    assembler.poison_after_dispatch_failure();
                                    return Err(SmsRuntimeSoftwareFrameError::Assembly(error));
                                }
                            }
                            Err(error) => {
                                assembler.poison_after_dispatch_failure();
                                return Err(SmsRuntimeSoftwareFrameError::Line(
                                    SmsRuntimeLineError::RenderAfterDispatch {
                                        boundary: Box::new(dispatched),
                                        error,
                                    },
                                ));
                            }
                        }
                    }
                }
            }

            let next =
                self.machine
                    .vdp_raster_cursor()
                    .ok_or(SmsRuntimeSoftwareFrameError::Raster(
                        VdpRasterDispatchError::NotConfigured,
                    ))?;
            if next.next_position().0 != target_frame {
                break;
            }
        }

        if let Some(frame) = self.pending_completed_frame.take() {
            self.performance_counters.frames_completed =
                self.performance_counters.frames_completed.saturating_add(1);
            return Ok(SmsRuntimeSoftwareFramePolicyOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Mode4(frame),
            });
        }
        if assembler.unconfigured_lines() > 0 {
            let total_lines = start_cursor.region().frame_lines();
            let frame = assembler
                .complete_unconfigured_frame(target_frame, total_lines)
                .map_err(SmsRuntimeSoftwareFrameError::Assembly)?;
            self.performance_counters.frames_completed =
                self.performance_counters.frames_completed.saturating_add(1);
            return Ok(SmsRuntimeSoftwareFramePolicyOutcome::FrameComplete { frame });
        }
        Err(SmsRuntimeSoftwareFrameError::FrameNotCompleted)
    }

    /// Same policy-aware frame advance using the admitted software-profile WAIT policy.
    pub fn run_software_modeled_frame_with_audio_policy_and_software_wait(
        &mut self,
        latched_vertical_scroll: u8,
        audio_policy: sun_audio_policy::AudioProcessingMode,
    ) -> Result<SmsRuntimeSoftwareFramePolicyOutcome, SmsRuntimeSoftwareFrameError> {
        self.run_software_modeled_frame_with_audio_policy_mode::<_, true>(
            latched_vertical_scroll,
            audio_policy,
            |_| None,
        )
    }

    /// Return the explicit inactive `/WAIT` observation for the `sms1-ntsc-japan`
    /// software-compatibility profile strictly for admitted operations.
    pub fn software_modeled_wait_sample(&self, action: Z80Action) -> Option<WaitSampleInput> {
        self.machine.software_modeled_wait_sample(action)
    }

    /// Run one software-modeled raster frame while capturing PSG samples from
    /// every CPU/PSG advance to the same CHRONOS line boundaries.
    ///
    /// The caller-owned capture buffer is bounded scratch storage; collected
    /// samples are retained across resumable stops and errors. They must not be
    /// sent to DSP/host output unless this method returns FrameComplete. No DSP
    /// or host output occurs here.
    pub fn run_software_modeled_frame_with_psg_capture<F>(
        &mut self,
        latched_vertical_scroll: u8,
        capture_buffer: &mut [SmsPsgCaptureSample],
        collected_samples: &mut Vec<SmsPsgCaptureSample>,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeSoftwareFrameCaptureOutcome, SmsRuntimeSoftwareFrameCaptureError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_software_modeled_frame_with_psg_capture_mode::<F, false>(
            latched_vertical_scroll,
            capture_buffer,
            collected_samples,
            wait_sample_provider,
        )
    }

    /// Same unified frame/PSG capture path using the explicit `sms1-ntsc-japan`
    /// software-compatibility `/WAIT` policy (`WaitSource::SoftwareProfile`).
    ///
    /// Physical SMS1 `/WAIT` timing remains `UNKNOWN`. Unadmitted operations
    /// continue returning `None` and fail closed.
    pub fn run_software_modeled_frame_with_psg_capture_and_software_wait(
        &mut self,
        latched_vertical_scroll: u8,
        capture_buffer: &mut [SmsPsgCaptureSample],
        collected_samples: &mut Vec<SmsPsgCaptureSample>,
    ) -> Result<SmsRuntimeSoftwareFrameCaptureOutcome, SmsRuntimeSoftwareFrameCaptureError> {
        self.run_software_modeled_frame_with_psg_capture_mode::<_, true>(
            latched_vertical_scroll,
            capture_buffer,
            collected_samples,
            |_| None,
        )
    }

    fn run_software_modeled_frame_with_psg_capture_mode<F, const SOFTWARE_WAIT: bool>(
        &mut self,
        latched_vertical_scroll: u8,
        capture_buffer: &mut [SmsPsgCaptureSample],
        collected_samples: &mut Vec<SmsPsgCaptureSample>,
        mut wait_sample_provider: F,
    ) -> Result<SmsRuntimeSoftwareFrameCaptureOutcome, SmsRuntimeSoftwareFrameCaptureError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        const MAX_TSTATES_PER_LINE: u64 = 229;
        if capture_buffer.is_empty() {
            return Err(SmsRuntimeSoftwareFrameCaptureError::CaptureBufferStalled);
        }
        let assembler = self
            .frame_assembler
            .as_mut()
            .ok_or(SmsRuntimeSoftwareFrameCaptureError::SoftwareRasterNotEnabled)?;
        let start_cursor =
            self.machine
                .vdp_raster_cursor()
                .ok_or(SmsRuntimeSoftwareFrameCaptureError::Raster(
                    VdpRasterDispatchError::NotConfigured,
                ))?;
        let target_frame = start_cursor.next_position().0;
        let mut frame_display_height = assembler.expected_display_height();

        loop {
            let cursor = self.machine.vdp_raster_cursor().ok_or(
                SmsRuntimeSoftwareFrameCaptureError::Raster(VdpRasterDispatchError::NotConfigured),
            )?;
            let (frame_index, scanline_index) = cursor.next_position();
            if frame_index != target_frame {
                break;
            }
            let boundary = self
                .machine
                .next_software_modeled_line_boundary()
                .map_err(SmsRuntimeSoftwareFrameCaptureError::Raster)?;
            if scanline_index < frame_display_height.lines() {
                assembler
                    .validate_boundary(boundary)
                    .map_err(SmsRuntimeSoftwareFrameCaptureError::Assembly)?;
            }

            let boundary_outcome = loop {
                let result = if SOFTWARE_WAIT {
                    self.machine
                        .run_until_vdp_line_boundary_with_psg_capture_and_software_wait(
                            boundary,
                            boundary.at(),
                            MAX_TSTATES_PER_LINE,
                            capture_buffer,
                        )
                } else {
                    self.machine.run_until_vdp_line_boundary_with_psg_capture(
                        boundary,
                        boundary.at(),
                        MAX_TSTATES_PER_LINE,
                        capture_buffer,
                        &mut wait_sample_provider,
                    )
                };
                match result {
                    Ok(SmsVdpBoundaryCaptureRunOutcome::Dispatched {
                        cpu,
                        vdp,
                        samples_written,
                    }) => {
                        collected_samples.extend_from_slice(&capture_buffer[..samples_written]);
                        break SmsVdpBoundaryCaptureRunOutcome::Dispatched {
                            cpu,
                            vdp,
                            samples_written,
                        };
                    }
                    Ok(SmsVdpBoundaryCaptureRunOutcome::StoppedBeforeBoundary {
                        cpu,
                        samples_written,
                    }) => {
                        collected_samples.extend_from_slice(&capture_buffer[..samples_written]);
                        if matches!(
                            cpu.stop_reason,
                            SmsCpuRunStopReason::PsgCaptureBufferFull { .. }
                        ) {
                            if samples_written == 0 {
                                return Err(
                                    SmsRuntimeSoftwareFrameCaptureError::CaptureBufferStalled,
                                );
                            }
                            continue;
                        }
                        break SmsVdpBoundaryCaptureRunOutcome::StoppedBeforeBoundary {
                            cpu,
                            samples_written,
                        };
                    }
                    Err(error) => {
                        let samples_written = match error {
                            SmsVdpBoundaryCaptureRunError::Machine(machine) => {
                                machine.samples_written
                            }
                            SmsVdpBoundaryCaptureRunError::Raster {
                                samples_written, ..
                            } => samples_written,
                        };
                        collected_samples.extend_from_slice(&capture_buffer[..samples_written]);
                        return Err(SmsRuntimeSoftwareFrameCaptureError::Boundary(error));
                    }
                }
            };

            match boundary_outcome {
                stopped @ SmsVdpBoundaryCaptureRunOutcome::StoppedBeforeBoundary { .. } => {
                    return Ok(
                        SmsRuntimeSoftwareFrameCaptureOutcome::StoppedBeforeBoundary {
                            boundary: Box::new(stopped),
                            frame_index,
                            scanline_index,
                            collected_scanlines: assembler.collected_scanlines(),
                            samples_written: collected_samples.len(),
                        },
                    );
                }
                dispatched @ SmsVdpBoundaryCaptureRunOutcome::Dispatched { .. } => {
                    self.performance_counters.scanlines_dispatched = self
                        .performance_counters
                        .scanlines_dispatched
                        .saturating_add(1);
                    if scanline_index == 0 {
                        frame_display_height = self.machine.active_vdp_display_height();
                        assembler.set_expected_display_height(frame_display_height);
                    }
                    if scanline_index == frame_display_height.lines() {
                        self.machine.clear_light_phaser_th();
                    }
                    if scanline_index < frame_display_height.lines() {
                        let render_started = self.machine.profile_enabled().then(Instant::now);
                        let rendered = Self::render_mode4_rgb8_scanline(
                            &mut self.machine,
                            scanline_index,
                            frame_display_height,
                            latched_vertical_scroll,
                            self.sprite_limit_mode,
                        );
                        if let Some(started) = render_started {
                            self.machine.record_profile_work(
                                ProfileMetric::Vdp,
                                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                                1,
                            );
                        }
                        let scanline_result = rendered.map(|scanline| {
                            self.performance_counters.vdp_scanlines_rendered = self
                                .performance_counters
                                .vdp_scanlines_rendered
                                .saturating_add(1);
                            if assembler.unconfigured_lines() > 0 {
                                None
                            } else {
                                Some(scanline)
                            }
                        });
                        match scanline_result {
                            Ok(Some(scanline)) => {
                                match assembler.accept_dispatched_line(boundary, scanline) {
                                    Ok(Some(frame)) => self.pending_completed_frame = Some(frame),
                                    Ok(None) => {}
                                    Err(error) => {
                                        assembler.poison_after_dispatch_failure();
                                        return Err(SmsRuntimeSoftwareFrameCaptureError::Assembly(
                                            error,
                                        ));
                                    }
                                }
                            }
                            Ok(None) => {
                                if let Err(error) =
                                    assembler.accept_unconfigured_mode4_line(boundary)
                                {
                                    assembler.poison_after_dispatch_failure();
                                    return Err(SmsRuntimeSoftwareFrameCaptureError::Assembly(
                                        error,
                                    ));
                                }
                            }
                            Err(VdpRenderError::BlockUnresolved(
                                VdpRenderBlockReason::Mode4NotEnabled
                                | VdpRenderBlockReason::Mode4M3ClearUnresolved
                                | VdpRenderBlockReason::InvalidModeCombination,
                            )) => {
                                self.performance_counters.unconfigured_scanlines = self
                                    .performance_counters
                                    .unconfigured_scanlines
                                    .saturating_add(1);
                                if let Err(error) = assembler.accept_unconfigured_line(boundary) {
                                    assembler.poison_after_dispatch_failure();
                                    return Err(SmsRuntimeSoftwareFrameCaptureError::Assembly(
                                        error,
                                    ));
                                }
                            }
                            Err(error) => {
                                assembler.poison_after_dispatch_failure();
                                return Err(
                                    SmsRuntimeSoftwareFrameCaptureError::RenderAfterDispatch {
                                        boundary: Box::new(dispatched),
                                        error,
                                    },
                                );
                            }
                        }
                    }
                }
            }
            let next = self.machine.vdp_raster_cursor().ok_or(
                SmsRuntimeSoftwareFrameCaptureError::Raster(VdpRasterDispatchError::NotConfigured),
            )?;
            if next.next_position().0 != target_frame {
                break;
            }
        }

        if let Some(frame) = self.pending_completed_frame.take() {
            self.performance_counters.frames_completed =
                self.performance_counters.frames_completed.saturating_add(1);
            return Ok(SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Mode4(frame),
                samples_written: collected_samples.len(),
            });
        }
        if assembler.unconfigured_lines() > 0 {
            let total_lines = start_cursor.region().frame_lines();
            let frame = assembler
                .complete_unconfigured_frame(target_frame, total_lines)
                .map_err(SmsRuntimeSoftwareFrameCaptureError::Assembly)?;
            self.performance_counters.frames_completed =
                self.performance_counters.frames_completed.saturating_add(1);
            return Ok(SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete {
                frame,
                samples_written: collected_samples.len(),
            });
        }
        Err(SmsRuntimeSoftwareFrameCaptureError::FrameNotCompleted)
    }

    /// Advance to one supplied CHRONOS boundary, render its active scanline,
    /// and feed that line into the incremental frame assembler.
    ///
    /// A stop before the boundary leaves the assembler untouched. A completed
    /// frame is returned only after all 192 active lines have been dispatched
    /// and accepted in order. The caller remains responsible for supplying
    /// every boundary, including vertical-blank boundaries through the normal
    /// non-rendering path. No raster schedule or host publication is created.
    pub fn run_to_line_boundary_render_and_assemble<F>(
        &mut self,
        assembler: &mut SmsRuntimeFrameAssembler,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        latched_vertical_scroll: u8,
        wait_sample_provider: F,
    ) -> Result<SmsRuntimeFrameStepOutcome, SmsRuntimeFrameStepError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        // Reject stale or out-of-order boundaries before advancing the machine.
        assembler
            .validate_boundary(boundary)
            .map_err(SmsRuntimeFrameStepError::Assembly)?;

        let boundary_outcome = self
            .run_to_line_boundary(boundary, safe_horizon, max_tstates, wait_sample_provider)
            .map_err(|error| {
                SmsRuntimeFrameStepError::Line(SmsRuntimeLineError::Boundary(error))
            })?;

        match boundary_outcome {
            stopped @ SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { .. } => {
                Ok(SmsRuntimeFrameStepOutcome::StoppedBeforeBoundary {
                    boundary: stopped,
                    collected_scanlines: assembler.collected_scanlines(),
                })
            }
            run @ SmsVdpBoundaryRunOutcome::Dispatched { .. } => {
                let display_height = self
                    .raster_cursor()
                    .ok_or(SmsRuntimeFrameStepError::Line(
                        SmsRuntimeLineError::Boundary(SmsVdpBoundaryRunError::Raster(
                            VdpRasterDispatchError::NotConfigured,
                        )),
                    ))?
                    .display_height();
                let render_started = self.machine.profile_enabled().then(Instant::now);
                let rendered = Self::render_mode4_rgb8_scanline(
                    &mut self.machine,
                    boundary.position().1,
                    display_height,
                    latched_vertical_scroll,
                    self.sprite_limit_mode,
                );
                if let Some(started) = render_started {
                    self.machine.record_profile_work(
                        ProfileMetric::Vdp,
                        u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                        1,
                    );
                }
                let scanline = match rendered {
                    Ok(scanline) => scanline,
                    Err(error) => {
                        assembler.poison_after_dispatch_failure();
                        return Err(SmsRuntimeFrameStepError::Line(
                            SmsRuntimeLineError::RenderAfterDispatch {
                                boundary: Box::new(run),
                                error,
                            },
                        ));
                    }
                };
                self.performance_counters.vdp_scanlines_rendered = self
                    .performance_counters
                    .vdp_scanlines_rendered
                    .saturating_add(1);

                match assembler
                    .accept_dispatched_line(boundary, scanline)
                    .map_err(SmsRuntimeFrameStepError::Assembly)?
                {
                    Some(frame) => {
                        self.performance_counters.frames_completed =
                            self.performance_counters.frames_completed.saturating_add(1);
                        Ok(SmsRuntimeFrameStepOutcome::FrameComplete {
                            boundary: run,
                            frame,
                        })
                    }
                    None => Ok(SmsRuntimeFrameStepOutcome::FrameIncomplete {
                        boundary: run,
                        collected_scanlines: assembler.collected_scanlines(),
                    }),
                }
            }
        }
    }
}
