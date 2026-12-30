#![forbid(unsafe_code)]

//! Discriminating E7 conformance tests for `sun-z80-core`.
//!
//! Covers:
//! 1. Reserved ED 8T NOP snapshot/restore round-trip (including ED CB/DD/ED/FD)
//!    and `EI` delay expiration across `ED FB`.
//! 2. Atomicity of `complete_uninterrupted_m1`, `complete_uninterrupted_memory_read`
//!    (including DJNZ T1 register mutation), and `complete_uninterrupted_memory_write`
//!    under invalid inputs, plus rejection of 4-T-state reads.
//! 3. Differential equivalence between uninterrupted fast paths and full stepped
//!    T-state execution across all seven opcode spaces (BASE, CB, ED, DD, FD,
//!    DDCB, FDCB).
//! 4. Exact 16-bit `PC` and `SP` wraparound across `0xFFFF <-> 0x0000`.
//! 5. Interrupt priority (`NMI` over `INT`), `EI` delay window, and `HALT` exit.

use sun_bus_core::{
    BusSample, CommitReceipt, PendingBusTransaction, TransactionDescriptor, TransactionKey,
    WaitBoundary, WaitObservation, WaitSource,
};
use sun_device_contracts::{
    DeviceIdentity, DeviceRevision, InterruptAcknowledgeAuthorizationSelector,
    IoCommitRuntimeIdentity, IoOperationId, ProfileIdentity, SoftwareDeviceModelIdentity,
    resolve_software_compatibility_interrupt_acknowledge_authorization,
};
use sun_z80_core::{
    InterruptAcknowledgePhase, M1Phase, MemoryReadPhase, MemoryWritePhase, Z80, Z80Action,
    Z80ArchitecturalState, Z80Error, Z80InterruptMode, Z80Registers, Z80TStateInput,
};

const OWNER: u64 = 1;
const GENERATION: u64 = 1;

fn key(id: u64) -> TransactionKey {
    TransactionKey {
        owner: OWNER,
        id,
        generation: GENERATION,
    }
}

fn make_m1_tokens(id: u64, address: u16, opcode: u8) -> (WaitObservation, BusSample) {
    let (wait_obs, sample, _) = PendingBusTransaction::completed_uninterrupted_opcode_fetch(
        key(id),
        address,
        WaitSource::Fixture,
        opcode,
    )
    .unwrap();
    (wait_obs, sample)
}

fn make_read_tokens(id: u64, address: u16, value: u8) -> (WaitObservation, BusSample) {
    let (wait_obs, sample, _) = PendingBusTransaction::completed_uninterrupted_memory_read(
        key(id),
        address,
        WaitSource::Fixture,
        value,
    )
    .unwrap();
    (wait_obs, sample)
}

fn make_write_tokens(id: u64, address: u16, data: u8) -> (WaitObservation, CommitReceipt) {
    let (wait_obs, receipt, _) =
        PendingBusTransaction::completed_uninterrupted_memory_write_infallible(
            key(id),
            address,
            data,
            id,
            WaitSource::Fixture,
            || {},
        )
        .unwrap();
    (wait_obs, receipt)
}

fn run_instruction_stepped(cpu: &mut Z80, ram: &mut [u8; 65536]) -> Result<(u8, u64), Z80Error> {
    cpu.begin_instruction()?;
    let mut tstates = 0u64;
    loop {
        match cpu.next_action() {
            Err(Z80Error::NoInstructionActive) => return Ok((0x00, tstates)),
            Err(err) => return Err(err),
            Ok(Z80Action::M1(pins)) => {
                let (wait_obs, sample) = make_m1_tokens(
                    pins.transaction_id,
                    pins.address,
                    ram[usize::from(pins.address)],
                );
                let input = match pins.phase {
                    M1Phase::T1 | M1Phase::T4 => Z80TStateInput::default(),
                    M1Phase::T2 | M1Phase::Wait => Z80TStateInput {
                        wait_observation: Some(wait_obs),
                        ..Z80TStateInput::default()
                    },
                    M1Phase::T3 => Z80TStateInput {
                        opcode_sample: Some(sample),
                        ..Z80TStateInput::default()
                    },
                };
                cpu.complete_m1_tstate(input)?;
                tstates += 1;
            }
            Ok(Z80Action::MemoryRead(pins)) => {
                let (wait_obs, sample) = make_read_tokens(
                    pins.transaction_id,
                    pins.address,
                    ram[usize::from(pins.address)],
                );
                let input = match pins.phase {
                    MemoryReadPhase::T1 | MemoryReadPhase::T4 => Z80TStateInput::default(),
                    MemoryReadPhase::T2 | MemoryReadPhase::Wait => Z80TStateInput {
                        wait_observation: Some(wait_obs),
                        ..Z80TStateInput::default()
                    },
                    MemoryReadPhase::T3 => Z80TStateInput {
                        memory_sample: Some(sample),
                        ..Z80TStateInput::default()
                    },
                };
                cpu.complete_memory_read_tstate(input)?;
                tstates += 1;
            }
            Ok(Z80Action::MemoryWrite(pins)) => {
                let (wait_obs, receipt) =
                    make_write_tokens(pins.transaction_id, pins.address, pins.data);
                let input = match pins.phase {
                    MemoryWritePhase::T1 => Z80TStateInput::default(),
                    MemoryWritePhase::T2 | MemoryWritePhase::Wait => Z80TStateInput {
                        wait_observation: Some(wait_obs),
                        ..Z80TStateInput::default()
                    },
                    MemoryWritePhase::T3 => {
                        ram[usize::from(pins.address)] = pins.data;
                        Z80TStateInput {
                            memory_commit: Some(receipt),
                            ..Z80TStateInput::default()
                        }
                    }
                };
                cpu.complete_memory_write_tstate(input)?;
                tstates += 1;
            }
            Ok(Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. }) => {
                cpu.complete_internal_tstate(Z80TStateInput::default())?;
                tstates += 1;
            }
            Ok(Z80Action::InstructionBoundary { .. }) => {
                let opcode = cpu.acknowledge_instruction_boundary()?;
                return Ok((opcode, tstates));
            }
            Ok(Z80Action::InterruptAcknowledge(pins)) => {
                let tx_key = key(pins.transaction_id);
                let selector = InterruptAcknowledgeAuthorizationSelector::new(
                    ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                    SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                    DeviceIdentity::new(
                        "sms-physical-identity-unresolved",
                        DeviceRevision::Unknown,
                    )
                    .unwrap(),
                    IoOperationId::new("sms1.vdp.interrupt-acknowledge").unwrap(),
                );
                let runtime =
                    IoCommitRuntimeIdentity::new(tx_key.owner, tx_key.generation).unwrap();
                let auth = resolve_software_compatibility_interrupt_acknowledge_authorization(
                    selector, runtime,
                )
                .unwrap();
                let mut tx = PendingBusTransaction::new(
                    TransactionDescriptor::interrupt_acknowledge_authorized(
                        tx_key,
                        pins.address,
                        1,
                        auth,
                    )
                    .unwrap(),
                )
                .unwrap();
                tx.begin().unwrap();
                let w0 = tx
                    .record_wait_sample(
                        tx_key,
                        0,
                        WaitSource::Fixture,
                        WaitBoundary::T2Falling,
                        false,
                    )
                    .unwrap();
                let w1 = tx
                    .record_wait_sample(
                        tx_key,
                        1,
                        WaitSource::Fixture,
                        WaitBoundary::TwFalling,
                        false,
                    )
                    .unwrap();
                let w2 = tx
                    .record_wait_sample(
                        tx_key,
                        2,
                        WaitSource::Fixture,
                        WaitBoundary::TwFalling,
                        false,
                    )
                    .unwrap();
                let input = match pins.phase {
                    InterruptAcknowledgePhase::T1
                    | InterruptAcknowledgePhase::T3
                    | InterruptAcknowledgePhase::T4 => Z80TStateInput::default(),
                    InterruptAcknowledgePhase::T2 => Z80TStateInput {
                        wait_observation: Some(w0),
                        ..Z80TStateInput::default()
                    },
                    InterruptAcknowledgePhase::Tw1 => Z80TStateInput {
                        wait_observation: Some(w1),
                        ..Z80TStateInput::default()
                    },
                    InterruptAcknowledgePhase::Tw2 | InterruptAcknowledgePhase::TwExternal => {
                        Z80TStateInput {
                            wait_observation: Some(w2),
                            ..Z80TStateInput::default()
                        }
                    }
                };
                cpu.complete_interrupt_acknowledge_tstate(input, None)?;
                tstates += 1;
            }
            Ok(other) => panic!("unexpected action in stepped runner: {other:?}"),
        }
    }
}

fn run_instruction_fast_path(cpu: &mut Z80, ram: &mut [u8; 65536]) -> Result<(u8, u64), Z80Error> {
    cpu.begin_instruction()?;
    let mut tstates = 0u64;
    loop {
        match cpu.next_action()? {
            Z80Action::M1(pins) if pins.phase == M1Phase::T1 => {
                let (wait_obs, sample) = make_m1_tokens(
                    pins.transaction_id,
                    pins.address,
                    ram[usize::from(pins.address)],
                );
                cpu.complete_uninterrupted_m1(wait_obs, sample)?;
                tstates += 4;
            }
            Z80Action::MemoryRead(pins) if cpu.is_three_tstate_memory_read_t1() => {
                let (wait_obs, sample) = make_read_tokens(
                    pins.transaction_id,
                    pins.address,
                    ram[usize::from(pins.address)],
                );
                cpu.complete_uninterrupted_memory_read(wait_obs, sample)?;
                tstates += 3;
            }
            Z80Action::MemoryRead(pins) => {
                let (wait_obs, sample) = make_read_tokens(
                    pins.transaction_id,
                    pins.address,
                    ram[usize::from(pins.address)],
                );
                let input = match pins.phase {
                    MemoryReadPhase::T1 | MemoryReadPhase::T4 => Z80TStateInput::default(),
                    MemoryReadPhase::T2 | MemoryReadPhase::Wait => Z80TStateInput {
                        wait_observation: Some(wait_obs),
                        ..Z80TStateInput::default()
                    },
                    MemoryReadPhase::T3 => Z80TStateInput {
                        memory_sample: Some(sample),
                        ..Z80TStateInput::default()
                    },
                };
                cpu.complete_memory_read_tstate(input)?;
                tstates += 1;
            }
            Z80Action::MemoryWrite(pins) if pins.phase == MemoryWritePhase::T1 => {
                let (wait_obs, receipt) =
                    make_write_tokens(pins.transaction_id, pins.address, pins.data);
                ram[usize::from(pins.address)] = pins.data;
                cpu.complete_uninterrupted_memory_write(wait_obs, receipt)?;
                tstates += 3;
            }
            Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. } => {
                cpu.complete_internal_tstate(Z80TStateInput::default())?;
                tstates += 1;
            }
            Z80Action::InstructionBoundary { .. } => {
                let opcode = cpu.acknowledge_instruction_boundary()?;
                return Ok((opcode, tstates));
            }
            other => panic!("unexpected action in fast-path runner: {other:?}"),
        }
    }
}

fn is_implemented_non_nop_ed(opcode: u8) -> bool {
    matches!(
        opcode,
        0x40..=0x76
            | 0x78..=0x7E
            | 0xA0..=0xA3
            | 0xA8..=0xAB
            | 0xB0..=0xB3
            | 0xB8..=0xBB
    )
}

#[test]
fn ed_reserved_opcodes_preserve_snapshot_roundtrip_and_expire_ei_delay() {
    // 1. Every reserved ED opcode (including ED CB, ED DD, ED ED, ED FD, ED FB)
    //    must round-trip cleanly through Z80::snapshot() -> Z80::restore() at
    //    its instruction boundary.
    let mut reserved_count = 0usize;
    for opcode in 0x00u8..=0xFF {
        if is_implemented_non_nop_ed(opcode) {
            continue;
        }
        reserved_count += 1;

        let mut ram = [0u8; 65536];
        ram[0x0100] = 0xED;
        ram[0x0101] = opcode;

        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.f = 0x55;
        arch.wz = Some(0xBEEF);
        let regs = Z80Registers {
            pc: 0x0100,
            sp: 0xDFF0,
            a: 0x42,
            bc: 0x1122,
            de: 0x3344,
            hl: 0x5566,
            i: 0x12,
            r: 0x80,
        };
        let mut cpu = Z80::new_with_identity_and_architectural_state(regs, arch, OWNER, GENERATION);
        cpu.begin_instruction().unwrap();

        // Execute both M1 cycles (ED prefix + reserved sub-opcode).
        for expected_addr in [0x0100u16, 0x0101u16] {
            let Z80Action::M1(pins) = cpu.next_action().unwrap() else {
                panic!("expected M1 at {expected_addr:#06X} for ED {opcode:#04X}");
            };
            assert_eq!(pins.address, expected_addr);
            let (w, s) = make_m1_tokens(
                pins.transaction_id,
                pins.address,
                ram[usize::from(pins.address)],
            );
            cpu.complete_uninterrupted_m1(w, s).unwrap();
        }

        // Snapshot at instruction boundary MUST restore cleanly (regression for ED CB/DD/ED/FD).
        let boundary_snap = cpu.snapshot();
        let mut restored = Z80::restore(boundary_snap).unwrap_or_else(|err| {
            panic!("restore failed at boundary for ED {opcode:#04X}: {err:?}")
        });
        assert_eq!(restored.acknowledge_instruction_boundary().unwrap(), opcode);
        assert_eq!(restored.registers().pc, 0x0102);
        assert_eq!(restored.registers().r, 0x82);
        assert_eq!(restored.architectural_state().f, 0x55);
        assert_eq!(restored.architectural_state().wz, Some(0xBEEF));
    }
    assert_eq!(reserved_count, 178);

    // 2. EI (0xFB) followed by reserved ED FB must expire ei_delay and accept
    //    a pending maskable INT at the ED FB instruction boundary.
    let mut ram = [0u8; 65536];
    ram[0x0200] = 0xFB; // EI
    ram[0x0201] = 0xED; // reserved ED FB (8T NOP)
    ram[0x0202] = 0xFB;

    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.interrupt_mode = Z80InterruptMode::Mode1;
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x0200,
            sp: 0xDFF0,
            ..Z80Registers::default()
        },
        arch,
        OWNER,
        GENERATION,
    );
    cpu.set_interrupt_lines(true, false);

    let (op1, t1) = run_instruction_fast_path(&mut cpu, &mut ram).unwrap();
    assert_eq!((op1, t1), (0xFB, 4));
    assert!(cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().ei_delay);
    assert!(!cpu.architectural_state().int_accept_pending);

    let (op2, t2) = run_instruction_fast_path(&mut cpu, &mut ram).unwrap();
    assert_eq!((op2, t2), (0xFB, 8));
    assert!(
        !cpu.architectural_state().ei_delay,
        "ED FB is a reserved NOP, not EI, so ei_delay must expire"
    );
    assert!(
        cpu.architectural_state().int_accept_pending,
        "pending INT must be accepted at the ED FB boundary after EI"
    );
    assert!(!cpu.architectural_state().iff1);
}

#[test]
fn uninterrupted_fast_paths_are_atomic_on_error_and_reject_4t_reads() {
    // 1. DJNZ displacement read: invalid memory_sample must NOT mutate B, PC, or phase.
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x1000,
            bc: 0x0500,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState::synthetic_zeroed(),
        OWNER,
        GENERATION,
    );
    cpu.begin_instruction().unwrap();
    let Z80Action::M1(m1) = cpu.next_action().unwrap() else {
        panic!("expected M1");
    };
    let (w, s) = make_m1_tokens(m1.transaction_id, m1.address, 0x10);
    cpu.complete_uninterrupted_m1(w, s).unwrap();
    // Advance DJNZ's 1 internal T-state before displacement read.
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let Z80Action::MemoryRead(rd) = cpu.next_action().unwrap() else {
        panic!("expected DJNZ MemoryRead");
    };
    let before_djnz = cpu.snapshot();
    let (valid_wait, _) = make_read_tokens(rd.transaction_id, rd.address, 0x02);
    let (_, wrong_key_sample) = make_read_tokens(rd.transaction_id + 99, rd.address, 0x02);
    assert!(matches!(
        cpu.complete_uninterrupted_memory_read(valid_wait, wrong_key_sample),
        Err(Z80Error::WrongTransactionKey { .. })
    ));
    assert_eq!(
        cpu.snapshot(),
        before_djnz,
        "DJNZ fast-path error must not mutate B, PC, or phase"
    );

    // 2. MemoryWrite: invalid commit receipt must NOT mutate phase from T1 to T3.
    let mut cpu_wr = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x2000,
            a: 0x99,
            hl: 0xC000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState::synthetic_zeroed(),
        OWNER,
        GENERATION,
    );
    cpu_wr.begin_instruction().unwrap();
    let Z80Action::M1(m1) = cpu_wr.next_action().unwrap() else {
        panic!("expected M1");
    };
    let (w, s) = make_m1_tokens(m1.transaction_id, m1.address, 0x77); // LD (HL),A
    cpu_wr.complete_uninterrupted_m1(w, s).unwrap();
    let Z80Action::MemoryWrite(wr) = cpu_wr.next_action().unwrap() else {
        panic!("expected MemoryWrite");
    };
    let before_wr = cpu_wr.snapshot();
    let (valid_wait, _) = make_write_tokens(wr.transaction_id, wr.address, wr.data);
    let (_, wrong_receipt) = make_write_tokens(wr.transaction_id + 99, wr.address, wr.data);
    assert!(matches!(
        cpu_wr.complete_uninterrupted_memory_write(valid_wait, wrong_receipt),
        Err(Z80Error::WrongTransactionKey { .. })
    ));
    assert_eq!(
        cpu_wr.snapshot(),
        before_wr,
        "MemoryWrite fast-path error must not mutate phase"
    );

    // 3. 4-T-state MemoryRead (INC (HL)) must be rejected by complete_uninterrupted_memory_read.
    let mut cpu_4t = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x3000,
            hl: 0xC100,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState::synthetic_zeroed(),
        OWNER,
        GENERATION,
    );
    cpu_4t.begin_instruction().unwrap();
    let Z80Action::M1(m1) = cpu_4t.next_action().unwrap() else {
        panic!("expected M1");
    };
    let (w, s) = make_m1_tokens(m1.transaction_id, m1.address, 0x34); // INC (HL)
    cpu_4t.complete_uninterrupted_m1(w, s).unwrap();
    assert!(!cpu_4t.is_three_tstate_memory_read_t1());
    let Z80Action::MemoryRead(rd) = cpu_4t.next_action().unwrap() else {
        panic!("expected 4T MemoryRead");
    };
    let before_4t = cpu_4t.snapshot();
    let (w, s) = make_read_tokens(rd.transaction_id, rd.address, 0x10);
    assert_eq!(
        cpu_4t.complete_uninterrupted_memory_read(w, s),
        Err(Z80Error::UnexpectedInput)
    );
    assert_eq!(cpu_4t.snapshot(), before_4t);
}

#[test]
fn uninterrupted_fast_paths_match_stepped_tstate_execution_across_all_seven_spaces() {
    // Program exercising BASE, CB, ED (including block & reserved 8T NOPs),
    // DD, FD, DDCB, and FDCB.
    let program: &[u8] = &[
        // BASE: LD, ALU, DAA, CPL, SCF, CCF, PUSH/POP, CALL/RET, DJNZ
        0x3E, 0x19, // LD A, 0x19
        0xC6, 0x27, // ADD A, 0x27 -> 0x40
        0x27, // DAA
        0x2F, // CPL
        0x37, // SCF
        0x3F, // CCF
        0x01, 0x03, 0x00, // LD BC, 0x0003
        0x21, 0x00, 0xC0, // LD HL, 0xC000
        0x11, 0x10, 0xC0, // LD DE, 0xC010
        0x36, 0x5A, // LD (HL), 0x5A
        0x34, // INC (HL) -> 0x5B
        0xC5, // PUSH BC
        0xD1, // POP DE (now DE = 0x0003)
        0x11, 0x10, 0xC0, // LD DE, 0xC010
        // ED: LDIR (copies 3 bytes C000..C002 -> C010..C012), NEG, ADC HL,DE, RRD, reserved ED
        0xED, 0xB0, // LDIR (3 iterations)
        0xED, 0x44, // NEG
        0xED, 0x5A, // ADC HL, DE
        0xED, 0x67, // RRD
        0xED, 0xCB, // reserved ED CB (8T NOP)
        0xED, 0xFB, // reserved ED FB (8T NOP)
        // CB: RLC B, BIT 3,(HL), SET 7,(HL)
        0xCB, 0x00, // RLC B
        0xCB, 0x5E, // BIT 3, (HL)
        0xCB, 0xFE, // SET 7, (HL)
        // DD & DDCB: LD IX, 0xC020; LD (IX+2), 0x33; RLC (IX+2), C; LD IXH, A
        0xDD, 0x21, 0x20, 0xC0, // LD IX, 0xC020
        0xDD, 0x36, 0x02, 0x33, // LD (IX+2), 0x33
        0xDD, 0xCB, 0x02, 0x01, // RLC (IX+2), C (undocumented copy to C)
        0xDD, 0x67, // LD IXH, A
        // FD & FDCB: LD IY, 0xC030; LD (IY-1), 0x81; SRA (IY-1), D; BIT 7, (IY-1)
        0xFD, 0x21, 0x30, 0xC0, // LD IY, 0xC030
        0xFD, 0x36, 0xFF, 0x81, // LD (IY-1), 0x81
        0xFD, 0xCB, 0xFF, 0x2A, // SRA (IY-1), D
        0xFD, 0xCB, 0xFF, 0x7E, // BIT 7, (IY-1)
        // BASE DJNZ loop (2 iterations)
        0x06, 0x02, // LD B, 2
        0x3C, // INC A
        0x10, 0xFD, // DJNZ -3 (back to INC A)
        0x00, // NOP
    ];

    let mut ram_stepped = [0u8; 65536];
    ram_stepped[0x0100..0x0100 + program.len()].copy_from_slice(program);
    ram_stepped[0xC001] = 0xAA;
    ram_stepped[0xC002] = 0xBB;
    let mut ram_fast = ram_stepped;

    let init_regs = Z80Registers {
        pc: 0x0100,
        sp: 0xDFF0,
        r: 0x81,
        ..Z80Registers::default()
    };
    let mut cpu_stepped = Z80::new_with_identity_and_architectural_state(
        init_regs,
        Z80ArchitecturalState::synthetic_zeroed(),
        OWNER,
        GENERATION,
    );
    let mut cpu_fast = Z80::new_with_identity_and_architectural_state(
        init_regs,
        Z80ArchitecturalState::synthetic_zeroed(),
        OWNER,
        GENERATION,
    );

    let end_pc = 0x0100 + program.len() as u16;
    let mut total_stepped = 0u64;
    let mut total_fast = 0u64;
    let mut steps = 0usize;

    while cpu_stepped.registers().pc != end_pc {
        let (op_s, t_s) = run_instruction_stepped(&mut cpu_stepped, &mut ram_stepped).unwrap();
        let (op_f, t_f) = run_instruction_fast_path(&mut cpu_fast, &mut ram_fast).unwrap();
        total_stepped += t_s;
        total_fast += t_f;
        steps += 1;

        assert_eq!(op_f, op_s, "opcode mismatch at step {steps}");
        assert_eq!(
            t_f, t_s,
            "T-state mismatch at step {steps} (opcode {op_s:#04X})"
        );
        assert_eq!(
            cpu_fast.registers(),
            cpu_stepped.registers(),
            "register mismatch at step {steps}"
        );
        assert_eq!(
            cpu_fast.architectural_state(),
            cpu_stepped.architectural_state(),
            "architectural state (F/WZ/Q/IX/IY/IFF) mismatch at step {steps}"
        );
        assert_eq!(
            cpu_fast.snapshot(),
            cpu_stepped.snapshot(),
            "snapshot mismatch at step {steps}"
        );
    }

    assert!(steps >= 25);
    assert_eq!(total_fast, total_stepped);
    assert_eq!(ram_fast, ram_stepped);
    // Verify key side effects actually occurred.
    assert_eq!(ram_fast[0xC010], 0x5B);
    assert_eq!(ram_fast[0xC011], 0xAA);
    assert_eq!(ram_fast[0xC012], 0xBB);
    assert_eq!(ram_fast[0xC022], 0x66); // RLC 0x33 -> 0x66
    assert_eq!(cpu_fast.registers().bc & 0x00FF, 0x66); // undocumented copy to C
    assert_eq!(ram_fast[0xC02F], 0xC0); // SRA 0x81 -> 0xC0
}

#[test]
fn pc_and_sp_wraparound_at_ffff_0000_is_exact() {
    let mut ram = [0u8; 65536];
    // LD A, 0x42 spanning 0xFFFF -> 0x0000
    ram[0xFFFF] = 0x3E;
    ram[0x0000] = 0x42;
    // PUSH AF with SP = 0x0001 writes high byte to 0x0000 and low byte to 0xFFFF
    ram[0x0001] = 0xF5;
    // POP BC with SP = 0xFFFF reads low byte from 0xFFFF and high byte from 0x0000
    ram[0x0002] = 0xC1;

    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.f = 0xAA;
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0xFFFF,
            sp: 0x0001,
            ..Z80Registers::default()
        },
        arch,
        OWNER,
        GENERATION,
    );

    let (_, t1) = run_instruction_fast_path(&mut cpu, &mut ram).unwrap();
    assert_eq!(t1, 7);
    assert_eq!(cpu.registers().pc, 0x0001);
    assert_eq!(cpu.registers().a, 0x42);

    let (_, t2) = run_instruction_fast_path(&mut cpu, &mut ram).unwrap();
    assert_eq!(t2, 11);
    assert_eq!(cpu.registers().sp, 0xFFFF);
    assert_eq!(ram[0x0000], 0x42); // A (high)
    assert_eq!(ram[0xFFFF], 0xAA); // F (low)

    let (_, t3) = run_instruction_fast_path(&mut cpu, &mut ram).unwrap();
    assert_eq!(t3, 10);
    assert_eq!(cpu.registers().sp, 0x0001);
    assert_eq!(cpu.registers().bc, 0x42AA);
}

#[test]
fn interrupt_priority_nmi_over_int_and_halt_exit_via_im1() {
    // 1. NMI takes priority over simultaneously asserted maskable INT when IFF1=1.
    //    Assert both lines during NOP before acknowledging its instruction boundary.
    let mut ram = [0u8; 65536];
    ram[0x0100] = 0x00; // NOP
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.iff1 = true;
    arch.iff2 = true;
    arch.interrupt_mode = Z80InterruptMode::Mode1;
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x0100,
            sp: 0xDFF0,
            ..Z80Registers::default()
        },
        arch,
        OWNER,
        GENERATION,
    );
    cpu.begin_instruction().unwrap();
    let Z80Action::M1(pins) = cpu.next_action().unwrap() else {
        panic!("expected M1");
    };
    let (w, s) = make_m1_tokens(pins.transaction_id, pins.address, 0x00);
    cpu.complete_uninterrupted_m1(w, s).unwrap();
    // Assert both INT and NMI before instruction-boundary acknowledgement.
    cpu.set_interrupt_lines(true, true);
    assert_eq!(cpu.acknowledge_instruction_boundary().unwrap(), 0x00);
    assert!(
        !cpu.architectural_state().int_accept_pending,
        "NMI must suppress maskable INT acceptance at the same boundary"
    );
    assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);

    // Next begin_instruction enters NMI acknowledge (11T -> PC = 0x0066, IFF1=0, IFF2=1).
    let (_, t_nmi) = run_instruction_stepped(&mut cpu, &mut ram).unwrap();
    assert_eq!(t_nmi, 11);
    assert_eq!(cpu.registers().pc, 0x0066);
    assert_eq!(cpu.registers().sp, 0xDFEE);
    assert_eq!(u16::from_le_bytes([ram[0xDFEE], ram[0xDFEF]]), 0x0101);
    assert!(!cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);

    // 2. HALT + INT (IM1): exits HALT and enters 0x0038 in 13 T-states (6T INTACK + 1T + 3T + 3T).
    let mut ram2 = [0u8; 65536];
    ram2[0x0200] = 0x76; // HALT
    let mut arch2 = Z80ArchitecturalState::synthetic_zeroed();
    arch2.iff1 = true;
    arch2.iff2 = true;
    arch2.interrupt_mode = Z80InterruptMode::Mode1;
    let mut cpu2 = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x0200,
            sp: 0xDFF0,
            ..Z80Registers::default()
        },
        arch2,
        OWNER,
        GENERATION,
    );
    let (_, t_halt) = run_instruction_stepped(&mut cpu2, &mut ram2).unwrap();
    assert_eq!(t_halt, 4);
    assert!(cpu2.architectural_state().halted);

    // Assert INT during HALT; repeated HALT M1 boundary accepts INT and clears halted.
    cpu2.set_interrupt_lines(true, false);
    let (_, t_halt_m1) = run_instruction_stepped(&mut cpu2, &mut ram2).unwrap();
    assert_eq!(t_halt_m1, 4);
    assert!(!cpu2.architectural_state().halted);
    assert!(cpu2.architectural_state().int_accept_pending);

    let (_, t_im1) = run_instruction_stepped(&mut cpu2, &mut ram2).unwrap();
    assert_eq!(t_im1, 13);
    assert_eq!(cpu2.registers().pc, 0x0038);
    assert_eq!(cpu2.registers().sp, 0xDFEE);
    assert_eq!(u16::from_le_bytes([ram2[0xDFEE], ram2[0xDFEF]]), 0x0201);
    assert_eq!(cpu2.architectural_state().wz, Some(0x0038));
}
