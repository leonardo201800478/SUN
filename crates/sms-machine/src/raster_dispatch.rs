//! CHRONOS-authorized serial dispatch of SMS VDP line-boundary events.
//!
//! Manual line boundaries remain caller-supplied. The admitted SMS1 software
//! raster driver additionally publishes integer 228-T-state line boundaries at
//! three common ticks per T-state; CHRONOS selects and reaches each boundary before
//! dispatch. This does not model physical raster phase, reset epoch, HPos or TH.

use core::fmt;

use sun_chronos_coordinator::{AdvanceConstraints, AdvancePlan, LimitSource, TemporalIdentity};
use sun_chronos_time::MachineTime;
use sun_sms_vdp::{
    DisplayHeight, VdpCounterError, VdpLineEvent, VdpPartNumber, VdpRegion,
    v_counter_value_for_scanline,
};

use crate::{
    SmsCpuRunReport, SmsCpuRunStopReason, SmsMachine, SmsMachineError, SmsPsgCaptureRunError,
    SmsPsgCaptureSample, WaitSampleInput,
};
use sun_z80_core::Z80Action;

/// Explicit serial position in a caller-scheduled VDP line stream.
///
/// The first frame/line is supplied by the owner. It is not inferred from
/// machine time or from an assumed hardware reset phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsVdpRasterCursor {
    identity: TemporalIdentity,
    region: VdpRegion,
    display_height: DisplayHeight,
    frame_index: u64,
    next_scanline_index: u16,
}

impl SmsVdpRasterCursor {
    pub fn new(
        identity: TemporalIdentity,
        region: VdpRegion,
        display_height: DisplayHeight,
        frame_index: u64,
        next_scanline_index: u16,
    ) -> Result<Self, VdpRasterDispatchError> {
        validate_identity(identity)?;
        if next_scanline_index >= region.frame_lines() {
            return Err(VdpRasterDispatchError::OutOfOrderBoundary {
                expected_frame: frame_index,
                expected_scanline: 0,
                actual_frame: frame_index,
                actual_scanline: next_scanline_index,
            });
        }
        v_counter_value_for_scanline(region, display_height, next_scanline_index)
            .map_err(VdpRasterDispatchError::UnsupportedDisplayMode)?;
        Ok(Self {
            identity,
            region,
            display_height,
            frame_index,
            next_scanline_index,
        })
    }

    pub const fn identity(self) -> TemporalIdentity {
        self.identity
    }

    pub const fn region(self) -> VdpRegion {
        self.region
    }

    pub const fn display_height(self) -> DisplayHeight {
        self.display_height
    }

    pub const fn next_position(self) -> (u64, u16) {
        (self.frame_index, self.next_scanline_index)
    }
}

/// A VDP line event already placed on the active CHRONOS common timeline.
///
/// A producer must publish this as an `OwnedBoundary` in
/// `AdvanceConstraints::next_external_boundary`. The scheduler then advances
/// the machine to the boundary; only afterward may the device event be applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsVdpLineBoundary {
    identity: TemporalIdentity,
    at: MachineTime,
    frame_index: u64,
    scanline_index: u16,
}

impl SmsVdpLineBoundary {
    pub fn new(
        identity: TemporalIdentity,
        at: MachineTime,
        frame_index: u64,
        scanline_index: u16,
    ) -> Result<Self, VdpRasterDispatchError> {
        validate_identity(identity)?;
        Ok(Self {
            identity,
            at,
            frame_index,
            scanline_index,
        })
    }

    pub const fn identity(self) -> TemporalIdentity {
        self.identity
    }

    pub const fn at(self) -> MachineTime {
        self.at
    }

    pub const fn position(self) -> (u64, u16) {
        (self.frame_index, self.scanline_index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpRasterDispatchError {
    InvalidIdentity,
    AlreadyConfigured,
    NotConfigured,
    IdentityMismatch,
    BoundaryNotAtCurrentTime {
        current: MachineTime,
        boundary: MachineTime,
    },
    NonMonotonicBoundaryTime {
        previous: MachineTime,
        boundary: MachineTime,
    },
    BoundaryNotSelectedByChronos,
    SimultaneousCausalTieUnresolved,
    OutOfOrderBoundary {
        expected_frame: u64,
        expected_scanline: u16,
        actual_frame: u64,
        actual_scanline: u16,
    },
    FrameIndexOverflow,
    UnsupportedDisplayMode(VdpCounterError),
    SoftwareRasterAlreadyConfigured,
    SoftwareRasterProfileMismatch,
    SoftwareRasterClockMismatch,
    SoftwareRasterUnsupportedVdp,
    SoftwareRasterNotEnabled,
    SoftwareRasterBoundaryMismatch {
        expected: MachineTime,
        actual: MachineTime,
    },
    SoftwareRasterTimeOverflow,
}

impl fmt::Display for VdpRasterDispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VdpRasterDispatchError {}

const SOFTWARE_MODELED_TSTATES_PER_LINE: u128 = 228;
const SOFTWARE_MODELED_TICKS_PER_TSTATE: u128 = 3;
const SOFTWARE_MODELED_TICKS_PER_LINE: u128 =
    SOFTWARE_MODELED_TSTATES_PER_LINE * SOFTWARE_MODELED_TICKS_PER_TSTATE;

/// Runtime-owned line cadence for the admitted SMS1 software compatibility model.
/// This is an integer CHRONOS schedule, not a measurement of physical silicon phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SmsSoftwareRasterDriver {
    next_boundary_at: MachineTime,
}

impl SmsSoftwareRasterDriver {
    const fn new(first_boundary_at: MachineTime) -> Self {
        Self {
            next_boundary_at: first_boundary_at,
        }
    }

    fn next_boundary_after_dispatch(&self) -> Result<MachineTime, VdpRasterDispatchError> {
        self.next_boundary_at
            .checked_add(SOFTWARE_MODELED_TICKS_PER_LINE)
            .ok_or(VdpRasterDispatchError::SoftwareRasterTimeOverflow)
    }
}

fn validate_identity(identity: TemporalIdentity) -> Result<(), VdpRasterDispatchError> {
    if identity.owner == 0 || identity.id == 0 || identity.generation == 0 {
        return Err(VdpRasterDispatchError::InvalidIdentity);
    }
    Ok(())
}

impl SmsMachine {
    /// Return the SMS1 software-model VCounter value for the currently active line.
    ///
    /// Before the first dispatched boundary, the cursor's first line is current.
    /// After a boundary, the last dispatched line remains current until the next
    /// CHRONOS-owned boundary. At frame wrap, cursor position (next line 0) means
    /// the final line of the preceding frame is still current. This is a line-level
    /// software compatibility model; it does not infer sub-line HPos or silicon phase.
    pub(crate) fn current_v_counter_value(&self) -> Result<u8, VdpRasterDispatchError> {
        let cursor = self
            .vdp_raster_cursor
            .ok_or(VdpRasterDispatchError::NotConfigured)?;
        if self.context.profile.id() != crate::SMS1_NTSC_JAPAN.id()
            || self.context.device_model.id() != crate::SMS1_NTSC_JAPAN.id()
        {
            return Err(VdpRasterDispatchError::SoftwareRasterProfileMismatch);
        }
        if cursor.identity.owner != self.context.z80_owner()
            || cursor.identity.generation != self.context.generation()
        {
            return Err(VdpRasterDispatchError::IdentityMismatch);
        }
        if self.vdp.part_number() == VdpPartNumber::Sms3155124
            && cursor.display_height != DisplayHeight::Lines192
        {
            return Err(VdpRasterDispatchError::SoftwareRasterUnsupportedVdp);
        }

        let next_scanline_index = cursor.next_scanline_index;
        let current_scanline_index = match self.last_vdp_boundary_at {
            None => next_scanline_index,
            Some(_) if next_scanline_index == 0 => cursor.region.frame_lines() - 1,
            Some(_) => next_scanline_index - 1,
        };
        let effective_height = self.effective_vdp_display_height(cursor);
        v_counter_value_for_scanline(cursor.region, effective_height, current_scanline_index)
            .map_err(VdpRasterDispatchError::UnsupportedDisplayMode)
    }

    /// Return the active VDP display height for the current raster cursor.
    ///
    /// On SMS2 (`315-5246`), games can dynamically switch between 192, 224,
    /// and (on PAL) 240 active lines via R0/R1. On NTSC, 240-line mode is not
    /// supported by the V-counter table so it falls back to the cursor height.
    pub fn active_vdp_display_height(&self) -> DisplayHeight {
        match self.vdp_raster_cursor {
            Some(cursor) => self.effective_vdp_display_height(cursor),
            None => self.vdp.active_display_height(),
        }
    }

    fn effective_vdp_display_height(&self, cursor: SmsVdpRasterCursor) -> DisplayHeight {
        if self.vdp.part_number() == VdpPartNumber::Sms3155246 {
            let active = self.vdp.active_display_height();
            if cursor.region == VdpRegion::Ntsc && active == DisplayHeight::Lines240 {
                cursor.display_height
            } else if active != DisplayHeight::Lines192 {
                active
            } else {
                cursor.display_height
            }
        } else {
            cursor.display_height
        }
    }

    /// Enable the admitted integer raster cadence for the selected SMS1 software profile.
    ///
    /// NTSC and PAL line counts come from the explicit cursor region (262/313).
    /// Each line is 228 Z80 T-states at three common ticks per T-state. CHRONOS
    /// still selects and commits every boundary; this driver only publishes the
    /// next software-modeled boundary. It does not model HPos or sub-scanline phase.
    pub fn enable_software_modeled_raster(&mut self) -> Result<(), VdpRasterDispatchError> {
        if self.software_raster_driver.is_some() {
            return Err(VdpRasterDispatchError::SoftwareRasterAlreadyConfigured);
        }
        let cursor = self
            .vdp_raster_cursor
            .ok_or(VdpRasterDispatchError::NotConfigured)?;
        if cursor.next_scanline_index != 0 || self.last_vdp_boundary_at.is_some() {
            return Err(VdpRasterDispatchError::SoftwareRasterProfileMismatch);
        }
        if self.context.profile.id() != crate::SMS1_NTSC_JAPAN.id()
            || self.context.device_model.id() != crate::SMS1_NTSC_JAPAN.id()
        {
            return Err(VdpRasterDispatchError::SoftwareRasterProfileMismatch);
        }
        if self.vdp.part_number() == VdpPartNumber::Sms3155124
            && cursor.display_height != DisplayHeight::Lines192
        {
            return Err(VdpRasterDispatchError::SoftwareRasterUnsupportedVdp);
        }
        let ratio = self.bridge.clock().ratio();
        if ratio.numerator() != 1 || ratio.denominator() != 3 {
            return Err(VdpRasterDispatchError::SoftwareRasterClockMismatch);
        }
        self.software_raster_driver = Some(SmsSoftwareRasterDriver::new(self.current_time()));
        Ok(())
    }

    /// Return the next autonomous line boundary generated by the software raster driver.
    pub fn next_software_modeled_line_boundary(
        &self,
    ) -> Result<SmsVdpLineBoundary, VdpRasterDispatchError> {
        let cursor = self
            .vdp_raster_cursor
            .ok_or(VdpRasterDispatchError::NotConfigured)?;
        let driver = self
            .software_raster_driver
            .ok_or(VdpRasterDispatchError::SoftwareRasterNotEnabled)?;
        SmsVdpLineBoundary::new(
            cursor.identity,
            driver.next_boundary_at,
            cursor.frame_index,
            cursor.next_scanline_index,
        )
    }

    /// Attach an explicitly positioned VDP line stream to this machine.
    ///
    /// This registers no clock and schedules no events. The caller remains
    /// responsible for producing common-time boundaries from accepted profile
    /// evidence. A second cursor cannot silently replace the active generation.
    pub fn configure_vdp_raster(
        &mut self,
        cursor: SmsVdpRasterCursor,
    ) -> Result<(), VdpRasterDispatchError> {
        if self.vdp_raster_cursor.is_some() {
            return Err(VdpRasterDispatchError::AlreadyConfigured);
        }
        self.vdp_raster_cursor = Some(cursor);
        Ok(())
    }

    pub const fn vdp_raster_cursor(&self) -> Option<SmsVdpRasterCursor> {
        self.vdp_raster_cursor
    }

    /// Apply one VDP scanline transition after CHRONOS selected and reached its
    /// exact external boundary.
    ///
    /// Simultaneous autonomous deadlines or causal limits are rejected. Their
    /// relationship to this VDP event is not inferred from insertion order,
    /// owner number, or the canonical serialization order.
    pub fn dispatch_vdp_line_boundary(
        &mut self,
        boundary: SmsVdpLineBoundary,
        plan: AdvancePlan,
    ) -> Result<VdpLineEvent, VdpRasterDispatchError> {
        let cursor = self
            .vdp_raster_cursor
            .ok_or(VdpRasterDispatchError::NotConfigured)?;

        if boundary.identity != cursor.identity {
            return Err(VdpRasterDispatchError::IdentityMismatch);
        }

        let current = self.current_time();
        if current != boundary.at {
            return Err(VdpRasterDispatchError::BoundaryNotAtCurrentTime {
                current,
                boundary: boundary.at,
            });
        }

        if let Some(previous) = self.last_vdp_boundary_at
            && boundary.at <= previous
        {
            return Err(VdpRasterDispatchError::NonMonotonicBoundaryTime {
                previous,
                boundary: boundary.at,
            });
        }

        if plan.limit() != boundary.at
            || plan.limiting_external_boundary() != Some(boundary.identity)
            || !plan
                .limiting_sources()
                .contains(LimitSource::ExternalBoundary)
        {
            return Err(VdpRasterDispatchError::BoundaryNotSelectedByChronos);
        }

        if plan
            .limiting_sources()
            .contains(LimitSource::AutonomousDeadline)
            || plan.limiting_sources().contains(LimitSource::CausalLimit)
        {
            return Err(VdpRasterDispatchError::SimultaneousCausalTieUnresolved);
        }

        if (boundary.frame_index, boundary.scanline_index)
            != (cursor.frame_index, cursor.next_scanline_index)
        {
            return Err(VdpRasterDispatchError::OutOfOrderBoundary {
                expected_frame: cursor.frame_index,
                expected_scanline: cursor.next_scanline_index,
                actual_frame: boundary.frame_index,
                actual_scanline: boundary.scanline_index,
            });
        }

        let next_software_boundary_at = if let Some(driver) = self.software_raster_driver {
            if boundary.at != driver.next_boundary_at {
                return Err(VdpRasterDispatchError::SoftwareRasterBoundaryMismatch {
                    expected: driver.next_boundary_at,
                    actual: boundary.at,
                });
            }
            Some(driver.next_boundary_after_dispatch()?)
        } else {
            None
        };

        let frame_lines = cursor.region.frame_lines();
        let (next_frame, next_scanline) = if boundary.scanline_index + 1 == frame_lines {
            (
                cursor
                    .frame_index
                    .checked_add(1)
                    .ok_or(VdpRasterDispatchError::FrameIndexOverflow)?,
                0,
            )
        } else {
            (cursor.frame_index, boundary.scanline_index + 1)
        };

        // All validation and next-position arithmetic complete before the VDP
        // mutates. The line transition itself has no fallible operation.
        let effective_height = self.effective_vdp_display_height(cursor);
        let event = self
            .vdp
            .on_scanline_boundary(boundary.scanline_index, effective_height);
        self.vdp_raster_cursor = Some(SmsVdpRasterCursor {
            frame_index: next_frame,
            next_scanline_index: next_scanline,
            ..cursor
        });
        self.last_vdp_boundary_at = Some(boundary.at);
        if let (Some(next_at), Some(driver)) = (
            next_software_boundary_at,
            self.software_raster_driver.as_mut(),
        ) {
            driver.next_boundary_at = next_at;
        }
        self.refresh_vdp_interrupt_line();
        Ok(event)
    }

    /// Propagate the VDP's combined VBlank/H-IRQ output to the Z80 input latch.
    /// The NMI input is preserved; this update itself never advances time.
    pub(super) fn refresh_vdp_interrupt_line(&mut self) {
        let nmi_active = self
            .bridge
            .cpu()
            .architectural_state()
            .interrupt_lines
            .nmi_level;
        self.bridge
            .set_interrupt_lines(self.vdp.irq_line_asserted(), nmi_active);
    }

    /// Core-level status acknowledge used by the device regression tests.
    /// This helper bypasses bus authorization. Under the `software-modeled`
    /// profile canonical VDP `$BE` R/W and the software-compatible `$BF`
    /// status read are admitted; physical electrical-drive behavior remains UNKNOWN.
    #[cfg(test)]
    fn read_vdp_status_and_refresh_int(&mut self) -> sun_sms_vdp::VdpStatusRead {
        let status = self.vdp.read_status_port();
        self.refresh_vdp_interrupt_line();
        status
    }
}

/// Result of one serial CPU/PSG advance ending at a CHRONOS-owned VDP line event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsVdpBoundaryRunOutcome {
    Dispatched {
        cpu: SmsCpuRunReport,
        vdp: VdpLineEvent,
    },
    /// The CPU/PSG participant stopped for another valid reason before the
    /// requested VDP boundary. The exact stop state is retained in the report.
    StoppedBeforeBoundary { cpu: SmsCpuRunReport },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsVdpBoundaryRunError {
    Machine(SmsMachineError),
    Raster(VdpRasterDispatchError),
}

impl fmt::Display for SmsVdpBoundaryRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsVdpBoundaryRunError {}

impl SmsMachine {
    /// Run the serial CPU/PSG path up to one CHRONOS-owned VDP line boundary,
    /// supplied manually or generated by the enabled software raster driver.
    ///
    /// CPU bus micro-operations and PSG input clocks advance only through
    /// CHRONOS grants. The VDP line transition is committed only after CHRONOS
    /// selects and reaches its owned external boundary. This method does not
    /// invent a VDP clock ratio, line period, raster phase, or reset epoch.
    ///
    /// If a safe horizon or T-state budget stops execution before the line
    /// event, the caller receives the partial CPU report and can resume with
    /// the same boundary. Simultaneous unresolved causal/deadline ties fail
    /// closed in dispatch_vdp_line_boundary.
    pub fn run_until_vdp_line_boundary<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryRunOutcome, SmsVdpBoundaryRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_until_vdp_line_boundary_with_audio_policy(
            boundary,
            safe_horizon,
            max_tstates,
            sun_audio_policy::AudioProcessingMode::Enabled,
            wait_sample_provider,
        )
    }

    /// Advance CPU and dispatch one raster boundary using the shared audio policy.
    pub fn run_until_vdp_line_boundary_with_audio_policy<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        audio_policy: sun_audio_policy::AudioProcessingMode,
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryRunOutcome, SmsVdpBoundaryRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_until_vdp_line_boundary_with_audio_policy_mode::<F, false>(
            boundary,
            safe_horizon,
            max_tstates,
            audio_policy,
            wait_sample_provider,
        )
    }

    fn run_until_vdp_line_boundary_with_audio_policy_mode<F, const SOFTWARE_WAIT: bool>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        audio_policy: sun_audio_policy::AudioProcessingMode,
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryRunOutcome, SmsVdpBoundaryRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let cursor = self
            .vdp_raster_cursor
            .ok_or(SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::NotConfigured,
            ))?;
        if boundary.identity() != cursor.identity {
            return Err(SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::IdentityMismatch,
            ));
        }
        if boundary.position() != (cursor.frame_index, cursor.next_scanline_index) {
            return Err(SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::OutOfOrderBoundary {
                    expected_frame: cursor.frame_index,
                    expected_scanline: cursor.next_scanline_index,
                    actual_frame: boundary.position().0,
                    actual_scanline: boundary.position().1,
                },
            ));
        }
        if let Some(previous) = self.last_vdp_boundary_at
            && boundary.at() <= previous
        {
            return Err(SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::NonMonotonicBoundaryTime {
                    previous,
                    boundary: boundary.at(),
                },
            ));
        }
        if boundary.at() < self.current_time() {
            return Err(SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::BoundaryNotAtCurrentTime {
                    current: self.current_time(),
                    boundary: boundary.at(),
                },
            ));
        }

        let constraints = AdvanceConstraints::new(safe_horizon).with_external_boundary(
            sun_chronos_coordinator::OwnedBoundary {
                identity: boundary.identity(),
                at: boundary.at(),
            },
        );
        let cpu_result = if SOFTWARE_WAIT {
            self.run_sms_until_with_audio_policy_and_software_wait(
                constraints,
                max_tstates,
                audio_policy,
            )
        } else {
            self.run_sms_until_with_audio_policy(
                constraints,
                max_tstates,
                audio_policy,
                wait_sample_provider,
            )
        };
        let cpu = cpu_result.map_err(SmsVdpBoundaryRunError::Machine)?;

        let plan = match cpu.stop_reason {
            SmsCpuRunStopReason::TemporalBoundary { at, plan }
            | SmsCpuRunStopReason::TemporalEndpoint { at, plan }
                if at == boundary.at() =>
            {
                plan
            }
            _ => {
                return Ok(SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { cpu });
            }
        };

        let vdp = self
            .dispatch_vdp_line_boundary(boundary, plan)
            .map_err(SmsVdpBoundaryRunError::Raster)?;
        Ok(SmsVdpBoundaryRunOutcome::Dispatched { cpu, vdp })
    }

    /// Same policy-aware raster advance using the admitted software-profile WAIT policy.
    pub fn run_until_vdp_line_boundary_with_audio_policy_and_software_wait(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        audio_policy: sun_audio_policy::AudioProcessingMode,
    ) -> Result<SmsVdpBoundaryRunOutcome, SmsVdpBoundaryRunError> {
        self.run_until_vdp_line_boundary_with_audio_policy_mode::<_, true>(
            boundary,
            safe_horizon,
            max_tstates,
            audio_policy,
            |_| None,
        )
    }
}

/// Result of advancing CPU/PSG to a raster boundary with caller-owned capture storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsVdpBoundaryCaptureRunOutcome {
    Dispatched {
        cpu: SmsCpuRunReport,
        vdp: VdpLineEvent,
        samples_written: usize,
    },
    StoppedBeforeBoundary {
        cpu: SmsCpuRunReport,
        samples_written: usize,
    },
}

/// Failure in a captured raster-boundary advance. The sample count includes
/// only PSG edges already committed by CHRONOS before the failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsVdpBoundaryCaptureRunError {
    Machine(SmsPsgCaptureRunError),
    Raster {
        error: VdpRasterDispatchError,
        samples_written: usize,
    },
}

impl fmt::Display for SmsVdpBoundaryCaptureRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsVdpBoundaryCaptureRunError {}

impl SmsMachine {
    /// Advance the existing CPU/PSG machine to one CHRONOS-selected VDP
    /// boundary while capturing PSG edges from that exact same serial advance.
    ///
    /// This is additive to the legacy boundary method. It uses the same
    /// CHRONOS constraints and raster dispatch validation; a partial stop is
    /// resumable with the same boundary and the returned sample count.
    pub fn run_until_vdp_line_boundary_with_psg_capture<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        output: &mut [SmsPsgCaptureSample],
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryCaptureRunOutcome, SmsVdpBoundaryCaptureRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_until_vdp_line_boundary_with_psg_capture_mode::<F, false>(
            boundary,
            safe_horizon,
            max_tstates,
            output,
            wait_sample_provider,
        )
    }

    /// Same captured raster-boundary advance using the explicit `sms1-ntsc-japan`
    /// software-compatibility `/WAIT` policy (`WaitSource::SoftwareProfile`).
    ///
    /// Physical SMS1 `/WAIT` timing remains `UNKNOWN`. Unadmitted operations
    /// continue returning `None` and fail closed.
    pub fn run_until_vdp_line_boundary_with_psg_capture_and_software_wait(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        output: &mut [SmsPsgCaptureSample],
    ) -> Result<SmsVdpBoundaryCaptureRunOutcome, SmsVdpBoundaryCaptureRunError> {
        self.run_until_vdp_line_boundary_with_psg_capture_mode::<_, true>(
            boundary,
            safe_horizon,
            max_tstates,
            output,
            |_| None,
        )
    }

    fn run_until_vdp_line_boundary_with_psg_capture_mode<F, const SOFTWARE_WAIT: bool>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        output: &mut [SmsPsgCaptureSample],
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryCaptureRunOutcome, SmsVdpBoundaryCaptureRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let cursor = self
            .vdp_raster_cursor
            .ok_or(SmsVdpBoundaryCaptureRunError::Raster {
                error: VdpRasterDispatchError::NotConfigured,
                samples_written: 0,
            })?;
        if boundary.identity() != cursor.identity {
            return Err(SmsVdpBoundaryCaptureRunError::Raster {
                error: VdpRasterDispatchError::IdentityMismatch,
                samples_written: 0,
            });
        }
        if boundary.position() != (cursor.frame_index, cursor.next_scanline_index) {
            return Err(SmsVdpBoundaryCaptureRunError::Raster {
                error: VdpRasterDispatchError::OutOfOrderBoundary {
                    expected_frame: cursor.frame_index,
                    expected_scanline: cursor.next_scanline_index,
                    actual_frame: boundary.position().0,
                    actual_scanline: boundary.position().1,
                },
                samples_written: 0,
            });
        }
        if let Some(previous) = self.last_vdp_boundary_at
            && boundary.at() <= previous
        {
            return Err(SmsVdpBoundaryCaptureRunError::Raster {
                error: VdpRasterDispatchError::NonMonotonicBoundaryTime {
                    previous,
                    boundary: boundary.at(),
                },
                samples_written: 0,
            });
        }
        if boundary.at() < self.current_time() {
            return Err(SmsVdpBoundaryCaptureRunError::Raster {
                error: VdpRasterDispatchError::BoundaryNotAtCurrentTime {
                    current: self.current_time(),
                    boundary: boundary.at(),
                },
                samples_written: 0,
            });
        }

        let constraints = AdvanceConstraints::new(safe_horizon).with_external_boundary(
            sun_chronos_coordinator::OwnedBoundary {
                identity: boundary.identity(),
                at: boundary.at(),
            },
        );
        let mut samples_written = 0;
        let cpu = self
            .run_until_internal_with_wait_mode::<F, true, SOFTWARE_WAIT>(
                constraints,
                max_tstates,
                wait_sample_provider,
                true,
                Some(output),
                &mut samples_written,
            )
            .map_err(|error| {
                SmsVdpBoundaryCaptureRunError::Machine(SmsPsgCaptureRunError {
                    error,
                    samples_written,
                })
            })?;

        let plan = match cpu.stop_reason {
            SmsCpuRunStopReason::TemporalBoundary { at, plan }
            | SmsCpuRunStopReason::TemporalEndpoint { at, plan }
                if at == boundary.at() =>
            {
                plan
            }
            _ => {
                return Ok(SmsVdpBoundaryCaptureRunOutcome::StoppedBeforeBoundary {
                    cpu,
                    samples_written,
                });
            }
        };

        let vdp = self
            .dispatch_vdp_line_boundary(boundary, plan)
            .map_err(|error| SmsVdpBoundaryCaptureRunError::Raster {
                error,
                samples_written,
            })?;
        Ok(SmsVdpBoundaryCaptureRunOutcome::Dispatched {
            cpu,
            vdp,
            samples_written,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SmsVdpBoundaryRunOutcome, SmsVdpLineBoundary, SmsVdpRasterCursor, VdpRasterDispatchError,
    };
    use crate::{DeviceModelIdentity, SmsMachine, SmsMachineContextAuthority};
    use sun_chronos_coordinator::{
        AdvanceConstraints, LimitSource, OwnedBoundary, TemporalIdentity, plan_advance,
    };
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{
        CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES, VdpCounterError,
        VdpRegion,
    };
    use sun_z80_core::Z80Registers;

    fn identity() -> TemporalIdentity {
        TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        }
    }

    fn machine() -> SmsMachine {
        let mut authority = SmsMachineContextAuthority::new(9).unwrap();
        let context = authority
            .next_context(
                ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms1", DeviceRevision::Exact(1)).unwrap(),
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
            registers: [0x10, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 1],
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
            tone_periods: [1; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [1; 3],
            tone_outputs: [false; 3],
            noise_counter: 1,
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

    fn cursor() -> SmsVdpRasterCursor {
        SmsVdpRasterCursor::new(identity(), VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0).unwrap()
    }

    fn software_modeled_machine_at(start: MachineTime) -> SmsMachine {
        let mut authority = SmsMachineContextAuthority::new(9).unwrap();
        let context = authority
            .next_context(
                ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap(),
            )
            .unwrap();
        let clock = ClockDomain::new(ClockRatio::new(1, 3).unwrap(), start);
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x8000]).unwrap(),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
            registers: [0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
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
            tone_periods: [1; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [1; 3],
            tone_outputs: [false; 3],
            noise_counter: 1,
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

    fn plan(boundary: SmsVdpLineBoundary) -> sun_chronos_coordinator::AdvancePlan {
        plan_advance(
            MachineTime::ZERO,
            boundary.at(),
            AdvanceConstraints::new(boundary.at()).with_external_boundary(OwnedBoundary {
                identity: boundary.identity(),
                at: boundary.at(),
            }),
        )
        .unwrap()
    }

    #[test]
    fn line_event_requires_exact_chronos_boundary_and_advances_one_line() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 0).unwrap();
        let plan = plan(boundary);

        let event = machine.dispatch_vdp_line_boundary(boundary, plan).unwrap();
        assert!(event.line_interrupt_raised);
        assert!(!event.frame_interrupt_raised);
        assert!(event.irq_line_asserted);
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 1));
    }

    #[test]
    fn line_event_is_rejected_when_chronos_did_not_select_its_identity() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 0).unwrap();
        let wrong_plan = plan_advance(
            MachineTime::ZERO,
            MachineTime::ZERO,
            AdvanceConstraints::new(MachineTime::ZERO),
        )
        .unwrap();

        assert_eq!(
            machine.dispatch_vdp_line_boundary(boundary, wrong_plan),
            Err(VdpRasterDispatchError::BoundaryNotSelectedByChronos)
        );
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 0));
        assert!(!machine.vdp().irq_line_asserted());
    }

    #[test]
    fn simultaneous_autonomous_or_causal_limit_blocks_without_mutation() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 0).unwrap();
        let constraints = AdvanceConstraints::new(MachineTime::ZERO)
            .with_external_boundary(OwnedBoundary {
                identity: boundary.identity(),
                at: boundary.at(),
            })
            .with_causal_limit(OwnedBoundary {
                identity: TemporalIdentity {
                    owner: 52,
                    id: 1,
                    generation: 1,
                },
                at: MachineTime::ZERO,
            });
        let plan = plan_advance(MachineTime::ZERO, MachineTime::ZERO, constraints).unwrap();

        assert!(plan.limiting_sources().contains(LimitSource::CausalLimit));
        assert_eq!(
            machine.dispatch_vdp_line_boundary(boundary, plan),
            Err(VdpRasterDispatchError::SimultaneousCausalTieUnresolved)
        );
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 0));
        assert!(!machine.vdp().irq_line_asserted());
    }

    #[test]
    fn stale_owner_or_generation_cannot_advance_the_raster_cursor() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        let stale = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 1,
        };
        let boundary = SmsVdpLineBoundary::new(stale, MachineTime::ZERO, 0, 0).unwrap();
        let plan = plan_advance(
            MachineTime::ZERO,
            MachineTime::ZERO,
            AdvanceConstraints::new(MachineTime::ZERO).with_external_boundary(OwnedBoundary {
                identity: stale,
                at: MachineTime::ZERO,
            }),
        )
        .unwrap();

        assert_eq!(
            machine.dispatch_vdp_line_boundary(boundary, plan),
            Err(VdpRasterDispatchError::IdentityMismatch)
        );
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 0));
    }

    #[test]
    fn out_of_order_line_is_rejected_and_frame_rollover_is_checked() {
        let mut initial_machine = machine();
        initial_machine.configure_vdp_raster(cursor()).unwrap();
        let out_of_order = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 1).unwrap();
        assert!(matches!(
            initial_machine.dispatch_vdp_line_boundary(out_of_order, plan(out_of_order)),
            Err(VdpRasterDispatchError::OutOfOrderBoundary { .. })
        ));
        assert_eq!(
            initial_machine.vdp_raster_cursor().unwrap().next_position(),
            (0, 0)
        );

        let last_line = SmsVdpRasterCursor::new(
            identity(),
            VdpRegion::Ntsc,
            DisplayHeight::Lines192,
            u64::MAX,
            261,
        )
        .unwrap();
        let mut machine = machine();
        machine.configure_vdp_raster(last_line).unwrap();
        let last = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, u64::MAX, 261).unwrap();
        assert_eq!(
            machine.dispatch_vdp_line_boundary(last, plan(last)),
            Err(VdpRasterDispatchError::FrameIndexOverflow)
        );
        assert_eq!(
            machine.vdp_raster_cursor().unwrap().next_position(),
            (u64::MAX, 261)
        );
    }

    #[test]
    fn duplicate_configuration_is_rejected() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        assert_eq!(
            machine.configure_vdp_raster(cursor()),
            Err(VdpRasterDispatchError::AlreadyConfigured)
        );
    }

    #[test]
    fn serial_runtime_runs_cpu_to_line_boundary_then_dispatches_vdp() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        let boundary =
            SmsVdpLineBoundary::new(identity(), MachineTime::from_ticks(1), 0, 0).unwrap();

        let outcome = machine
            .run_until_vdp_line_boundary(boundary, MachineTime::from_ticks(10), 8, |_| None)
            .unwrap();

        match outcome {
            SmsVdpBoundaryRunOutcome::Dispatched { cpu, vdp } => {
                assert_eq!(cpu.end_time, boundary.at());
                assert_eq!(cpu.tstates_completed, 0);
                assert!(matches!(
                    cpu.stop_reason,
                    crate::SmsCpuRunStopReason::TemporalEndpoint { .. }
                ));
                assert!(vdp.line_interrupt_raised);
            }
            other => panic!("expected VDP line dispatch, got {other:?}"),
        }
        assert_eq!(machine.current_time(), boundary.at());
        assert_eq!(machine.psg().snapshot().input_divider_phase, 1);
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 1));

        let next = machine
            .step_read_only_tstate(AdvanceConstraints::new(MachineTime::from_ticks(10)), None)
            .unwrap();
        assert!(matches!(
            next,
            crate::MachineStepOutcome::TStateCompleted { .. }
        ));
        assert_eq!(machine.current_time(), boundary.at());
    }

    #[test]
    fn serial_runtime_retains_boundary_when_safe_horizon_precedes_it() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        let boundary =
            SmsVdpLineBoundary::new(identity(), MachineTime::from_ticks(5), 0, 0).unwrap();

        let outcome = machine
            .run_until_vdp_line_boundary(boundary, MachineTime::from_ticks(2), 8, |action| {
                match action {
                    sun_z80_core::Z80Action::M1(pins) if pins.wait_sample => {
                        Some(crate::WaitSampleInput {
                            source: sun_bus_core::WaitSource::Fixture,
                            asserted: false,
                        })
                    }
                    _ => None,
                }
            })
            .unwrap();

        let SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { cpu } = outcome else {
            panic!("the safe horizon must stop before the VDP line event");
        };
        // The safe horizon bounds the next grant; it is not itself a
        // synthetic clock edge. The runtime may stop at the last reached
        // machine-time coordinate strictly before that horizon.
        assert!(cpu.end_time <= MachineTime::from_ticks(2));
        assert_eq!(
            cpu.stop_reason,
            crate::SmsCpuRunStopReason::SafeHorizonReached { at: cpu.end_time }
        );
        assert_eq!(machine.current_time(), cpu.end_time);
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 0));
    }

    #[test]
    fn successful_frame_rollover_advances_to_next_frame_line_zero() {
        let mut machine = machine();
        let last_line =
            SmsVdpRasterCursor::new(identity(), VdpRegion::Ntsc, DisplayHeight::Lines192, 4, 261)
                .unwrap();
        machine.configure_vdp_raster(last_line).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 4, 261).unwrap();

        machine
            .dispatch_vdp_line_boundary(boundary, plan(boundary))
            .unwrap();

        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (5, 0));
    }

    #[test]
    fn stale_or_unconfigured_high_level_boundary_fails_before_time_advances() {
        let mut unconfigured = machine();
        let boundary =
            SmsVdpLineBoundary::new(identity(), MachineTime::from_ticks(1), 0, 0).unwrap();
        assert_eq!(
            unconfigured.run_until_vdp_line_boundary(
                boundary,
                MachineTime::from_ticks(10),
                8,
                |_| None,
            ),
            Err(super::SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::NotConfigured
            ))
        );
        assert_eq!(unconfigured.current_time(), MachineTime::ZERO);

        let mut configured = machine();
        configured.configure_vdp_raster(cursor()).unwrap();
        let stale = SmsVdpLineBoundary::new(
            TemporalIdentity {
                owner: 41,
                id: 7,
                generation: 1,
            },
            MachineTime::from_ticks(1),
            0,
            0,
        )
        .unwrap();
        assert_eq!(
            configured
                .run_until_vdp_line_boundary(stale, MachineTime::from_ticks(10), 8, |_| None,),
            Err(super::SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::IdentityMismatch
            ))
        );
        assert_eq!(configured.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn scheduled_frame_boundary_raises_vdp_frame_interrupt_flag() {
        let mut machine = machine();
        let frame_boundary_cursor =
            SmsVdpRasterCursor::new(identity(), VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 193)
                .unwrap();
        machine.configure_vdp_raster(frame_boundary_cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 193).unwrap();

        let event = machine
            .dispatch_vdp_line_boundary(boundary, plan(boundary))
            .unwrap();

        assert!(event.frame_interrupt_raised);
        assert!(!event.line_interrupt_raised);
        assert_eq!(
            machine.vdp_raster_cursor().unwrap().next_position(),
            (0, 194)
        );
    }

    #[test]
    fn unsupported_ntsc_240_line_mode_is_not_admitted_to_raster_cursor() {
        assert!(matches!(
            SmsVdpRasterCursor::new(identity(), VdpRegion::Ntsc, DisplayHeight::Lines240, 0, 0,),
            Err(VdpRasterDispatchError::UnsupportedDisplayMode(
                VdpCounterError::UnsupportedRegionMode { .. }
            ))
        ));
    }

    #[test]
    fn invalid_boundary_identity_is_rejected() {
        let invalid = TemporalIdentity {
            owner: 0,
            id: 1,
            generation: 1,
        };
        assert_eq!(
            SmsVdpLineBoundary::new(invalid, MachineTime::ZERO, 0, 0),
            Err(VdpRasterDispatchError::InvalidIdentity)
        );
    }

    #[test]
    fn endpoint_line_dispatch_does_not_consume_the_pending_cpu_tstate() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();
        machine.begin_instruction().unwrap();
        let boundary =
            SmsVdpLineBoundary::new(identity(), MachineTime::from_ticks(1), 0, 0).unwrap();
        let constraints = AdvanceConstraints::new(MachineTime::from_ticks(10))
            .with_external_boundary(OwnedBoundary {
                identity: identity(),
                at: MachineTime::from_ticks(1),
            });
        let outcome = machine.step_read_only_tstate(constraints, None).unwrap();
        let plan = match outcome {
            crate::MachineStepOutcome::StoppedAtEndpoint { at, plan } => {
                assert_eq!(at, boundary.at());
                plan
            }
            other => panic!("expected CHRONOS endpoint stop, got {other:?}"),
        };

        machine.dispatch_vdp_line_boundary(boundary, plan).unwrap();
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 1));
        assert_eq!(machine.current_time(), boundary.at());

        let released = machine
            .step_read_only_tstate(AdvanceConstraints::new(MachineTime::from_ticks(10)), None)
            .unwrap();
        assert!(matches!(
            released,
            crate::MachineStepOutcome::TStateCompleted { .. }
        ));
        assert_eq!(machine.current_time(), boundary.at());
    }
    #[test]
    fn vdp_hirq_and_vblank_drive_and_release_the_z80_int_level() {
        let mut machine = machine();

        let first = machine.vdp.on_scanline_boundary(0, DisplayHeight::Lines192);
        assert!(first.line_interrupt_raised);
        machine.refresh_vdp_interrupt_line();
        assert!(
            machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );

        let status = machine.read_vdp_status_and_refresh_int();
        assert_eq!(status.value & 0x80, 0);
        assert!(
            !machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );

        let second = machine.vdp.on_scanline_boundary(1, DisplayHeight::Lines192);
        assert!(!second.line_interrupt_raised);
        machine.refresh_vdp_interrupt_line();
        assert!(
            !machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );

        let third = machine.vdp.on_scanline_boundary(2, DisplayHeight::Lines192);
        assert!(
            third.line_interrupt_raised,
            "R#10=1 reloads and raises on the next zero"
        );
        machine.refresh_vdp_interrupt_line();
        assert!(
            machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );

        let vblank = machine
            .vdp
            .on_scanline_boundary(193, DisplayHeight::Lines192);
        assert!(vblank.frame_interrupt_raised);
        machine.refresh_vdp_interrupt_line();
        assert!(
            machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );

        let _ = machine.read_vdp_status_and_refresh_int();
        assert!(
            !machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );
        let after_ack = machine
            .vdp
            .on_scanline_boundary(194, DisplayHeight::Lines192);
        assert!(!after_ack.frame_interrupt_raised);
        machine.refresh_vdp_interrupt_line();
        assert!(
            !machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );
    }

    #[test]
    fn software_raster_driver_publishes_the_next_line_to_chronos() {
        let mut authority = SmsMachineContextAuthority::new(9).unwrap();
        let context = authority
            .next_context(
                ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap(),
            )
            .unwrap();
        let clock = ClockDomain::new(ClockRatio::new(1, 3).unwrap(), MachineTime::ZERO);
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x4000]).unwrap(),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
            registers: [0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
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
            tone_periods: [1; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [1; 3],
            tone_outputs: [false; 3],
            noise_counter: 1,
            noise_counter_output: false,
            lfsr: 0x8000,
            noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
        })
        .unwrap();
        let mut machine =
            SmsMachine::new(context, clock, Z80Registers::default(), memory, vdp, psg);
        let cursor =
            SmsVdpRasterCursor::new(identity(), VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        machine.configure_vdp_raster(cursor).unwrap();
        machine.enable_software_modeled_raster().unwrap();

        let first = machine.next_software_modeled_line_boundary().unwrap();
        assert_eq!(first.position(), (0, 0));
        assert_eq!(first.at(), MachineTime::ZERO);
        let plan = plan_advance(
            MachineTime::ZERO,
            first.at(),
            AdvanceConstraints::new(first.at()).with_external_boundary(OwnedBoundary {
                identity: first.identity(),
                at: first.at(),
            }),
        )
        .unwrap();
        machine.dispatch_vdp_line_boundary(first, plan).unwrap();

        let second = machine.next_software_modeled_line_boundary().unwrap();
        assert_eq!(second.position(), (0, 1));
        assert_eq!(second.at(), MachineTime::from_ticks(684));
    }

    #[test]
    fn software_raster_overflow_preserves_device_and_timeline_state_and_original_error() {
        let start = MachineTime::from_ticks(u128::MAX - 683);
        let mut machine = software_modeled_machine_at(start);
        machine.configure_vdp_raster(cursor()).unwrap();
        machine.enable_software_modeled_raster().unwrap();
        let boundary = machine.next_software_modeled_line_boundary().unwrap();
        let plan = plan_advance(
            start,
            start,
            AdvanceConstraints::new(start).with_external_boundary(OwnedBoundary {
                identity: boundary.identity(),
                at: start,
            }),
        )
        .unwrap();

        let vdp_before = machine.vdp().snapshot();
        let cpu_before = machine.bridge().cpu().snapshot();
        let psg_before = machine.psg().snapshot();
        let cursor_before = machine.vdp_raster_cursor();
        let time_before = machine.current_time();

        assert_eq!(
            machine.dispatch_vdp_line_boundary(boundary, plan),
            Err(VdpRasterDispatchError::SoftwareRasterTimeOverflow)
        );
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.bridge().cpu().snapshot(), cpu_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
        assert_eq!(machine.vdp_raster_cursor(), cursor_before);
        assert_eq!(machine.current_time(), time_before);
        assert_eq!(
            machine.next_software_modeled_line_boundary().unwrap(),
            boundary
        );
    }

    #[test]
    fn successive_raster_boundaries_require_strictly_increasing_machine_time() {
        let mut machine = machine();
        machine.configure_vdp_raster(cursor()).unwrap();

        let first = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 0).unwrap();
        machine
            .dispatch_vdp_line_boundary(first, plan(first))
            .unwrap();

        let simultaneous = SmsVdpLineBoundary::new(identity(), MachineTime::ZERO, 0, 1).unwrap();
        let vdp_before = machine.vdp().snapshot();
        let cpu_before = machine.bridge().cpu().snapshot();
        let adapter_before = machine.bridge().adapter().snapshot();
        let psg_before = machine.psg().snapshot();
        let time_before = machine.current_time();

        assert_eq!(
            machine.dispatch_vdp_line_boundary(simultaneous, plan(simultaneous)),
            Err(VdpRasterDispatchError::NonMonotonicBoundaryTime {
                previous: MachineTime::ZERO,
                boundary: MachineTime::ZERO,
            })
        );
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.vdp_raster_cursor().unwrap().next_position(), (0, 1));

        assert!(matches!(
            machine.run_until_vdp_line_boundary(simultaneous, MachineTime::ZERO, 8, |_| None),
            Err(super::SmsVdpBoundaryRunError::Raster(
                VdpRasterDispatchError::NonMonotonicBoundaryTime { .. }
            ))
        ));
        assert_eq!(machine.bridge().cpu().snapshot(), cpu_before);
        assert_eq!(machine.bridge().adapter().snapshot(), adapter_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
        assert_eq!(machine.current_time(), time_before);
    }
}
