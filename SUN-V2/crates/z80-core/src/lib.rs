#![forbid(unsafe_code)]

//! Minimal temporal Z80 participant for SUN V2.
//!
//! The CPU never advances machine time. CHRONOS grants local T-states and the
//! bus adapter supplies WAIT samples and the opcode byte at the exposed edge.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Z80Registers {
    pub pc: u16,
    pub i: u8,
    pub r: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M1Phase {
    T1,
    T2,
    Wait,
    T3,
    T4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M1Pins {
    pub transaction_id: u64,
    pub phase: M1Phase,
    pub address: u16,
    pub m1_n: bool,
    pub mreq_n: bool,
    pub rd_n: bool,
    pub rfsh_n: bool,
    pub wait_sample: bool,
    pub opcode_sample: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80Action {
    M1(M1Pins),
    InstructionBoundary { opcode: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Z80TStateInput {
    /// Required only at T2 and each Tw. true inserts/continues WAIT.
    pub wait_asserted: Option<bool>,
    /// Required only at the end of T3, with the active transaction identity.
    pub opcode_sample: Option<BusSample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusSample {
    pub transaction_id: u64,
    pub data: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80Error {
    InstructionAlreadyActive,
    NoInstructionActive,
    InstructionBoundaryPending,
    NoInstructionBoundary,
    RequestIdExhausted,
    UnexpectedInput,
    MissingWaitSample,
    MissingOpcodeSample,
    WrongTransactionId { expected: u64, received: u64 },
    WaitCounterOverflow,
    UnsupportedOpcode { opcode: u8, address: u16 },
    InvalidSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M1Snapshot {
    pub transaction_id: u64,
    pub address: u16,
    pub refresh_address: u16,
    pub refresh_after_m1: u8,
    pub phase: M1Phase,
    pub wait_tstates: u32,
    pub opcode: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80ExecutionSnapshot {
    Ready,
    M1(M1Snapshot),
    InstructionBoundary { opcode: u8 },
    Fault { opcode: u8, address: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80Snapshot {
    pub registers: Z80Registers,
    pub next_transaction_id: u64,
    pub execution: Z80ExecutionSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct M1State {
    transaction_id: u64,
    address: u16,
    refresh_address: u16,
    refresh_after_m1: u8,
    phase: M1Phase,
    wait_tstates: u32,
    opcode: Option<u8>,
}

impl From<M1State> for M1Snapshot {
    fn from(value: M1State) -> Self {
        Self {
            transaction_id: value.transaction_id,
            address: value.address,
            refresh_address: value.refresh_address,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
            wait_tstates: value.wait_tstates,
            opcode: value.opcode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Execution {
    Ready,
    M1(M1State),
    InstructionBoundary { opcode: u8 },
    Fault { opcode: u8, address: u16 },
}

/// Z80 architectural subset and resumable M1 continuation.
///
/// This type deliberately contains no timestamp, clock-domain accumulator,
/// scheduler, event queue, or method that advances common machine time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80 {
    registers: Z80Registers,
    next_transaction_id: u64,
    execution: Execution,
}

impl Z80 {
    pub fn new(registers: Z80Registers) -> Self {
        Self {
            registers,
            next_transaction_id: 0,
            execution: Execution::Ready,
        }
    }

    pub const fn registers(&self) -> Z80Registers {
        self.registers
    }

    /// Begin the next opcode fetch. The previous boundary must be acknowledged.
    pub fn begin_instruction(&mut self) -> Result<u64, Z80Error> {
        match self.execution {
            Execution::Ready => {}
            Execution::M1(_) => return Err(Z80Error::InstructionAlreadyActive),
            Execution::InstructionBoundary { .. } => {
                return Err(Z80Error::InstructionBoundaryPending);
            }
            Execution::Fault { .. } => return Err(Z80Error::NoInstructionActive),
        }

        let transaction_id = self.next_transaction_id;
        self.next_transaction_id = transaction_id
            .checked_add(1)
            .ok_or(Z80Error::RequestIdExhausted)?;
        let refresh_after_m1 =
            (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
        let refresh_address = u16::from_be_bytes([self.registers.i, refresh_after_m1]);
        self.execution = Execution::M1(M1State {
            transaction_id,
            address: self.registers.pc,
            refresh_address,
            refresh_after_m1,
            phase: M1Phase::T1,
            wait_tstates: 0,
            opcode: None,
        });
        Ok(transaction_id)
    }

    /// Return the current CPU obligation without changing CPU or machine state.
    pub fn next_action(&self) -> Result<Z80Action, Z80Error> {
        match self.execution {
            Execution::M1(m1) => Ok(Z80Action::M1(m1_pins(m1))),
            Execution::InstructionBoundary { opcode } => {
                Ok(Z80Action::InstructionBoundary { opcode })
            }
            Execution::Ready => Err(Z80Error::NoInstructionActive),
            Execution::Fault { opcode, address } => {
                Err(Z80Error::UnsupportedOpcode { opcode, address })
            }
        }
    }

    /// Complete exactly one local T-state granted by CHRONOS.
    ///
    /// Input shape is phase-checked. A failed call leaves the continuation
    /// unchanged. The opcode is sampled only at T3; PC/R are committed at T4.
    /// Only NOP (0x00) is implemented in this initial slice.
    pub fn complete_m1_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        let Execution::M1(mut m1) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };

        match m1.phase {
            M1Phase::T1 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                m1.phase = M1Phase::T2;
            }
            M1Phase::T2 | M1Phase::Wait => {
                if input.opcode_sample.is_some() {
                    return Err(Z80Error::UnexpectedInput);
                }
                let wait_asserted = input.wait_asserted.ok_or(Z80Error::MissingWaitSample)?;
                if m1.phase == M1Phase::T2 {
                    m1.phase = if wait_asserted {
                        M1Phase::Wait
                    } else {
                        M1Phase::T3
                    };
                } else {
                    m1.wait_tstates = m1
                        .wait_tstates
                        .checked_add(1)
                        .ok_or(Z80Error::WaitCounterOverflow)?;
                    if !wait_asserted {
                        m1.phase = M1Phase::T3;
                    }
                }
            }
            M1Phase::T3 => {
                if input.wait_asserted.is_some() {
                    return Err(Z80Error::UnexpectedInput);
                }
                let sample = input.opcode_sample.ok_or(Z80Error::MissingOpcodeSample)?;
                if sample.transaction_id != m1.transaction_id {
                    return Err(Z80Error::WrongTransactionId {
                        expected: m1.transaction_id,
                        received: sample.transaction_id,
                    });
                }
                if m1.opcode.is_some() {
                    return Err(Z80Error::UnexpectedInput);
                }
                m1.opcode = Some(sample.data);
                m1.phase = M1Phase::T4;
            }
            M1Phase::T4 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                let opcode = m1.opcode.ok_or(Z80Error::InvalidSnapshot)?;
                self.registers.pc = self.registers.pc.wrapping_add(1);
                self.registers.r = m1.refresh_after_m1;
                self.execution = if opcode == 0x00 {
                    Execution::InstructionBoundary { opcode }
                } else {
                    Execution::Fault {
                        opcode,
                        address: m1.address,
                    }
                };
                if opcode != 0x00 {
                    return Err(Z80Error::UnsupportedOpcode {
                        opcode,
                        address: m1.address,
                    });
                }
                return Ok(());
            }
        }

        self.execution = Execution::M1(m1);
        Ok(())
    }

    /// Consume the boundary after CHRONOS performs the required observation.
    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, Z80Error> {
        match self.execution {
            Execution::InstructionBoundary { opcode } => {
                self.execution = Execution::Ready;
                Ok(opcode)
            }
            _ => Err(Z80Error::NoInstructionBoundary),
        }
    }

    pub fn snapshot(&self) -> Z80Snapshot {
        let execution = match self.execution {
            Execution::Ready => Z80ExecutionSnapshot::Ready,
            Execution::M1(m1) => Z80ExecutionSnapshot::M1(m1.into()),
            Execution::InstructionBoundary { opcode } => {
                Z80ExecutionSnapshot::InstructionBoundary { opcode }
            }
            Execution::Fault { opcode, address } => Z80ExecutionSnapshot::Fault { opcode, address },
        };
        Z80Snapshot {
            registers: self.registers,
            next_transaction_id: self.next_transaction_id,
            execution,
        }
    }

    pub fn restore(snapshot: Z80Snapshot) -> Result<Self, Z80Error> {
        let execution = match snapshot.execution {
            Z80ExecutionSnapshot::Ready => Execution::Ready,
            Z80ExecutionSnapshot::M1(state) => {
                let expected_r =
                    (snapshot.registers.r & 0x80) | (snapshot.registers.r.wrapping_add(1) & 0x7F);
                let expected_refresh = u16::from_be_bytes([snapshot.registers.i, expected_r]);
                let phase_valid = match state.phase {
                    M1Phase::T1 | M1Phase::T2 => state.opcode.is_none() && state.wait_tstates == 0,
                    M1Phase::Wait | M1Phase::T3 => state.opcode.is_none(),
                    M1Phase::T4 => state.opcode.is_some(),
                };
                if state.transaction_id >= snapshot.next_transaction_id
                    || state.address != snapshot.registers.pc
                    || state.refresh_after_m1 != expected_r
                    || state.refresh_address != expected_refresh
                    || !phase_valid
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::M1(M1State {
                    transaction_id: state.transaction_id,
                    address: state.address,
                    refresh_address: state.refresh_address,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                    wait_tstates: state.wait_tstates,
                    opcode: state.opcode,
                })
            }
            Z80ExecutionSnapshot::InstructionBoundary { opcode } if opcode == 0x00 => {
                Execution::InstructionBoundary { opcode }
            }
            Z80ExecutionSnapshot::Fault { opcode, address } => Execution::Fault { opcode, address },
            _ => return Err(Z80Error::InvalidSnapshot),
        };
        Ok(Self {
            registers: snapshot.registers,
            next_transaction_id: snapshot.next_transaction_id,
            execution,
        })
    }
}

fn m1_pins(m1: M1State) -> M1Pins {
    let (address, m1_n, mreq_n, rd_n, rfsh_n, wait_sample, opcode_sample) = match m1.phase {
        M1Phase::T1 => (m1.address, false, true, true, true, false, false),
        M1Phase::T2 | M1Phase::Wait | M1Phase::T3 => (
            m1.address,
            false,
            false,
            false,
            true,
            matches!(m1.phase, M1Phase::T2 | M1Phase::Wait),
            m1.phase == M1Phase::T3,
        ),
        M1Phase::T4 => (m1.refresh_address, true, false, true, false, false, false),
    };
    M1Pins {
        transaction_id: m1.transaction_id,
        phase: m1.phase,
        address,
        m1_n,
        mreq_n,
        rd_n,
        rfsh_n,
        wait_sample,
        opcode_sample,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BusSample, M1Phase, Z80, Z80Action, Z80Error, Z80ExecutionSnapshot, Z80Registers,
        Z80TStateInput,
    };

    fn wait(asserted: bool) -> Z80TStateInput {
        Z80TStateInput {
            wait_asserted: Some(asserted),
            opcode_sample: None,
        }
    }
    fn opcode(transaction_id: u64, data: u8) -> Z80TStateInput {
        Z80TStateInput {
            wait_asserted: None,
            opcode_sample: Some(BusSample {
                transaction_id,
                data,
            }),
        }
    }

    #[test]
    fn nop_m1_exposes_fetch_sample_refresh_and_boundary() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x1234,
            i: 0xAB,
            r: 0xFE,
        });
        let id = cpu.begin_instruction().unwrap();
        let Z80Action::M1(t1) = cpu.next_action().unwrap() else {
            panic!("expected T1");
        };
        assert_eq!((t1.phase, t1.address), (M1Phase::T1, 0x1234));
        assert!(!t1.m1_n);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::M1(t2) = cpu.next_action().unwrap() else {
            panic!("expected T2");
        };
        assert!(t2.wait_sample);
        cpu.complete_m1_tstate(wait(false)).unwrap();

        let Z80Action::M1(t3) = cpu.next_action().unwrap() else {
            panic!("expected T3");
        };
        assert!(t3.opcode_sample);
        cpu.complete_m1_tstate(opcode(id, 0x00)).unwrap();

        let Z80Action::M1(t4) = cpu.next_action().unwrap() else {
            panic!("expected T4");
        };
        assert_eq!((t4.phase, t4.address), (M1Phase::T4, 0xABFF));
        assert!(!t4.rfsh_n && !t4.mreq_n);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x00 }
        );
        assert_eq!((cpu.registers().pc, cpu.registers().r), (0x1235, 0xFF));
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
    }

    #[test]
    fn wait_extends_m1_without_changing_transaction_identity() {
        let mut cpu = Z80::new(Z80Registers::default());
        let id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(true)).unwrap();
        let Z80Action::M1(tw) = cpu.next_action().unwrap() else {
            panic!("expected Tw");
        };
        assert_eq!((tw.phase, tw.transaction_id), (M1Phase::Wait, id));
        cpu.complete_m1_tstate(wait(true)).unwrap();
        cpu.complete_m1_tstate(wait(false)).unwrap();
        let Z80Action::M1(t3) = cpu.next_action().unwrap() else {
            panic!("expected T3");
        };
        assert_eq!((t3.transaction_id, t3.phase), (id, M1Phase::T3));
        cpu.complete_m1_tstate(opcode(id, 0x00)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        assert_eq!(cpu.registers().pc, 1);
    }

    #[test]
    fn wrong_sample_identity_and_wrong_phase_are_atomic() {
        let mut cpu = Z80::new(Z80Registers::default());
        let id = cpu.begin_instruction().unwrap();
        let before = cpu.snapshot();
        assert_eq!(
            cpu.complete_m1_tstate(opcode(id, 0)),
            Err(Z80Error::UnexpectedInput)
        );
        assert_eq!(cpu.snapshot(), before);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(false)).unwrap();
        let before_t3 = cpu.snapshot();
        assert_eq!(
            cpu.complete_m1_tstate(opcode(id + 1, 0)),
            Err(Z80Error::WrongTransactionId {
                expected: id,
                received: id + 1
            })
        );
        assert_eq!(cpu.snapshot(), before_t3);
    }

    #[test]
    fn snapshot_restore_preserves_mid_wait_continuation() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4567,
            i: 0x12,
            r: 0xFE,
        });
        cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(true)).unwrap();
        cpu.complete_m1_tstate(wait(true)).unwrap();
        let restored = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(restored.snapshot(), cpu.snapshot());
        assert_eq!(restored.next_action(), cpu.next_action());
    }

    #[test]
    fn restore_rejects_inconsistent_refresh_and_phase_history() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x1000,
            i: 0x34,
            r: 0x7F,
        });
        cpu.begin_instruction().unwrap();
        let mut snapshot = cpu.snapshot();
        let Z80ExecutionSnapshot::M1(mut m1) = snapshot.execution else {
            panic!("expected M1 snapshot");
        };
        m1.refresh_address ^= 1;
        snapshot.execution = Z80ExecutionSnapshot::M1(m1);
        assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));

        let mut cpu = Z80::new(Z80Registers::default());
        cpu.begin_instruction().unwrap();
        let mut snapshot = cpu.snapshot();
        let Z80ExecutionSnapshot::M1(mut m1) = snapshot.execution else {
            panic!("expected M1 snapshot");
        };
        m1.phase = M1Phase::T2;
        m1.wait_tstates = 1;
        snapshot.execution = Z80ExecutionSnapshot::M1(m1);
        assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));
    }

    #[test]
    fn unsupported_opcode_faults_explicitly_after_m1() {
        let mut cpu = Z80::new(Z80Registers::default());
        let id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(false)).unwrap();
        cpu.complete_m1_tstate(opcode(id, 0x76)).unwrap();
        assert_eq!(
            cpu.complete_m1_tstate(Z80TStateInput::default()),
            Err(Z80Error::UnsupportedOpcode {
                opcode: 0x76,
                address: 0
            })
        );
        assert_eq!(
            cpu.next_action(),
            Err(Z80Error::UnsupportedOpcode {
                opcode: 0x76,
                address: 0
            })
        );
    }
}
