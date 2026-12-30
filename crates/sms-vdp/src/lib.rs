#![forbid(unsafe_code)]

//! SMS1 VDP device-state core.
//!
//! This crate deliberately does not own time. The machine/temporal owner supplies
//! line-boundary notifications and performs all bus sampling and commit timing.

use core::fmt;

mod mode;
mod palette;
mod render;
pub(crate) use mode::{VdpMode4Selection, mode4_selection};
pub use palette::{Sms1RgbColor, sms1_cram_color_to_rgb, sms1_cram_palette_to_rgb};
pub use render::{
    SpriteLimitMode, VDP_MODE4_STATIC_FRAME_LINES, VDP_RGBA8_FRAME_BYTES, VDP_SCANLINE_WIDTH,
    VdpBackgroundScanline, VdpComposedScanline, VdpMode4StaticFrame, VdpRenderBlockReason,
    VdpRenderError, VdpRgbScanline, VdpRgbStaticFrame, VdpRgba8BufferError, VdpSpriteScanline,
    compose_mode4_scanline,
};

pub const VRAM_BYTES: usize = 0x4000;
pub const CRAM_BYTES: usize = 32;
pub const REGISTER_COUNT: usize = 11;
pub const VRAM_ADDRESS_MASK: u16 = 0x3FFF;
pub const SMS_VDP_PORT_WINDOW: u8 = 0x80;
pub const SMS_VDP_PORT_MASK: u8 = 0xC0;
/// Logical mask of documented status flags (bits 7–5).
/// The separate SMS1 software-compatibility byte may carry the first overflow
/// SAT index in bits 4–0; neither value establishes physical bus-drive ownership.
pub const STATUS_KNOWN_MASK: u8 = 0xE0;
pub const VDP_SNAPSHOT_VERSION: u16 = 3;

/// Silicon part number that identifies the SMS VDP implementation target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpPartNumber {
    Sms3155124,
    Sms3155246,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpError {
    InvalidAddress(u16),
    InvalidCode(u8),
    InvalidSnapshotVersion(u16),
    InvalidSpriteOverflowIndex(u8),
    UnsupportedPartNumber(VdpPartNumber),
    IncompatibleSnapshotPartNumber {
        device: VdpPartNumber,
        snapshot: VdpPartNumber,
    },
}

impl fmt::Display for VdpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VdpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayHeight {
    Lines192,
    Lines224,
    Lines240,
}

impl DisplayHeight {
    pub const fn lines(self) -> u16 {
        match self {
            Self::Lines192 => 192,
            Self::Lines224 => 224,
            Self::Lines240 => 240,
        }
    }
}

/// Television standard used by the documented SMS VCounter sequence.
///
/// PAL-M is intentionally not represented: its board-specific timing profile
/// remains UNKNOWN in SUN V2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpRegion {
    Ntsc,
    Pal,
}

impl VdpRegion {
    pub const fn frame_lines(self) -> u16 {
        match self {
            Self::Ntsc => 262,
            Self::Pal => 313,
        }
    }
}

/// Failure to map an explicitly supplied display-line index to the documented
/// SMS VCounter sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpCounterError {
    UnsupportedRegionMode {
        region: VdpRegion,
        display_height: DisplayHeight,
    },
    ScanlineOutOfRange {
        display_line_index: u16,
        frame_lines: u16,
    },
}

impl fmt::Display for VdpCounterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VdpCounterError {}

/// Return the documented SMS VCounter value for a caller-supplied display line.
///
/// `display_line_index` is counted from the first displayed line (index 0)
/// through the complete frame, including vertical blanking. This is a pure
/// sequence mapping: it does not advance time, establish the current line,
/// model HCounter/TH latching, or infer a reset phase. The caller must provide
/// the line index and region explicitly.
///
/// The sequence is based on the SMS Power Scanline Counter reference and is
/// classified as OBSERVATION. NTSC 240-line mode is rejected because the
/// reference says it does not produce valid output and its listed sequence is
/// not a 262-line frame. PAL-M is not represented.
pub fn v_counter_value_for_scanline(
    region: VdpRegion,
    display_height: DisplayHeight,
    display_line_index: u16,
) -> Result<u8, VdpCounterError> {
    let frame_lines = region.frame_lines();
    if display_line_index >= frame_lines {
        return Err(VdpCounterError::ScanlineOutOfRange {
            display_line_index,
            frame_lines,
        });
    }

    let value = match (region, display_height) {
        (VdpRegion::Ntsc, DisplayHeight::Lines192) => {
            if display_line_index <= 218 {
                display_line_index
            } else {
                0xD5 + (display_line_index - 219)
            }
        }
        (VdpRegion::Ntsc, DisplayHeight::Lines224) => {
            if display_line_index <= 234 {
                display_line_index
            } else {
                0xE5 + (display_line_index - 235)
            }
        }
        (VdpRegion::Ntsc, DisplayHeight::Lines240) => {
            return Err(VdpCounterError::UnsupportedRegionMode {
                region,
                display_height,
            });
        }
        (VdpRegion::Pal, DisplayHeight::Lines192) => {
            if display_line_index <= 242 {
                display_line_index
            } else {
                0xBA + (display_line_index - 243)
            }
        }
        (VdpRegion::Pal, DisplayHeight::Lines224) => match display_line_index {
            0..=255 => display_line_index,
            256..=258 => display_line_index - 256,
            _ => 0xCA + (display_line_index - 259),
        },
        (VdpRegion::Pal, DisplayHeight::Lines240) => match display_line_index {
            0..=255 => display_line_index,
            256..=266 => display_line_index - 256,
            _ => 0xD2 + (display_line_index - 267),
        },
    };

    Ok(value as u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpPort {
    Data,
    Control,
}

/// Decode SMS VDP ports from the low byte of the Z80 I/O address.
///
/// The documented decode uses A7, A6 and A0: A7=1, A6=0 selects the VDP;
/// A0 selects data (0) or control/status (1). Other address bits are ignored.
pub const fn decode_vdp_port(port_address: u16) -> Option<VdpPort> {
    let low = port_address.to_le_bytes()[0];
    if low & SMS_VDP_PORT_MASK != SMS_VDP_PORT_WINDOW {
        None
    } else if low & 0x01 == 0 {
        Some(VdpPort::Data)
    } else {
        Some(VdpPort::Control)
    }
}

/// Explicit initial device state. No hardware power-on defaults are inferred.
#[derive(Debug)]
pub struct SmsVdpInitialState {
    pub part_number: VdpPartNumber,
    pub registers: [u8; REGISTER_COUNT],
    pub vram: Box<[u8; VRAM_BYTES]>,
    pub cram: [u8; CRAM_BYTES],
    pub address: u16,
    pub code: u8,
    pub read_buffer: u8,
    pub control_pending: bool,
    pub first_control_byte: u8,
    pub frame_interrupt_pending: bool,
    pub line_interrupt_pending: bool,
    pub sprite_overflow: bool,
    pub sprite_collision: bool,
    pub line_counter: u8,
}

/// Complete in-memory SMS1 VDP device-state snapshot.
///
/// This typed snapshot is local to the VDP core. It is not a serialized byte
/// codec, machine-wide snapshot, bus-effect ledger, or guarantee that external
/// side effects can be rolled back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsVdpSnapshotV3 {
    pub schema_version: u16,
    pub part_number: VdpPartNumber,
    pub registers: [u8; REGISTER_COUNT],
    pub vram: Box<[u8; VRAM_BYTES]>,
    pub cram: [u8; CRAM_BYTES],
    pub address: u16,
    pub code: u8,
    pub read_buffer: u8,
    pub control_pending: bool,
    pub first_control_byte: u8,
    pub frame_interrupt_pending: bool,
    pub line_interrupt_pending: bool,
    pub sprite_overflow: bool,
    pub sprite_overflow_index: u8,
    pub sprite_collision: bool,
    pub line_counter: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VdpStatusRead {
    /// Status flags with only documented bits semantically defined.
    pub value: u8,
    /// Complete V1-compatible software result; this is not an electrical drive mask.
    pub software_compatibility_value: u8,
    /// Logical known-bit mask, not an electrical bus-drive mask.
    pub known_mask: u8,
}

/// Small staged state for the destructive status-port read. It intentionally
/// excludes VRAM/CRAM so an IoRead sample does not clone the 16 KiB VDP memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsVdpStatusReadStage {
    frame_interrupt_pending: bool,
    line_interrupt_pending: bool,
    sprite_overflow: bool,
    sprite_overflow_index: u8,
    sprite_collision: bool,
    control_pending: bool,
}

impl SmsVdpStatusReadStage {
    pub fn read_status_port(&mut self) -> VdpStatusRead {
        let value = (u8::from(self.frame_interrupt_pending) << 7)
            | (u8::from(self.sprite_overflow) << 6)
            | (u8::from(self.sprite_collision) << 5);
        let software_compatibility_value = value
            | if self.sprite_overflow {
                self.sprite_overflow_index & 0x1F
            } else {
                0
            };
        self.frame_interrupt_pending = false;
        self.line_interrupt_pending = false;
        self.sprite_overflow = false;
        self.sprite_overflow_index = 0;
        self.sprite_collision = false;
        self.control_pending = false;
        VdpStatusRead {
            value,
            software_compatibility_value,
            known_mask: STATUS_KNOWN_MASK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpReadValue {
    Data(u8),
    Status(VdpStatusRead),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpDataTarget {
    Vram,
    Cram,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VdpDataWriteEffect {
    pub target: VdpDataTarget,
    pub address: u16,
    pub bus_value: u8,
    pub stored_value: u8,
    pub next_address: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpControlEffect {
    FirstByteLatched {
        address: u16,
    },
    VramReadAddressSet {
        address: u16,
        prefetched: u8,
        next_address: u16,
    },
    VramWriteAddressSet {
        address: u16,
    },
    RegisterWritten {
        index: u8,
        value: u8,
        address: u16,
    },
    UnsupportedRegister {
        index: u8,
        address: u16,
    },
    CramWriteAddressSet {
        address: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VdpWriteEffect {
    Data(VdpDataWriteEffect),
    Control(VdpControlEffect),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VdpLineEvent {
    pub line_interrupt_raised: bool,
    pub frame_interrupt_raised: bool,
    pub irq_line_asserted: bool,
}

/// Device-state model for the SMS1/315-5124 two-port VDP interface.
///
/// No method in this type advances time. The scanline transition method consumes a
/// caller-owned line boundary; its horizontal phase is intentionally absent.
#[derive(Debug, Clone)]
pub struct SmsVdp {
    part_number: VdpPartNumber,
    registers: [u8; REGISTER_COUNT],
    vram: Box<[u8; VRAM_BYTES]>,
    cram: [u8; CRAM_BYTES],
    address: u16,
    code: u8,
    read_buffer: u8,
    control_pending: bool,
    first_control_byte: u8,
    frame_interrupt_pending: bool,
    line_interrupt_pending: bool,
    sprite_overflow: bool,
    sprite_overflow_index: u8,
    sprite_collision: bool,
    line_counter: u8,
}

impl SmsVdp {
    pub fn new(initial: SmsVdpInitialState) -> Result<Self, VdpError> {
        validate_address_and_code(initial.address, initial.code)?;

        Ok(Self {
            part_number: initial.part_number,
            registers: initial.registers,
            vram: initial.vram,
            cram: initial.cram,
            address: initial.address,
            code: initial.code,
            read_buffer: initial.read_buffer,
            control_pending: initial.control_pending,
            first_control_byte: initial.first_control_byte,
            frame_interrupt_pending: initial.frame_interrupt_pending,
            line_interrupt_pending: initial.line_interrupt_pending,
            sprite_overflow: initial.sprite_overflow,
            sprite_overflow_index: 0,
            sprite_collision: initial.sprite_collision,
            line_counter: initial.line_counter,
        })
    }

    /// Return the active Mode 4 display height decoded from R0/R1 for this VDP part.
    pub fn active_display_height(&self) -> DisplayHeight {
        match mode4_selection(self.part_number, self.registers[0], self.registers[1]) {
            VdpMode4Selection::Mode4(height) => height,
            VdpMode4Selection::NotMode4 | VdpMode4Selection::InvalidTextMode => {
                DisplayHeight::Lines192
            }
        }
    }

    /// Capture every mutable field owned by this VDP device core.
    ///
    /// The snapshot is an in-memory value. No clock, scheduler, renderer,
    /// external bus effect, or machine-level transaction state is included.
    pub fn snapshot(&self) -> SmsVdpSnapshotV3 {
        SmsVdpSnapshotV3 {
            schema_version: VDP_SNAPSHOT_VERSION,
            part_number: self.part_number,
            registers: self.registers,
            vram: self.vram.clone(),
            cram: self.cram,
            address: self.address,
            code: self.code,
            read_buffer: self.read_buffer,
            control_pending: self.control_pending,
            first_control_byte: self.first_control_byte,
            frame_interrupt_pending: self.frame_interrupt_pending,
            line_interrupt_pending: self.line_interrupt_pending,
            sprite_overflow: self.sprite_overflow,
            sprite_overflow_index: self.sprite_overflow_index,
            sprite_collision: self.sprite_collision,
            line_counter: self.line_counter,
        }
    }

    /// Restore a complete local VDP snapshot.
    ///
    /// Validation is performed before mutation, so an invalid version/address/
    /// command code leaves the current device state unchanged.
    pub fn restore(&mut self, snapshot: SmsVdpSnapshotV3) -> Result<(), VdpError> {
        if snapshot.schema_version != VDP_SNAPSHOT_VERSION {
            return Err(VdpError::InvalidSnapshotVersion(snapshot.schema_version));
        }
        if snapshot.part_number != self.part_number {
            return Err(VdpError::IncompatibleSnapshotPartNumber {
                device: self.part_number,
                snapshot: snapshot.part_number,
            });
        }
        validate_address_and_code(snapshot.address, snapshot.code)?;
        if snapshot.sprite_overflow_index > 0x1F
            || (!snapshot.sprite_overflow && snapshot.sprite_overflow_index != 0)
        {
            return Err(VdpError::InvalidSpriteOverflowIndex(
                snapshot.sprite_overflow_index,
            ));
        }

        self.registers = snapshot.registers;
        self.vram = snapshot.vram;
        self.cram = snapshot.cram;
        self.address = snapshot.address;
        self.code = snapshot.code;
        self.read_buffer = snapshot.read_buffer;
        self.control_pending = snapshot.control_pending;
        self.first_control_byte = snapshot.first_control_byte;
        self.frame_interrupt_pending = snapshot.frame_interrupt_pending;
        self.line_interrupt_pending = snapshot.line_interrupt_pending;
        self.sprite_overflow = snapshot.sprite_overflow;
        self.sprite_overflow_index = snapshot.sprite_overflow_index;
        self.sprite_collision = snapshot.sprite_collision;
        self.line_counter = snapshot.line_counter;
        Ok(())
    }

    /// Return the silicon identity selected when this VDP instance was constructed.
    pub const fn part_number(&self) -> VdpPartNumber {
        self.part_number
    }

    pub const fn address(&self) -> u16 {
        self.address
    }

    pub const fn code(&self) -> u8 {
        self.code
    }

    pub const fn read_buffer(&self) -> u8 {
        self.read_buffer
    }

    pub const fn control_pending(&self) -> bool {
        self.control_pending
    }

    pub const fn line_counter(&self) -> u8 {
        self.line_counter
    }

    pub const fn register(&self, index: usize) -> Option<u8> {
        if index < REGISTER_COUNT {
            Some(self.registers[index])
        } else {
            None
        }
    }

    pub fn vram(&self) -> &[u8; VRAM_BYTES] {
        self.vram.as_ref()
    }

    pub const fn cram(&self) -> &[u8; CRAM_BYTES] {
        &self.cram
    }

    pub const fn irq_line_asserted(&self) -> bool {
        let line_enabled = self.registers[0] & 0x10 != 0;
        let frame_enabled = self.registers[1] & 0x20 != 0;
        (self.line_interrupt_pending && line_enabled)
            || (self.frame_interrupt_pending && frame_enabled)
    }

    /// Read a VDP port at a sample boundary already established by the caller.
    /// This device core does not determine or advance that boundary.
    pub fn read_port(&mut self, port_address: u16) -> Option<VdpReadValue> {
        match decode_vdp_port(port_address)? {
            VdpPort::Data => Some(VdpReadValue::Data(self.read_data_port())),
            VdpPort::Control => Some(VdpReadValue::Status(self.read_status_port())),
        }
    }

    /// Apply a VDP port write only after the caller has established its
    /// peripheral-specific commit boundary. The physical 315-5124 edge remains
    /// UNKNOWN here; this method does not establish a production bus commit.
    pub fn write_port(&mut self, port_address: u16, value: u8) -> Option<VdpWriteEffect> {
        match decode_vdp_port(port_address)? {
            VdpPort::Data => Some(VdpWriteEffect::Data(self.write_data_port(value))),
            VdpPort::Control => Some(VdpWriteEffect::Control(self.write_control_port(value))),
        }
    }

    /// Side-effect-free preflight for the admitted control-port model.
    /// Unsupported register indices 11-15 are rejected before the bus grant.
    pub const fn can_write_control_port(&self, value: u8) -> bool {
        if !self.control_pending {
            true
        } else {
            let code = value >> 6;
            code != 2 || (value & 0x0F) < REGISTER_COUNT as u8
        }
    }

    /// Apply one control-port byte after the caller-established write commit.
    /// The first control byte updates the low address byte immediately.
    /// The second byte supplies address bits 8-13 and the two-bit command code.
    pub fn write_control_port(&mut self, value: u8) -> VdpControlEffect {
        if !self.control_pending {
            self.address = (self.address & 0x3F00) | u16::from(value);
            self.first_control_byte = value;
            self.control_pending = true;
            return VdpControlEffect::FirstByteLatched {
                address: self.address,
            };
        }

        self.address = (self.address & 0x00FF) | (u16::from(value & 0x3F) << 8);
        self.code = value >> 6;
        self.control_pending = false;

        match self.code {
            0 => {
                let address = self.address;
                let prefetched = self.vram[usize::from(address)];
                self.read_buffer = prefetched;
                self.address = increment_vram_address(address);
                VdpControlEffect::VramReadAddressSet {
                    address,
                    prefetched,
                    next_address: self.address,
                }
            }
            1 => VdpControlEffect::VramWriteAddressSet {
                address: self.address,
            },
            2 => {
                let index = value & 0x0F;
                if usize::from(index) < REGISTER_COUNT {
                    self.registers[usize::from(index)] = self.first_control_byte;
                    VdpControlEffect::RegisterWritten {
                        index,
                        value: self.first_control_byte,
                        address: self.address,
                    }
                } else {
                    VdpControlEffect::UnsupportedRegister {
                        index,
                        address: self.address,
                    }
                }
            }
            3 => VdpControlEffect::CramWriteAddressSet {
                address: self.address,
            },
            _ => unreachable!(),
        }
    }

    /// Apply a data-port read at the caller-established sample boundary.
    /// Return the old buffer, prefetch VRAM at the current address, then increment.
    /// The operation also cancels a pending first control byte.
    pub fn read_data_port(&mut self) -> u8 {
        let value = self.read_buffer;
        self.read_buffer = self.vram[usize::from(self.address)];
        self.address = increment_vram_address(self.address);
        self.control_pending = false;
        value
    }

    /// Apply a data-port write after the caller-established peripheral commit.
    /// Code 3 writes the 32-byte SMS CRAM; codes 0-2 write VRAM.
    /// The data latch receives the bus byte and the address increments once.
    pub fn write_data_port(&mut self, value: u8) -> VdpDataWriteEffect {
        let address = self.address;
        let (target, stored_value) = if self.code == 3 {
            let index = usize::from(address) & (CRAM_BYTES - 1);
            let stored = value & 0x3F;
            self.cram[index] = stored;
            (VdpDataTarget::Cram, stored)
        } else {
            self.vram[usize::from(address)] = value;
            (VdpDataTarget::Vram, value)
        };

        self.read_buffer = value;
        self.address = increment_vram_address(address);
        self.control_pending = false;

        VdpDataWriteEffect {
            target,
            address,
            bus_value: value,
            stored_value,
            next_address: self.address,
        }
    }

    /// Capture the small mutable subset affected by a destructive status read.
    pub fn status_read_stage(&self) -> SmsVdpStatusReadStage {
        SmsVdpStatusReadStage {
            frame_interrupt_pending: self.frame_interrupt_pending,
            line_interrupt_pending: self.line_interrupt_pending,
            sprite_overflow: self.sprite_overflow,
            sprite_overflow_index: self.sprite_overflow_index,
            sprite_collision: self.sprite_collision,
            control_pending: self.control_pending,
        }
    }

    /// Apply a successfully sampled status-read stage. The bridge serializes
    /// this operation with the bus sample; the stage deliberately excludes VRAM.
    pub fn apply_status_read_stage(&mut self, stage: SmsVdpStatusReadStage) {
        self.frame_interrupt_pending = stage.frame_interrupt_pending;
        self.line_interrupt_pending = stage.line_interrupt_pending;
        self.sprite_overflow = stage.sprite_overflow;
        self.sprite_overflow_index = stage.sprite_overflow_index & 0x1F;
        self.sprite_collision = stage.sprite_collision;
        self.control_pending = stage.control_pending;
    }

    /// Apply a status-port read at the caller-established sample boundary.
    /// The semantic flag mask remains 0xE0; the full software-compatible byte
    /// is a separate value and makes no electrical bus-drive claim.
    pub fn read_status_port(&mut self) -> VdpStatusRead {
        let mut stage = self.status_read_stage();
        let result = stage.read_status_port();
        self.apply_status_read_stage(stage);
        result
    }

    /// Apply one abstract scanline transition supplied by the machine owner.
    ///
    /// The caller must provide one notification per line in increasing
    /// scanline-index order. This method does not validate frame progression.
    /// The counter decrements through the active display and the first line
    /// after it, then reloads from R10 during the remaining non-active lines.
    /// The frame interrupt is raised on the following line. This is a logical
    /// line-level transition only; it assigns no physical H-counter or sub-line phase.
    /// The caller owns the line index; this method does not derive it from
    /// elapsed CHRONOS time or establish a raster clock, epoch, reset phase,
    /// or CPU interrupt-delivery boundary.
    pub fn on_scanline_boundary(
        &mut self,
        scanline_index: u16,
        display_height: DisplayHeight,
    ) -> VdpLineEvent {
        let mut line_interrupt_raised = false;
        if scanline_index <= display_height.lines() {
            if self.line_counter == 0 {
                self.line_interrupt_pending = true;
                self.line_counter = self.registers[10];
                line_interrupt_raised = true;
            } else {
                self.line_counter -= 1;
            }
        } else {
            self.line_counter = self.registers[10];
        }

        let frame_interrupt_raised = scanline_index == display_height.lines() + 1;
        if frame_interrupt_raised {
            self.frame_interrupt_pending = true;
        }

        VdpLineEvent {
            line_interrupt_raised,
            frame_interrupt_raised,
            irq_line_asserted: self.irq_line_asserted(),
        }
    }

    /// Called by a future sprite evaluator when its observable result is known.
    pub fn signal_sprite_overflow(&mut self) {
        self.sprite_overflow = true;
    }

    /// Called by a future sprite evaluator when its observable result is known.
    pub fn signal_sprite_collision(&mut self) {
        self.sprite_collision = true;
    }

    /// Set the frame interrupt flag at a caller-owned VDP boundary.
    pub fn signal_frame_interrupt(&mut self) {
        self.frame_interrupt_pending = true;
    }

    /// Latch line-local sprite collision/overflow observations into the
    /// sticky VDP status flags.
    ///
    /// The caller must invoke this only when the corresponding scanline
    /// observation becomes visible to the emulated device model. This method
    /// does not choose a raster boundary, advance time, or infer pixel timing.
    /// Existing status flags remain set until the status port is read.
    pub fn latch_sprite_scanline_status(&mut self, observation: &VdpComposedScanline) {
        self.latch_sprite_flags(
            observation.sprite_collision,
            observation.sprite_overflow,
            observation.sprite_overflow_index,
        );
    }

    /// Latch sprite collision and overflow flags directly (used by both Mode 4 and TMS9918A).
    pub fn latch_sprite_flags(
        &mut self,
        sprite_collision: bool,
        sprite_overflow: bool,
        sprite_overflow_index: Option<u8>,
    ) {
        self.sprite_collision |= sprite_collision;
        if sprite_overflow && !self.sprite_overflow {
            self.sprite_overflow_index = sprite_overflow_index.unwrap_or(0) & 0x1F;
        }
        self.sprite_overflow |= sprite_overflow;
    }

    /// Set the line interrupt flag at a caller-owned VDP boundary.
    pub fn signal_line_interrupt(&mut self) {
        self.line_interrupt_pending = true;
    }
}

fn validate_address_and_code(address: u16, code: u8) -> Result<(), VdpError> {
    if address > VRAM_ADDRESS_MASK {
        return Err(VdpError::InvalidAddress(address));
    }
    if code > 0x03 {
        return Err(VdpError::InvalidCode(code));
    }
    Ok(())
}

const fn increment_vram_address(address: u16) -> u16 {
    address.wrapping_add(1) & VRAM_ADDRESS_MASK
}

#[cfg(test)]
mod tests {
    use super::{
        CRAM_BYTES, DisplayHeight, REGISTER_COUNT, STATUS_KNOWN_MASK, SmsVdp, SmsVdpInitialState,
        SmsVdpSnapshotV3, VDP_SNAPSHOT_VERSION, VRAM_BYTES, VdpControlEffect, VdpCounterError,
        VdpDataTarget, VdpPartNumber, VdpPort, VdpReadValue, VdpWriteEffect, decode_vdp_port,
        v_counter_value_for_scanline,
    };

    fn initial_state() -> SmsVdpInitialState {
        SmsVdpInitialState {
            part_number: VdpPartNumber::Sms3155124,
            registers: [0; REGISTER_COUNT],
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
        }
    }

    fn vdp() -> SmsVdp {
        SmsVdp::new(initial_state()).unwrap()
    }

    fn set_command(vdp: &mut SmsVdp, address: u16, code: u8) {
        let [low, high] = address.to_le_bytes();
        vdp.write_control_port(low);
        vdp.write_control_port(((code & 0x03) << 6) | (high & 0x3F));
    }

    #[test]
    fn port_decode_uses_a7_a6_a0_and_ignores_other_address_bits() {
        assert_eq!(decode_vdp_port(0x0080), Some(VdpPort::Data));
        assert_eq!(decode_vdp_port(0x0081), Some(VdpPort::Control));
        assert_eq!(decode_vdp_port(0x00BE), Some(VdpPort::Data));
        assert_eq!(decode_vdp_port(0x00BF), Some(VdpPort::Control));
        assert_eq!(decode_vdp_port(0x00BD), Some(VdpPort::Control));
        assert_eq!(decode_vdp_port(0xABBE), Some(VdpPort::Data));
        assert_eq!(decode_vdp_port(0xAB81), Some(VdpPort::Control));
        assert_eq!(decode_vdp_port(0x007E), None);
        assert_eq!(decode_vdp_port(0x0040), None);

        // Exhaust the complete 16-bit Z80 I/O address space against the
        // current A7/A6/A0 mirror model. This protects the model; it is not
        // independent physical-hardware evidence for the decode.
        for address in 0..=u16::MAX {
            let low = address as u8;
            let expected = if low & 0xC0 == 0x80 {
                if low & 0x01 == 0 {
                    Some(VdpPort::Data)
                } else {
                    Some(VdpPort::Control)
                }
            } else {
                None
            };
            assert_eq!(
                decode_vdp_port(address),
                expected,
                "unexpected VDP decode for Z80 I/O address {address:#06X}"
            );
        }
    }

    #[test]
    fn port_api_routes_data_and_status_reads_and_data_writes() {
        let mut state = initial_state();
        state.read_buffer = 0xA5;
        state.vram[0] = 0x5A;
        state.frame_interrupt_pending = true;
        let mut vdp = SmsVdp::new(state).unwrap();

        assert_eq!(vdp.read_port(0x0080), Some(VdpReadValue::Data(0xA5)));
        assert_eq!(vdp.read_buffer(), 0x5A);
        assert!(matches!(
            vdp.read_port(0x00BF),
            Some(VdpReadValue::Status(status))
                if status.value == 0x80 && status.known_mask == STATUS_KNOWN_MASK
        ));

        set_command(&mut vdp, 0x0000, 1);
        assert!(matches!(
            vdp.write_port(0x00BE, 0x99),
            Some(VdpWriteEffect::Data(effect))
                if effect.target == VdpDataTarget::Vram && effect.stored_value == 0x99
        ));
    }

    #[test]
    fn read_command_prefetches_and_data_read_returns_buffer_before_next_prefetch() {
        let mut state = initial_state();
        state.vram[0x1234] = 0xA5;
        state.vram[0x1235] = 0x5A;
        let mut vdp = SmsVdp::new(state).unwrap();

        set_command(&mut vdp, 0x1234, 0);
        assert_eq!(vdp.address(), 0x1235);
        assert_eq!(vdp.read_buffer(), 0xA5);
        assert_eq!(vdp.read_data_port(), 0xA5);
        assert_eq!(vdp.read_buffer(), 0x5A);
        assert_eq!(vdp.address(), 0x1236);
    }

    #[test]
    fn read_prefetch_wraps_from_last_vram_byte_to_zero() {
        let mut state = initial_state();
        state.vram[0x3FFF] = 0x12;
        state.vram[0] = 0x34;
        let mut vdp = SmsVdp::new(state).unwrap();

        set_command(&mut vdp, 0x3FFF, 0);
        assert_eq!(vdp.address(), 0);
        assert_eq!(vdp.read_buffer(), 0x12);
        assert_eq!(vdp.read_data_port(), 0x12);
        assert_eq!(vdp.read_buffer(), 0x34);
        assert_eq!(vdp.address(), 1);
    }

    #[test]
    fn data_write_updates_vram_buffer_and_wraps_fourteen_bit_address() {
        let mut vdp = vdp();
        set_command(&mut vdp, 0x3FFF, 1);

        let effect = vdp.write_data_port(0xA6);
        assert_eq!(effect.target, VdpDataTarget::Vram);
        assert_eq!(effect.address, 0x3FFF);
        assert_eq!(effect.stored_value, 0xA6);
        assert_eq!(effect.next_address, 0);
        assert_eq!(vdp.vram()[0x3FFF], 0xA6);
        assert_eq!(vdp.read_buffer(), 0xA6);
        assert_eq!(vdp.address(), 0);
    }

    #[test]
    fn cram_write_uses_thirty_two_byte_sms_window_and_six_bit_color() {
        let mut vdp = vdp();
        set_command(&mut vdp, 0x003F, 3);

        let effect = vdp.write_data_port(0xFF);
        assert_eq!(effect.target, VdpDataTarget::Cram);
        assert_eq!(effect.address, 0x003F);
        assert_eq!(effect.stored_value, 0x3F);
        assert_eq!(vdp.cram()[31], 0x3F);
        assert_eq!(vdp.read_buffer(), 0xFF);
        assert_eq!(vdp.address(), 0x0040);
    }

    #[test]
    fn register_write_uses_first_byte_and_second_byte_index() {
        let mut vdp = vdp();
        let first = vdp.write_control_port(0xA5);
        assert!(matches!(first, VdpControlEffect::FirstByteLatched { .. }));
        let second = vdp.write_control_port(0x83);

        assert_eq!(
            second,
            VdpControlEffect::RegisterWritten {
                index: 3,
                value: 0xA5,
                address: 0x03A5,
            }
        );
        assert_eq!(vdp.register(3), Some(0xA5));
        assert_eq!(vdp.address(), 0x03A5);
    }

    #[test]
    fn single_control_byte_updates_low_address_before_read_data_access() {
        let mut state = initial_state();
        state.address = 0x1200;
        state.code = 0;
        state.read_buffer = 0x77;
        state.vram[0x12A5] = 0x42;
        state.vram[0x12A6] = 0x99;
        let mut vdp = SmsVdp::new(state).unwrap();

        // SMS VDP control-port semantics: the first byte updates A7..A0
        // immediately; only the second byte updates the code/high address.
        let effect = vdp.write_control_port(0xA5);
        assert_eq!(
            effect,
            VdpControlEffect::FirstByteLatched { address: 0x12A5 }
        );
        assert_eq!(vdp.address(), 0x12A5);
        assert_eq!(vdp.code(), 0);
        assert_eq!(vdp.read_buffer(), 0x77);
        assert!(vdp.control_pending());

        // A data-port read cancels the pending control byte, returns the old
        // buffer, then prefetches from the address selected by the first byte.
        assert_eq!(vdp.read_data_port(), 0x77);
        assert_eq!(vdp.read_buffer(), 0x42);
        assert_eq!(vdp.address(), 0x12A6);
        assert!(!vdp.control_pending());
    }

    #[test]
    fn single_control_byte_updates_low_address_before_write_data_access() {
        let mut state = initial_state();
        state.address = 0x1200;
        state.code = 1;
        let mut vdp = SmsVdp::new(state).unwrap();

        let effect = vdp.write_control_port(0xA5);
        assert_eq!(
            effect,
            VdpControlEffect::FirstByteLatched { address: 0x12A5 }
        );
        assert_eq!(vdp.address(), 0x12A5);
        assert_eq!(vdp.code(), 1);
        assert!(vdp.control_pending());

        // A data-port write uses the updated low address and existing code;
        // it does not wait for a second control byte.
        let write = vdp.write_data_port(0x5A);
        assert_eq!(write.target, VdpDataTarget::Vram);
        assert_eq!(write.address, 0x12A5);
        assert_eq!(write.stored_value, 0x5A);
        assert_eq!(write.next_address, 0x12A6);
        assert_eq!(vdp.vram()[0x12A5], 0x5A);
        assert_eq!(vdp.read_buffer(), 0x5A);
        assert!(!vdp.control_pending());
    }

    #[test]
    fn register_indices_eleven_through_fifteen_are_ignored() {
        let mut vdp = vdp();
        vdp.write_control_port(0xA5);
        let effect = vdp.write_control_port(0x8F);

        assert_eq!(
            effect,
            VdpControlEffect::UnsupportedRegister {
                index: 15,
                address: 0x0FA5,
            }
        );
        assert_eq!(vdp.register(10), Some(0));
    }

    #[test]
    fn data_access_and_status_read_cancel_pending_control_byte() {
        let mut data_read_vdp = vdp();
        data_read_vdp.write_control_port(0x34);
        assert!(data_read_vdp.control_pending());
        data_read_vdp.read_data_port();
        assert!(!data_read_vdp.control_pending());

        let mut data_write_vdp = vdp();
        data_write_vdp.write_control_port(0x34);
        data_write_vdp.write_data_port(0x56);
        assert!(!data_write_vdp.control_pending());

        let mut status_vdp = vdp();
        status_vdp.write_control_port(0x34);
        status_vdp.read_status_port();
        assert!(!status_vdp.control_pending());
    }

    #[test]
    fn status_read_drives_only_three_high_flags_and_clears_pending_state() {
        let mut state = initial_state();
        state.registers[0] = 0x10;
        state.registers[1] = 0x20;
        state.frame_interrupt_pending = true;
        state.line_interrupt_pending = true;
        state.sprite_overflow = true;
        state.sprite_collision = true;
        state.control_pending = true;
        let mut vdp = SmsVdp::new(state).unwrap();

        assert!(vdp.irq_line_asserted());
        let status = vdp.read_status_port();
        assert_eq!(status.value, 0xE0);
        assert_eq!(status.known_mask, STATUS_KNOWN_MASK);
        assert!(!vdp.irq_line_asserted());
        assert!(!vdp.control_pending());
        assert_eq!(vdp.read_status_port().value, 0);
    }

    #[test]
    fn irq_line_is_gated_by_the_two_enable_register_bits() {
        let mut state = initial_state();
        state.frame_interrupt_pending = true;
        state.line_interrupt_pending = true;
        let mut vdp = SmsVdp::new(state).unwrap();

        assert!(!vdp.irq_line_asserted());
        vdp.write_control_port(0x10);
        vdp.write_control_port(0x80);
        assert!(vdp.irq_line_asserted());
        vdp.write_control_port(0x20);
        vdp.write_control_port(0xA1);
        assert!(vdp.irq_line_asserted());
    }

    #[test]
    fn line_counter_decrements_through_post_active_line_then_reloads() {
        let mut state = initial_state();
        state.registers[10] = 5;
        state.registers[0] = 0x10;
        state.registers[1] = 0x20;
        state.line_counter = 1;
        let mut vdp = SmsVdp::new(state).unwrap();

        let first = vdp.on_scanline_boundary(0, DisplayHeight::Lines192);
        assert!(!first.line_interrupt_raised);
        assert_eq!(vdp.line_counter(), 0);

        let second = vdp.on_scanline_boundary(1, DisplayHeight::Lines192);
        assert!(second.line_interrupt_raised);
        assert_eq!(vdp.line_counter(), 5);
        assert!(second.irq_line_asserted);

        let post_active = vdp.on_scanline_boundary(192, DisplayHeight::Lines192);
        assert!(!post_active.frame_interrupt_raised);
        assert_eq!(vdp.line_counter(), 4);

        let vblank = vdp.on_scanline_boundary(193, DisplayHeight::Lines192);
        assert!(vblank.frame_interrupt_raised);
        assert_eq!(vdp.line_counter(), 5);
        assert!(vblank.irq_line_asserted);
    }

    #[test]
    fn frame_interrupt_boundary_tracks_explicit_display_height() {
        let mut state_224 = initial_state();
        state_224.registers[1] = 0x20;
        let mut vdp_224 = SmsVdp::new(state_224).unwrap();
        let event_224 = vdp_224.on_scanline_boundary(225, DisplayHeight::Lines224);
        assert!(event_224.frame_interrupt_raised);
        assert!(event_224.irq_line_asserted);

        let mut state_240 = initial_state();
        state_240.registers[1] = 0x20;
        let mut vdp_240 = SmsVdp::new(state_240).unwrap();
        let event_240 = vdp_240.on_scanline_boundary(241, DisplayHeight::Lines240);
        assert!(event_240.frame_interrupt_raised);
        assert!(event_240.irq_line_asserted);
    }

    #[test]
    fn register_ten_changes_reload_value_not_current_line_counter() {
        let mut state = initial_state();
        state.registers[10] = 0x22;
        state.line_counter = 0x44;
        let mut vdp = SmsVdp::new(state).unwrap();

        vdp.write_control_port(0x11);
        vdp.write_control_port(0x8A);
        assert_eq!(vdp.register(10), Some(0x11));
        assert_eq!(vdp.line_counter(), 0x44);

        vdp.on_scanline_boundary(193, DisplayHeight::Lines192);
        assert_eq!(vdp.line_counter(), 0x11);
    }

    #[test]
    fn status_read_clears_line_and_frame_flags_but_irq_is_gated() {
        let mut state = initial_state();
        state.registers[0] = 0x10;
        state.line_interrupt_pending = true;
        let mut vdp = SmsVdp::new(state).unwrap();

        assert!(vdp.irq_line_asserted());
        let status = vdp.read_status_port();
        assert_eq!(status.value & 0xE0, 0);
        assert!(!vdp.irq_line_asserted());
    }

    #[test]
    fn snapshot_round_trip_preserves_every_vdp_owned_state_field() {
        let mut state = initial_state();
        state.registers = [
            0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xA0, 0xB0,
        ];
        state.vram[0x0000] = 0x12;
        state.vram[0x1234] = 0xA5;
        state.vram[0x3FFF] = 0xFE;
        state.cram[0] = 0x01;
        state.cram[31] = 0x3F;
        state.address = 0x1234;
        state.code = 3;
        state.read_buffer = 0x5A;
        state.control_pending = true;
        state.first_control_byte = 0xA5;
        state.frame_interrupt_pending = true;
        state.line_interrupt_pending = true;
        state.sprite_overflow = true;
        state.sprite_collision = true;
        state.line_counter = 0xD7;
        let source = SmsVdp::new(state).unwrap();
        let snapshot: SmsVdpSnapshotV3 = source.snapshot();

        assert_eq!(snapshot.schema_version, VDP_SNAPSHOT_VERSION);
        let mut restored = vdp();
        restored.restore(snapshot.clone()).unwrap();

        assert_eq!(restored.snapshot(), snapshot);
    }

    #[test]
    fn snapshot_restore_resumes_pending_control_byte_identically() {
        let mut source = vdp();
        let first = source.write_control_port(0xA5);
        assert!(matches!(first, VdpControlEffect::FirstByteLatched { .. }));
        let checkpoint = source.snapshot();

        let mut restored = vdp();
        restored.restore(checkpoint).unwrap();

        let source_effect = source.write_control_port(0x83);
        let restored_effect = restored.write_control_port(0x83);
        let expected = VdpControlEffect::RegisterWritten {
            index: 3,
            value: 0xA5,
            address: 0x03A5,
        };
        assert_eq!(source_effect, expected);
        assert_eq!(restored_effect, expected);
        assert_eq!(restored.snapshot(), source.snapshot());
    }

    #[test]
    fn invalid_snapshot_restore_is_atomic() {
        let mut target = vdp();
        target.write_control_port(0x34);
        let before = target.snapshot();

        let mut invalid_version = before.clone();
        invalid_version.schema_version = VDP_SNAPSHOT_VERSION + 1;
        assert_eq!(
            target.restore(invalid_version),
            Err(super::VdpError::InvalidSnapshotVersion(
                VDP_SNAPSHOT_VERSION + 1
            ))
        );
        assert_eq!(target.snapshot(), before);

        let mut invalid_address = before.clone();
        invalid_address.address = 0x4000;
        assert_eq!(
            target.restore(invalid_address),
            Err(super::VdpError::InvalidAddress(0x4000))
        );
        assert_eq!(target.snapshot(), before);

        let mut invalid_overflow_index = before.clone();
        invalid_overflow_index.sprite_overflow = true;
        invalid_overflow_index.sprite_overflow_index = 0x20;
        assert_eq!(
            target.restore(invalid_overflow_index),
            Err(super::VdpError::InvalidSpriteOverflowIndex(0x20))
        );
        assert_eq!(target.snapshot(), before);

        let mut invalid_stale_overflow_index = before.clone();
        invalid_stale_overflow_index.sprite_overflow_index = 1;
        assert_eq!(
            target.restore(invalid_stale_overflow_index),
            Err(super::VdpError::InvalidSpriteOverflowIndex(1))
        );
        assert_eq!(target.snapshot(), before);

        let mut invalid_code = before.clone();
        invalid_code.code = 4;
        assert_eq!(
            target.restore(invalid_code),
            Err(super::VdpError::InvalidCode(4))
        );
        assert_eq!(target.snapshot(), before);
    }

    #[test]
    fn sms2_315_5246_vdp_is_supported_and_preserves_part_number_identity() {
        let mut state = initial_state();
        state.part_number = VdpPartNumber::Sms3155246;
        state.registers[0] = 0x06;
        state.registers[1] = 0x50; // M4=1, M2=1, M1=1, M3=0 => 224 lines on 315-5246

        let vdp = SmsVdp::new(state).unwrap();
        assert_eq!(vdp.part_number(), VdpPartNumber::Sms3155246);
        assert_eq!(vdp.active_display_height(), DisplayHeight::Lines224);
    }

    #[test]
    fn snapshot_restore_rejects_a_different_part_number_atomically() {
        let mut target = vdp();
        target.write_control_port(0x34);
        let before = target.snapshot();

        let mut foreign_snapshot = before.clone();
        foreign_snapshot.part_number = VdpPartNumber::Sms3155246;
        assert_eq!(
            target.restore(foreign_snapshot),
            Err(super::VdpError::IncompatibleSnapshotPartNumber {
                device: VdpPartNumber::Sms3155124,
                snapshot: VdpPartNumber::Sms3155246,
            })
        );
        assert_eq!(target.snapshot(), before);
    }

    #[test]
    fn invalid_initial_address_and_code_are_rejected() {
        let mut state = initial_state();
        state.address = 0x4000;
        assert_eq!(
            SmsVdp::new(state).err(),
            Some(super::VdpError::InvalidAddress(0x4000))
        );

        let mut state = initial_state();
        state.code = 4;
        assert_eq!(
            SmsVdp::new(state).err(),
            Some(super::VdpError::InvalidCode(4))
        );
    }

    #[test]
    fn ntsc_vcounter_sequences_match_documented_192_and_224_boundaries() {
        use super::VdpRegion::Ntsc;

        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines192, 0),
            Ok(0x00)
        );
        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines192, 218),
            Ok(0xDA)
        );
        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines192, 219),
            Ok(0xD5)
        );
        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines192, 261),
            Ok(0xFF)
        );

        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines224, 234),
            Ok(0xEA)
        );
        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines224, 235),
            Ok(0xE5)
        );
        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines224, 261),
            Ok(0xFF)
        );
    }

    #[test]
    fn pal_vcounter_sequences_match_documented_192_224_and_240_boundaries() {
        use super::VdpRegion::Pal;

        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines192, 242),
            Ok(0xF2)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines192, 243),
            Ok(0xBA)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines192, 312),
            Ok(0xFF)
        );

        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines224, 255),
            Ok(0xFF)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines224, 256),
            Ok(0x00)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines224, 258),
            Ok(0x02)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines224, 259),
            Ok(0xCA)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines224, 312),
            Ok(0xFF)
        );

        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines240, 255),
            Ok(0xFF)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines240, 256),
            Ok(0x00)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines240, 266),
            Ok(0x0A)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines240, 267),
            Ok(0xD2)
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines240, 312),
            Ok(0xFF)
        );
    }

    #[test]
    fn vcounter_mapping_rejects_unsupported_ntsc_240_and_out_of_range_lines() {
        use super::VdpRegion::{Ntsc, Pal};

        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines240, 0),
            Err(VdpCounterError::UnsupportedRegionMode {
                region: Ntsc,
                display_height: DisplayHeight::Lines240,
            })
        );
        assert_eq!(
            v_counter_value_for_scanline(Ntsc, DisplayHeight::Lines192, 262),
            Err(VdpCounterError::ScanlineOutOfRange {
                display_line_index: 262,
                frame_lines: 262,
            })
        );
        assert_eq!(
            v_counter_value_for_scanline(Pal, DisplayHeight::Lines240, 313),
            Err(VdpCounterError::ScanlineOutOfRange {
                display_line_index: 313,
                frame_lines: 313,
            })
        );
    }

    #[test]
    fn every_supported_vcounter_line_maps_inside_the_frame() {
        use super::VdpRegion::{Ntsc, Pal};

        for (region, height) in [
            (Ntsc, DisplayHeight::Lines192),
            (Ntsc, DisplayHeight::Lines224),
            (Pal, DisplayHeight::Lines192),
            (Pal, DisplayHeight::Lines224),
            (Pal, DisplayHeight::Lines240),
        ] {
            for line in 0..region.frame_lines() {
                assert!(v_counter_value_for_scanline(region, height, line).is_ok());
            }
        }
    }
}

#[cfg(test)]
mod sprite_status_observation_tests {
    use super::{
        CRAM_BYTES, REGISTER_COUNT, STATUS_KNOWN_MASK, SmsVdp, SmsVdpInitialState, VRAM_BYTES,
        VdpComposedScanline, VdpPartNumber,
    };

    fn vdp() -> SmsVdp {
        SmsVdp::new(SmsVdpInitialState {
            part_number: VdpPartNumber::Sms3155124,
            registers: [0; REGISTER_COUNT],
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
        .unwrap()
    }

    fn observation(collision: bool, overflow: bool) -> VdpComposedScanline {
        VdpComposedScanline {
            palette_indices: [0; 256],
            backdrop: [true; 256],
            sprite_indices: [u8::MAX; 256],
            sprite_collision: collision,
            sprite_overflow: overflow,
            sprite_overflow_index: overflow.then_some(10),
            sprites_on_line: 0,
        }
    }

    #[test]
    fn latches_sprite_flags_stickily_until_status_read() {
        let mut vdp = vdp();
        vdp.signal_frame_interrupt();

        vdp.latch_sprite_scanline_status(&observation(true, false));

        // A second observation can raise overflow without clearing collision.
        vdp.latch_sprite_scanline_status(&observation(false, true));
        let mut later_overflow = observation(false, true);
        later_overflow.sprite_overflow_index = Some(3);
        vdp.latch_sprite_scanline_status(&later_overflow);
        let status = vdp.read_status_port();
        assert_eq!(status.value, 0xE0);
        assert_eq!(status.software_compatibility_value, 0xEA);
        assert_eq!(status.known_mask, STATUS_KNOWN_MASK);

        // Status read clears both sticky sprite flags and the compatibility index.
        let cleared = vdp.read_status_port();
        assert_eq!(cleared.value, 0);
        assert_eq!(cleared.software_compatibility_value, 0);

        // A new overflow after acknowledgement may latch a new first index.
        let mut next_overflow = observation(false, true);
        next_overflow.sprite_overflow_index = Some(3);
        vdp.latch_sprite_scanline_status(&next_overflow);
        assert_eq!(vdp.read_status_port().software_compatibility_value, 0x43);
    }

    #[test]
    fn staged_status_read_does_not_mutate_vdp_until_stage_is_applied() {
        let mut vdp = vdp();
        vdp.signal_frame_interrupt();
        vdp.latch_sprite_scanline_status(&observation(true, true));
        let before = vdp.snapshot();

        let mut stage = vdp.status_read_stage();
        let sampled = stage.read_status_port();
        assert_eq!(sampled.value, 0xE0);
        assert_eq!(sampled.software_compatibility_value, 0xEA);
        assert_eq!(vdp.snapshot(), before);

        vdp.apply_status_read_stage(stage);
        let cleared = vdp.read_status_port();
        assert_eq!(cleared.software_compatibility_value, 0);
        assert!(!vdp.snapshot().sprite_overflow);
        assert_eq!(vdp.snapshot().sprite_overflow_index, 0);
    }

    #[test]
    fn sprite_status_latches_survive_vdp_snapshot_restore() {
        let mut source = vdp();
        source.latch_sprite_scanline_status(&observation(true, true));
        let snapshot = source.snapshot();

        let mut restored = vdp();
        restored.restore(snapshot).unwrap();

        let status = restored.read_status_port();
        assert_eq!(status.value, 0x60);
        assert_eq!(status.software_compatibility_value, 0x6A);
        assert_eq!(status.known_mask, STATUS_KNOWN_MASK);
    }

    #[test]
    fn sprite_status_latching_does_not_change_registers_or_line_counter() {
        let mut vdp = vdp();
        let registers_before = (0..REGISTER_COUNT)
            .map(|index| vdp.register(index).unwrap())
            .collect::<Vec<_>>();
        let line_counter_before = vdp.line_counter();

        vdp.latch_sprite_scanline_status(&observation(true, true));

        let registers_after = (0..REGISTER_COUNT)
            .map(|index| vdp.register(index).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(registers_after, registers_before);
        assert_eq!(vdp.line_counter(), line_counter_before);
        assert!(!vdp.irq_line_asserted());
    }
}
