//! Explicit Z80 architectural state that is not part of the currently
//! implemented base-register subset.
//!
//! This module describes state storage only. It does not implement opcode
//! semantics, interrupt acceptance, reset behavior, or additional T-states.
//! The deterministic defaults are synthetic fixture values, not a claim about
//! physical Z80 or SMS power-on/reset contents.

/// Version 2 adds the immediate-ALU pending memory-read purpose to snapshots.
/// Version 1 snapshots are rejected; no cross-version migration is defined.
pub const Z80_SNAPSHOT_VERSION: u16 = 2;

/// The three documented Z80 interrupt modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Z80InterruptMode {
    /// Interrupt data is supplied by the external interrupting device.
    #[default]
    Mode0,
    /// Interrupt acknowledge selects the fixed mode-1 restart location.
    Mode1,
    /// The interrupting device supplies a vector used with register I.
    Mode2,
}

/// The alternate register bank selected by EX AF,AF' and EXX.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Z80AlternateRegisters {
    pub a: u8,
    pub f: u8,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
}

/// External interrupt line levels and the latched NMI edge.
///
/// These are input/latch state only. This type does not claim that the CPU
/// currently accepts, acknowledges, or services an interrupt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Z80InterruptLines {
    /// Current active level presented to the maskable INT input.
    pub int_level: bool,
    /// Current active level presented to the NMI input.
    pub nmi_level: bool,
    /// An NMI edge has been observed and remains pending for acceptance.
    pub nmi_edge_pending: bool,
}

/// Architectural state complementary to Z80Registers.
///
/// Together, this value and Z80Registers hold the primary F flag register,
/// alternate AF'/BC'/DE'/HL' bank, IX/IY, IFF1/IFF2, interrupt mode, HALT,
/// EI inhibition and the sampled INT/NMI input state. WZ/MEMPTR, Q and
/// undocumented silicon-dependent state are deliberately not fabricated here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Z80ArchitecturalState {
    /// Primary flag register F.
    pub f: u8,
    /// Alternate AF'/BC'/DE'/HL' register bank.
    pub alternate: Z80AlternateRegisters,
    /// Index register IX.
    pub ix: u16,
    /// Index register IY.
    pub iy: u16,
    /// Interrupt flip-flop 1.
    pub iff1: bool,
    /// Interrupt flip-flop 2.
    pub iff2: bool,
    /// Current documented interrupt mode.
    pub interrupt_mode: Z80InterruptMode,
    /// CPU is in the HALT state.
    pub halted: bool,
    /// EI has executed and the following instruction has not yet completed;
    /// maskable INT acceptance remains inhibited until that boundary.
    pub ei_delay: bool,
    /// Current external interrupt levels and pending NMI edge.
    pub interrupt_lines: Z80InterruptLines,
}

impl Z80ArchitecturalState {
    /// Deterministic all-zero fixture state.
    ///
    /// This is a test/construction convenience only. It is not a physical
    /// power-on or reset profile for a Z80 or Sega Master System.
    pub const fn synthetic_zeroed() -> Self {
        Self {
            f: 0,
            alternate: Z80AlternateRegisters {
                a: 0,
                f: 0,
                bc: 0,
                de: 0,
                hl: 0,
            },
            ix: 0,
            iy: 0,
            iff1: false,
            iff2: false,
            interrupt_mode: Z80InterruptMode::Mode0,
            halted: false,
            ei_delay: false,
            interrupt_lines: Z80InterruptLines {
                int_level: false,
                nmi_level: false,
                nmi_edge_pending: false,
            },
        }
    }
}
