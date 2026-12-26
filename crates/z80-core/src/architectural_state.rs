//! Explicit Z80 architectural state that is not part of the currently
//! implemented base-register subset.
//!
//! This module stores architectural state, input-edge latches, and the accepted
//! maskable-interrupt decision awaiting the separately implemented acknowledge
//! cycle. It does not implement the acknowledge bus transaction. CPU reset is an explicit
//! resumable operation; undocumented WZ/Q reset values are selected by a
//! software-compatibility policy. Deterministic defaults remain synthetic fixture
//! values, not physical power-on contents.

/// Version 48 adds a resumable three-T-state CPU reset hold and generation fencing.
/// Version 47 executes IM0 injected opcodes directly after the INTACK T4 tail.
/// Version 46 adds resumable IM2 stack and vector-table service.
/// Version 45 separates the INTACK vector sample from its T4 refresh tail.
/// Version 44 adds direct IM1 service entry through the RST 38h stack sequencer.\n/// Version 43 adds resumable maskable INT acknowledge, two automatic TW states and vector latch.
/// Version 42 adds the accepted-INT pending latch to architectural snapshots.
/// Version 41 adds resumable DD/FD IXH/IXL/IYH/IYL immediate-load continuations.
/// Version 40 adds resumable DDCB/FDCB displacement, opcode, internal, read and write continuations.
/// Version 39 adds resumable DD/FD indexed-memory INC/DEC read-modify-write state.
/// Version 38 adds resumable DD/FD indexed-memory ALU reads and accumulator capture.
/// Version 37 adds resumable DD/FD indexed displacement loads and stores.
/// Version 36 adds resumable DD/FD absolute, stack, and EX (SP),IX/IY operations.
/// Version 35 adds resumable LD IX/IY,nn immediate operand reads.
/// Version 34 adds resumable IX/IY 16-bit arithmetic and LD SP,IX/IY continuations.
/// Version 33 adds resumable DD/FD index-prefix M1 states and fallback continuations.
/// Version 32 adds resumable ED 70 IN (C) and ED 71 OUT (C),0 I/O alias snapshots.
/// Version 31 adds resumable ED INI/IND/INIR/INDR/OUTI/OUTD/OTIR/OTDR snapshots.
/// Version 30 adds resumable ED CPI/CPD/CPIR/CPDR compare and repeat snapshots.
/// Version 29 adds resumable ED LDI/LDD/LDIR/LDDR transfer, write-tail and repeat snapshots.
/// Version 28 records the V1-observed RRD/RLD Q and previous-Q transition.
/// Version 27 adds resumable ED RRD/RLD memory and internal-tail snapshots.
/// Version 26 adds ED LD A,I/R semantics and all RETN/RETI aliases.
/// Version 25 adds resumable ED LD I,A and LD R,A internal T-states.
/// Version 24 adds ED absolute register-pair load/store snapshots.
/// Version 23 adds ED IN r,(C) destination and flag-continuation snapshots.
/// Version 22 adds CB (HL) read-modify-write read/pending/write snapshots.
/// Version 21 adds resumable CB BIT (HL) read/T4-pending snapshots.
/// Version 20 adds HALT repeated-M1 snapshot purpose and halted-state validation.
/// Version 19 adds resumable EX (SP),HL read/write and internal-tail snapshots.
/// Version 18 adds resumable NMI acknowledge and stack-entry snapshots.
/// Version 17 added prefix-aware resumable RETN stack-read snapshots.
/// Version 16 added resumable LD SP,HL internal-T-state snapshots.
/// Version 15 added prefix provenance to completed ED/CB boundaries.
/// Versions 1 through 40 are rejected; no migration is defined.
pub const Z80_SNAPSHOT_VERSION: u16 = 48;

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
    /// True while the active-low physical INT input is asserted.
    pub int_level: bool,
    /// True while the active-low physical NMI input is asserted.
    pub nmi_level: bool,
    /// An inactive-to-active NMI transition was observed and remains pending for acceptance.
    pub nmi_edge_pending: bool,
}

/// Software-compatibility values for undocumented extension latches at CPU reset.
///
/// Documented reset fields are applied by the core. The SMS1 profile preserves
/// unspecified general, alternate, index and stack registers plus F, while WZ/Q
/// remain UNKNOWN. These are profile choices, not physical reset guarantees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80ResetPolicy {
    pub wz: Option<u16>,
    pub q: Option<u8>,
    pub q_previous: Option<u8>,
}

impl Z80ResetPolicy {
    /// Conservative profile policy: undocumented WZ/Q reset contents remain UNKNOWN.
    pub const fn unknown_extension_state() -> Self {
        Self {
            wz: None,
            q: None,
            q_previous: None,
        }
    }
}

/// Architectural state complementary to Z80Registers.
///
/// Together, this value and Z80Registers hold the primary F flag register,
/// alternate AF'/BC'/DE'/HL' bank, IX/IY, IFF1/IFF2, interrupt mode, HALT,
/// EI inhibition and the sampled INT/NMI input state. WZ/MEMPTR and Q are
/// optional carriers: None means UNKNOWN. Q is shifted into Q-previous at
/// normal instruction admission; supported flag writers set Q to resulting F.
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
    /// INT was accepted at an instruction boundary and must enter its acknowledge cycle.
    /// This latch is independent of the externally owned INT line, which may deassert later.
    pub int_accept_pending: bool,
    /// Optional WZ/MEMPTR latch. None means UNKNOWN, not zero.
    pub wz: Option<u16>,
    /// Optional Q flag-update latch. Normal instruction admission sets Q to zero;
    /// supported instructions that write F replace it with the resulting F byte.
    /// This is a bounded V1 compatibility observation. None means UNKNOWN, not zero.
    pub q: Option<u8>,
    /// Optional previous-Q context. At normal instruction admission, the incoming
    /// Q value is copied here before Q is cleared. DD/FD prefix admission overrides
    /// it to zero as a bounded V1 observation. None means UNKNOWN, not zero.
    pub q_previous: Option<u8>,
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
            int_accept_pending: false,
            wz: None,
            q: None,
            q_previous: None,
        }
    }
}
