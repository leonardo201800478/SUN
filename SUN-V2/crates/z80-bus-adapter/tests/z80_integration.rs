use std::cell::Cell;

use sun_bus_core::{BusBoundary, WaitBoundary, WaitSource};
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_core::{
    M1Phase, MemoryReadPhase, MemoryWritePhase, Z80, Z80Action, Z80Registers, Z80TStateInput,
};

fn drive_m1(cpu: &mut Z80, adapter: &mut Z80BusAdapter, opcode: u8) {
    loop {
        let action = cpu.next_action().unwrap();
        let Z80Action::M1(pins) = action else {
            panic!("expected M1 action");
        };
        let key = adapter.admit_action(action).unwrap();

        match pins.phase {
            M1Phase::T1 => cpu
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap(),
            M1Phase::T2 => {
                let wait = adapter
                    .record_wait_sample(
                        key,
                        0,
                        WaitSource::Fixture,
                        WaitBoundary::T2Falling,
                        false,
                    )
                    .unwrap();
                cpu.complete_m1_tstate(Z80TStateInput {
                    wait_observation: Some(wait),
                    ..Z80TStateInput::default()
                })
                .unwrap();
            }
            M1Phase::Wait => panic!("unexpected WAIT extension in fixture"),
            M1Phase::T3 => {
                let sample = adapter
                    .sample_read(key, 0, BusBoundary::M1OpcodeT3, opcode as u64)
                    .unwrap();
                cpu.complete_m1_tstate(Z80TStateInput {
                    opcode_sample: Some(sample),
                    ..Z80TStateInput::default()
                })
                .unwrap();
            }
            M1Phase::T4 => {
                cpu.complete_m1_tstate(Z80TStateInput::default())
                    .unwrap();
                adapter.complete(key).unwrap();
                break;
            }
        }
    }
}

fn drive_memory_read(cpu: &mut Z80, adapter: &mut Z80BusAdapter, value: u8) {
    loop {
        let action = cpu.next_action().unwrap();
        let Z80Action::MemoryRead(pins) = action else {
            panic!("expected memory-read action");
        };
        let key = adapter.admit_action(action).unwrap();

        match pins.phase {
            MemoryReadPhase::T1 => cpu
                .complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap(),
            MemoryReadPhase::T2 => {
                let wait = adapter
                    .record_wait_sample(
                        key,
                        0,
                        WaitSource::Fixture,
                        WaitBoundary::T2Falling,
                        false,
                    )
                    .unwrap();
                cpu.complete_memory_read_tstate(Z80TStateInput {
                    wait_observation: Some(wait),
                    ..Z80TStateInput::default()
                })
                .unwrap();
            }
            MemoryReadPhase::Wait => panic!("unexpected WAIT extension in fixture"),
            MemoryReadPhase::T3 => {
                let sample = adapter
                    .sample_read(key, 0, BusBoundary::MemoryReadT3, value as u64)
                    .unwrap();
                cpu.complete_memory_read_tstate(Z80TStateInput {
                    memory_sample: Some(sample),
                    ..Z80TStateInput::default()
                })
                .unwrap();
                adapter.complete(key).unwrap();
                break;
            }
        }
    }
}

fn drive_memory_write(
    cpu: &mut Z80,
    adapter: &mut Z80BusAdapter,
    effects: &Cell<u8>,
) {
    loop {
        let action = cpu.next_action().unwrap();
        let Z80Action::MemoryWrite(pins) = action else {
            panic!("expected memory-write action");
        };
        let key = adapter.admit_action(action).unwrap();

        match pins.phase {
            MemoryWritePhase::T1 => cpu
                .complete_memory_write_tstate(Z80TStateInput::default())
                .unwrap(),
            MemoryWritePhase::T2 => {
                let wait = adapter
                    .record_wait_sample(
                        key,
                        0,
                        WaitSource::Fixture,
                        WaitBoundary::T2Falling,
                        false,
                    )
                    .unwrap();
                cpu.complete_memory_write_tstate(Z80TStateInput {
                    wait_observation: Some(wait),
                    ..Z80TStateInput::default()
                })
                .unwrap();
            }
            MemoryWritePhase::Wait => panic!("unexpected WAIT extension in fixture"),
            MemoryWritePhase::T3 => {
                assert!(pins.commit_boundary);
                assert!(!pins.mreq_n && !pins.wr_n);
                let receipt = adapter
                    .commit_write(
                        key,
                        0,
                        BusBoundary::MemoryWriteWrDeassert,
                        0xD00D,
                        || {
                            effects.set(effects.get() + 1);
                            Ok::<(), ()>(())
                        },
                    )
                    .unwrap();
                cpu.complete_memory_write_tstate(Z80TStateInput {
                    memory_commit: Some(receipt),
                    ..Z80TStateInput::default()
                })
                .unwrap();
                adapter.complete(key).unwrap();
                break;
            }
        }
    }
}

#[test]
fn cpu_and_adapter_execute_nop_through_one_m1_ledger() {
    let owner = 0x51;
    let generation = 4;
    let mut cpu = Z80::new_with_identity(Z80Registers::default(), owner, generation);
    let mut adapter = Z80BusAdapter::new(owner, generation);

    cpu.begin_instruction().unwrap();
    drive_m1(&mut cpu, &mut adapter, 0x00);

    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
    assert!(!adapter.has_pending_transaction());
}

#[test]
fn cpu_and_adapter_execute_ld_a_immediate_through_read_ledger() {
    let owner = 0x52;
    let generation = 5;
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x0100,
            ..Z80Registers::default()
        },
        owner,
        generation,
    );
    let mut adapter = Z80BusAdapter::new(owner, generation);

    cpu.begin_instruction().unwrap();
    drive_m1(&mut cpu, &mut adapter, 0x3E);
    drive_memory_read(&mut cpu, &mut adapter, 0x42);

    assert_eq!(cpu.registers().a, 0x42);
    assert_eq!(cpu.registers().pc, 0x0102);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x3E));
    assert!(!adapter.has_pending_transaction());
}

#[test]
fn cpu_and_adapter_commit_ld_hl_a_once_at_wr_deactivation() {
    let owner = 0x53;
    let generation = 6;
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x2000,
            a: 0x7F,
            hl: 0xC000,
            ..Z80Registers::default()
        },
        owner,
        generation,
    );
    let mut adapter = Z80BusAdapter::new(owner, generation);
    let effects = Cell::new(0_u8);

    cpu.begin_instruction().unwrap();
    drive_m1(&mut cpu, &mut adapter, 0x77);
    drive_memory_write(&mut cpu, &mut adapter, &effects);

    assert_eq!(effects.get(), 1);
    assert_eq!(cpu.registers().pc, 0x2001);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x77));
    assert!(!adapter.has_pending_transaction());
}
