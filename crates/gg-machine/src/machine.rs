//! Sega Game Gear machine core driven by CHRONOS as sole temporal authority.
//!
//! Shares Z80 (`sun-z80-core`), `Z80ChronosBridge`, VDP core (`sun-sms-vdp`),
//! PSG (`sun-sms-psg`), memory mappers (`sun-sms-memory`), and `AudioProcessingMode`
//! (ADR-0014), while isolating Game Gear's dedicated `$00..$06` system/stereo I/O,
//! 12-bit 64-byte CRAM palette, and 160×144 LCD viewport.

use std::convert::Infallible;

use sun_audio_policy::AudioProcessingMode;
use sun_bus_core::{
    BusBoundary, CommitError, CommitPlan, EvidenceClass as BusEvidenceClass, WaitSource,
};
use sun_chronos_coordinator::AdvanceConstraints;
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
use sun_device_contracts::{
    DeviceIdentity, DeviceRevision, InterruptAcknowledgeAuthorization,
    InterruptAcknowledgeAuthorizationSelector, IoCommitAuthorization,
    IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection, IoOperationId,
    IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
    IoReadEffectDisposition, IoReadEffectId, IoReadOperationContract, IoReadSampleBoundary,
    PortMatch, ProfileIdentity, SoftwareDeviceModelIdentity,
    resolve_software_compatibility_interrupt_acknowledge_authorization,
    resolve_software_compatibility_io_commit_authorization,
    resolve_software_compatibility_io_read_authorization,
};
use sun_sms_machine::{SmsControllerInput, SmsPsgCaptureSample};
use sun_sms_memory::SmsMemorySnapshot;
use sun_sms_psg::{INPUT_CLOCK_DIVIDER, PsgDigitalOutput, SmsPsg, SmsPsgSnapshotV1};
use sun_sms_vdp::{
    DisplayHeight, SmsVdp, SmsVdpInitialState, SmsVdpSnapshotV3, SpriteLimitMode, VdpPartNumber,
    VdpRegion, VdpRgbScanline, v_counter_value_for_scanline,
};
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_chronos_bridge::{GrantDecision, Z80ChronosBridge, Z80ChronosBridgeSnapshot};
use sun_z80_core::{
    InterruptAcknowledgePhase, IoCyclePhase, M1Phase, MemoryReadPhase, MemoryWritePhase, Z80,
    Z80Action, Z80ArchitecturalState, Z80Registers, Z80TStateInput,
};

use crate::io::{GgRegion, GgSystemRegisters};
use crate::memory::GgMemory;
use crate::video::{GG_LCD_HEIGHT, GgColorRam};

const Z80_OWNER_ID: u64 = 1;
const Z80_INITIAL_GENERATION: u64 = 1;
const TSTATES_PER_SCANLINE: u64 = 228;
const ACTIVE_SCANLINES: u16 = 192;
const TOTAL_NTSC_SCANLINES: u16 = 262;
const MASTER_TICKS_PER_TSTATE: u128 = 3;

/// Nominal NTSC Game Gear frame rate (`3,579,545 / (262 * 228) = 59.922743 Hz`).
pub const GG_NOMINAL_FPS_NUM_DEN: (u64, u64) = (3_579_545, 59_736);
pub const GG_Z80_CLOCK_HZ: u64 = 3_579_545;

/// Lightweight telemetry counters for Game Gear execution.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GgPerformanceCounters {
    pub frames_completed: u64,
    pub scanlines_dispatched: u64,
    pub z80_instructions_completed: u64,
    pub z80_tstates_completed: u64,
    pub psg_input_clocks_advanced: u64,
    pub psg_samples_captured: u64,
}

/// Complete deterministic snapshot of a Game Gear machine (save state / rewind / replay).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GgSnapshotV1 {
    pub bridge: Z80ChronosBridgeSnapshot,
    pub memory: SmsMemorySnapshot,
    pub bios_enabled: bool,
    pub vdp: SmsVdpSnapshotV3,
    pub gg_cram: GgColorRam,
    pub psg: SmsPsgSnapshotV1,
    pub io_regs: GgSystemRegisters,
    pub frame_index: u64,
    pub scanline_index: u16,
    pub latched_vscroll: u8,
    pub controller_input: SmsControllerInput,
    pub counters: GgPerformanceCounters,
}

#[derive(Debug, Clone, Copy)]
struct GgAuthorizations {
    low_even_write: IoCommitAuthorization,
    low_odd_write: IoCommitAuthorization,
    psg_write: IoCommitAuthorization,
    vdp_data_write: IoCommitAuthorization,
    vdp_control_write: IoCommitAuthorization,
    high_noop_write: IoCommitAuthorization,
    gg_sys_read: IoReadAuthorization,
    vdp_vcounter_read: IoReadAuthorization,
    vdp_hcounter_read: IoReadAuthorization,
    vdp_data_read: IoReadAuthorization,
    vdp_status_read: IoReadAuthorization,
    joy_a_read: IoReadAuthorization,
    joy_b_read: IoReadAuthorization,
    intack_im1: InterruptAcknowledgeAuthorization,
}

impl GgAuthorizations {
    fn resolve(owner: u64, generation: u64) -> Result<Self, String> {
        let profile = ProfileIdentity::new("sms1-ntsc-japan", 1, 1)
            .ok_or_else(|| "invalid profile identity".to_owned())?;
        let model = SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1)
            .ok_or_else(|| "invalid software model identity".to_owned())?;
        let hardware =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .ok_or_else(|| "invalid hardware identity".to_owned())?;
        let runtime = IoCommitRuntimeIdentity::new(owner, generation)
            .ok_or_else(|| "invalid runtime identity".to_owned())?;

        let resolve_write =
            |op: &'static str, port: u16, mask: u16| -> Result<IoCommitAuthorization, String> {
                let op_id = IoOperationId::new(op).ok_or_else(|| format!("invalid op {op}"))?;
                let port_match =
                    PortMatch::new(port, mask).ok_or_else(|| "invalid port match".to_owned())?;
                let selector = IoCommitAuthorizationSelector::new(
                    profile,
                    model,
                    hardware,
                    op_id,
                    port_match,
                    IoDirection::Write,
                );
                resolve_software_compatibility_io_commit_authorization(selector, runtime)
                    .map_err(|e| format!("GG write auth failed for {op}: {e:?}"))
            };

        let resolve_read = |op: &'static str,
                            port: u16,
                            mask: u16,
                            stateful: bool,
                            drive: IoReadDriveDisposition|
         -> Result<IoReadAuthorization, String> {
            let op_id = IoOperationId::new(op).ok_or_else(|| format!("invalid op {op}"))?;
            let port_match =
                PortMatch::new(port, mask).ok_or_else(|| "invalid port match".to_owned())?;
            let effect = if stateful {
                IoReadEffectDisposition::StatefulSample {
                    effect: IoReadEffectId::new(op)
                        .ok_or_else(|| format!("invalid effect {op}"))?,
                }
            } else {
                IoReadEffectDisposition::NoStateMutation
            };
            let contract =
                IoReadOperationContract::new(IoReadSampleBoundary::T3Inference, effect, drive);
            let selector = IoReadAuthorizationSelector::new(
                profile, model, hardware, op_id, port_match, contract,
            );
            resolve_software_compatibility_io_read_authorization(selector, runtime)
                .map_err(|e| format!("GG read auth failed for {op}: {e:?}"))
        };

        let intack_op = IoOperationId::new("sms1.vdp.interrupt-acknowledge")
            .ok_or_else(|| "invalid intack op".to_owned())?;
        let intack_selector =
            InterruptAcknowledgeAuthorizationSelector::new(profile, model, hardware, intack_op);
        let intack_im1 = resolve_software_compatibility_interrupt_acknowledge_authorization(
            intack_selector,
            runtime,
        )
        .map_err(|e| format!("GG INTACK auth failed: {e:?}"))?;

        Ok(Self {
            vdp_data_write: resolve_write("sms1.vdp.data-write", 0x0080, 0x00C1)?,
            vdp_control_write: resolve_write("sms1.vdp.control-write", 0x0081, 0x00C1)?,
            psg_write: resolve_write("sms1.psg.data-write", 0x0040, 0x00C0)?,
            low_even_write: resolve_write("sms1.memory-control.ram-and-io-enable", 0x0000, 0x00C1)?,
            low_odd_write: resolve_write("sms1.controller.port-control-write", 0x0001, 0x00C1)?,
            high_noop_write: resolve_write("gg.io.high-port-write-no-effect", 0x00C0, 0x00C0)?,
            gg_sys_read: resolve_read(
                "gg.system.port-read",
                0x0000,
                0x00C0,
                false,
                IoReadDriveDisposition::FullByteDriven,
            )?,
            vdp_vcounter_read: resolve_read(
                "sms1.vdp.v-counter-read",
                0x0040,
                0x00C1,
                false,
                IoReadDriveDisposition::FullByteDriven,
            )?,
            vdp_hcounter_read: resolve_read(
                "gg.vdp.h-counter-read",
                0x0041,
                0x00C1,
                false,
                IoReadDriveDisposition::FullByteDriven,
            )?,
            vdp_data_read: resolve_read(
                "sms1.vdp.data-read",
                0x0080,
                0x00C1,
                true,
                IoReadDriveDisposition::FullByteDriven,
            )?,
            vdp_status_read: resolve_read(
                "sms1.vdp.status-read",
                0x0081,
                0x00C1,
                true,
                IoReadDriveDisposition::SoftwareCompatibilityByte,
            )?,
            joy_a_read: resolve_read(
                "sms1.controller.port-a-read",
                0x00C0,
                0x00C1,
                false,
                IoReadDriveDisposition::FullByteDriven,
            )?,
            joy_b_read: resolve_read(
                "sms1.controller.port-b-read",
                0x00C1,
                0x00C1,
                false,
                IoReadDriveDisposition::FullByteDriven,
            )?,
            intack_im1,
        })
    }
}

/// Complete Sega Game Gear machine driven by CHRONOS.
pub struct GgMachine {
    bridge: Z80ChronosBridge,
    memory: GgMemory,
    vdp: SmsVdp,
    gg_cram: GgColorRam,
    psg: SmsPsg,
    io_regs: GgSystemRegisters,
    auth: GgAuthorizations,
    frame_index: u64,
    scanline_index: u16,
    latched_vscroll: u8,
    controller_input: SmsControllerInput,
    wait_sample_id: u32,
    wait_sample_tx: Option<u64>,
    counters: GgPerformanceCounters,
}

impl GgMachine {
    pub fn new(rom: Vec<u8>, region: GgRegion) -> Result<Self, String> {
        Self::new_with_bios(rom, None, region)
    }

    pub fn new_with_bios(
        rom: Vec<u8>,
        bios: Option<Vec<u8>>,
        region: GgRegion,
    ) -> Result<Self, String> {
        let memory = GgMemory::from_rom_with_bios(rom, bios)?;
        let regs = Z80Registers {
            sp: 0xDFF0,
            ..Z80Registers::default()
        };
        let cpu = Z80::new_with_identity_and_architectural_state(
            regs,
            Z80ArchitecturalState::synthetic_zeroed(),
            Z80_OWNER_ID,
            Z80_INITIAL_GENERATION,
        );
        let adapter = Z80BusAdapter::new(Z80_OWNER_ID, Z80_INITIAL_GENERATION);
        let domain = ClockDomain::new(
            ClockRatio::new(1, 3).expect("valid 1:3 CHRONOS clock ratio"),
            MachineTime::ZERO,
        );
        let bridge = Z80ChronosBridge::new(domain, cpu, adapter);

        // Game Gear 315-5377 shares SMS2 (315-5246) Mode 4 timing/register behavior.
        let mut initial_regs = [0u8; sun_sms_vdp::REGISTER_COUNT];
        initial_regs[0] = 0x06; // Mode 4 enabled
        initial_regs[1] = 0x80; // 16 KiB VRAM
        initial_regs[2] = 0xFF;
        initial_regs[3] = 0xFF;
        initial_regs[4] = 0xFF;
        initial_regs[5] = 0xFF;
        initial_regs[6] = 0xFB;
        initial_regs[10] = 0xFF;

        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: VdpPartNumber::Sms3155246,
            registers: initial_regs,
            vram: Box::new([0; sun_sms_vdp::VRAM_BYTES]),
            cram: [0; sun_sms_vdp::CRAM_BYTES],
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
        })
        .map_err(|e| format!("GG VDP init failed: {e:?}"))?;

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
            noise_clock_model: sun_sms_psg::NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: sun_sms_psg::ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: sun_sms_psg::NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy:
                sun_sms_psg::Tone2NoiseClockPolicy::SmsCompatibilityClampToOne,
        })
        .map_err(|e| format!("GG PSG init failed: {e:?}"))?;

        let auth = GgAuthorizations::resolve(Z80_OWNER_ID, Z80_INITIAL_GENERATION)?;

        Ok(Self {
            bridge,
            memory,
            vdp,
            gg_cram: GgColorRam::new(),
            psg,
            io_regs: GgSystemRegisters::new(region),
            auth,
            frame_index: 0,
            scanline_index: 0,
            latched_vscroll: 0,
            controller_input: SmsControllerInput::default(),
            wait_sample_id: 0,
            wait_sample_tx: None,
            counters: GgPerformanceCounters::default(),
        })
    }

    pub const fn region(&self) -> GgRegion {
        self.io_regs.region
    }

    pub const fn mapper_label(&self) -> &'static str {
        self.memory.mapper_label()
    }

    pub fn system_ram(&self) -> &[u8] {
        self.memory.system_ram()
    }

    pub fn cartridge_sram(&self) -> Option<&[u8]> {
        self.memory.cartridge_sram()
    }

    pub fn load_cartridge_sram(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.memory.load_cartridge_sram(bytes)
    }

    pub const fn frame_index(&self) -> u64 {
        self.frame_index
    }

    pub const fn counters(&self) -> GgPerformanceCounters {
        self.counters
    }

    pub const fn psg_stereo(&self) -> u8 {
        self.io_regs.psg_stereo
    }

    pub fn set_controller_input(&mut self, input: SmsControllerInput) {
        self.controller_input = input;
    }

    /// Set Game Gear physical START button state (`$00` bit 7 active low).
    pub fn set_start_pressed(&mut self, pressed: bool) {
        self.io_regs.start_pressed = pressed;
    }

    pub fn snapshot(&self) -> GgSnapshotV1 {
        GgSnapshotV1 {
            bridge: self.bridge.snapshot(),
            memory: self.memory.snapshot(),
            bios_enabled: self.memory.bios_enabled(),
            vdp: self.vdp.snapshot(),
            gg_cram: self.gg_cram.clone(),
            psg: self.psg.snapshot(),
            io_regs: self.io_regs,
            frame_index: self.frame_index,
            scanline_index: self.scanline_index,
            latched_vscroll: self.latched_vscroll,
            controller_input: self.controller_input,
            counters: self.counters,
        }
    }

    pub fn restore_snapshot(&mut self, snap: &GgSnapshotV1) -> Result<(), String> {
        let restored_bridge = Z80ChronosBridge::restore(snap.bridge)
            .map_err(|e| format!("GG bridge restore failed: {e:?}"))?;
        let mut restored_vdp = self.vdp.clone();
        restored_vdp
            .restore(snap.vdp.clone())
            .map_err(|e| format!("GG VDP restore failed: {e:?}"))?;
        let restored_psg =
            SmsPsg::new(snap.psg).map_err(|e| format!("GG PSG restore failed: {e:?}"))?;
        self.memory.restore_snapshot(&snap.memory)?;
        self.memory.set_bios_enabled(snap.bios_enabled);
        self.bridge = restored_bridge;
        self.vdp = restored_vdp;
        self.gg_cram = snap.gg_cram.clone();
        self.psg = restored_psg;
        self.io_regs = snap.io_regs;
        self.frame_index = snap.frame_index;
        self.scanline_index = snap.scanline_index;
        self.latched_vscroll = snap.latched_vscroll;
        self.controller_input = snap.controller_input;
        self.wait_sample_id = 0;
        self.wait_sample_tx = None;
        self.counters = snap.counters;
        Ok(())
    }

    /// Execute one complete Game Gear NTSC frame (262 scanlines) driven by CHRONOS.
    ///
    /// Returns the 144 visible LCD scanlines (`y = 24..168`, `pixels[0..160]`) when
    /// `render_video` is `true`.
    pub fn step_frame(
        &mut self,
        audio_policy: AudioProcessingMode,
        sprite_limit_mode: SpriteLimitMode,
        render_video: bool,
        psg_capture: &mut Vec<SmsPsgCaptureSample>,
    ) -> Result<Option<Box<[VdpRgbScanline]>>, String> {
        let mut rendered_lines = if render_video {
            Some(Vec::with_capacity(GG_LCD_HEIGHT))
        } else {
            None
        };

        self.latched_vscroll = self.vdp.register(9).unwrap_or(0);

        for line in 0..TOTAL_NTSC_SCANLINES {
            self.scanline_index = line;
            self.run_scanline_tstates(TSTATES_PER_SCANLINE, audio_policy, psg_capture)?;
            self.counters.scanlines_dispatched =
                self.counters.scanlines_dispatched.saturating_add(1);

            if line < ACTIVE_SCANLINES {
                let maybe_rgb = self.gg_cram.render_scanline(
                    &mut self.vdp,
                    line,
                    self.latched_vscroll,
                    sprite_limit_mode,
                );
                if let (Some(lines), Some(rgb)) = (rendered_lines.as_mut(), maybe_rgb) {
                    lines.push(rgb);
                }
            }

            let _event = self.vdp.on_scanline_boundary(line, DisplayHeight::Lines192);
            self.refresh_vdp_interrupt_line();
        }

        self.frame_index = self.frame_index.saturating_add(1);
        self.scanline_index = 0;
        self.counters.frames_completed = self.counters.frames_completed.saturating_add(1);
        Ok(rendered_lines.map(Vec::into_boxed_slice))
    }

    #[inline]
    fn refresh_vdp_interrupt_line(&mut self) {
        self.bridge
            .set_interrupt_lines(self.vdp.irq_line_asserted(), false);
    }

    fn run_scanline_tstates(
        &mut self,
        tstates_to_run: u64,
        audio_policy: AudioProcessingMode,
        psg_capture: &mut Vec<SmsPsgCaptureSample>,
    ) -> Result<(), String> {
        let advance_psg = audio_policy == AudioProcessingMode::Enabled;
        let target_ticks = self
            .bridge
            .current_time()
            .ticks()
            .saturating_add(u128::from(tstates_to_run) * MASTER_TICKS_PER_TSTATE);
        let constraints = AdvanceConstraints::new(MachineTime::from_ticks(target_ticks));
        let mut completed = 0_u64;

        while completed < tstates_to_run {
            let action = match self.bridge.cpu().next_action() {
                Ok(action) => action,
                Err(_) => {
                    self.bridge
                        .begin_instruction()
                        .map_err(|e| format!("GG begin_instruction: {e:?}"))?;
                    continue;
                }
            };

            if matches!(action, Z80Action::InstructionBoundary { .. }) {
                self.bridge
                    .acknowledge_instruction_boundary()
                    .map_err(|e| format!("GG ack boundary: {e:?}"))?;
                self.counters.z80_instructions_completed =
                    self.counters.z80_instructions_completed.saturating_add(1);
                continue;
            }

            let remaining = tstates_to_run - completed;
            if let Some(fast_tstates) =
                self.try_fast_m_cycle(action, remaining, constraints, advance_psg, psg_capture)?
            {
                completed += fast_tstates;
                continue;
            }

            self.step_single_tstate(action, constraints, advance_psg, psg_capture)?;
            completed += 1;
        }
        Ok(())
    }

    fn try_fast_m_cycle(
        &mut self,
        action: Z80Action,
        remaining: u64,
        constraints: AdvanceConstraints,
        advance_psg: bool,
        psg_capture: &mut Vec<SmsPsgCaptureSample>,
    ) -> Result<Option<u64>, String> {
        enum FastOp {
            M1 {
                tx: u64,
                addr: u16,
                opcode: u8,
            },
            MemRead {
                tx: u64,
                addr: u16,
                val: u8,
            },
            MemWrite {
                tx: u64,
                addr: u16,
                data: u8,
                effect_id: u64,
            },
            VdpIoWrite {
                tx: u64,
                port: u16,
                data: u8,
                effect_id: u64,
                is_control: bool,
            },
        }

        let candidate = match action {
            Z80Action::M1(pins) if pins.phase == M1Phase::T1 && remaining >= 4 => Some((
                4_u8,
                FastOp::M1 {
                    tx: pins.transaction_id,
                    addr: pins.address,
                    opcode: self.memory.read(pins.address),
                },
            )),
            Z80Action::MemoryRead(pins)
                if pins.phase == MemoryReadPhase::T1
                    && remaining >= 3
                    && self.bridge.cpu().is_three_tstate_memory_read_t1() =>
            {
                Some((
                    3_u8,
                    FastOp::MemRead {
                        tx: pins.transaction_id,
                        addr: pins.address,
                        val: self.memory.read(pins.address),
                    },
                ))
            }
            Z80Action::MemoryWrite(pins)
                if pins.phase == MemoryWritePhase::T1 && remaining >= 3 =>
            {
                pins.transaction_id.checked_add(1).map(|effect_id| {
                    (
                        3_u8,
                        FastOp::MemWrite {
                            tx: pins.transaction_id,
                            addr: pins.address,
                            data: pins.data,
                            effect_id,
                        },
                    )
                })
            }
            Z80Action::IoWrite(pins)
                if pins.phase == IoCyclePhase::T1
                    && remaining >= 4
                    && ((pins.port_address as u8) & 0xC0) == 0x80 =>
            {
                pins.transaction_id.checked_add(1).map(|effect_id| {
                    (
                        4_u8,
                        FastOp::VdpIoWrite {
                            tx: pins.transaction_id,
                            port: pins.port_address,
                            data: pins.data,
                            effect_id,
                            is_control: (pins.port_address & 1) != 0,
                        },
                    )
                })
            }
            _ => None,
        };

        let Some((cycle_tstates, op)) = candidate else {
            return Ok(None);
        };

        let mut psg_after = self.psg;
        let phase_before = self.psg.input_divider_phase();
        let mut capture_sample_clock: Option<u128> = None;
        let mut capture_output: Option<PsgDigitalOutput> = None;

        let pre_capture_time = if advance_psg
            && u16::from(phase_before) + u16::from(cycle_tstates) >= u16::from(INPUT_CLOCK_DIVIDER)
        {
            let delta = u128::from(INPUT_CLOCK_DIVIDER.saturating_sub(phase_before));
            Some(
                self.bridge
                    .edge_time_after_tstates(delta)
                    .map_err(|e| format!("GG edge_time: {e:?}"))?,
            )
        } else {
            None
        };

        let preflight = |cycles: u128| -> Result<(), ()> {
            if !advance_psg {
                return Ok(());
            }
            let mut out_buf = [PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            }; 1];
            match psg_after.advance_input_clocks_into(cycles, &mut out_buf) {
                Ok(report) => {
                    if report.internal_ticks == 1 {
                        capture_sample_clock =
                            Some(u128::from(INPUT_CLOCK_DIVIDER.saturating_sub(phase_before)));
                        capture_output = Some(out_buf[0]);
                    } else if report.internal_ticks > 1 {
                        return Err(());
                    }
                    Ok(())
                }
                Err(_) => Err(()),
            }
        };

        let exec_res = match op {
            FastOp::M1 { tx, addr, opcode } => self
                .bridge
                .try_execute_uninterrupted_m1(
                    tx,
                    addr,
                    WaitSource::SoftwareProfile,
                    opcode,
                    constraints,
                    preflight,
                )
                .map_err(|e| format!("GG fast M1: {e:?}"))?,
            FastOp::MemRead { tx, addr, val } => self
                .bridge
                .try_execute_uninterrupted_memory_read(
                    tx,
                    addr,
                    WaitSource::SoftwareProfile,
                    val,
                    constraints,
                    preflight,
                )
                .map_err(|e| format!("GG fast MemRead: {e:?}"))?,
            FastOp::MemWrite {
                tx,
                addr,
                data,
                effect_id,
            } => {
                let mem = &mut self.memory;
                self.bridge
                    .try_execute_uninterrupted_memory_write_infallible(
                        tx,
                        addr,
                        data,
                        effect_id,
                        WaitSource::SoftwareProfile,
                        constraints,
                        preflight,
                        || mem.write(addr, data),
                    )
                    .map_err(|e| format!("GG fast MemWrite: {e:?}"))?
            }
            FastOp::VdpIoWrite {
                tx,
                port,
                data,
                effect_id,
                is_control,
            } => {
                let vdp = &mut self.vdp;
                let gg_cram = &mut self.gg_cram;
                let auth = if is_control {
                    self.auth.vdp_control_write
                } else {
                    self.auth.vdp_data_write
                };
                let res = self
                    .bridge
                    .try_execute_uninterrupted_io_write_infallible(
                        tx,
                        port,
                        data,
                        effect_id,
                        CommitPlan {
                            marker_id: 0,
                            boundary: BusBoundary::IoWriteOperationCompletion,
                            evidence: BusEvidenceClass::Observation,
                            authorization: Some(auth),
                        },
                        WaitSource::SoftwareProfile,
                        constraints,
                        preflight,
                        || {
                            if is_control {
                                let _ = vdp.write_control_port(data);
                            } else {
                                let effect = vdp.write_data_port(data);
                                gg_cram.on_vdp_data_write(effect);
                            }
                        },
                    )
                    .map_err(|e| format!("GG fast VdpIoWrite: {e:?}"))?;
                if matches!(res, Ok(true)) && is_control {
                    self.refresh_vdp_interrupt_line();
                }
                res
            }
        };

        match exec_res {
            Ok(true) => {
                if advance_psg {
                    self.psg = psg_after;
                    self.counters.psg_input_clocks_advanced = self
                        .counters
                        .psg_input_clocks_advanced
                        .saturating_add(u64::from(cycle_tstates));
                    if let (Some(_), Some(out), Some(at)) =
                        (capture_sample_clock, capture_output, pre_capture_time)
                    {
                        psg_capture.push(SmsPsgCaptureSample {
                            at,
                            output: out,
                            fm_output: None,
                            fm_audio_control: self.io_regs.psg_stereo,
                        });
                        self.counters.psg_samples_captured =
                            self.counters.psg_samples_captured.saturating_add(1);
                    }
                }
                self.counters.z80_tstates_completed = self
                    .counters
                    .z80_tstates_completed
                    .saturating_add(u64::from(cycle_tstates));
                Ok(Some(u64::from(cycle_tstates)))
            }
            Ok(false) | Err(()) => Ok(None),
        }
    }

    fn step_single_tstate(
        &mut self,
        action: Z80Action,
        constraints: AdvanceConstraints,
        advance_psg: bool,
        psg_capture: &mut Vec<SmsPsgCaptureSample>,
    ) -> Result<(), String> {
        let tx_id = match action {
            Z80Action::M1(p) => Some(p.transaction_id),
            Z80Action::MemoryRead(p) => Some(p.transaction_id),
            Z80Action::MemoryWrite(p) => Some(p.transaction_id),
            Z80Action::IoRead(p) => Some(p.transaction_id),
            Z80Action::IoWrite(p) => Some(p.transaction_id),
            Z80Action::InterruptAcknowledge(p) => Some(p.transaction_id),
            _ => None,
        };

        let io_write_commit_plan = match action {
            Z80Action::IoWrite(p) if p.phase == IoCyclePhase::T1 => {
                let low = p.port_address as u8;
                let auth = match low & 0xC0 {
                    0x00 => {
                        if (low & 1) == 0 {
                            self.auth.low_even_write
                        } else {
                            self.auth.low_odd_write
                        }
                    }
                    0x40 => self.auth.psg_write,
                    0x80 => {
                        if (low & 1) == 0 {
                            self.auth.vdp_data_write
                        } else {
                            self.auth.vdp_control_write
                        }
                    }
                    _ => self.auth.high_noop_write,
                };
                Some(CommitPlan {
                    marker_id: 0,
                    boundary: BusBoundary::IoWriteOperationCompletion,
                    evidence: BusEvidenceClass::Observation,
                    authorization: Some(auth),
                })
            }
            _ => None,
        };

        let io_read_authorization = match action {
            Z80Action::IoRead(p) => {
                let low = p.port_address as u8;
                Some(if (low & 0xC0) == 0x00 {
                    self.auth.gg_sys_read
                } else {
                    match low & 0xC1 {
                        0x40 => self.auth.vdp_vcounter_read,
                        0x41 => self.auth.vdp_hcounter_read,
                        0x80 => self.auth.vdp_data_read,
                        0x81 => self.auth.vdp_status_read,
                        0xC0 => self.auth.joy_a_read,
                        0xC1 => self.auth.joy_b_read,
                        _ => self.auth.joy_a_read,
                    }
                })
            }
            _ => None,
        };

        let interrupt_ack_authorization = match action {
            Z80Action::InterruptAcknowledge(p) if p.phase == InterruptAcknowledgePhase::T1 => {
                Some(self.auth.intack_im1)
            }
            Z80Action::InterruptAcknowledge(_) => Some(self.auth.intack_im1),
            _ => None,
        };

        let wait_required = match action {
            Z80Action::M1(p) => p.wait_sample,
            Z80Action::MemoryRead(p) => p.wait_sample,
            Z80Action::MemoryWrite(p) => p.wait_sample,
            Z80Action::IoRead(p) => p.wait_sample,
            Z80Action::IoWrite(p) => p.wait_sample,
            Z80Action::InterruptAcknowledge(p) => p.wait_sample,
            _ => false,
        };

        let mut psg_after = self.psg;
        let mut psg_sample_out: Option<PsgDigitalOutput> = None;
        let decision = self
            .bridge
            .grant_next_tstate_with_device_authorizations_and_preflight(
                constraints,
                io_write_commit_plan,
                io_read_authorization,
                interrupt_ack_authorization,
                |cycles| -> Result<(), String> {
                    if advance_psg && cycles == 1 {
                        let mut out_buf = [PsgDigitalOutput {
                            channel_logic_levels: [false; 4],
                            attenuation: [0; 4],
                        }; 1];
                        if let Ok(report) = psg_after.advance_input_clocks_into(1, &mut out_buf)
                            && report.internal_ticks > 0
                        {
                            psg_sample_out = Some(out_buf[0]);
                        }
                    }
                    Ok(())
                },
            )
            .map_err(|e| format!("GG grant_tstate: {e:?}"))?
            .map_err(|e| format!("GG preflight: {e}"))?;

        let grant = match decision {
            GrantDecision::Granted(g) => g,
            other => return Err(format!("GG unexpected grant decision: {other:?}")),
        };

        if advance_psg {
            self.counters.psg_input_clocks_advanced =
                self.counters.psg_input_clocks_advanced.saturating_add(1);
            if let Some(out) = psg_sample_out {
                psg_capture.push(SmsPsgCaptureSample {
                    at: grant.at(),
                    output: out,
                    fm_output: None,
                    fm_audio_control: self.io_regs.psg_stereo,
                });
                self.counters.psg_samples_captured =
                    self.counters.psg_samples_captured.saturating_add(1);
            }
        }

        let mut input = Z80TStateInput::default();
        if wait_required {
            let sid = if self.wait_sample_tx == tx_id {
                self.wait_sample_id
            } else {
                self.wait_sample_tx = tx_id;
                self.wait_sample_id = 0;
                0
            };
            self.wait_sample_id = sid.saturating_add(1);
            let obs = self
                .bridge
                .record_wait_sample(grant, sid, WaitSource::SoftwareProfile, false)
                .map_err(|e| format!("GG wait sample: {e:?}"))?;
            input.wait_observation = Some(obs);
        }

        match action {
            Z80Action::M1(p) if p.opcode_sample => {
                let val = self.memory.read(p.address);
                input.opcode_sample = Some(
                    self.bridge
                        .sample_read(grant, val)
                        .map_err(|e| format!("GG M1 sample: {e:?}"))?,
                );
            }
            Z80Action::MemoryRead(p) if p.data_sample => {
                let val = self.memory.read(p.address);
                input.memory_sample = Some(
                    self.bridge
                        .sample_read(grant, val)
                        .map_err(|e| format!("GG MemRead sample: {e:?}"))?,
                );
            }
            Z80Action::MemoryWrite(p) if p.commit_boundary => {
                let effect_id = p.transaction_id.wrapping_add(1);
                let mem = &mut self.memory;
                let receipt = self
                    .bridge
                    .commit_write_infallible(grant, effect_id, || {
                        mem.write(p.address, p.data);
                    })
                    .map_err(|e| format!("GG MemWrite: {e:?}"))?;
                input.memory_commit = Some(receipt);
            }
            Z80Action::IoRead(p) if p.data_sample => {
                let low = p.port_address as u8;
                let sample = if let Some(gg_val) = self.io_regs.read_port(low) {
                    self.bridge
                        .sample_read(grant, gg_val)
                        .map_err(|e| format!("GG sys port read: {e:?}"))?
                } else {
                    match low & 0xC1 {
                        0x40 => {
                            let vc = v_counter_value_for_scanline(
                                VdpRegion::Ntsc,
                                DisplayHeight::Lines192,
                                self.scanline_index,
                            )
                            .unwrap_or(self.scanline_index as u8);
                            self.bridge
                                .sample_read(grant, vc)
                                .map_err(|e| format!("GG VCounter read: {e:?}"))?
                        }
                        0x41 => {
                            // Approximate HCounter from current T-state modulo scanline length.
                            let hc = ((self.counters.z80_tstates_completed % TSTATES_PER_SCANLINE)
                                as u8)
                                .wrapping_mul(1);
                            self.bridge
                                .sample_read(grant, hc)
                                .map_err(|e| format!("GG HCounter read: {e:?}"))?
                        }
                        0x80 => {
                            let mut vdp_candidate = self.vdp.clone();
                            let s = self
                                .bridge
                                .sample_read_staged(
                                    grant,
                                    &mut vdp_candidate,
                                    0xD002,
                                    |candidate| {
                                        Ok::<u64, Infallible>(u64::from(candidate.read_data_port()))
                                    },
                                )
                                .map_err(|e: CommitError<Infallible>| {
                                    format!("GG VDP data read: {e:?}")
                                })?;
                            self.vdp = vdp_candidate;
                            s
                        }
                        0x81 => {
                            let mut stage = self.vdp.status_read_stage();
                            let s = self
                                .bridge
                                .sample_read_staged(grant, &mut stage, 0xD003, |candidate| {
                                    Ok::<u64, Infallible>(u64::from(
                                        candidate.read_status_port().software_compatibility_value,
                                    ))
                                })
                                .map_err(|e: CommitError<Infallible>| {
                                    format!("GG VDP status read: {e:?}")
                                })?;
                            self.vdp.apply_status_read_stage(stage);
                            self.refresh_vdp_interrupt_line();
                            s
                        }
                        0xC0 => self
                            .bridge
                            .sample_read(grant, self.controller_input.port_dc_value())
                            .map_err(|e| format!("GG joy A read: {e:?}"))?,
                        0xC1 => self
                            .bridge
                            .sample_read(grant, self.controller_input.port_dd_value())
                            .map_err(|e| format!("GG joy B read: {e:?}"))?,
                        _ => self
                            .bridge
                            .sample_read(grant, 0xFF)
                            .map_err(|e| format!("GG open bus read: {e:?}"))?,
                    }
                };
                input.io_sample = Some(sample);
            }
            Z80Action::IoWrite(p) if p.device_commit_pending => {
                let effect_id = p.transaction_id.wrapping_add(1);
                let low = p.port_address as u8;
                let data = p.data;
                let receipt = if low <= 0x06 {
                    let io_regs = &mut self.io_regs;
                    self.bridge
                        .commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                io_regs.write_port(low, data);
                                Ok::<(), Infallible>(())
                            },
                        )
                        .map_err(|e| format!("GG sys port write: {e:?}"))?
                } else {
                    match low & 0xC0 {
                        0x00 => {
                            let is_mem_ctrl = (low & 1) == 0;
                            let mem = &mut self.memory;
                            self.bridge
                                .commit_io_write(
                                    grant,
                                    BusBoundary::IoWriteOperationCompletion,
                                    effect_id,
                                    || {
                                        if is_mem_ctrl {
                                            mem.write_memory_control_port(data);
                                        }
                                        Ok::<(), Infallible>(())
                                    },
                                )
                                .map_err(|e| format!("GG low port write: {e:?}"))?
                        }
                        0x40 => self
                            .bridge
                            .commit_io_write(
                                grant,
                                BusBoundary::IoWriteOperationCompletion,
                                effect_id,
                                || {
                                    if advance_psg {
                                        let _ = psg_after.write_data(data);
                                    }
                                    Ok::<(), Infallible>(())
                                },
                            )
                            .map_err(|e| format!("GG PSG write: {e:?}"))?,
                        0x80 => {
                            let is_ctrl = (low & 1) != 0;
                            let vdp = &mut self.vdp;
                            let gg_cram = &mut self.gg_cram;
                            let r = self
                                .bridge
                                .commit_io_write(
                                    grant,
                                    BusBoundary::IoWriteOperationCompletion,
                                    effect_id,
                                    || {
                                        if is_ctrl {
                                            let _ = vdp.write_control_port(data);
                                        } else {
                                            let effect = vdp.write_data_port(data);
                                            gg_cram.on_vdp_data_write(effect);
                                        }
                                        Ok::<(), Infallible>(())
                                    },
                                )
                                .map_err(|e| format!("GG VDP write: {e:?}"))?;
                            if is_ctrl {
                                self.refresh_vdp_interrupt_line();
                            }
                            r
                        }
                        _ => self
                            .bridge
                            .commit_io_write(
                                grant,
                                BusBoundary::IoWriteOperationCompletion,
                                effect_id,
                                || Ok::<(), Infallible>(()),
                            )
                            .map_err(|e| format!("GG noop I/O write: {e:?}"))?,
                    }
                };
                input.io_commit = Some(receipt);
            }
            Z80Action::InterruptAcknowledge(p) if p.vector_sample => {
                input.io_sample = Some(
                    self.bridge
                        .sample_read(grant, 0xFF)
                        .map_err(|e| format!("GG INTACK sample: {e:?}"))?,
                );
            }
            _ => {}
        }

        self.bridge
            .complete_grant(grant, input)
            .map_err(|e| format!("GG complete_grant: {e:?}"))?;
        if advance_psg {
            self.psg = psg_after;
        }
        self.counters.z80_tstates_completed = self.counters.z80_tstates_completed.saturating_add(1);
        Ok(())
    }
}
