use super::{
    InternalTStatePhase, InterruptAcknowledgePhase, IoCyclePhase, M1Phase, M1Prefix, M1Purpose,
    M1Snapshot, MemoryReadPhase, MemoryReadPurpose, MemoryReadSnapshot, MemoryWritePhase,
    MemoryWritePurpose, MemoryWriteSnapshot, RelativeJumpSnapshot, RstPreWriteSnapshot, Z80,
    Z80_SNAPSHOT_VERSION, Z80AbsoluteRegisterPair, Z80Action, Z80AlternateRegisters,
    Z80ArchitecturalState, Z80Error, Z80ExecutionSnapshot, Z80InterruptLines, Z80InterruptMode,
    Z80Register8, Z80RegisterPair, Z80Registers, Z80ResetPolicy, Z80TStateInput,
    register_transfer_fields,
};
use std::cell::Cell;
use sun_bus_core::{
    BusBoundary, BusOperation, CommitPlan, EvidenceClass, PendingBusTransaction,
    TransactionDescriptor, TransactionKey, WaitBoundary, WaitSource,
};
use sun_device_contracts::{
    DeviceIdentity, DeviceRevision, EvidenceClass as DeviceEvidenceClass,
    InterruptAcknowledgeAuthorizationSelector, IoCommitAuthorization,
    IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection, IoOperationId,
    IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
    IoReadEffectDisposition, IoReadOperationContract, IoReadSampleBoundary, PortMatch,
    ProfileIdentity, SoftwareDeviceModelIdentity, TestEvidence,
    resolve_software_compatibility_interrupt_acknowledge_authorization,
};

fn key(id: u64) -> TransactionKey {
    TransactionKey {
        owner: 0,
        id,
        generation: 0,
    }
}

fn io_key(id: u64) -> TransactionKey {
    TransactionKey {
        owner: 1,
        id,
        generation: 1,
    }
}

fn wait(id: u64, sample_id: u32, boundary: WaitBoundary, asserted: bool) -> Z80TStateInput {
    wait_for_key(key(id), sample_id, boundary, asserted)
}

fn io_wait(id: u64, sample_id: u32, boundary: WaitBoundary, asserted: bool) -> Z80TStateInput {
    wait_for_key(io_key(id), sample_id, boundary, asserted)
}

fn intack_stack_write_receipt(
    transaction_id: u64,
    address: u16,
    data: u8,
) -> sun_bus_core::CommitReceipt {
    let transaction_key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::memory_write(transaction_key, address, data).unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let receipt = ledger
        .commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            (u64::from(address) << 8) | u64::from(data),
            || Ok::<(), ()>(()),
        )
        .unwrap();
    ledger.complete().unwrap();
    receipt
}

fn complete_stack_write(cpu: &mut Z80, transaction_id: u64, address: u16, data: u8) {
    let Z80Action::MemoryWrite(pins) = cpu.next_action().unwrap() else {
        panic!("stack memory write expected");
    };
    assert_eq!(pins.transaction_id, transaction_id);
    assert_eq!(pins.address, address);
    assert_eq!(pins.data, data);
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_memory_write_tstate(wait_for_key(
        io_key(transaction_id),
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_memory_write_tstate(Z80TStateInput {
        memory_commit: Some(intack_stack_write_receipt(transaction_id, address, data)),
        ..Z80TStateInput::default()
    })
    .unwrap();
}

fn wait_for_key(
    transaction_key: TransactionKey,
    sample_id: u32,
    _boundary: WaitBoundary,
    asserted: bool,
) -> Z80TStateInput {
    let descriptor = TransactionDescriptor::new(
        transaction_key,
        BusOperation::MemoryRead,
        0,
        None,
        &[sun_bus_core::SamplePlan {
            marker_id: 0,
            boundary: BusBoundary::MemoryReadT3,
            evidence: sun_bus_core::EvidenceClass::Inference,
        }],
        &[],
        false,
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == sample_id { asserted } else { true },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        opcode_sample: None,
        memory_sample: None,
        memory_commit: None,
        io_sample: None,
        io_commit: None,
    }
}

fn write_wait(
    transaction_id: u64,
    address: u16,
    data: u8,
    sample_id: u32,
    asserted: bool,
) -> Z80TStateInput {
    let transaction_key = key(transaction_id);
    let mut ledger = PendingBusTransaction::new(
        TransactionDescriptor::memory_write(transaction_key, address, data).unwrap(),
    )
    .unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == sample_id { asserted } else { true },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        ..Z80TStateInput::default()
    }
}

fn memory(transaction_id: u64, data: u8) -> Z80TStateInput {
    memory_for_key(key(transaction_id), data)
}

fn memory_io(transaction_id: u64, data: u8) -> Z80TStateInput {
    memory_for_key(io_key(transaction_id), data)
}

fn memory_for_key(transaction_key: TransactionKey, data: u8) -> Z80TStateInput {
    let mut ledger =
        PendingBusTransaction::new(TransactionDescriptor::memory_read(transaction_key, 0).unwrap())
            .unwrap();
    ledger.begin().unwrap();
    let sample = ledger
        .sample(transaction_key, 0, BusBoundary::MemoryReadT3, data as u64)
        .unwrap();
    Z80TStateInput {
        wait_observation: None,
        opcode_sample: None,
        memory_sample: Some(sample),
        memory_commit: None,
        io_sample: None,
        io_commit: None,
    }
}

fn im2_memory_at(transaction_id: u64, address: u16, data: u8) -> Z80TStateInput {
    let key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::memory_read(key, address).unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let sample = ledger
        .sample(key, 0, BusBoundary::MemoryReadT3, u64::from(data))
        .unwrap();
    Z80TStateInput {
        memory_sample: Some(sample),
        ..Z80TStateInput::default()
    }
}

fn im2_interrupt_vector_sample(transaction_id: u64, vector: u8) -> sun_bus_core::BusSample {
    let key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::new(
        key,
        sun_bus_core::BusOperation::MemoryRead,
        0,
        None,
        &[sun_bus_core::SamplePlan {
            marker_id: 0,
            boundary: BusBoundary::InterruptVectorT3,
            evidence: sun_bus_core::EvidenceClass::Inference,
        }],
        &[],
        false,
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    ledger
        .sample(key, 0, BusBoundary::InterruptVectorT3, u64::from(vector))
        .unwrap()
}

fn complete_im2_memory_read_cycle(cpu: &mut Z80, transaction_id: u64, address: u16, data: u8) {
    let Z80Action::MemoryRead(pins) = cpu.next_action().unwrap() else {
        panic!("IM2 vector-table memory read expected");
    };
    assert_eq!(pins.transaction_id, transaction_id);
    assert_eq!(pins.address, address);
    assert_eq!(pins.phase, MemoryReadPhase::T1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_memory_read_tstate(wait_for_key(
        io_key(transaction_id),
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_memory_read_tstate(im2_memory_at(transaction_id, address, data))
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
}

fn opcode(transaction_id: u64, data: u8) -> Z80TStateInput {
    opcode_for_key(key(transaction_id), data)
}

fn opcode_io(transaction_id: u64, data: u8) -> Z80TStateInput {
    opcode_for_key(io_key(transaction_id), data)
}

fn opcode_for_key(transaction_key: TransactionKey, data: u8) -> Z80TStateInput {
    let mut ledger = PendingBusTransaction::new(
        TransactionDescriptor::opcode_fetch(transaction_key, 0).unwrap(),
    )
    .unwrap();
    ledger.begin().unwrap();
    let sample = ledger
        .sample(transaction_key, 0, BusBoundary::M1OpcodeT3, data as u64)
        .unwrap();
    Z80TStateInput {
        wait_observation: None,
        opcode_sample: Some(sample),
        memory_sample: None,
        memory_commit: None,
        io_sample: None,
        io_commit: None,
    }
}

fn execute_single_m1_register_instruction(cpu: &mut Z80, opcode_byte: u8) {
    let initial_pc = cpu.registers().pc;
    let initial_r = cpu.registers().r;
    let id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(id, opcode_byte)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.registers().pc, initial_pc.wrapping_add(1));
    assert_eq!(
        cpu.registers().r,
        (initial_r & 0x80) | (initial_r.wrapping_add(1) & 0x7F)
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
}

fn execute_single_m1_alu_hl_instruction(cpu: &mut Z80, opcode_byte: u8, operand: u8) {
    let address = cpu.registers().hl;
    let original_a = cpu.registers().a;
    let original_f = cpu.architectural_state().f;
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected ALU (HL) memory-read T1");
    };
    assert_eq!(
        (read_t1.phase, read_t1.address),
        (MemoryReadPhase::T1, address)
    );
    let read_id = read_t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(cpu.registers().a, original_a);
    assert_eq!(cpu.architectural_state().f, original_f);

    let Z80Action::MemoryRead(read_t2) = cpu.next_action().unwrap() else {
        panic!("expected ALU (HL) memory-read T2");
    };
    assert_eq!(read_t2.phase, MemoryReadPhase::T2);
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    assert_eq!(cpu.registers().a, original_a);
    assert_eq!(cpu.architectural_state().f, original_f);

    let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
        panic!("expected ALU (HL) memory-read T3");
    };
    assert!(read_t3.data_sample);
    cpu.complete_memory_read_tstate(memory(read_id, operand))
        .unwrap();

    assert_eq!(cpu.registers().pc, 1);
    assert_eq!(cpu.registers().r, 1);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    let boundary_restored = Z80::restore(cpu.snapshot()).unwrap();
    assert_eq!(boundary_restored.snapshot(), cpu.snapshot());
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
}

fn execute_single_m1_immediate_alu_instruction(cpu: &mut Z80, opcode_byte: u8, operand: u8) {
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected immediate ALU operand memory-read T1");
    };
    assert_eq!((read_t1.phase, read_t1.address), (MemoryReadPhase::T1, 1));
    let read_id = read_t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();

    let Z80Action::MemoryRead(read_t2) = cpu.next_action().unwrap() else {
        panic!("expected immediate ALU operand memory-read T2");
    };
    assert_eq!(read_t2.phase, MemoryReadPhase::T2);
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();

    let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
        panic!("expected immediate ALU operand memory-read T3");
    };
    assert!(read_t3.data_sample);
    cpu.complete_memory_read_tstate(memory(read_id, operand))
        .unwrap();

    assert_eq!(cpu.registers().pc, 2);
    assert_eq!(cpu.registers().r, 1);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    let boundary_restored = Z80::restore(cpu.snapshot()).unwrap();
    assert_eq!(boundary_restored.snapshot(), cpu.snapshot());
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
}

fn io_read_authorization(owner_id: u64, generation: u64, port_address: u16) -> IoReadAuthorization {
    IoReadAuthorization::test_fixture(
        IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-z80-read-test", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-z80-read-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-z80-read-test", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("sms1.vdp.read-data-test").unwrap(),
            PortMatch::new(port_address, u16::MAX).unwrap(),
            IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                IoReadEffectDisposition::NoStateMutation,
                IoReadDriveDisposition::FullByteDriven,
            ),
        ),
        TestEvidence {
            digest: [0x6B; 32],
            class: DeviceEvidenceClass::Observation,
            source_locator: "test://z80/io-read",
            source_revision: "z80-read-fixture-1",
            observation_scenario: Some("exact-port-read"),
        },
        IoCommitRuntimeIdentity::new(owner_id, generation).unwrap(),
    )
    .unwrap()
}

fn io_read_wait(id: u64, sample_id: u32, asserted: bool) -> Z80TStateInput {
    let transaction_key = io_key(id);
    let descriptor = TransactionDescriptor::io_read_authorized(
        transaction_key,
        0xA5BE,
        io_read_authorization(transaction_key.owner, transaction_key.generation, 0xA5BE),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        if index == 1 {
            ledger.record_automatic_tw(transaction_key, 0).unwrap();
        }
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == sample_id { asserted } else { true },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        ..Z80TStateInput::default()
    }
}

fn io_write_plan_for(port_address: u16) -> CommitPlan {
    let authorization = IoCommitAuthorization::test_fixture(
        IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-z80-test", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-z80-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-z80-test", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("vdp-control-write-test").unwrap(),
            PortMatch::new(port_address, u16::MAX).unwrap(),
            IoDirection::Write,
        ),
        TestEvidence {
            digest: [0xA5; 32],
            class: DeviceEvidenceClass::Observation,
            source_locator: "test://z80/io-write",
            source_revision: "z80-fixture-1",
            observation_scenario: Some("one-control-write"),
        },
        IoCommitRuntimeIdentity::new(1, 1).unwrap(),
    )
    .unwrap();
    CommitPlan {
        marker_id: 0,
        boundary: BusBoundary::IoWriteOperationCompletion,
        evidence: EvidenceClass::Observation,
        authorization: Some(authorization),
    }
}

fn io_write_wait(id: u64, sample_id: u32, asserted: bool) -> Z80TStateInput {
    io_write_wait_for(id, 0x66BE, 0x66, sample_id, asserted)
}

fn io_write_wait_for(
    id: u64,
    port_address: u16,
    data: u8,
    sample_id: u32,
    asserted: bool,
) -> Z80TStateInput {
    let transaction_key = io_key(id);
    let descriptor = TransactionDescriptor::io_write(
        transaction_key,
        port_address,
        data,
        io_write_plan_for(port_address),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        if index == 1 {
            ledger.record_automatic_tw(transaction_key, 0).unwrap();
        }
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == sample_id { asserted } else { true },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        ..Z80TStateInput::default()
    }
}

fn io_read_sample(id: u64, value: u8) -> Z80TStateInput {
    let transaction_key = io_key(id);
    let descriptor = TransactionDescriptor::io_read_authorized(
        transaction_key,
        0xA5BE,
        io_read_authorization(transaction_key.owner, transaction_key.generation, 0xA5BE),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    ledger
        .record_wait_sample(
            transaction_key,
            0,
            WaitSource::Fixture,
            WaitBoundary::T2Falling,
            false,
        )
        .unwrap();
    ledger.record_automatic_tw(transaction_key, 0).unwrap();
    ledger
        .record_wait_sample(
            transaction_key,
            1,
            WaitSource::Fixture,
            WaitBoundary::TwFalling,
            false,
        )
        .unwrap();
    let sample = ledger
        .sample(
            transaction_key,
            0,
            BusBoundary::IoReadT3Inference,
            u64::from(value),
        )
        .unwrap();
    Z80TStateInput {
        io_sample: Some(sample),
        ..Z80TStateInput::default()
    }
}

fn io_write_commit(id: u64, effect_id: u64) -> Z80TStateInput {
    io_write_commit_for(id, 0x66BE, 0x66, effect_id)
}

fn io_write_commit_for(id: u64, port_address: u16, data: u8, effect_id: u64) -> Z80TStateInput {
    let transaction_key = io_key(id);
    let plan = io_write_plan_for(port_address);
    let descriptor =
        TransactionDescriptor::io_write(transaction_key, port_address, data, plan).unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    ledger
        .record_wait_sample(
            transaction_key,
            0,
            WaitSource::Fixture,
            WaitBoundary::T2Falling,
            false,
        )
        .unwrap();
    ledger.record_automatic_tw(transaction_key, 0).unwrap();
    ledger
        .record_wait_sample(
            transaction_key,
            1,
            WaitSource::Fixture,
            WaitBoundary::TwFalling,
            false,
        )
        .unwrap();
    let receipt = ledger
        .commit_with(transaction_key, 0, plan.boundary, effect_id, || {
            Ok::<(), ()>(())
        })
        .unwrap();
    Z80TStateInput {
        io_commit: Some(receipt),
        ..Z80TStateInput::default()
    }
}

#[test]
fn ld_a_indirect_bc_reads_at_bc_in_seven_tstates_and_restores_pending_read() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x2100,
        a: 0x11,
        bc: 0xFFFF,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x0A)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected BC-indirect memory read");
    };
    assert_eq!(
        (read_t1.phase, read_t1.address),
        (MemoryReadPhase::T1, 0xFFFF)
    );
    let read_id = read_t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();

    let snapshot = cpu.snapshot();
    let mut invalid_snapshot = snapshot;
    invalid_snapshot.registers.bc = 0xC235;
    assert_eq!(
        Z80::restore(invalid_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut restored = Z80::restore(snapshot).unwrap();
    let Z80Action::MemoryRead(read_t2) = restored.next_action().unwrap() else {
        panic!("expected restored memory-read T2");
    };
    assert_eq!(
        (read_t2.phase, read_t2.address),
        (MemoryReadPhase::T2, 0xFFFF)
    );
    restored
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();

    let Z80Action::MemoryRead(read_t3) = restored.next_action().unwrap() else {
        panic!("expected memory-read T3");
    };
    assert!(read_t3.data_sample);
    restored
        .complete_memory_read_tstate(memory(read_id, 0x6D))
        .unwrap();

    assert_eq!(restored.registers().a, 0x6D);
    assert_eq!(restored.architectural_state().wz, Some(0x0000));
    assert_eq!(restored.registers().pc, 0x2101);
    assert_eq!(
        restored.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x0A }
    );
    assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x0A));
}

#[test]
fn ld_a_indirect_de_reads_at_de_in_seven_tstates_and_restores_pending_read() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x2100,
        a: 0x11,
        de: 0xC456,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x1A)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected DE-indirect memory read");
    };
    assert_eq!(
        (read_t1.phase, read_t1.address),
        (MemoryReadPhase::T1, 0xC456)
    );
    let read_id = read_t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();

    let snapshot = cpu.snapshot();
    let mut invalid_snapshot = snapshot;
    invalid_snapshot.registers.de = 0xC457;
    assert_eq!(
        Z80::restore(invalid_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut restored = Z80::restore(snapshot).unwrap();
    let Z80Action::MemoryRead(read_t2) = restored.next_action().unwrap() else {
        panic!("expected restored memory-read T2");
    };
    assert_eq!(
        (read_t2.phase, read_t2.address),
        (MemoryReadPhase::T2, 0xC456)
    );
    restored
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();

    let Z80Action::MemoryRead(read_t3) = restored.next_action().unwrap() else {
        panic!("expected memory-read T3");
    };
    assert!(read_t3.data_sample);
    restored
        .complete_memory_read_tstate(memory(read_id, 0x5E))
        .unwrap();

    assert_eq!(restored.registers().a, 0x5E);
    assert_eq!(restored.architectural_state().wz, Some(0xC457));
    assert_eq!(restored.registers().pc, 0x2101);
    assert_eq!(
        restored.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x1A }
    );
    assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x1A));
}

#[test]
fn ld_a_indirect_hl_reads_at_hl_in_seven_tstates_and_restores_pending_read() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x2000,
        a: 0x11,
        hl: 0xC123,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    let mut tstates = 0;

    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(opcode(m1_id, 0x7E)).unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    tstates += 1;

    assert_eq!(cpu.registers().pc, 0x2001);
    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected indirect memory read");
    };
    assert_eq!(
        (read_t1.phase, read_t1.address),
        (MemoryReadPhase::T1, 0xC123)
    );
    assert!(read_t1.mreq_n && read_t1.rd_n);
    let read_id = read_t1.transaction_id;

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    tstates += 1;

    let snapshot = cpu.snapshot();
    let mut restored = Z80::restore(snapshot).unwrap();
    let Z80Action::MemoryRead(read_t2) = restored.next_action().unwrap() else {
        panic!("expected restored memory-read T2");
    };
    assert_eq!(
        (read_t2.phase, read_t2.address),
        (MemoryReadPhase::T2, 0xC123)
    );
    restored
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;

    let Z80Action::MemoryRead(read_t3) = restored.next_action().unwrap() else {
        panic!("expected memory-read T3");
    };
    assert!(read_t3.data_sample);
    restored
        .complete_memory_read_tstate(memory(read_id, 0xA5))
        .unwrap();
    tstates += 1;

    assert_eq!(tstates, 7);
    assert_eq!(restored.registers().a, 0xA5);
    assert_eq!(restored.registers().pc, 0x2001);
    assert_eq!(
        restored.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x7E }
    );
    assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x7E));
}

#[test]
fn nop_m1_exposes_fetch_sample_refresh_and_boundary() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x1234,
        a: 0,
        bc: 0,
        de: 0,
        hl: 0,
        sp: 0,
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
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();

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
fn in_a_immediate_runs_three_m_cycles_and_samples_at_io_t3() {
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x4000,
            a: 0xA5,
            ..Z80Registers::default()
        },
        1,
        1,
    );
    let m1_id = cpu.begin_instruction().unwrap();
    let mut cycles = 0;

    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(opcode_io(m1_id, 0xDB)).unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cycles += 1;

    let Z80Action::MemoryRead(operand_t1) = cpu.next_action().unwrap() else {
        panic!("expected immediate port operand read");
    };
    let operand_id = operand_t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cycles += 1;
    cpu.complete_memory_read_tstate(io_wait(operand_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cycles += 1;
    cpu.complete_memory_read_tstate(memory_io(operand_id, 0xBE))
        .unwrap();
    cycles += 1;

    let Z80Action::IoRead(io_t1) = cpu.next_action().unwrap() else {
        panic!("expected I/O read T1");
    };
    let io_id = io_t1.transaction_id;
    assert_eq!(io_id, operand_id + 1);
    assert_eq!(io_t1.port_address, 0xA5BE);
    assert!(io_t1.iorq_n && io_t1.rd_n);
    cpu.complete_io_read_tstate(Z80TStateInput::default())
        .unwrap();
    cycles += 1;

    let Z80Action::IoRead(io_t2) = cpu.next_action().unwrap() else {
        panic!("expected I/O read T2");
    };
    assert_eq!(io_t2.phase, IoCyclePhase::T2);
    assert!(io_t2.wait_sample && !io_t2.iorq_n && !io_t2.rd_n);
    cpu.complete_io_read_tstate(io_read_wait(io_id, 0, true))
        .unwrap();
    cycles += 1;

    let Z80Action::IoRead(io_tw) = cpu.next_action().unwrap() else {
        panic!("expected automatic I/O TW");
    };
    assert_eq!(io_tw.phase, IoCyclePhase::TwAutomatic);
    assert!(io_tw.wait_sample);
    cpu.complete_io_read_tstate(io_read_wait(io_id, 1, false))
        .unwrap();
    cycles += 1;

    let Z80Action::IoRead(io_t3) = cpu.next_action().unwrap() else {
        panic!("expected I/O read T3");
    };
    assert_eq!(io_t3.phase, IoCyclePhase::T3);
    assert!(io_t3.data_sample);
    assert_eq!(
        cpu.architectural_state().wz,
        None,
        "WZ commits only at I/O SAMPLE"
    );
    cpu.complete_io_read_tstate(io_read_sample(io_id, 0x5A))
        .unwrap();
    cycles += 1;

    assert_eq!(cycles, 11);
    assert_eq!(cpu.registers().a, 0x5A);
    assert_eq!(cpu.architectural_state().wz, Some(0xA5BF));
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xDB }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xDB));
}

#[test]
fn io_wait_sampling_distinguishes_automatic_and_external_tw_states() {
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x4100,
            a: 0xA5,
            ..Z80Registers::default()
        },
        1,
        1,
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(m1_id, 0xDB)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(operand) = cpu.next_action().unwrap() else {
        panic!("expected operand read");
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(io_wait(
        operand.transaction_id,
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    cpu.complete_memory_read_tstate(memory_io(operand.transaction_id, 0xBE))
        .unwrap();

    let Z80Action::IoRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected I/O read");
    };
    let io_id = t1.transaction_id;
    cpu.complete_io_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_io_read_tstate(io_read_wait(io_id, 0, false))
        .unwrap();

    let Z80Action::IoRead(tw_auto) = cpu.next_action().unwrap() else {
        panic!("expected automatic TW");
    };
    assert_eq!(tw_auto.phase, IoCyclePhase::TwAutomatic);
    cpu.complete_io_read_tstate(io_read_wait(io_id, 1, true))
        .unwrap();

    let Z80Action::IoRead(tw_external) = cpu.next_action().unwrap() else {
        panic!("expected external TW after T2 WAIT");
    };
    assert_eq!(tw_external.phase, IoCyclePhase::TwExternal);
    cpu.complete_io_read_tstate(io_read_wait(io_id, 2, true))
        .unwrap();

    let Z80Action::IoRead(tw_external_again) = cpu.next_action().unwrap() else {
        panic!("expected repeated external TW");
    };
    assert_eq!(tw_external_again.phase, IoCyclePhase::TwExternal);
    cpu.complete_io_read_tstate(io_read_wait(io_id, 3, false))
        .unwrap();

    let Z80Action::IoRead(t3) = cpu.next_action().unwrap() else {
        panic!("expected T3 after WAIT release");
    };
    assert_eq!(t3.phase, IoCyclePhase::T3);
    cpu.complete_io_read_tstate(io_read_sample(io_id, 0xC3))
        .unwrap();
    assert_eq!(cpu.registers().a, 0xC3);
}

#[test]
fn out_immediate_a_preserves_port_and_data_until_device_commit() {
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x5000,
            a: 0x66,
            ..Z80Registers::default()
        },
        1,
        1,
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(m1_id, 0xD3)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(operand) = cpu.next_action().unwrap() else {
        panic!("expected immediate port operand read");
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(io_wait(
        operand.transaction_id,
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    cpu.complete_memory_read_tstate(memory_io(operand.transaction_id, 0xFF))
        .unwrap();

    let Z80Action::IoWrite(t1) = cpu.next_action().unwrap() else {
        panic!("expected I/O write T1");
    };
    let io_id = t1.transaction_id;
    assert_eq!((t1.port_address, t1.data), (0x66FF, 0x66));
    let io_snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(io_snapshot).unwrap().snapshot(), io_snapshot);
    assert_eq!(
        cpu.architectural_state().wz,
        None,
        "WZ waits for device COMMIT"
    );
    cpu.complete_io_write_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_io_write_tstate(io_write_wait(io_id, 0, false))
        .unwrap();
    cpu.complete_io_write_tstate(io_write_wait(io_id, 1, false))
        .unwrap();

    let Z80Action::IoWrite(t3) = cpu.next_action().unwrap() else {
        panic!("expected I/O write T3");
    };
    assert_eq!(t3.phase, IoCyclePhase::T3);
    assert!(t3.device_commit_pending);
    cpu.complete_io_write_tstate(io_write_commit(io_id, 0x77))
        .unwrap();

    assert_eq!(cpu.registers().a, 0x66);
    assert_eq!(cpu.architectural_state().wz, Some(0x6600));
    assert_eq!(cpu.registers().pc, 0x5002);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xD3 }
    );
}

#[test]
fn ed_out_c_register_opcodes_use_bc_and_complete_in_twelve_tstates() {
    for (subopcode, expected_data) in [
        (0x41, 0xFF), // B
        (0x49, 0xFF), // C
        (0x51, 0x56), // D
        (0x59, 0x78), // E
        (0x61, 0x9A), // H
        (0x69, 0xBC), // L
        (0x79, 0xDE), // A
    ] {
        let initial = Z80Registers {
            pc: 0x7FFE,
            a: 0xDE,
            bc: 0xFFFF,
            de: 0x5678,
            hl: 0x9ABC,
            i: 0x12,
            r: 0xFE,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new_with_identity(initial, 1, 1);
        let mut tstates = 0;

        let first_m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(io_wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode_io(first_m1_id, 0xED))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;

        let Z80Action::M1(second_m1_t1) = cpu.next_action().unwrap() else {
            panic!("ED prefix must start a second M1 fetch");
        };
        assert_eq!(second_m1_t1.phase, M1Phase::T1);
        assert_eq!(second_m1_t1.transaction_id, first_m1_id + 1);
        assert_eq!(second_m1_t1.address, 0x7FFF);
        let prefix_snapshot = cpu.snapshot();
        let restored_prefix = Z80::restore(prefix_snapshot).unwrap();
        assert_eq!(restored_prefix.snapshot(), prefix_snapshot);
        let Z80ExecutionSnapshot::M1(prefix_state) = prefix_snapshot.execution else {
            panic!("expected second M1 snapshot");
        };
        assert_eq!(prefix_state.prefix, M1Prefix::Ed);

        let second_m1_id = second_m1_t1.transaction_id;
        let mut cpu = restored_prefix;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode_io(second_m1_id, subopcode))
            .unwrap();
        tstates += 1;

        let Z80Action::M1(second_m1_t4) = cpu.next_action().unwrap() else {
            panic!("expected second M1 refresh T4");
        };
        assert_eq!(second_m1_t4.phase, M1Phase::T4);
        assert_eq!(second_m1_t4.address, 0x1280);
        let opcode_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(opcode_snapshot).unwrap().snapshot(),
            opcode_snapshot
        );

        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        assert_eq!(cpu.registers().pc, 0x8000);
        assert_eq!(cpu.registers().r, 0x80);

        let Z80Action::IoWrite(io_t1) = cpu.next_action().unwrap() else {
            panic!("ED OUT (C),r must start an I/O write cycle");
        };
        assert_eq!(io_t1.phase, IoCyclePhase::T1);
        assert_eq!(io_t1.transaction_id, first_m1_id + 2);
        assert_eq!(io_t1.port_address, initial.bc);
        assert_eq!(io_t1.data, expected_data);

        let io_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(io_snapshot).unwrap().snapshot(), io_snapshot);
        assert_eq!(
            cpu.architectural_state().wz,
            None,
            "WZ waits for I/O COMMIT"
        );
        let mut invalid_io_snapshot = io_snapshot;
        if let Z80ExecutionSnapshot::IoWrite(mut state) = invalid_io_snapshot.execution {
            state.data ^= 0x80;
            invalid_io_snapshot.execution = Z80ExecutionSnapshot::IoWrite(state);
        } else {
            panic!("expected I/O write snapshot");
        }
        assert_eq!(
            Z80::restore(invalid_io_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );
        let mut invalid_port_snapshot = io_snapshot;
        if let Z80ExecutionSnapshot::IoWrite(mut state) = invalid_port_snapshot.execution {
            state.port_address ^= 0x0100;
            invalid_port_snapshot.execution = Z80ExecutionSnapshot::IoWrite(state);
        } else {
            panic!("expected I/O write snapshot");
        }
        assert_eq!(
            Z80::restore(invalid_port_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let io_id = io_t1.transaction_id;
        cpu.complete_io_write_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        cpu.complete_io_write_tstate(io_write_wait_for(
            io_id,
            initial.bc,
            expected_data,
            0,
            false,
        ))
        .unwrap();
        tstates += 1;
        cpu.complete_io_write_tstate(io_write_wait_for(
            io_id,
            initial.bc,
            expected_data,
            1,
            false,
        ))
        .unwrap();
        tstates += 1;

        let Z80Action::IoWrite(io_t3) = cpu.next_action().unwrap() else {
            panic!("expected I/O write T3");
        };
        assert_eq!(io_t3.phase, IoCyclePhase::T3);
        assert_eq!(io_t3.port_address, initial.bc);
        assert_eq!(io_t3.data, expected_data);
        assert!(io_t3.device_commit_pending);
        cpu.complete_io_write_tstate(io_write_commit_for(
            io_id,
            initial.bc,
            expected_data,
            io_id + 1,
        ))
        .unwrap();
        tstates += 1;

        assert_eq!(tstates, 12);
        assert_eq!(cpu.registers().pc, 0x8000);
        assert_eq!(cpu.registers().r, 0x80);
        assert_eq!(cpu.architectural_state().wz, Some(0x0000));
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: subopcode }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
    }
}

#[test]
fn ed_out_c_register_snapshot_restores_wait_extension_without_changing_request() {
    let initial = Z80Registers {
        pc: 0x9000,
        a: 0xA5,
        bc: 0x7E7F,
        de: 0x1234,
        hl: 0x5678,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_identity(initial, 1, 1);
    let first_m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(first_m1_id, 0xED))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::M1(second_m1) = cpu.next_action().unwrap() else {
        panic!("expected ED second M1");
    };
    let second_m1_id = second_m1.transaction_id;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(second_m1_id, 0x41))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::IoWrite(io_t1) = cpu.next_action().unwrap() else {
        panic!("expected OUT (C),B I/O cycle");
    };
    let io_id = io_t1.transaction_id;
    cpu.complete_io_write_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_io_write_tstate(io_write_wait_for(io_id, initial.bc, 0x7E, 0, true))
        .unwrap();

    let snapshot = cpu.snapshot();
    let mut restored = Z80::restore(snapshot).unwrap();
    let Z80Action::IoWrite(tw_automatic) = restored.next_action().unwrap() else {
        panic!("expected mandatory automatic TW after T2 WAIT");
    };
    assert_eq!(tw_automatic.phase, IoCyclePhase::TwAutomatic);
    assert_eq!(tw_automatic.transaction_id, io_id);
    assert_eq!(tw_automatic.port_address, initial.bc);
    assert_eq!(tw_automatic.data, 0x7E);

    restored
        .complete_io_write_tstate(io_write_wait_for(io_id, initial.bc, 0x7E, 1, true))
        .unwrap();
    let Z80Action::IoWrite(tw_external) = restored.next_action().unwrap() else {
        panic!("expected external WAIT extension");
    };
    assert_eq!(tw_external.phase, IoCyclePhase::TwExternal);
    assert_eq!(tw_external.transaction_id, io_id);
    assert_eq!(tw_external.port_address, initial.bc);
    assert_eq!(tw_external.data, 0x7E);
}

#[test]
fn io_snapshot_preserves_automatic_tw_phase_after_t2() {
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x6000,
            a: 0xA5,
            ..Z80Registers::default()
        },
        1,
        1,
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(m1_id, 0xDB)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(operand) = cpu.next_action().unwrap() else {
        panic!("expected operand read");
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(io_wait(
        operand.transaction_id,
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    cpu.complete_memory_read_tstate(memory_io(operand.transaction_id, 0xBE))
        .unwrap();

    let Z80Action::IoRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected I/O read");
    };
    let io_id = t1.transaction_id;
    cpu.complete_io_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_io_read_tstate(io_read_wait(io_id, 0, true))
        .unwrap();

    let snapshot = cpu.snapshot();
    let mut restored = Z80::restore(snapshot).unwrap();
    let Z80Action::IoRead(tw_auto) = restored.next_action().unwrap() else {
        panic!("expected automatic TW after restore");
    };
    assert_eq!(tw_auto.phase, IoCyclePhase::TwAutomatic);
    restored
        .complete_io_read_tstate(io_read_wait(io_id, 1, false))
        .unwrap();
    let Z80Action::IoRead(tw_external) = restored.next_action().unwrap() else {
        panic!("expected external TW after restore");
    };
    assert_eq!(tw_external.phase, IoCyclePhase::T3);
}

#[test]
fn ld_a_immediate_uses_a_separate_resumable_memory_read_cycle() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x2000,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x3E)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected immediate memory read T1");
    };
    assert_eq!(
        (t1.phase, t1.address, t1.mreq_n, t1.rd_n),
        (MemoryReadPhase::T1, 0x2001, true, true)
    );
    let read_id = t1.transaction_id;
    assert_eq!(read_id, m1_id + 1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();

    let Z80Action::MemoryRead(t2) = cpu.next_action().unwrap() else {
        panic!("expected T2");
    };
    assert!(t2.wait_sample && !t2.mreq_n && !t2.rd_n);
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();

    let Z80Action::MemoryRead(t3) = cpu.next_action().unwrap() else {
        panic!("expected T3");
    };
    assert!(t3.data_sample);
    cpu.complete_memory_read_tstate(memory(read_id, 0x42))
        .unwrap();

    assert_eq!(cpu.registers().a, 0x42);
    assert_eq!(cpu.registers().pc, 0x2002);
    assert_eq!(cpu.registers().r, 1);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x3E }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x3E));
}

#[test]
fn memory_read_wait_keeps_identity_and_snapshot_restores_pending_sample() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x3000,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x3E)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected T1");
    };
    let read_id = t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let Z80Action::MemoryRead(tw) = cpu.next_action().unwrap() else {
        panic!("expected Tw");
    };
    assert_eq!(
        (tw.phase, tw.transaction_id),
        (MemoryReadPhase::Wait, read_id)
    );

    let restored = Z80::restore(cpu.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), cpu.snapshot());
    restored.next_action().unwrap();
}

#[test]
fn memory_read_sample_is_required_and_identity_checked_atomically() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x3E)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected T1");
    };
    let read_id = t1.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();

    let before = cpu.snapshot();
    assert_eq!(
        cpu.complete_memory_read_tstate(Z80TStateInput::default()),
        Err(Z80Error::MissingMemorySample)
    );
    assert_eq!(cpu.snapshot(), before);
    assert_eq!(
        cpu.complete_memory_read_tstate(memory(read_id + 1, 0x55)),
        Err(Z80Error::WrongTransactionKey {
            expected: key(read_id),
            received: key(read_id + 1)
        })
    );
    assert_eq!(cpu.snapshot(), before);

    cpu.complete_memory_read_tstate(memory(read_id, 0x55))
        .unwrap();
    assert_eq!(cpu.registers().a, 0x55);
    assert_eq!(cpu.registers().pc, 0x4002);
}

#[test]
fn wait_extends_m1_without_changing_transaction_identity() {
    let mut cpu = Z80::new(Z80Registers::default());
    let id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let Z80Action::M1(tw) = cpu.next_action().unwrap() else {
        panic!("expected Tw");
    };
    assert_eq!((tw.phase, tw.transaction_id), (M1Phase::Wait, id));
    cpu.complete_m1_tstate(wait(id, 1, WaitBoundary::TwFalling, true))
        .unwrap();
    cpu.complete_m1_tstate(wait(id, 2, WaitBoundary::TwFalling, false))
        .unwrap();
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
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    let before_t3 = cpu.snapshot();
    assert_eq!(
        cpu.complete_m1_tstate(opcode(id + 1, 0)),
        Err(Z80Error::WrongTransactionKey {
            expected: key(id),
            received: key(id + 1)
        })
    );
    assert_eq!(cpu.snapshot(), before_t3);
}

#[test]
fn snapshot_restore_preserves_mid_wait_continuation() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4567,
        a: 0,
        bc: 0,
        de: 0,
        hl: 0,
        sp: 0,
        i: 0x12,
        r: 0xFE,
    });
    let id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    cpu.complete_m1_tstate(wait(id, 1, WaitBoundary::TwFalling, true))
        .unwrap();
    let restored = Z80::restore(cpu.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_eq!(restored.next_action(), cpu.next_action());
}

#[test]
fn restore_rejects_inconsistent_refresh_and_phase_history() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x1000,
        a: 0,
        bc: 0,
        de: 0,
        hl: 0,
        sp: 0,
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
    m1.opcode = Some(0x00);
    snapshot.execution = Z80ExecutionSnapshot::M1(m1);
    assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));
}

#[test]
fn transaction_id_exhaustion_is_rejected_before_instruction_starts() {
    let snapshot = super::Z80Snapshot {
        version: Z80_SNAPSHOT_VERSION,
        registers: Z80Registers::default(),
        architectural_state: Z80ArchitecturalState::synthetic_zeroed(),
        owner: 0,
        generation: 0,
        next_transaction_id: u64::MAX - 1,
        execution: Z80ExecutionSnapshot::Ready,
    };
    let mut cpu = Z80::restore(snapshot).unwrap();
    let before = cpu.snapshot();
    assert_eq!(cpu.begin_instruction(), Err(Z80Error::RequestIdExhausted));
    assert_eq!(cpu.snapshot(), before);
}

#[test]
fn ld_hl_a_commits_only_at_wr_deassert_and_consumes_ledger_receipt() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        a: 0xA5,
        hl: 0xC123,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x77)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryWrite(t1) = cpu.next_action().unwrap() else {
        panic!("expected memory-write T1");
    };
    let write_id = t1.transaction_id;
    assert_eq!((t1.address, t1.data), (0xC123, 0xA5));
    assert!(t1.mreq_n && t1.wr_n && !t1.commit_boundary);

    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_write_tstate(write_wait(write_id, 0xC123, 0xA5, 0, true))
        .unwrap();
    let Z80Action::MemoryWrite(tw) = cpu.next_action().unwrap() else {
        panic!("expected memory-write Tw");
    };
    assert_eq!(tw.phase, MemoryWritePhase::Wait);
    assert_eq!(tw.transaction_id, write_id);
    cpu.complete_memory_write_tstate(write_wait(write_id, 0xC123, 0xA5, 1, false))
        .unwrap();

    let Z80Action::MemoryWrite(t3) = cpu.next_action().unwrap() else {
        panic!("expected memory-write T3");
    };
    assert_eq!(t3.phase, MemoryWritePhase::T3);
    assert!(!t3.mreq_n && !t3.wr_n && t3.commit_boundary);

    let before = cpu.snapshot();
    assert_eq!(
        cpu.complete_memory_write_tstate(Z80TStateInput::default()),
        Err(Z80Error::MissingMemoryCommit)
    );
    assert_eq!(cpu.snapshot(), before);

    let transaction_key = cpu.transaction_key(write_id);
    let mut ledger = PendingBusTransaction::new(
        TransactionDescriptor::memory_write(transaction_key, 0xC123, 0xA5).unwrap(),
    )
    .unwrap();
    ledger.begin().unwrap();
    let effects = Cell::new(0_u8);
    let first_receipt = ledger
        .commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xC123_A500,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        )
        .unwrap();
    let ledger_snapshot = ledger.snapshot();
    let mut restored_ledger = PendingBusTransaction::restore(ledger_snapshot).unwrap();
    let retry_receipt = restored_ledger
        .commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xC123_A500,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        )
        .unwrap();
    assert_eq!(first_receipt, retry_receipt);
    assert_eq!(effects.get(), 1);

    let mut restored_cpu = Z80::restore(before).unwrap();
    restored_cpu
        .complete_memory_write_tstate(Z80TStateInput {
            memory_commit: Some(retry_receipt),
            ..Z80TStateInput::default()
        })
        .unwrap();
    assert_eq!(restored_cpu.registers().pc, 0x4001);
    assert_eq!(
        restored_cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x77 }
    );
    assert_eq!(restored_cpu.acknowledge_instruction_boundary(), Ok(0x77));
}

#[test]
fn stale_generation_sample_is_rejected_before_cpu_mutation() {
    let mut cpu = Z80::new_with_identity(Z80Registers::default(), 0x51, 7);
    let id = cpu.begin_instruction().unwrap();
    let active_key = cpu.transaction_key(id);

    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let mut wait_ledger =
        PendingBusTransaction::new(TransactionDescriptor::memory_read(active_key, 0).unwrap())
            .unwrap();
    wait_ledger.begin().unwrap();
    let wait = wait_ledger
        .record_wait_sample(
            active_key,
            0,
            WaitSource::Fixture,
            WaitBoundary::T2Falling,
            false,
        )
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput {
        wait_observation: Some(wait),
        opcode_sample: None,
        memory_sample: None,
        memory_commit: None,
        io_sample: None,
        io_commit: None,
    })
    .unwrap();

    let stale_key = TransactionKey {
        owner: active_key.owner,
        id: active_key.id,
        generation: active_key.generation + 1,
    };
    let mut stale_ledger =
        PendingBusTransaction::new(TransactionDescriptor::opcode_fetch(stale_key, 0).unwrap())
            .unwrap();
    stale_ledger.begin().unwrap();
    let stale_sample = stale_ledger
        .sample(stale_key, 0, BusBoundary::M1OpcodeT3, 0)
        .unwrap();

    let before = cpu.snapshot();
    assert_eq!(
        cpu.complete_m1_tstate(Z80TStateInput {
            wait_observation: None,
            opcode_sample: Some(stale_sample),
            memory_sample: None,
            memory_commit: None,
            io_sample: None,
            io_commit: None,
        }),
        Err(Z80Error::WrongTransactionKey {
            expected: active_key,
            received: stale_key,
        })
    );
    assert_eq!(cpu.snapshot(), before);
}

#[test]
fn ld_register_to_register_covers_all_49_pairs_and_snapshot_boundaries() {
    let registers = [
        (Z80Register8::B, 0_u8),
        (Z80Register8::C, 1_u8),
        (Z80Register8::D, 2_u8),
        (Z80Register8::E, 3_u8),
        (Z80Register8::H, 4_u8),
        (Z80Register8::L, 5_u8),
        (Z80Register8::A, 7_u8),
    ];

    let initial = Z80Registers {
        pc: 0xFFFF,
        a: 0x78,
        bc: 0x1223,
        de: 0x3445,
        hl: 0x5667,
        sp: 0,
        i: 0x9A,
        r: 0xFF,
    };

    for (destination, destination_code) in registers {
        for (source, source_code) in registers {
            let opcode_byte = 0x40 | (destination_code << 3) | source_code;
            let mut expected = initial;
            let source_value = match source {
                Z80Register8::A => initial.a,
                Z80Register8::B => (initial.bc >> 8) as u8,
                Z80Register8::C => initial.bc as u8,
                Z80Register8::D => (initial.de >> 8) as u8,
                Z80Register8::E => initial.de as u8,
                Z80Register8::H => (initial.hl >> 8) as u8,
                Z80Register8::L => initial.hl as u8,
            };
            match destination {
                Z80Register8::A => expected.a = source_value,
                Z80Register8::B => {
                    expected.bc = (u16::from(source_value) << 8) | (expected.bc & 0x00FF);
                }
                Z80Register8::C => {
                    expected.bc = (expected.bc & 0xFF00) | u16::from(source_value);
                }
                Z80Register8::D => {
                    expected.de = (u16::from(source_value) << 8) | (expected.de & 0x00FF);
                }
                Z80Register8::E => {
                    expected.de = (expected.de & 0xFF00) | u16::from(source_value);
                }
                Z80Register8::H => {
                    expected.hl = (u16::from(source_value) << 8) | (expected.hl & 0x00FF);
                }
                Z80Register8::L => {
                    expected.hl = (expected.hl & 0xFF00) | u16::from(source_value);
                }
            }
            expected.pc = initial.pc.wrapping_add(1);
            expected.r = 0x80;

            let mut cpu = Z80::new(initial);
            let m1_id = cpu.begin_instruction().unwrap();
            assert_eq!(m1_id, 0);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();

            let m1_t4_snapshot = cpu.snapshot();
            let restored_before_t4 = Z80::restore(m1_t4_snapshot).unwrap();
            assert_eq!(restored_before_t4.snapshot(), m1_t4_snapshot);
            assert_eq!(restored_before_t4.registers(), initial);

            let mut restored = restored_before_t4;
            restored
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();

            assert_eq!(restored.registers(), expected, "opcode {opcode_byte:#04X}");
            assert_eq!(
                restored.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            let boundary_snapshot = restored.snapshot();
            assert_eq!(
                Z80::restore(boundary_snapshot).unwrap().snapshot(),
                boundary_snapshot
            );
            assert_eq!(boundary_snapshot.next_transaction_id, 2);

            for memory_opcode in [
                0x46, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x7E, // source (HL)
                0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, // destination (HL)
            ] {
                assert!(register_transfer_fields(memory_opcode).is_none());
                let mut memory_boundary = boundary_snapshot;
                memory_boundary.execution = Z80ExecutionSnapshot::InstructionBoundary {
                    opcode: memory_opcode,
                };
                // These opcodes already have independent memory-cycle implementations.
                assert_eq!(
                    Z80::restore(memory_boundary).unwrap().snapshot(),
                    memory_boundary
                );
            }

            let mut invalid_halt = boundary_snapshot;
            invalid_halt.execution = Z80ExecutionSnapshot::InstructionBoundary { opcode: 0x76 };
            assert_eq!(Z80::restore(invalid_halt), Err(Z80Error::InvalidSnapshot));

            assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }
}

#[test]
fn ld_register_to_register_excludes_hl_memory_encodings_and_halt() {
    for opcode_byte in [
        0x46, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x7E, // source (HL)
        0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, // destination (HL)
        0x76, // HALT
    ] {
        assert!(register_transfer_fields(opcode_byte).is_none());
    }
}

#[test]
fn ed_im_modes_select_mode_and_preserve_other_architectural_state() {
    for (subopcode, expected_mode) in [
        (0x46_u8, Z80InterruptMode::Mode0),
        (0x56_u8, Z80InterruptMode::Mode1),
        (0x5E_u8, Z80InterruptMode::Mode2),
    ] {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0xA5,
                iff1: true,
                iff2: false,
                ei_delay: true,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let first = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(first, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(first, 0xED)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
            panic!("ED prefix must request its second M1");
        };
        assert_eq!(second_t1.address, 0x4001);
        assert_eq!(second_t1.transaction_id, first + 1);
        let second = second_t1.transaction_id;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(second, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(second, subopcode)).unwrap();
        let pending = cpu.snapshot();
        assert_eq!(Z80::restore(pending).unwrap().snapshot(), pending);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        assert_eq!(cpu.architectural_state().interrupt_mode, expected_mode);
        assert_eq!(cpu.architectural_state().f, 0xA5);
        assert!(cpu.architectural_state().iff1);
        assert!(!cpu.architectural_state().iff2);
        assert!(cpu.architectural_state().ei_delay);
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(cpu.registers().r, 0x82);
        let boundary = cpu.snapshot();
        assert_eq!(
            boundary.execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: M1Prefix::Ed,
                opcode: subopcode,
            }
        );
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        let mut invalid_boundary = boundary;
        invalid_boundary.architectural_state.interrupt_mode = match expected_mode {
            Z80InterruptMode::Mode0 => Z80InterruptMode::Mode1,
            Z80InterruptMode::Mode1 => Z80InterruptMode::Mode2,
            Z80InterruptMode::Mode2 => Z80InterruptMode::Mode0,
        };
        assert_eq!(
            Z80::restore(invalid_boundary),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
    }
}

#[test]
fn ed_adc_sbc_hl_register_pairs_use_seven_internal_tstates_and_restore() {
    let cases = [
        (0x4A_u8, 0x7FFF_u16, 0x0000_u16, 0x29_u8, 0x8000, 0x94),
        (0x5A, 0xFFFF, 0x0000, 0x01, 0x0000, 0x51),
        (0x6A, 0x4000, 0x0000, 0x00, 0x8000, 0x84),
        (0x7A, 0x0FFF, 0x0000, 0x01, 0x1000, 0x10),
        (0x42, 0x8000, 0x7FFF, 0x29, 0x0000, 0x56),
        (0x52, 0x0000, 0x0001, 0x01, 0xFFFE, 0xBB),
        (0x62, 0x4000, 0x0000, 0x00, 0x0000, 0x02),
        (0x72, 0x1000, 0x0001, 0x00, 0x0FFF, 0x1A),
    ];

    for (opcode_byte, lhs, rhs, initial_flags, expected_result, expected_flags) in cases {
        let pair = match opcode_byte {
            0x4A | 0x42 => Z80RegisterPair::BC,
            0x5A | 0x52 => Z80RegisterPair::DE,
            0x6A | 0x62 => Z80RegisterPair::HL,
            0x7A | 0x72 => Z80RegisterPair::SP,
            _ => unreachable!(),
        };
        let registers = Z80Registers {
            pc: 0x4000,
            r: 0x80,
            hl: lhs,
            bc: if pair == Z80RegisterPair::BC {
                rhs
            } else {
                0x1234
            },
            de: if pair == Z80RegisterPair::DE {
                rhs
            } else {
                0x2345
            },
            sp: if pair == Z80RegisterPair::SP {
                rhs
            } else {
                0x3456
            },
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new_with_architectural_state(
            registers,
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        let first_m1 = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(first_m1, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(first_m1, 0xED)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
            panic!("ED prefix must request its second M1");
        };
        let second_m1 = second_t1.transaction_id;
        assert_eq!(second_m1, first_m1 + 1);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(second_m1, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(second_m1, opcode_byte))
            .unwrap();
        let pending_m1 = cpu.snapshot();
        assert_eq!(Z80::restore(pending_m1).unwrap().snapshot(), pending_m1);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        // Expected arithmetic/flags are independent fixed vectors, not the production helper.
        let mut elapsed_tstates = 8;
        for phase in [
            InternalTStatePhase::T5,
            InternalTStatePhase::T6,
            InternalTStatePhase::T7,
            InternalTStatePhase::T8,
            InternalTStatePhase::T9,
            InternalTStatePhase::T10,
            InternalTStatePhase::T11,
        ] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            let before = cpu.snapshot();
            assert_eq!(Z80::restore(before).unwrap().snapshot(), before);
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            if phase != InternalTStatePhase::T11 {
                assert_eq!(cpu.registers().hl, lhs, "HL commits only on final T-state");
                assert_eq!(
                    cpu.architectural_state().f,
                    initial_flags,
                    "F commits only on final T-state"
                );
                assert_eq!(
                    cpu.architectural_state().wz,
                    None,
                    "WZ commits only on final T-state"
                );
            }
        }
        assert_eq!(elapsed_tstates, 15);
        assert_eq!(cpu.registers().hl, expected_result, "ED {opcode_byte:02X}");
        assert_eq!(
            cpu.architectural_state().f,
            expected_flags,
            "ED {opcode_byte:02X}"
        );
        assert_eq!(cpu.architectural_state().wz, Some(lhs.wrapping_add(1)));
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(cpu.registers().r, 0x82);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn ed_neg_updates_accumulator_and_documented_flags_without_advancing_global_time() {
    for accumulator in 0_u8..=u8::MAX {
        for initial_flags in [0x00_u8, 0x28, 0xD7, 0xFF] {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x5000,
                    a: accumulator,
                    r: 0x80,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    iff1: true,
                    iff2: false,
                    ei_delay: true,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let first = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(first, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(first, 0xED)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
                panic!("ED prefix must request its second M1");
            };
            let second = second_t1.transaction_id;
            assert_eq!(second, first + 1);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(second, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(second, 0x44)).unwrap();
            let pending = cpu.snapshot();
            assert_eq!(Z80::restore(pending).unwrap().snapshot(), pending);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let result = 0_u8.wrapping_sub(accumulator);
            let mut expected_flags = result & 0x28;
            if result & 0x80 != 0 {
                expected_flags |= 0x80;
            }
            if result == 0 {
                expected_flags |= 0x40;
            }
            if accumulator & 0x0F != 0 {
                expected_flags |= 0x10;
            }
            if accumulator == 0x80 {
                expected_flags |= 0x04;
            }
            expected_flags |= 0x02;
            if accumulator != 0 {
                expected_flags |= 0x01;
            }

            assert_eq!(cpu.registers().a, result, "A={accumulator:02X}");
            assert_eq!(
                cpu.architectural_state().f,
                expected_flags,
                "A={accumulator:02X}, F={initial_flags:02X}"
            );
            assert!(cpu.architectural_state().iff1);
            assert!(!cpu.architectural_state().iff2);
            assert!(cpu.architectural_state().ei_delay);
            assert_eq!(cpu.registers().pc, 0x5002);
            assert_eq!(cpu.registers().r, 0x82);
            let boundary = cpu.snapshot();
            assert_eq!(
                boundary.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode: 0x44,
                }
            );
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x44));
        }
    }
}

#[test]
fn dd_prefix_enters_resumable_ix_opcode_fetch_after_m1() {
    let mut cpu = Z80::new(Z80Registers::default());
    let id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(id, 0xDD)).unwrap();
    assert_eq!(cpu.complete_m1_tstate(Z80TStateInput::default()), Ok(()));

    let snapshot = cpu.snapshot();
    assert!(matches!(
        snapshot.execution,
        Z80ExecutionSnapshot::M1(M1Snapshot {
            prefix: M1Prefix::IndexIx,
            ..
        })
    ));
    assert_eq!(snapshot.registers.pc, 1);
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    assert!(cpu.next_action().is_ok());
}

#[test]
fn ld_indirect_bc_and_de_a_write_selected_pair_and_validate_snapshot() {
    for (opcode_byte, registers, expected_address) in [
        (
            0x02,
            Z80Registers {
                pc: 0x4100,
                a: 0xA6,
                bc: 0xC2FF,
                de: 0xD345,
                ..Z80Registers::default()
            },
            0xC2FF,
        ),
        (
            0x12,
            Z80Registers {
                pc: 0x4200,
                a: 0x5B,
                bc: 0xC234,
                de: 0xD345,
                ..Z80Registers::default()
            },
            0xD345,
        ),
    ] {
        let mut cpu = Z80::new(registers);
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryWrite(t1) = cpu.next_action().unwrap() else {
            panic!("expected indirect memory-write T1");
        };
        assert_eq!((t1.address, t1.data), (expected_address, registers.a));
        let snapshot = cpu.snapshot();
        let mut invalid = snapshot;
        if opcode_byte == 0x02 {
            invalid.registers.bc ^= 1;
        } else {
            invalid.registers.de ^= 1;
        }
        assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

        let mut restored = Z80::restore(snapshot).unwrap();
        let write_id = t1.transaction_id;
        restored
            .complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_memory_write_tstate(write_wait(
                write_id,
                expected_address,
                registers.a,
                0,
                false,
            ))
            .unwrap();
        let Z80Action::MemoryWrite(t3) = restored.next_action().unwrap() else {
            panic!("expected indirect memory-write T3");
        };
        assert!(t3.commit_boundary);
        let key = restored.transaction_key(write_id);
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(key, expected_address, registers.a).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let receipt = ledger
            .commit_with(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                (u64::from(expected_address) << 8) | u64::from(registers.a),
                || Ok::<(), ()>(()),
            )
            .unwrap();
        restored
            .complete_memory_write_tstate(Z80TStateInput {
                memory_commit: Some(receipt),
                ..Z80TStateInput::default()
            })
            .unwrap();
        let expected_wz =
            (u16::from(registers.a) << 8) | (expected_address.wrapping_add(1) & 0x00FF);
        assert_eq!(restored.architectural_state().wz, Some(expected_wz));
        assert_eq!(restored.registers().pc, registers.pc.wrapping_add(1));
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn ld_register_immediate_samples_operand_and_restores_pending_read() {
    for (opcode_byte, expected_a, expected_bc, expected_de, expected_hl) in [
        (0x06, 0x11, 0xAA33, 0x4455, 0x6677),
        (0x0E, 0x11, 0x22AA, 0x4455, 0x6677),
        (0x16, 0x11, 0x2233, 0xAA55, 0x6677),
        (0x1E, 0x11, 0x2233, 0x44AA, 0x6677),
        (0x26, 0x11, 0x2233, 0x4455, 0xAA77),
        (0x2E, 0x11, 0x2233, 0x4455, 0x66AA),
        (0x3E, 0xAA, 0x2233, 0x4455, 0x6677),
    ] {
        let initial = Z80Registers {
            pc: 0x2000,
            a: 0x11,
            bc: 0x2233,
            de: 0x4455,
            hl: 0x6677,
            ..Z80Registers::default()
        };
        let mut expected = initial;
        expected.pc = 0x2002;
        expected.r = 1;
        expected.a = expected_a;
        expected.bc = expected_bc;
        expected.de = expected_de;
        expected.hl = expected_hl;

        let mut cpu = Z80::new(initial);
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
            panic!("expected immediate memory-read T1");
        };
        assert_eq!(t1.address, 0x2001);
        let read_id = t1.transaction_id;
        let snapshot = cpu.snapshot();
        let restored = Z80::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), snapshot);

        let mut invalid = snapshot;
        invalid.registers.pc = invalid.registers.pc.wrapping_add(1);
        assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

        let mut restored = restored;
        restored
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        restored
            .complete_memory_read_tstate(memory(read_id, 0xAA))
            .unwrap();

        assert_eq!(restored.registers(), expected);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn ld_hl_immediate_reads_operand_then_commits_distinct_memory_write() {
    let initial = Z80Registers {
        pc: 0x2200,
        a: 0x55,
        hl: 0xC345,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new(initial);
    let mut tstates = 0;

    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(opcode(m1_id, 0x36)).unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    tstates += 1;

    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected immediate operand read T1");
    };
    assert_eq!(read_t1.address, 0x2201);
    assert_eq!(read_t1.transaction_id, m1_id + 1);
    let read_id = read_t1.transaction_id;
    let read_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(read_snapshot).unwrap().snapshot(),
        read_snapshot
    );

    let mut invalid_read = read_snapshot;
    invalid_read.registers.pc = invalid_read.registers.pc.wrapping_add(1);
    assert_eq!(Z80::restore(invalid_read), Err(Z80Error::InvalidSnapshot));

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    tstates += 1;
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;
    cpu.complete_memory_read_tstate(memory(read_id, 0xA9))
        .unwrap();
    tstates += 1;

    let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
        panic!("expected memory write T1 after immediate sample");
    };
    assert_eq!(write_t1.transaction_id, read_id + 1);
    assert_eq!(write_t1.address, initial.hl);
    assert_eq!(write_t1.data, 0xA9);
    let write_id = write_t1.transaction_id;
    let write_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(write_snapshot).unwrap().snapshot(),
        write_snapshot
    );

    let mut invalid_write = write_snapshot;
    invalid_write.registers.hl = invalid_write.registers.hl.wrapping_add(1);
    assert_eq!(Z80::restore(invalid_write), Err(Z80Error::InvalidSnapshot));

    let mut restored = Z80::restore(write_snapshot).unwrap();
    restored
        .complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    tstates += 1;
    restored
        .complete_memory_write_tstate(write_wait(write_id, initial.hl, 0xA9, 0, false))
        .unwrap();
    tstates += 1;

    let Z80Action::MemoryWrite(write_t3) = restored.next_action().unwrap() else {
        panic!("expected memory write T3");
    };
    assert!(write_t3.commit_boundary);
    let key = restored.transaction_key(write_id);
    let mut ledger = PendingBusTransaction::new(
        TransactionDescriptor::memory_write(key, initial.hl, 0xA9).unwrap(),
    )
    .unwrap();
    ledger.begin().unwrap();
    let receipt = ledger
        .commit_with(
            key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            (u64::from(initial.hl) << 8) | 0xA9,
            || Ok::<(), ()>(()),
        )
        .unwrap();
    restored
        .complete_memory_write_tstate(Z80TStateInput {
            memory_commit: Some(receipt),
            ..Z80TStateInput::default()
        })
        .unwrap();
    tstates += 1;

    assert_eq!(tstates, 10);
    assert_eq!(restored.registers().pc, 0x2202);
    assert_eq!(restored.registers().hl, initial.hl);
    assert_eq!(restored.registers().a, initial.a);
    assert_eq!(
        restored.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x36 }
    );
    assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x36));
}

#[test]
fn jp_nn_reads_little_endian_target_in_ten_tstates_and_restores() {
    let initial = Z80Registers {
        pc: 0x2300,
        a: 0x5A,
        hl: 0xC345,
        ..Z80Registers::default()
    };
    let initial_flags = 0xA5;
    let mut cpu = Z80::new_with_architectural_state(
        initial,
        Z80ArchitecturalState {
            f: initial_flags,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let mut tstates = 0;

    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(opcode(m1_id, 0xC3)).unwrap();
    tstates += 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    tstates += 1;

    let Z80Action::MemoryRead(low_t1) = cpu.next_action().unwrap() else {
        panic!("expected JP nn low-byte read T1");
    };
    assert_eq!(low_t1.address, 0x2301);
    assert_eq!(low_t1.transaction_id, m1_id + 1);
    let low_id = low_t1.transaction_id;
    let low_snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
    let mut invalid_low = low_snapshot;
    invalid_low.registers.pc = invalid_low.registers.pc.wrapping_add(1);
    assert_eq!(Z80::restore(invalid_low), Err(Z80Error::InvalidSnapshot));

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    tstates += 1;
    let low_t2_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(low_t2_snapshot).unwrap().snapshot(),
        low_t2_snapshot
    );
    cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;
    let low_t3_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(low_t3_snapshot).unwrap().snapshot(),
        low_t3_snapshot
    );
    cpu.complete_memory_read_tstate(memory(low_id, 0x34))
        .unwrap();
    tstates += 1;

    let Z80Action::MemoryRead(high_t1) = cpu.next_action().unwrap() else {
        panic!("expected JP nn high-byte read T1");
    };
    assert_eq!(high_t1.address, 0x2302);
    assert_eq!(high_t1.transaction_id, low_id + 1);
    let high_id = high_t1.transaction_id;
    let high_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(high_snapshot).unwrap().snapshot(),
        high_snapshot
    );
    let mut invalid_high = high_snapshot;
    invalid_high.registers.pc = invalid_high.registers.pc.wrapping_add(1);
    assert_eq!(Z80::restore(invalid_high), Err(Z80Error::InvalidSnapshot));

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    tstates += 1;
    let high_t2_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(high_t2_snapshot).unwrap().snapshot(),
        high_t2_snapshot
    );
    cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    tstates += 1;
    cpu.complete_memory_read_tstate(memory(high_id, 0x12))
        .unwrap();
    tstates += 1;

    assert_eq!(tstates, 10);
    assert_eq!(cpu.registers().pc, 0x1234);
    assert_eq!(cpu.architectural_state().wz, Some(0x1234));
    assert_eq!(cpu.registers().r, 1);
    assert_eq!(cpu.registers().a, initial.a);
    assert_eq!(cpu.registers().hl, initial.hl);
    assert_eq!(cpu.architectural_state().f, initial_flags);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xC3 }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC3));
}

#[test]
fn jp_cc_nn_covers_all_conditions_taken_and_not_taken_without_changing_flags() {
    let cases = [
        (0xC2, 0x40, false), // NZ
        (0xCA, 0x40, true),  // Z
        (0xD2, 0x01, false), // NC
        (0xDA, 0x01, true),  // C
        (0xE2, 0x04, false), // PO
        (0xEA, 0x04, true),  // PE
        (0xF2, 0x80, false), // P
        (0xFA, 0x80, true),  // M
    ];

    for (opcode_byte, condition_mask, set_means_taken) in cases {
        for taken in [false, true] {
            let initial_flags = (0xA5 & !condition_mask)
                | if taken == set_means_taken {
                    condition_mask
                } else {
                    0
                };
            let initial = Z80Registers {
                pc: 0x2300,
                a: 0x5A,
                hl: 0xC345,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new_with_architectural_state(
                initial,
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let Z80Action::MemoryRead(low_t1) = cpu.next_action().unwrap() else {
                panic!("expected JP cc,nn low-byte read");
            };
            assert_eq!(low_t1.address, 0x2301);
            let low_id = low_t1.transaction_id;
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);

            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_memory_read_tstate(memory(low_id, 0x34))
                .unwrap();

            let Z80Action::MemoryRead(high_t1) = cpu.next_action().unwrap() else {
                panic!("expected JP cc,nn high-byte read");
            };
            assert_eq!(high_t1.address, 0x2302);
            let high_id = high_t1.transaction_id;
            assert_eq!(high_id, low_id + 1);
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );

            let mut invalid_condition = high_snapshot;
            invalid_condition.architectural_state.f ^= condition_mask;
            assert_eq!(
                Z80::restore(invalid_condition),
                Err(Z80Error::InvalidSnapshot)
            );

            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_memory_read_tstate(memory(high_id, 0x12))
                .unwrap();

            assert_eq!(cpu.registers().pc, if taken { 0x1234 } else { 0x2303 });
            assert_eq!(cpu.architectural_state().wz, Some(0x1234));
            assert_eq!(cpu.registers().r, 1);
            assert_eq!(cpu.registers().a, initial.a);
            assert_eq!(cpu.registers().hl, initial.hl);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }
}

#[test]
fn jp_cc_nn_not_taken_wraps_operand_fetch_and_sequential_pc() {
    let initial_flags = 0x40; // Z set: NZ is false.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0xFFFE,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: initial_flags,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0xC2)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0xFFFF);
            pins.transaction_id
        }
        other => panic!("expected JP NZ low-byte read, got {other:?}"),
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(low_id, 0x34))
        .unwrap();

    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0x0000);
            pins.transaction_id
        }
        other => panic!("expected JP NZ high-byte read, got {other:?}"),
    };
    assert_eq!(high_id, low_id + 1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(high_id, 0x12))
        .unwrap();

    assert_eq!(cpu.registers().pc, 0x0001);
    assert_eq!(cpu.architectural_state().f, initial_flags);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0xC2 })
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC2));
}

#[test]
fn jp_hl_loads_pc_from_hl_in_one_m1_without_changing_flags() {
    let initial_flags = 0xD7;
    for target in [0x0000, 0x1234, 0xFFFF] {
        let initial = Z80Registers {
            pc: 0xFFFF,
            hl: target,
            r: 0x80,
            a: 0x5A,
            ..Z80Registers::default()
        };
        let mut uninterrupted = Z80::new_with_architectural_state(
            initial,
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = uninterrupted.begin_instruction().unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(opcode(m1_id, 0xE9))
            .unwrap();

        let t4_snapshot = uninterrupted.snapshot();
        let mut restored = Z80::restore(t4_snapshot).unwrap();
        assert_eq!(restored.snapshot(), t4_snapshot);

        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();

        assert_eq!(uninterrupted.snapshot(), restored.snapshot());
        assert_eq!(uninterrupted.registers().pc, target);
        assert_eq!(uninterrupted.registers().hl, target);
        assert_eq!(uninterrupted.registers().r, 0x81);
        assert_eq!(uninterrupted.registers().a, initial.a);
        assert_eq!(uninterrupted.architectural_state().f, initial_flags);
        assert_eq!(
            uninterrupted.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0xE9 })
        );
        assert_eq!(
            Z80::restore(uninterrupted.snapshot()).unwrap().snapshot(),
            uninterrupted.snapshot()
        );
        assert_eq!(uninterrupted.acknowledge_instruction_boundary(), Ok(0xE9));
    }
}

#[test]
fn djnz_decrements_b_preserves_flags_and_uses_documented_m_cycle_timing() {
    for original_b in [0x00_u8, 0x01, 0x02, 0xFF] {
        for (instruction_address, displacement) in [(0x1000_u16, 0xFE_u8), (0xFFFE_u16, 0x02_u8)] {
            let initial_flags = 0xD7;
            let initial = Z80Registers {
                pc: instruction_address,
                r: 0x80,
                a: 0x5A,
                bc: (u16::from(original_b) << 8) | 0x34,
                de: 0x1234,
                hl: 0xBEEF,
                sp: 0xD000,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new_with_architectural_state(
                initial,
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let m1_id = cpu.begin_instruction().unwrap();
            let mut elapsed_tstates = 0;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 1;
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            elapsed_tstates += 1;
            cpu.complete_m1_tstate(opcode(m1_id, 0x10)).unwrap();
            elapsed_tstates += 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 1;

            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InternalTState {
                    opcode: 0x10,
                    phase: InternalTStatePhase::T5,
                })
            );
            let pre_read = cpu.snapshot();
            assert_eq!(Z80::restore(pre_read).unwrap().snapshot(), pre_read);
            cpu = Z80::restore(pre_read).unwrap();
            let mut malformed_pre_read = pre_read;
            if let Z80ExecutionSnapshot::DjnzPreRead(mut state) = malformed_pre_read.execution {
                state.decremented_b ^= 1;
                malformed_pre_read.execution = Z80ExecutionSnapshot::DjnzPreRead(state);
            } else {
                panic!("expected DJNZ pre-read snapshot");
            }
            assert_eq!(
                Z80::restore(malformed_pre_read),
                Err(Z80Error::InvalidSnapshot)
            );

            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            let decremented_b = original_b.wrapping_sub(1);
            assert_eq!(cpu.registers().bc >> 8, u16::from(original_b));
            let operand_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, instruction_address.wrapping_add(1));
                    pins.transaction_id
                }
                other => panic!("expected DJNZ displacement read, got {other:?}"),
            };
            let pending_operand = cpu.snapshot();
            assert_eq!(
                Z80::restore(pending_operand).unwrap().snapshot(),
                pending_operand
            );
            cpu = Z80::restore(pending_operand).unwrap();
            let mut malformed_operand = pending_operand;
            malformed_operand.registers.bc ^= 0x0100;
            assert_eq!(
                Z80::restore(malformed_operand),
                Err(Z80Error::InvalidSnapshot)
            );

            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            assert_eq!(cpu.registers().bc >> 8, u16::from(decremented_b));
            assert_eq!(cpu.registers().pc, instruction_address.wrapping_add(2));
            let after_m2_t1 = cpu.snapshot();
            assert_eq!(Z80::restore(after_m2_t1).unwrap().snapshot(), after_m2_t1);
            cpu = Z80::restore(after_m2_t1).unwrap();
            cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            elapsed_tstates += 1;
            cpu.complete_memory_read_tstate(memory(operand_id, displacement))
                .unwrap();
            elapsed_tstates += 1;

            let sequential_pc = instruction_address.wrapping_add(2);
            let expected_target = sequential_pc.wrapping_add((displacement as i8) as i16 as u16);
            let taken = decremented_b != 0;
            if taken {
                for phase in [
                    InternalTStatePhase::T9,
                    InternalTStatePhase::T10,
                    InternalTStatePhase::T11,
                    InternalTStatePhase::T12,
                    InternalTStatePhase::T13,
                ] {
                    let snapshot = cpu.snapshot();
                    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                    cpu = Z80::restore(snapshot).unwrap();
                    assert_eq!(
                        cpu.next_action(),
                        Ok(Z80Action::InternalTState {
                            opcode: 0x10,
                            phase,
                        })
                    );
                    if phase == InternalTStatePhase::T9 {
                        let mut malformed_taken = snapshot;
                        if let Z80ExecutionSnapshot::DjnzTaken(mut state) =
                            malformed_taken.execution
                        {
                            state.target_pc ^= 1;
                            malformed_taken.execution = Z80ExecutionSnapshot::DjnzTaken(state);
                        } else {
                            panic!("expected DJNZ taken snapshot");
                        }
                        assert_eq!(
                            Z80::restore(malformed_taken),
                            Err(Z80Error::InvalidSnapshot)
                        );
                    }
                    cpu.complete_internal_tstate(Z80TStateInput::default())
                        .unwrap();
                    elapsed_tstates += 1;
                }
                assert_eq!(cpu.registers().pc, expected_target);
                assert_eq!(cpu.architectural_state().wz, Some(expected_target));
                assert_eq!(elapsed_tstates, 13);
            } else {
                assert_eq!(cpu.registers().pc, sequential_pc);
                assert_eq!(cpu.architectural_state().wz, None);
                assert_eq!(elapsed_tstates, 8);
            }

            assert_eq!(cpu.registers().bc >> 8, u16::from(decremented_b));
            assert_eq!(cpu.registers().bc as u8, initial.bc as u8);
            assert_eq!(cpu.registers().a, initial.a);
            assert_eq!(cpu.registers().de, initial.de);
            assert_eq!(cpu.registers().hl, initial.hl);
            assert_eq!(cpu.registers().sp, initial.sp);
            assert_eq!(cpu.registers().r, 0x81);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary { opcode: 0x10 })
            );
            let boundary = cpu.snapshot();
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x10));
        }
    }
}

#[test]
fn djnz_displacement_wait_is_resumable_without_repeating_b_decrement() {
    let initial_flags = 0xA5;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x2000,
            r: 0x80,
            bc: 0x0207,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: initial_flags,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x10)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    let pre_read = cpu.snapshot();
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let operand_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected DJNZ displacement read, got {other:?}"),
    };
    assert_eq!(cpu.registers().bc >> 8, 2);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(cpu.registers().bc >> 8, 1);
    assert_eq!(cpu.registers().pc, 0x2002);
    let after_m2_t1 = cpu.snapshot();
    assert_eq!(Z80::restore(after_m2_t1).unwrap().snapshot(), after_m2_t1);
    cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let waiting = cpu.snapshot();
    assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
    cpu = Z80::restore(waiting).unwrap();
    cpu.complete_memory_read_tstate(wait(operand_id, 1, WaitBoundary::TwFalling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(operand_id, 0xFC))
        .unwrap();
    assert_eq!(cpu.registers().bc >> 8, 1);
    assert_eq!(cpu.architectural_state().f, initial_flags);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InternalTState {
            opcode: 0x10,
            phase: InternalTStatePhase::T9,
        })
    );
    let resumed = Z80::restore(cpu.snapshot()).unwrap();
    assert_eq!(resumed.snapshot(), cpu.snapshot());
    assert_eq!(Z80::restore(pre_read).unwrap().snapshot(), pre_read);
}

#[test]
fn jr_cc_uses_z_and_c_flags_with_taken_and_not_taken_timing_and_restore() {
    let cases = [
        (0x20, 0x00, true),  // JR NZ, Z clear
        (0x20, 0x40, false), // JR NZ, Z set
        (0x28, 0x40, true),  // JR Z, Z set
        (0x28, 0x00, false), // JR Z, Z clear
        (0x30, 0x00, true),  // JR NC, C clear
        (0x30, 0x01, false), // JR NC, C set
        (0x38, 0x01, true),  // JR C, C set
        (0x38, 0x00, false), // JR C, C clear
    ];

    for (opcode_byte, initial_flags, taken) in cases {
        for displacement in [0x02_u8, 0xFE_u8] {
            let instruction_address = 0xFFFE_u16;
            let sequential_pc = instruction_address.wrapping_add(2);
            let expected_target = sequential_pc.wrapping_add((displacement as i8) as i16 as u16);
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: instruction_address,
                    r: 0x80,
                    a: 0x5A,
                    hl: 0xBEEF,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            let m1_id = cpu.begin_instruction().unwrap();
            let mut elapsed_tstates = 0;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 1;
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            elapsed_tstates += 1;
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            elapsed_tstates += 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 1;

            let operand_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, instruction_address.wrapping_add(1));
                    pins.transaction_id
                }
                other => panic!("expected JR cc displacement read, got {other:?}"),
            };
            let pending_read = cpu.snapshot();
            assert_eq!(Z80::restore(pending_read).unwrap().snapshot(), pending_read);
            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            elapsed_tstates += 1;
            let mut malformed = cpu.snapshot();
            malformed.architectural_state.f ^= 0x40;
            assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
            cpu.complete_memory_read_tstate(memory(operand_id, displacement))
                .unwrap();
            elapsed_tstates += 1;

            assert_eq!(cpu.registers().pc, sequential_pc);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            if taken {
                for phase in [
                    InternalTStatePhase::T8,
                    InternalTStatePhase::T9,
                    InternalTStatePhase::T10,
                    InternalTStatePhase::T11,
                    InternalTStatePhase::T12,
                ] {
                    let snapshot = cpu.snapshot();
                    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                    assert_eq!(
                        cpu.next_action(),
                        Ok(Z80Action::InternalTState {
                            opcode: opcode_byte,
                            phase,
                        })
                    );
                    cpu.complete_internal_tstate(Z80TStateInput::default())
                        .unwrap();
                    elapsed_tstates += 1;
                }
                assert_eq!(cpu.registers().pc, expected_target);
                assert_eq!(cpu.architectural_state().wz, Some(expected_target));
                assert_eq!(elapsed_tstates, 12);
            } else {
                assert_eq!(cpu.registers().pc, sequential_pc);
                assert_eq!(cpu.architectural_state().wz, None);
                assert_eq!(elapsed_tstates, 7);
            }

            assert_eq!(cpu.registers().r, 0x81);
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.registers().hl, 0xBEEF);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary {
                    opcode: opcode_byte,
                })
            );
            let boundary = cpu.snapshot();
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }
}

#[test]
fn jr_e_signed_displacement_uses_five_internal_tstates_and_wraps_pc() {
    let cases = [
        (0x1000, 0x03_u8, 0x1005), // +3 from the PC after the displacement.
        (0x1000, 0xFE_u8, 0x1000), // -2 returns to the opcode.
        (0x1000, 0x7F_u8, 0x1081), // maximum positive displacement.
        (0x1000, 0x80_u8, 0x0F82), // minimum negative displacement.
        (0xFFFE, 0xFE_u8, 0xFFFE), // operand fetch and target wrap at 16 bits.
        (0xFFFD, 0x02_u8, 0x0001), // positive target wraps after the operand fetch.
    ];

    for (instruction_address, displacement, expected_target) in cases {
        let initial_flags = 0xD7;
        let initial = Z80Registers {
            pc: instruction_address,
            r: 0x80,
            a: 0x5A,
            hl: 0xBEEF,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new_with_architectural_state(
            initial,
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x18)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(operand_t1) = cpu.next_action().unwrap() else {
            panic!("expected JR e displacement read");
        };
        assert_eq!(operand_t1.address, instruction_address.wrapping_add(1));
        let operand_id = operand_t1.transaction_id;
        assert_eq!(operand_id, m1_id + 1);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(operand_id, displacement))
            .unwrap();

        let sequential_pc = instruction_address.wrapping_add(2);
        assert_eq!(cpu.registers().pc, sequential_pc);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0x18,
                phase: InternalTStatePhase::T8
            })
        );

        let mut internal_tstates = 0;
        for phase in [
            InternalTStatePhase::T8,
            InternalTStatePhase::T9,
            InternalTStatePhase::T10,
            InternalTStatePhase::T11,
            InternalTStatePhase::T12,
        ] {
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            if phase == InternalTStatePhase::T8 {
                let mutations: [fn(&mut RelativeJumpSnapshot); 6] = [
                    |state| state.target_pc ^= 1,
                    |state| state.opcode = 0x20,
                    |state| state.displacement ^= 1,
                    |state| state.previous_flags ^= 1,
                    |state| state.refresh_after_m1 ^= 1,
                    |state| state.phase = InternalTStatePhase::T5,
                ];
                for mutate in mutations {
                    let mut invalid = snapshot;
                    let Z80ExecutionSnapshot::RelativeJump(ref mut state) = invalid.execution
                    else {
                        panic!("expected relative-jump snapshot");
                    };
                    mutate(state);
                    assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
                }
            }

            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InternalTState {
                    opcode: 0x18,
                    phase
                })
            );
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            internal_tstates += 1;
        }

        assert_eq!(internal_tstates, 5);
        assert_eq!(cpu.registers().pc, expected_target);
        assert_eq!(cpu.registers().r, 0x81);
        assert_eq!(cpu.registers().a, initial.a);
        assert_eq!(cpu.registers().hl, initial.hl);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0x18 })
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x18));
    }
}

#[test]
fn jr_e_operand_wait_and_snapshot_restore_preserve_relative_continuation() {
    let initial_flags = 0xA5;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x2200,
            r: 0x80,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: initial_flags,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x18)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let operand_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected JR e operand read, got {other:?}"),
    };
    let operand_t1 = cpu.snapshot();
    assert_eq!(Z80::restore(operand_t1).unwrap().snapshot(), operand_t1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    let operand_t2 = cpu.snapshot();
    assert_eq!(Z80::restore(operand_t2).unwrap().snapshot(), operand_t2);
    cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let waiting = cpu.snapshot();
    assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);

    cpu.complete_memory_read_tstate(wait(operand_id, 1, WaitBoundary::TwFalling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(operand_id, 0x03))
        .unwrap();
    let internal = cpu.snapshot();
    let mut resumed = Z80::restore(internal).unwrap();
    assert_eq!(resumed.snapshot(), internal);

    for _ in 0..5 {
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        resumed
            .complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(resumed.snapshot(), cpu.snapshot());
    }

    assert_eq!(cpu.registers().pc, 0x2205);
    assert_eq!(cpu.architectural_state().f, initial_flags);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0x18 })
    );
}

#[test]
fn jp_cc_nn_waits_and_snapshot_restore_preserve_both_operand_reads() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x2400,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0xC2)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected JP nn low read, got {other:?}"),
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let low_wait_snapshot = cpu.snapshot();
    let mut restored = Z80::restore(low_wait_snapshot).unwrap();
    assert_eq!(restored.snapshot(), cpu.snapshot());
    let low_release = wait(low_id, 1, WaitBoundary::TwFalling, false);
    cpu.complete_memory_read_tstate(low_release).unwrap();
    restored.complete_memory_read_tstate(low_release).unwrap();
    let low_sample = memory(low_id, 0x78);
    cpu.complete_memory_read_tstate(low_sample).unwrap();
    restored.complete_memory_read_tstate(low_sample).unwrap();

    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected JP nn high read, got {other:?}"),
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let high_wait_snapshot = cpu.snapshot();
    restored = Z80::restore(high_wait_snapshot).unwrap();
    assert_eq!(restored.snapshot(), cpu.snapshot());
    let high_release = wait(high_id, 1, WaitBoundary::TwFalling, false);
    cpu.complete_memory_read_tstate(high_release).unwrap();
    restored.complete_memory_read_tstate(high_release).unwrap();
    let high_sample = memory(high_id, 0x56);
    cpu.complete_memory_read_tstate(high_sample).unwrap();
    restored.complete_memory_read_tstate(high_sample).unwrap();

    assert_eq!(cpu.snapshot(), restored.snapshot());
    assert_eq!(cpu.registers().pc, 0x5678);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0xC2 })
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC2));
}

#[test]
fn jp_nn_operand_fetch_wraps_from_ffff_to_0000() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0xFFFE,
        ..Z80Registers::default()
    });
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0xC3)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0xFFFF);
            pins.transaction_id
        }
        other => panic!("expected JP nn low read, got {other:?}"),
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(low_id, 0xCD))
        .unwrap();

    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0x0000);
            pins.transaction_id
        }
        other => panic!("expected JP nn high read, got {other:?}"),
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(high_id, 0xAB))
        .unwrap();

    assert_eq!(cpu.registers().pc, 0xABCD);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC3));
}

#[test]
fn ld_register_pair_immediate_reads_little_endian_bytes_and_restores() {
    for (opcode_byte, expected_bc, expected_de, expected_hl) in [
        (0x01, 0x1234, 0xCCDD, 0xEEFF),
        (0x11, 0xAABB, 0x1234, 0xEEFF),
        (0x21, 0xAABB, 0xCCDD, 0x1234),
    ] {
        let initial = Z80Registers {
            pc: 0x2300,
            a: 0x55,
            bc: 0xAABB,
            de: 0xCCDD,
            hl: 0xEEFF,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new(initial);
        let mut tstates = 0;

        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;

        let Z80Action::MemoryRead(low_t1) = cpu.next_action().unwrap() else {
            panic!("expected low immediate byte read T1");
        };
        assert_eq!(low_t1.address, 0x2301);
        assert_eq!(low_t1.transaction_id, m1_id + 1);
        let low_id = low_t1.transaction_id;
        let low_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);

        let mut invalid_low = low_snapshot;
        invalid_low.registers.pc = invalid_low.registers.pc.wrapping_add(1);
        assert_eq!(Z80::restore(invalid_low), Err(Z80Error::InvalidSnapshot));

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_memory_read_tstate(memory(low_id, 0x34))
            .unwrap();
        tstates += 1;

        let Z80Action::MemoryRead(high_t1) = cpu.next_action().unwrap() else {
            panic!("expected high immediate byte read T1");
        };
        assert_eq!(high_t1.address, 0x2302);
        assert_eq!(high_t1.transaction_id, low_id + 1);
        let high_id = high_t1.transaction_id;
        let high_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_snapshot).unwrap().snapshot(),
            high_snapshot
        );

        let mut invalid_high = high_snapshot;
        invalid_high.registers.pc = invalid_high.registers.pc.wrapping_add(1);
        assert_eq!(Z80::restore(invalid_high), Err(Z80Error::InvalidSnapshot));

        let mut restored = Z80::restore(high_snapshot).unwrap();
        restored
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        restored
            .complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        restored
            .complete_memory_read_tstate(memory(high_id, 0x12))
            .unwrap();
        tstates += 1;

        assert_eq!(tstates, 10);
        assert_eq!(restored.registers().pc, 0x2303);
        assert_eq!(restored.registers().a, initial.a);
        assert_eq!(restored.registers().bc, expected_bc);
        assert_eq!(restored.registers().de, expected_de);
        assert_eq!(restored.registers().hl, expected_hl);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn ld_indirect_hl_register_writes_selected_byte_and_restores() {
    for (opcode_byte, expected_data) in [
        (0x70, 0x22),
        (0x71, 0x33),
        (0x72, 0x44),
        (0x73, 0x55),
        (0x74, 0xC3),
        (0x75, 0x45),
    ] {
        let initial = Z80Registers {
            pc: 0x2400,
            a: 0x5A,
            bc: 0x2233,
            de: 0x4455,
            hl: 0xC345,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new(initial);
        let mut tstates = 0;
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;

        let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
            panic!("expected register-to-(HL) write T1");
        };
        assert_eq!(write_t1.address, initial.hl);
        assert_eq!(write_t1.data, expected_data);
        let write_id = write_t1.transaction_id;
        let snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);

        let mut invalid = snapshot;
        match opcode_byte {
            0x70 => invalid.registers.bc ^= 0x0100,
            0x71 => invalid.registers.bc ^= 0x0001,
            0x72 => invalid.registers.de ^= 0x0100,
            0x73 => invalid.registers.de ^= 0x0001,
            0x74 => invalid.registers.hl ^= 0x0100,
            0x75 => invalid.registers.hl ^= 0x0001,
            _ => unreachable!(),
        }
        assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

        let mut restored = Z80::restore(snapshot).unwrap();
        restored
            .complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        restored
            .complete_memory_write_tstate(write_wait(write_id, initial.hl, expected_data, 0, false))
            .unwrap();
        tstates += 1;
        let Z80Action::MemoryWrite(write_t3) = restored.next_action().unwrap() else {
            panic!("expected register-to-(HL) write T3");
        };
        assert!(write_t3.commit_boundary);
        let key = restored.transaction_key(write_id);
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(key, initial.hl, expected_data).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let receipt = ledger
            .commit_with(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                (u64::from(initial.hl) << 8) | u64::from(expected_data),
                || Ok::<(), ()>(()),
            )
            .unwrap();
        restored
            .complete_memory_write_tstate(Z80TStateInput {
                memory_commit: Some(receipt),
                ..Z80TStateInput::default()
            })
            .unwrap();
        tstates += 1;

        assert_eq!(tstates, 7);
        assert_eq!(restored.registers().pc, 0x2401);
        assert_eq!(restored.registers().bc, initial.bc);
        assert_eq!(restored.registers().de, initial.de);
        assert_eq!(restored.registers().hl, initial.hl);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn ld_register_from_hl_indirect_samples_memory_and_restores() {
    for (opcode_byte, expected_a, expected_bc, expected_de, expected_hl) in [
        (0x46, 0x5A, 0xA933, 0x4455, 0xC345),
        (0x4E, 0x5A, 0x22A9, 0x4455, 0xC345),
        (0x56, 0x5A, 0x2233, 0xA955, 0xC345),
        (0x5E, 0x5A, 0x2233, 0x44A9, 0xC345),
        (0x66, 0x5A, 0x2233, 0x4455, 0xA945),
        (0x6E, 0x5A, 0x2233, 0x4455, 0xC3A9),
    ] {
        let initial = Z80Registers {
            pc: 0x2500,
            a: 0x5A,
            bc: 0x2233,
            de: 0x4455,
            hl: 0xC345,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new(initial);
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected HL-indirect memory read T1");
        };
        assert_eq!(read_t1.address, initial.hl);
        assert_eq!(read_t1.transaction_id, m1_id + 1);
        let read_id = read_t1.transaction_id;
        let snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);

        let mut invalid = snapshot;
        invalid.registers.hl = invalid.registers.hl.wrapping_add(1);
        assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

        let mut restored = Z80::restore(snapshot).unwrap();
        restored
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        restored
            .complete_memory_read_tstate(memory(read_id, 0xA9))
            .unwrap();

        assert_eq!(restored.registers().pc, 0x2501);
        assert_eq!(restored.registers().a, expected_a);
        assert_eq!(restored.registers().bc, expected_bc);
        assert_eq!(restored.registers().de, expected_de);
        assert_eq!(restored.registers().hl, expected_hl);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn register_alu_families_update_accumulator_and_documented_flags() {
    let cases: [(u8, u8, u8, u8, u8, u8); 8] = [
        (0x80, 0x7F, 0x01, 0x28, 0x80, 0xBC),
        (0x88, 0x7F, 0x00, 0x29, 0x80, 0xBC),
        (0x90, 0x80, 0x01, 0x28, 0x7F, 0x3E),
        (0x98, 0x00, 0x00, 0x29, 0xFF, 0xBB),
        (0xA0, 0xF0, 0x0F, 0x28, 0x00, 0x7C),
        (0xA8, 0x0F, 0x03, 0x28, 0x0C, 0x2C),
        (0xB0, 0x01, 0x02, 0x28, 0x03, 0x2C),
        (0xB8, 0x10, 0x20, 0x28, 0x10, 0xAB),
    ];

    for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: accumulator,
                bc: u16::from(operand) << 8,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        execute_single_m1_register_instruction(&mut cpu, opcode_byte);
        assert_eq!(cpu.registers().a, expected_a, "opcode {opcode_byte:02X}");
        assert_eq!(
            cpu.architectural_state().f,
            expected_f,
            "opcode {opcode_byte:02X}"
        );
    }
}

#[test]
fn inc_dec_register_families_preserve_carry_and_unused_flag_bits() {
    let mut increment_cpu = Z80::new_with_architectural_state(
        Z80Registers {
            bc: 0x7F00,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut increment_cpu, 0x04);
    assert_eq!(increment_cpu.registers().bc >> 8, 0x80);
    assert_eq!(increment_cpu.architectural_state().f, 0xBD);

    let mut decrement_cpu = Z80::new_with_architectural_state(
        Z80Registers {
            bc: 0x8000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut decrement_cpu, 0x05);
    assert_eq!(decrement_cpu.registers().bc >> 8, 0x7F);
    assert_eq!(decrement_cpu.architectural_state().f, 0x3F);
}

#[test]
fn add_hl_register_pairs_take_eleven_tstates_update_flags_and_resume_snapshots() {
    let cases = [
        (
            0x09,
            super::Z80RegisterPair::BC,
            0x0FFF,
            0x0001,
            0x1000,
            0xFF,
            0xFC,
        ),
        (
            0x19,
            super::Z80RegisterPair::DE,
            0xFFFF,
            0x0001,
            0x0000,
            0xFF,
            0xFD,
        ),
        (
            0x29,
            super::Z80RegisterPair::HL,
            0x8000,
            0x8000,
            0x0000,
            0xFF,
            0xED,
        ),
        (
            0x39,
            super::Z80RegisterPair::SP,
            0x1234,
            0x0100,
            0x1334,
            0x13,
            0x00,
        ),
    ];

    for (
        opcode_byte,
        source_pair,
        original_hl,
        source_value,
        expected_hl,
        initial_flags,
        expected_flags,
    ) in cases
    {
        let mut registers = Z80Registers {
            pc: 0x2100,
            hl: original_hl,
            ..Z80Registers::default()
        };
        if source_pair != super::Z80RegisterPair::HL {
            registers.write_register_pair(source_pair, source_value);
        }
        let mut uninterrupted = Z80::new_with_architectural_state(
            registers,
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = uninterrupted.begin_instruction().unwrap();
        let mut t_states = 0;
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;
        uninterrupted
            .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        t_states += 1;
        uninterrupted
            .complete_m1_tstate(opcode(m1_id, opcode_byte))
            .unwrap();
        t_states += 1;
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;

        assert_eq!(uninterrupted.registers().hl, original_hl);
        assert_eq!(uninterrupted.architectural_state().f, initial_flags);
        let phases = [
            super::InternalTStatePhase::T5,
            super::InternalTStatePhase::T6,
            super::InternalTStatePhase::T7,
            super::InternalTStatePhase::T8,
            super::InternalTStatePhase::T9,
            super::InternalTStatePhase::T10,
            super::InternalTStatePhase::T11,
        ];
        for (index, phase) in phases.into_iter().enumerate() {
            assert_eq!(
                uninterrupted.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            let snapshot = uninterrupted.snapshot();
            let mut resumed = Z80::restore(snapshot).unwrap();
            assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
            if index == 0 {
                let mut invalid = snapshot;
                let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid.execution else {
                    panic!("expected ADD HL internal snapshot");
                };
                state.result ^= 1;
                assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
                let mut invalid_source = snapshot;
                let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid_source.execution
                else {
                    panic!("expected ADD HL internal snapshot");
                };
                state.source_value = Some(state.source_value.unwrap() ^ 1);
                assert_eq!(Z80::restore(invalid_source), Err(Z80Error::InvalidSnapshot));
                let before_invalid = uninterrupted.snapshot();
                assert_eq!(
                    uninterrupted.complete_internal_tstate(memory(2, 0xAA)),
                    Err(Z80Error::UnexpectedInput)
                );
                assert_eq!(uninterrupted.snapshot(), before_invalid);
            }
            uninterrupted
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            resumed
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;
            assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
            if phase != super::InternalTStatePhase::T11 {
                assert_eq!(uninterrupted.architectural_state().wz, None);
            }
        }

        assert_eq!(t_states, 11, "opcode {opcode_byte:02X}");
        assert_eq!(uninterrupted.registers().hl, expected_hl);
        assert_eq!(
            uninterrupted.architectural_state().wz,
            Some(original_hl.wrapping_add(1))
        );
        assert_eq!(uninterrupted.architectural_state().f, expected_flags);
        assert_eq!(uninterrupted.registers().pc, 0x2101);
        assert_eq!(uninterrupted.registers().r, 1);
        assert_eq!(
            uninterrupted.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(
            uninterrupted.acknowledge_instruction_boundary(),
            Ok(opcode_byte)
        );
    }
}

#[test]
fn inc_dec_register_pairs_take_six_tstates_preserve_flags_and_resume_snapshots() {
    let cases = [
        (0x03, super::Z80RegisterPair::BC, 0xFFFF, 0x0000),
        (0x13, super::Z80RegisterPair::DE, 0x00FF, 0x0100),
        (0x23, super::Z80RegisterPair::HL, 0x8000, 0x8001),
        (0x33, super::Z80RegisterPair::SP, 0x1234, 0x1235),
        (0x0B, super::Z80RegisterPair::BC, 0x0000, 0xFFFF),
        (0x1B, super::Z80RegisterPair::DE, 0x0100, 0x00FF),
        (0x2B, super::Z80RegisterPair::HL, 0x0001, 0x0000),
        (0x3B, super::Z80RegisterPair::SP, 0x0000, 0xFFFF),
    ];

    for (opcode_byte, pair, original, expected) in cases {
        let mut registers = Z80Registers {
            pc: 0x2000,
            ..Z80Registers::default()
        };
        registers.write_register_pair(pair, original);
        let mut uninterrupted = Z80::new_with_architectural_state(
            registers,
            Z80ArchitecturalState {
                f: 0xD7,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = uninterrupted.begin_instruction().unwrap();
        let mut t_states = 0;
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;
        uninterrupted
            .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        t_states += 1;
        uninterrupted
            .complete_m1_tstate(opcode(m1_id, opcode_byte))
            .unwrap();
        t_states += 1;
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;

        assert_eq!(uninterrupted.registers().read_register_pair(pair), original);
        assert_eq!(uninterrupted.architectural_state().f, 0xD7);
        assert_eq!(
            uninterrupted.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: opcode_byte,
                phase: super::InternalTStatePhase::T5,
            }
        );

        let t5_snapshot = uninterrupted.snapshot();
        let mut resumed = Z80::restore(t5_snapshot).unwrap();
        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        let mut invalid = t5_snapshot;
        let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid.execution else {
            panic!("expected internal T5 snapshot");
        };
        state.result ^= 1;
        assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

        uninterrupted
            .complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;
        resumed
            .complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        assert_eq!(
            resumed.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: opcode_byte,
                phase: super::InternalTStatePhase::T6,
            }
        );
        let t6_snapshot = uninterrupted.snapshot();
        resumed = Z80::restore(t6_snapshot).unwrap();
        assert_eq!(resumed.next_action(), uninterrupted.next_action());

        let before_invalid = uninterrupted.snapshot();
        let bad_input = memory(2, 0xAA);
        assert_eq!(
            uninterrupted.complete_internal_tstate(bad_input),
            Err(Z80Error::UnexpectedInput)
        );
        assert_eq!(uninterrupted.snapshot(), before_invalid);

        uninterrupted
            .complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        resumed
            .complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;

        assert_eq!(t_states, 6, "opcode {opcode_byte:02X}");
        assert_eq!(uninterrupted.registers().read_register_pair(pair), expected);
        assert_eq!(uninterrupted.architectural_state().f, 0xD7);
        assert_eq!(uninterrupted.registers().pc, 0x2001);
        assert_eq!(uninterrupted.registers().r, 1);
        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        assert_eq!(
            uninterrupted.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(
            uninterrupted.acknowledge_instruction_boundary(),
            Ok(opcode_byte)
        );
    }
}

#[test]
fn register_alu_opcode_matrix_accepts_only_register_sources() {
    for base in [0x80, 0x88, 0x90, 0x98, 0xA0, 0xA8, 0xB0, 0xB8] {
        for source in [0_u8, 1, 2, 3, 4, 5, 7] {
            let mut cpu = Z80::new(Z80Registers {
                a: 0x31,
                bc: 0x4253,
                de: 0x6475,
                hl: 0x8697,
                ..Z80Registers::default()
            });
            execute_single_m1_register_instruction(&mut cpu, base | source);
        }
    }

    for base in [0x04, 0x05] {
        for register in [0_u8, 1, 2, 3, 4, 5, 7] {
            let mut cpu = Z80::new(Z80Registers {
                bc: 0x4253,
                de: 0x6475,
                hl: 0x8697,
                ..Z80Registers::default()
            });
            execute_single_m1_register_instruction(&mut cpu, base | (register << 3));
        }
    }
}

#[test]
fn indirect_hl_alu_families_execute_with_documented_flags_and_seven_tstates() {
    let cases: [(u8, u8, u8, u8, u8, u8); 8] = [
        (0x86, 0x7F, 0x01, 0x28, 0x80, 0xBC),
        (0x8E, 0x7F, 0x00, 0x29, 0x80, 0xBC),
        (0x96, 0x80, 0x01, 0x28, 0x7F, 0x3E),
        (0x9E, 0x00, 0x00, 0x29, 0xFF, 0xBB),
        (0xA6, 0xF0, 0x0F, 0x28, 0x00, 0x7C),
        (0xAE, 0x0F, 0x03, 0x28, 0x0C, 0x2C),
        (0xB6, 0x01, 0x02, 0x28, 0x03, 0x2C),
        (0xBE, 0x10, 0x20, 0x28, 0x10, 0xAB),
    ];

    for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: accumulator,
                hl: 0x4567,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        execute_single_m1_alu_hl_instruction(&mut cpu, opcode_byte, operand);
        assert_eq!(cpu.registers().a, expected_a, "opcode {opcode_byte:02X}");
        assert_eq!(
            cpu.architectural_state().f,
            expected_f,
            "opcode {opcode_byte:02X}"
        );
    }
}

#[test]
fn indirect_hl_alu_wait_snapshot_restore_has_identical_continuation() {
    let mut uninterrupted = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0x7F,
            hl: 0x4567,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = uninterrupted.begin_instruction().unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(opcode(m1_id, 0x8E))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();

    let Z80Action::MemoryRead(read_t1) = uninterrupted.next_action().unwrap() else {
        panic!("expected ALU (HL) operand read");
    };
    assert_eq!(
        (read_t1.phase, read_t1.address),
        (MemoryReadPhase::T1, 0x4567)
    );
    let read_id = read_t1.transaction_id;
    uninterrupted
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();

    let snapshot = uninterrupted.snapshot();
    let mut invalid_address_snapshot = snapshot;
    invalid_address_snapshot.registers.hl = 0x4568;
    assert_eq!(
        Z80::restore(invalid_address_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut invalid_purpose_snapshot = snapshot;
    let Z80ExecutionSnapshot::MemoryRead(read_state) = &mut invalid_purpose_snapshot.execution
    else {
        panic!("expected ALU (HL) memory-read snapshot");
    };
    read_state.purpose = super::MemoryReadPurpose::Alu8IndirectHl { opcode: 0x00 };
    assert_eq!(
        Z80::restore(invalid_purpose_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.next_action(), uninterrupted.next_action());

    let release_wait = wait(read_id, 1, WaitBoundary::TwFalling, false);
    uninterrupted
        .complete_memory_read_tstate(release_wait)
        .unwrap();
    restored.complete_memory_read_tstate(release_wait).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.next_action(), uninterrupted.next_action());

    let operand_sample = memory(read_id, 0x00);
    uninterrupted
        .complete_memory_read_tstate(operand_sample)
        .unwrap();
    restored
        .complete_memory_read_tstate(operand_sample)
        .unwrap();

    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.registers().a, 0x80);
    assert_eq!(restored.architectural_state().f, 0xBC);
    assert_eq!(restored.registers().pc, 1);
    assert_eq!(restored.registers().r, 1);
    assert_eq!(
        restored.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0x8E })
    );
}

#[test]
fn immediate_alu_families_execute_with_documented_flags_and_seven_tstates() {
    let cases: [(u8, u8, u8, u8, u8, u8); 8] = [
        (0xC6, 0x7F, 0x01, 0x28, 0x80, 0xBC),
        (0xCE, 0x7F, 0x00, 0x29, 0x80, 0xBC),
        (0xD6, 0x80, 0x01, 0x28, 0x7F, 0x3E),
        (0xDE, 0x00, 0x00, 0x29, 0xFF, 0xBB),
        (0xE6, 0xF0, 0x0F, 0x28, 0x00, 0x7C),
        (0xEE, 0x0F, 0x03, 0x28, 0x0C, 0x2C),
        (0xF6, 0x01, 0x02, 0x28, 0x03, 0x2C),
        (0xFE, 0x10, 0x20, 0x28, 0x10, 0xAB),
    ];

    for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: accumulator,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        execute_single_m1_immediate_alu_instruction(&mut cpu, opcode_byte, operand);
        assert_eq!(cpu.registers().a, expected_a, "opcode {opcode_byte:02X}");
        assert_eq!(
            cpu.architectural_state().f,
            expected_f,
            "opcode {opcode_byte:02X}"
        );
    }
}

#[test]
fn immediate_alu_wait_snapshot_restore_has_identical_continuation() {
    let mut uninterrupted = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0x7F,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = uninterrupted.begin_instruction().unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(opcode(m1_id, 0xCE))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();

    let Z80Action::MemoryRead(read_t1) = uninterrupted.next_action().unwrap() else {
        panic!("expected immediate ADC operand read");
    };
    let read_id = read_t1.transaction_id;
    uninterrupted
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();

    let snapshot = uninterrupted.snapshot();
    let mut invalid_snapshot = snapshot;
    invalid_snapshot.registers.pc = invalid_snapshot.registers.pc.wrapping_add(1);
    assert_eq!(
        Z80::restore(invalid_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut invalid_purpose_snapshot = snapshot;
    let Z80ExecutionSnapshot::MemoryRead(read_state) = &mut invalid_purpose_snapshot.execution
    else {
        panic!("expected immediate ALU memory-read snapshot");
    };
    read_state.purpose = super::MemoryReadPurpose::Alu8Immediate { opcode: 0x00 };
    assert_eq!(
        Z80::restore(invalid_purpose_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.next_action(), uninterrupted.next_action());

    let release_wait = wait(read_id, 1, WaitBoundary::TwFalling, false);
    uninterrupted
        .complete_memory_read_tstate(release_wait)
        .unwrap();
    restored.complete_memory_read_tstate(release_wait).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.next_action(), uninterrupted.next_action());

    let operand_sample = memory(read_id, 0x00);
    uninterrupted
        .complete_memory_read_tstate(operand_sample)
        .unwrap();
    restored
        .complete_memory_read_tstate(operand_sample)
        .unwrap();

    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.registers().a, 0x80);
    assert_eq!(restored.architectural_state().f, 0xBC);
    assert_eq!(restored.registers().pc, 2);
    assert_eq!(restored.registers().r, 1);
    assert_eq!(
        restored.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0xCE })
    );
}

#[test]
fn register_alu_snapshot_at_m1_t4_restores_identical_result() {
    let mut uninterrupted = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0x7F,
            bc: 0x0000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let id = uninterrupted.begin_instruction().unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    uninterrupted.complete_m1_tstate(opcode(id, 0x88)).unwrap();

    let mut restored = Z80::restore(uninterrupted.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());

    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    restored
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();

    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.registers().a, 0x80);
    assert_eq!(restored.architectural_state().f, 0xBC);
    assert_eq!(
        restored.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0x88 })
    );

    let mut boundary_restored = Z80::restore(restored.snapshot()).unwrap();
    assert_eq!(boundary_restored.snapshot(), restored.snapshot());
    assert_eq!(
        boundary_restored.acknowledge_instruction_boundary(),
        Ok(0x88)
    );
}

fn architectural_state_fixture() -> Z80ArchitecturalState {
    Z80ArchitecturalState {
        f: 0xD7,
        alternate: Z80AlternateRegisters {
            a: 0xA5,
            f: 0xB6,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
        },
        ix: 0x1357,
        iy: 0x2468,
        iff1: true,
        iff2: false,
        interrupt_mode: Z80InterruptMode::Mode2,
        halted: true,
        ei_delay: true,
        interrupt_lines: Z80InterruptLines {
            int_level: true,
            nmi_level: false,
            nmi_edge_pending: true,
        },
        int_accept_pending: false,
        wz: Some(0xBEEF),
        q: Some(0x5A),
        q_previous: Some(0xA5),
    }
}

#[test]
fn architectural_extension_is_preserved_by_versioned_ready_snapshot() {
    let architectural_state = architectural_state_fixture();
    let cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x2345,
            a: 0x67,
            bc: 0x89AB,
            de: 0xCDEF,
            hl: 0x0123,
            sp: 0xFEDC,
            i: 0x42,
            r: 0x81,
        },
        architectural_state,
        0x51,
        0x17,
    );

    let snapshot = cpu.snapshot();
    assert_eq!(snapshot.version, Z80_SNAPSHOT_VERSION);
    assert_eq!(snapshot.architectural_state, architectural_state);

    let restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.architectural_state(), architectural_state);
    assert_eq!(restored.snapshot(), snapshot);
}

#[test]
fn architectural_extension_survives_active_m1_snapshot_restore() {
    let mut architectural_state = architectural_state_fixture();
    // Keep the NMI edge inactive; this test covers ordinary M1 snapshot restore.
    architectural_state.interrupt_lines.nmi_edge_pending = false;
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x4567,
            i: 0x89,
            r: 0xFE,
            ..Z80Registers::default()
        },
        architectural_state,
        0x61,
        0x19,
    );
    cpu.begin_instruction().unwrap();

    let expected_state = Z80ArchitecturalState {
        q: Some(0),
        q_previous: architectural_state.q,
        ..architectural_state
    };
    let snapshot = cpu.snapshot();
    assert_eq!(snapshot.architectural_state, expected_state);
    let restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.architectural_state(), expected_state);
    assert_eq!(restored.snapshot(), snapshot);
}

#[test]
fn architectural_extension_survives_mid_wait_restore_with_identical_continuation() {
    let mut architectural_state = architectural_state_fixture();
    // Keep the NMI edge inactive; this test covers ordinary M1 wait continuation.
    architectural_state.interrupt_lines.nmi_edge_pending = false;
    let mut uninterrupted = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x4567,
            i: 0x12,
            r: 0xFE,
            ..Z80Registers::default()
        },
        architectural_state,
        0,
        0,
    );

    let id = uninterrupted.begin_instruction().unwrap();
    let expected_state = Z80ArchitecturalState {
        q: Some(0),
        q_previous: architectural_state.q,
        ..architectural_state
    };
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(wait(id, 1, WaitBoundary::TwFalling, true))
        .unwrap();

    let mut resumed = Z80::restore(uninterrupted.snapshot()).unwrap();
    assert_eq!(resumed.architectural_state(), expected_state);
    assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
    assert_eq!(resumed.next_action(), uninterrupted.next_action());

    uninterrupted
        .complete_m1_tstate(wait(id, 2, WaitBoundary::TwFalling, false))
        .unwrap();
    resumed
        .complete_m1_tstate(wait(id, 2, WaitBoundary::TwFalling, false))
        .unwrap();
    assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
    assert_eq!(resumed.next_action(), uninterrupted.next_action());

    uninterrupted.complete_m1_tstate(opcode(id, 0x00)).unwrap();
    resumed.complete_m1_tstate(opcode(id, 0x00)).unwrap();
    assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
    assert_eq!(resumed.next_action(), uninterrupted.next_action());

    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    resumed
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();

    assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
    assert_eq!(resumed.registers(), uninterrupted.registers());
    assert_eq!(resumed.architectural_state(), expected_state);
}

#[test]
fn synthetic_zeroed_keeps_wz_and_q_unknown() {
    let state = Z80ArchitecturalState::synthetic_zeroed();
    assert_eq!(state.wz, None);
    assert_eq!(state.q, None);
    assert_eq!(state.q_previous, None);

    let cpu = Z80::new_with_architectural_state(Z80Registers::default(), state);
    let restored = Z80::restore(cpu.snapshot()).unwrap();
    assert_eq!(restored.architectural_state(), state);
}

#[test]
fn interrupt_line_updates_latch_nmi_edges_without_advancing_execution() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState::synthetic_zeroed(),
    );
    cpu.begin_instruction().unwrap();
    let action_before = cpu.next_action().unwrap();
    let snapshot_before = cpu.snapshot();

    cpu.set_interrupt_lines(false, true);
    assert_eq!(
        cpu.architectural_state().interrupt_lines,
        Z80InterruptLines {
            int_level: false,
            nmi_level: true,
            nmi_edge_pending: true,
        }
    );
    assert_eq!(cpu.next_action(), Ok(action_before));
    assert_eq!(cpu.registers(), snapshot_before.registers);
    assert_eq!(cpu.snapshot().execution, snapshot_before.execution);
    assert_eq!(
        cpu.snapshot().next_transaction_id,
        snapshot_before.next_transaction_id
    );
    assert_eq!(
        cpu.architectural_state().iff1,
        snapshot_before.architectural_state.iff1
    );
    assert_eq!(
        cpu.architectural_state().iff2,
        snapshot_before.architectural_state.iff2
    );
    assert_eq!(
        cpu.architectural_state().ei_delay,
        snapshot_before.architectural_state.ei_delay
    );

    // A held NMI level does not retrigger; INT remains level-sensitive.
    cpu.set_interrupt_lines(true, true);
    assert_eq!(
        cpu.architectural_state().interrupt_lines,
        Z80InterruptLines {
            int_level: true,
            nmi_level: true,
            nmi_edge_pending: true,
        }
    );

    // Releasing NMI rearms the edge detector but does not erase the pending latch.
    cpu.set_interrupt_lines(false, false);
    assert_eq!(
        cpu.architectural_state().interrupt_lines,
        Z80InterruptLines {
            int_level: false,
            nmi_level: false,
            nmi_edge_pending: true,
        }
    );
    let snapshot = cpu.snapshot();
    let restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.snapshot(), snapshot);
    assert_eq!(restored.architectural_state(), cpu.architectural_state());

    // After release, a later assertion satisfies the inactive-to-active edge condition.
    // The one-bit hardware latch remains set until a future NMI acceptance consumes it.
    cpu.set_interrupt_lines(false, true);
    assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);
}

#[test]
fn already_asserted_nmi_level_does_not_synthesize_a_new_edge() {
    let mut state = Z80ArchitecturalState::synthetic_zeroed();
    state.interrupt_lines.nmi_level = true;
    let mut cpu = Z80::new_with_architectural_state(Z80Registers::default(), state);

    cpu.set_interrupt_lines(false, true);

    assert!(cpu.architectural_state().interrupt_lines.nmi_level);
    assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
}

#[test]
fn restore_rejects_previous_and_unknown_z80_snapshot_versions() {
    for version in 1..Z80_SNAPSHOT_VERSION {
        let mut snapshot = Z80::new(Z80Registers::default()).snapshot();
        snapshot.version = version;

        assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));
    }

    let mut future_snapshot = Z80::new(Z80Registers::default()).snapshot();
    future_snapshot.version = Z80_SNAPSHOT_VERSION + 1;
    assert_eq!(
        Z80::restore(future_snapshot),
        Err(Z80Error::InvalidSnapshot)
    );
}

#[test]
fn indirect_hl_alu_flag_matrix_covers_arithmetic_logic_and_compare_edges() {
    // Expected bytes are explicit test oracles, not computed through apply_accumulator.
    let cases: [(u8, u8, u8, u8, u8, u8); 15] = [
        (0x86, 0xFF, 0x01, 0x28, 0x00, 0x55), // ADD: zero, H, P/V and C; F3/F5 from result
        (0x8E, 0x7F, 0x00, 0x29, 0x80, 0x94), // ADC: signed overflow, carry-in
        (0x8E, 0xFF, 0x00, 0x29, 0x00, 0x51), // ADC: carry-in, half-carry and carry-out
        (0x96, 0x80, 0x01, 0x28, 0x7F, 0x3E), // SUB: half-borrow and signed overflow
        (0x96, 0x10, 0x10, 0x28, 0x00, 0x46), // SUB: equality / zero
        (0x9E, 0x00, 0x00, 0x29, 0xFF, 0xBB), // SBC: borrow-in and wrapping
        (0x9E, 0x80, 0x7F, 0x29, 0x00, 0x56), // SBC: half-borrow and signed overflow
        (0xA6, 0xF0, 0x0F, 0x28, 0x00, 0x54), // AND: zero, H and even parity
        (0xA6, 0x0F, 0x03, 0x28, 0x03, 0x10), // AND: nonzero, H; F3/F5 from result
        (0xAE, 0x0F, 0x03, 0x28, 0x0C, 0x0C), // XOR: even parity
        (0xAE, 0x01, 0x00, 0x28, 0x01, 0x00), // XOR: odd parity
        (0xB6, 0x01, 0x02, 0x28, 0x03, 0x00), // OR: odd parity
        (0xB6, 0x01, 0x00, 0x28, 0x01, 0x00), // OR: odd parity
        (0xBE, 0x10, 0x20, 0x28, 0x10, 0xA3), // CP: operand supplies F3/F5, A unchanged
        (0xBE, 0x20, 0x20, 0x28, 0x20, 0x66), // CP: operand supplies F3/F5, A unchanged
    ];

    for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: accumulator,
                hl: 0xA55A,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        execute_single_m1_alu_hl_instruction(&mut cpu, opcode_byte, operand);
        assert_eq!(
            cpu.registers().a,
            expected_a,
            "A for opcode {opcode_byte:02X}"
        );
        assert_eq!(
            cpu.architectural_state().f,
            expected_f,
            "F for opcode {opcode_byte:02X}"
        );
    }
}

#[test]
fn indirect_hl_alu_derives_f3_f5_from_result_or_cp_operand() {
    for opcode_byte in [0x86, 0x8E, 0x96, 0x9E, 0xA6, 0xAE, 0xB6, 0xBE] {
        for undefined_bits in [0x00, 0x08, 0x20, 0x28] {
            let carry_in = matches!(opcode_byte, 0x8E | 0x9E);
            let initial_flags = undefined_bits | u8::from(carry_in);
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    a: 0x55,
                    hl: 0xC123,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            execute_single_m1_alu_hl_instruction(&mut cpu, opcode_byte, 0x0F);
            let xy_source = if opcode_byte == 0xBE {
                0x0F
            } else {
                cpu.registers().a
            };
            assert_eq!(
                cpu.architectural_state().f & 0x28,
                xy_source & 0x28,
                "F3/F5 source for opcode {opcode_byte:02X}, initial {undefined_bits:02X}"
            );
        }
    }
}

#[test]
fn indirect_hl_alu_wait_can_remain_asserted_for_multiple_tw_samples() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0x7F,
            hl: 0x4567,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(m1_id, 0x8E)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(read) = cpu.next_action().unwrap() else {
        panic!("expected ALU (HL) memory read");
    };
    let read_id = read.transaction_id;
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    let foreign_key = TransactionKey {
        owner: 9,
        id: read_id,
        generation: 0,
    };
    let foreign_wait = wait_for_key(foreign_key, 0, WaitBoundary::T2Falling, true);
    assert!(matches!(
        cpu.complete_memory_read_tstate(foreign_wait),
        Err(super::Z80Error::InvalidWaitObservation)
    ));
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    assert!(
        matches!(cpu.next_action().unwrap(), Z80Action::MemoryRead(pins) if pins.phase == MemoryReadPhase::Wait && pins.transaction_id == read_id)
    );

    cpu.complete_memory_read_tstate(wait(read_id, 1, WaitBoundary::TwFalling, true))
        .unwrap();
    assert_eq!(cpu.registers().a, 0x7F);
    assert_eq!(cpu.architectural_state().f, 0x29);

    cpu.complete_memory_read_tstate(wait(read_id, 2, WaitBoundary::TwFalling, false))
        .unwrap();
    assert_eq!(cpu.registers().a, 0x7F);
    assert_eq!(cpu.architectural_state().f, 0x29);
    assert!(matches!(
        cpu.next_action().unwrap(),
        Z80Action::MemoryRead(pins) if pins.phase == MemoryReadPhase::T3 && pins.transaction_id == read_id
    ));
    cpu.complete_memory_read_tstate(memory(read_id, 0x00))
        .unwrap();
    assert_eq!(cpu.registers().a, 0x80);
    assert_eq!(cpu.architectural_state().f, 0xBC);
}
fn memory_write_receipt(transaction_id: u64, address: u16, data: u8) -> Z80TStateInput {
    let transaction_key = key(transaction_id);
    let mut ledger = PendingBusTransaction::new(
        TransactionDescriptor::memory_write(transaction_key, address, data).unwrap(),
    )
    .unwrap();
    ledger.begin().unwrap();
    let receipt = ledger
        .commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            (u64::from(address) << 8) | u64::from(data),
            || Ok::<(), ()>(()),
        )
        .unwrap();
    Z80TStateInput {
        memory_commit: Some(receipt),
        ..Z80TStateInput::default()
    }
}

fn complete_instruction_m1(cpu: &mut Z80, opcode_byte: u8) {
    let transaction_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(transaction_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(transaction_id, opcode_byte))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
}

fn complete_memory_read_cycle(cpu: &mut Z80, transaction_id: u64, data: u8) {
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(transaction_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(transaction_id, data))
        .unwrap();
}

fn complete_memory_write_cycle(cpu: &mut Z80, transaction_id: u64, address: u16, data: u8) {
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_write_tstate(write_wait(transaction_id, address, data, 0, false))
        .unwrap();
    cpu.complete_memory_write_tstate(memory_write_receipt(transaction_id, address, data))
        .unwrap();
}

#[test]
fn push_register_pairs_store_high_then_low_and_use_eleven_tstates() {
    let initial_flags = 0xA5;
    let cases = [
        (0xC5, super::Z80StackRegisterPair::BC, 0x1234),
        (0xD5, super::Z80StackRegisterPair::DE, 0x5678),
        (0xE5, super::Z80StackRegisterPair::HL, 0x9ABC),
        (0xF5, super::Z80StackRegisterPair::AF, 0x5AA5),
    ];

    for (opcode_byte, pair, pair_value) in cases {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                a: 0x5A,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        assert_eq!(
            super::read_stack_pair(&cpu.registers(), &cpu.architectural_state(), pair),
            pair_value
        );
        let mut elapsed_tstates = 0;
        complete_instruction_m1(&mut cpu, opcode_byte);
        elapsed_tstates += 4;

        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: opcode_byte,
                phase: InternalTStatePhase::T5,
            })
        );
        let prewrite = cpu.snapshot();
        assert_eq!(Z80::restore(prewrite).unwrap().snapshot(), prewrite);
        let mut malformed = prewrite;
        let Z80ExecutionSnapshot::PushPreWrite(ref mut state) = malformed.execution else {
            panic!("expected PUSH pre-write continuation");
        };
        state.pair_value ^= 1;
        assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;

        let high_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected PUSH high stack write, got {other:?}"),
        };
        assert_eq!(high_write.address, 0xCFFF);
        assert_eq!(high_write.data, (pair_value >> 8) as u8);
        assert_eq!(cpu.registers().sp, 0xCFFF);
        let high_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_snapshot).unwrap().snapshot(),
            high_snapshot
        );
        let mut malformed = high_snapshot;
        let Z80ExecutionSnapshot::MemoryWrite(ref mut state) = malformed.execution else {
            panic!("expected PUSH high write snapshot");
        };
        state.data ^= 1;
        assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
        complete_memory_write_cycle(
            &mut cpu,
            high_write.transaction_id,
            high_write.address,
            high_write.data,
        );
        elapsed_tstates += 3;

        let low_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected PUSH low stack write, got {other:?}"),
        };
        assert_eq!(low_write.address, 0xCFFE);
        assert_eq!(low_write.data, pair_value as u8);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        let low_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
        complete_memory_write_cycle(
            &mut cpu,
            low_write.transaction_id,
            low_write.address,
            low_write.data,
        );
        elapsed_tstates += 3;

        assert_eq!(elapsed_tstates, 11);
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert_eq!(cpu.registers().a, 0x5A);
        assert_eq!(cpu.registers().bc, 0x1234);
        assert_eq!(cpu.registers().de, 0x5678);
        assert_eq!(cpu.registers().hl, 0x9ABC);
        assert_eq!(cpu.registers().r, 0x81);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary {
                opcode: opcode_byte
            })
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn push_stack_pointer_wraps_at_zero_without_changing_byte_order() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        bc: 0x1234,
        sp: 0x0000,
        ..Z80Registers::default()
    });
    complete_instruction_m1(&mut cpu, 0xC5);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let high = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected wrapped PUSH high write, got {other:?}"),
    };
    assert_eq!(high.address, 0xFFFF);
    assert_eq!(high.data, 0x12);
    complete_memory_write_cycle(&mut cpu, high.transaction_id, high.address, high.data);
    let low = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected wrapped PUSH low write, got {other:?}"),
    };
    assert_eq!(low.address, 0xFFFE);
    assert_eq!(low.data, 0x34);
    complete_memory_write_cycle(&mut cpu, low.transaction_id, low.address, low.data);
    assert_eq!(cpu.registers().sp, 0xFFFE);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC5));
}

#[test]
fn pop_register_pairs_read_low_then_high_and_use_ten_tstates() {
    let initial_flags = 0x5A;
    let cases = [
        (0xC1, super::Z80StackRegisterPair::BC, 0x34, 0x12),
        (0xD1, super::Z80StackRegisterPair::DE, 0x34, 0x12),
        (0xE1, super::Z80StackRegisterPair::HL, 0x34, 0x12),
        (0xF1, super::Z80StackRegisterPair::AF, 0xA5, 0x5A),
    ];

    for (opcode_byte, pair, low_byte, high_byte) in cases {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                a: 0xA0,
                bc: 0x1111,
                de: 0x2222,
                hl: 0x3333,
                sp: 0xFFFF,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let mut elapsed_tstates = 0;
        complete_instruction_m1(&mut cpu, opcode_byte);
        elapsed_tstates += 4;

        let low_read = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected POP low stack read, got {other:?}"),
        };
        assert_eq!(low_read.address, 0xFFFF);
        let low_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
        complete_memory_read_cycle(&mut cpu, low_read.transaction_id, low_byte);
        elapsed_tstates += 3;
        assert_eq!(cpu.registers().sp, 0x0000);

        let high_read = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected POP high stack read, got {other:?}"),
        };
        assert_eq!(high_read.address, 0x0000);
        let high_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_snapshot).unwrap().snapshot(),
            high_snapshot
        );
        let mut mutated_destination = high_snapshot;
        match pair {
            super::Z80StackRegisterPair::BC => mutated_destination.registers.bc ^= 1,
            super::Z80StackRegisterPair::DE => mutated_destination.registers.de ^= 1,
            super::Z80StackRegisterPair::HL => mutated_destination.registers.hl ^= 1,
            super::Z80StackRegisterPair::AF => mutated_destination.registers.a ^= 1,
            super::Z80StackRegisterPair::IX => mutated_destination.architectural_state.ix ^= 1,
            super::Z80StackRegisterPair::IY => mutated_destination.architectural_state.iy ^= 1,
        }
        assert_eq!(
            Z80::restore(mutated_destination),
            Err(Z80Error::InvalidSnapshot)
        );
        let mut malformed = high_snapshot;
        let Z80ExecutionSnapshot::MemoryRead(ref mut state) = malformed.execution else {
            panic!("expected POP high read snapshot");
        };
        state.address ^= 1;
        assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
        complete_memory_read_cycle(&mut cpu, high_read.transaction_id, high_byte);
        elapsed_tstates += 3;

        assert_eq!(elapsed_tstates, 10);
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.registers().sp, 0x0001);
        assert_eq!(cpu.registers().r, 0x81);
        let expected_pair = u16::from_be_bytes([high_byte, low_byte]);
        match pair {
            super::Z80StackRegisterPair::BC => {
                assert_eq!(cpu.registers().bc, expected_pair);
                assert_eq!(cpu.architectural_state().f, initial_flags);
            }
            super::Z80StackRegisterPair::DE => {
                assert_eq!(cpu.registers().de, expected_pair);
                assert_eq!(cpu.architectural_state().f, initial_flags);
            }
            super::Z80StackRegisterPair::HL => {
                assert_eq!(cpu.registers().hl, expected_pair);
                assert_eq!(cpu.architectural_state().f, initial_flags);
            }
            super::Z80StackRegisterPair::AF => {
                assert_eq!(cpu.registers().a, high_byte);
                assert_eq!(cpu.architectural_state().f, low_byte);
            }
            super::Z80StackRegisterPair::IX => {
                assert_eq!(cpu.architectural_state().ix, expected_pair);
                assert_eq!(cpu.architectural_state().f, initial_flags);
            }
            super::Z80StackRegisterPair::IY => {
                assert_eq!(cpu.architectural_state().iy, expected_pair);
                assert_eq!(cpu.architectural_state().f, initial_flags);
            }
        }
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary {
                opcode: opcode_byte
            })
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn dd_fd_push_pop_ix_iy_are_resumable_and_wrap_stack() {
    for (prefix, pair, initial_value) in [
        (0xDD, super::Z80StackRegisterPair::IX, 0x1234),
        (0xFD, super::Z80StackRegisterPair::IY, 0x5678),
    ] {
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.ix = if prefix == 0xDD {
            initial_value
        } else {
            0x1357
        };
        architectural_state.iy = if prefix == 0xFD {
            initial_value
        } else {
            0x2468
        };
        architectural_state.f = 0xA5;
        architectural_state.wz = Some(0xBEEF);
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0x0000,
                ..Z80Registers::default()
            },
            architectural_state,
        );

        let push_m1_id = complete_index_prefixed_instruction(&mut cpu, prefix, 0xE5);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xE5,
                phase: InternalTStatePhase::T5,
            })
        );
        let prewrite = cpu.snapshot();
        assert_eq!(Z80::restore(prewrite).unwrap().snapshot(), prewrite);
        let mut malformed_prewrite = prewrite;
        let Z80ExecutionSnapshot::PushPreWrite(ref mut state) = malformed_prewrite.execution else {
            panic!("expected prefixed PUSH pre-write state");
        };
        state.prefix = Some(if prefix == 0xDD {
            super::M1Prefix::IndexIy
        } else {
            super::M1Prefix::IndexIx
        });
        assert_eq!(
            Z80::restore(malformed_prewrite),
            Err(Z80Error::InvalidSnapshot)
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();

        let high = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected prefixed PUSH high write, got {other:?}"),
        };
        assert_eq!(high.transaction_id, push_m1_id + 1);
        assert_eq!(high.address, 0xFFFF);
        assert_eq!(high.data, (initial_value >> 8) as u8);
        let mut elapsed_tstates = 9_u32;
        elapsed_tstates += complete_ed_pair_memory_write(
            &mut cpu,
            high.transaction_id,
            high.address,
            high.data,
            1,
            true,
        );
        let low = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected prefixed PUSH low write, got {other:?}"),
        };
        assert_eq!(low.transaction_id, push_m1_id + 2);
        assert_eq!(low.address, 0xFFFE);
        assert_eq!(low.data, initial_value as u8);
        elapsed_tstates += complete_ed_pair_memory_write(
            &mut cpu,
            low.transaction_id,
            low.address,
            low.data,
            0,
            true,
        );
        assert_eq!(elapsed_tstates, 16);
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(cpu.registers().sp, 0xFFFE);
        assert_eq!(
            super::read_stack_pair(&cpu.registers(), &cpu.architectural_state(), pair),
            initial_value
        );
        assert_eq!(cpu.architectural_state().f, 0xA5);
        assert_eq!(cpu.architectural_state().wz, Some(0xBEEF));
        assert_eq!(cpu.registers().r, 0x82);
        assert_eq!(
            cpu.snapshot().execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: if prefix == 0xDD {
                    super::M1Prefix::IndexIx
                } else {
                    super::M1Prefix::IndexIy
                },
                opcode: 0xE5,
            }
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xE5));

        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.ix = if prefix == 0xDD { 0xAAAA } else { 0x1357 };
        architectural_state.iy = if prefix == 0xFD { 0xBBBB } else { 0x2468 };
        architectural_state.f = 0x5A;
        architectural_state.wz = Some(0xCAFE);
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x5000,
                r: 0x80,
                sp: 0xFFFF,
                ..Z80Registers::default()
            },
            architectural_state,
        );
        let pop_m1_id = complete_index_prefixed_instruction(&mut cpu, prefix, 0xE1);
        let low = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected prefixed POP low read, got {other:?}"),
        };
        assert_eq!(low.transaction_id, pop_m1_id + 1);
        assert_eq!(low.address, 0xFFFF);
        let mut elapsed_tstates = 8_u32;
        elapsed_tstates +=
            complete_ed_pair_memory_read(&mut cpu, low.transaction_id, 0xFFFF, 0x34, 0, true);
        assert_eq!(cpu.registers().sp, 0x0000);
        let high = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected prefixed POP high read, got {other:?}"),
        };
        assert_eq!(high.transaction_id, pop_m1_id + 2);
        assert_eq!(high.address, 0x0000);
        elapsed_tstates +=
            complete_ed_pair_memory_read(&mut cpu, high.transaction_id, 0x0000, 0x12, 1, true);
        assert_eq!(elapsed_tstates, 15);
        assert_eq!(cpu.registers().pc, 0x5002);
        assert_eq!(cpu.registers().sp, 0x0001);
        assert_eq!(
            super::read_stack_pair(&cpu.registers(), &cpu.architectural_state(), pair),
            0x1234
        );
        assert_eq!(cpu.architectural_state().f, 0x5A);
        assert_eq!(cpu.architectural_state().wz, Some(0xCAFE));
        assert_eq!(cpu.registers().r, 0x82);
        assert_eq!(
            cpu.snapshot().execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: if prefix == 0xDD {
                    super::M1Prefix::IndexIx
                } else {
                    super::M1Prefix::IndexIy
                },
                opcode: 0xE1,
            }
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xE1));
    }
}

#[test]
fn dd_fd_ex_sp_ix_iy_swaps_word_with_waits_and_restores_every_boundary() {
    for (prefix, pair, original_pair) in [
        (0xDD, super::Z80StackRegisterPair::IX, 0x3988),
        (0xFD, super::Z80StackRegisterPair::IY, 0x5678),
    ] {
        let memory_word = 0x4890;
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.ix = if prefix == 0xDD {
            original_pair
        } else {
            0x1357
        };
        architectural_state.iy = if prefix == 0xFD {
            original_pair
        } else {
            0x2468
        };
        architectural_state.f = 0xD3;
        architectural_state.wz = Some(0xA55A);
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x6000,
                r: 0x80,
                sp: 0xFFFF,
                ..Z80Registers::default()
            },
            architectural_state,
        );
        let m1_id = complete_index_prefixed_instruction(&mut cpu, prefix, 0xE3);
        let mut elapsed_tstates = 8_u32;

        let low_read = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected EX (SP),IX/IY low read, got {other:?}"),
        };
        assert_eq!(low_read.transaction_id, m1_id + 1);
        assert_eq!(low_read.address, 0xFFFF);
        elapsed_tstates += complete_ed_pair_memory_read(
            &mut cpu,
            low_read.transaction_id,
            0xFFFF,
            memory_word as u8,
            1,
            true,
        );
        let high_read = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected EX (SP),IX/IY high read, got {other:?}"),
        };
        assert_eq!(high_read.transaction_id, m1_id + 2);
        assert_eq!(high_read.address, 0x0000);
        elapsed_tstates += complete_ed_pair_memory_read(
            &mut cpu,
            high_read.transaction_id,
            0x0000,
            (memory_word >> 8) as u8,
            2,
            true,
        );
        let pending_t4 = cpu.snapshot();
        assert_eq!(Z80::restore(pending_t4).unwrap().snapshot(), pending_t4);
        assert!(matches!(
            pending_t4.execution,
            Z80ExecutionSnapshot::MemoryRead(state)
                if state.phase == MemoryReadPhase::T4
        ));
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        maybe_restore_ed_pair_cpu(&mut cpu, true);
        elapsed_tstates += 1;

        let low_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected EX (SP),IX/IY low write, got {other:?}"),
        };
        assert_eq!(low_write.transaction_id, m1_id + 3);
        assert_eq!(low_write.address, 0xFFFF);
        assert_eq!(low_write.data, original_pair as u8);
        elapsed_tstates += complete_ed_pair_memory_write(
            &mut cpu,
            low_write.transaction_id,
            low_write.address,
            low_write.data,
            1,
            true,
        );
        let high_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected EX (SP),IX/IY high write, got {other:?}"),
        };
        assert_eq!(high_write.transaction_id, m1_id + 4);
        assert_eq!(high_write.address, 0x0000);
        assert_eq!(high_write.data, (original_pair >> 8) as u8);
        elapsed_tstates += complete_ed_pair_memory_write(
            &mut cpu,
            high_write.transaction_id,
            high_write.address,
            high_write.data,
            0,
            true,
        );

        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xE3,
                phase: InternalTStatePhase::T12,
            })
        );
        let t12 = cpu.snapshot();
        assert_eq!(Z80::restore(t12).unwrap().snapshot(), t12);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        maybe_restore_ed_pair_cpu(&mut cpu, true);
        elapsed_tstates += 1;
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xE3,
                phase: InternalTStatePhase::T13,
            })
        );
        let t13 = cpu.snapshot();
        assert_eq!(Z80::restore(t13).unwrap().snapshot(), t13);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;

        assert_eq!(elapsed_tstates, 27);
        assert_eq!(cpu.registers().pc, 0x6002);
        assert_eq!(cpu.registers().sp, 0xFFFF);
        assert_eq!(
            super::read_stack_pair(&cpu.registers(), &cpu.architectural_state(), pair),
            memory_word
        );
        assert_eq!(cpu.architectural_state().f, 0xD3);
        assert_eq!(cpu.architectural_state().wz, Some(memory_word));
        assert_eq!(cpu.registers().r, 0x82);
        assert_eq!(
            cpu.snapshot().execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: if prefix == 0xDD {
                    super::M1Prefix::IndexIx
                } else {
                    super::M1Prefix::IndexIy
                },
                opcode: 0xE3,
            }
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xE3));
    }
}

#[test]
fn push_high_write_wait_is_resumable_without_repeating_sp_decrement() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        bc: 0x1234,
        sp: 0xD000,
        ..Z80Registers::default()
    });
    complete_instruction_m1(&mut cpu, 0xC5);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let write = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected PUSH high stack write, got {other:?}"),
    };
    assert_eq!(cpu.registers().sp, 0xCFFF);
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_write_tstate(write_wait(
        write.transaction_id,
        write.address,
        write.data,
        0,
        true,
    ))
    .unwrap();
    let waiting = cpu.snapshot();
    assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
    cpu = Z80::restore(waiting).unwrap();
    assert_eq!(cpu.registers().sp, 0xCFFF);
    cpu.complete_memory_write_tstate(write_wait(
        write.transaction_id,
        write.address,
        write.data,
        1,
        false,
    ))
    .unwrap();
    cpu.complete_memory_write_tstate(memory_write_receipt(
        write.transaction_id,
        write.address,
        write.data,
    ))
    .unwrap();
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::MemoryWrite(pins)) if pins.address == 0xCFFE && pins.data == 0x34
    ));
}

#[test]
fn pop_high_read_wait_is_resumable_without_repeating_sp_increment() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        sp: 0xCFFE,
        ..Z80Registers::default()
    });
    complete_instruction_m1(&mut cpu, 0xC1);
    let low = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins,
        other => panic!("expected POP low stack read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low.transaction_id, 0x34);
    assert_eq!(cpu.registers().sp, 0xCFFF);
    let high = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins,
        other => panic!("expected POP high stack read, got {other:?}"),
    };
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait(high.transaction_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    let waiting = cpu.snapshot();
    assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
    cpu = Z80::restore(waiting).unwrap();
    assert_eq!(cpu.registers().sp, 0xCFFF);
    cpu.complete_memory_read_tstate(wait(high.transaction_id, 1, WaitBoundary::TwFalling, false))
        .unwrap();
    cpu.complete_memory_read_tstate(memory(high.transaction_id, 0x12))
        .unwrap();
    assert_eq!(cpu.registers().sp, 0xD000);
    assert_eq!(cpu.registers().bc, 0x1234);
}

#[test]
fn ret_cc_taken_pops_stack_and_uses_eleven_tstates() {
    // RET Z (0xC8) with Z set -> taken: M1(4) + internal(1) + read low(3) + read high(3) = 11T.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x40, // Z set
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    complete_instruction_m1(&mut cpu, 0xC8);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::InternalTState {
            opcode: 0xC8,
            phase: InternalTStatePhase::T5
        })
    ));
    let snap = cpu.snapshot();
    assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected RET cc low read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x34);
    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected RET cc high read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, high_id, 0x12);
    assert_eq!(cpu.registers().pc, 0x1234);
    assert_eq!(cpu.architectural_state().wz, Some(0x1234));
    assert_eq!(cpu.registers().sp, 0xD002);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC8));
}

#[test]
fn ret_cc_not_taken_uses_five_tstates_and_preserves_sp() {
    // RET Z (0xC8) with Z clear -> not taken: M1(4) + 1 internal T = 5T, SP unchanged.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x00,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    complete_instruction_m1(&mut cpu, 0xC8);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::InternalTState {
            opcode: 0xC8,
            phase: InternalTStatePhase::T5
        })
    ));
    let snap = cpu.snapshot();
    assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(cpu.registers().pc, 0x4001);
    assert_eq!(cpu.architectural_state().wz, None);
    assert_eq!(cpu.registers().sp, 0xD000);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC8));
}

#[test]
fn call_cc_not_taken_reads_operands_without_pushing() {
    // CALL Z (0xCC) with Z clear -> not taken: M1(4)+read(3)+read(3)=10T, no stack writes, PC=+3.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x00,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    complete_instruction_m1(&mut cpu, 0xCC);
    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL cc low read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x34);
    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL cc high read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, high_id, 0x12);
    // T4 pending -> boundary, no MemoryWrite action.
    let snap = cpu.snapshot();
    assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(cpu.registers().pc, 0x4003);
    assert_eq!(cpu.architectural_state().wz, Some(0x1234));
    assert_eq!(cpu.registers().sp, 0xD000);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCC));
}

#[test]
fn call_cc_taken_pushes_return_and_jumps() {
    // CALL Z (0xCC) with Z set -> taken: 17T like CALL nn, boundary opcode 0xCC.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x40,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    complete_instruction_m1(&mut cpu, 0xCC);
    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL cc low read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x34);
    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL cc high read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, high_id, 0x12);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    let hw = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL cc high write, got {other:?}"),
    };
    assert_eq!((hw.address, hw.data), (0xCFFF, 0x40));
    complete_memory_write_cycle(&mut cpu, hw.transaction_id, hw.address, hw.data);
    let lw = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL cc low write, got {other:?}"),
    };
    assert_eq!((lw.address, lw.data), (0xCFFE, 0x03));
    complete_memory_write_cycle(&mut cpu, lw.transaction_id, lw.address, lw.data);
    assert_eq!(cpu.registers().pc, 0x1234);
    assert_eq!(cpu.architectural_state().wz, Some(0x1234));
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCC));
}

#[test]
fn rst_pushes_return_high_then_low_and_jumps_to_vector() {
    // RST 0x18 (0xDF): M1(4)+internal(1)+write high(3)+write low(3)=11T; PC=0x0018.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0xA5,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    complete_instruction_m1(&mut cpu, 0xDF);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::InternalTState {
            opcode: 0xDF,
            phase: InternalTStatePhase::T5
        })
    ));
    let snap = cpu.snapshot();
    assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let hw = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected RST high write, got {other:?}"),
    };
    assert_eq!((hw.address, hw.data), (0xCFFF, 0x40));
    let wsnap = cpu.snapshot();
    assert_eq!(Z80::restore(wsnap).unwrap().snapshot(), wsnap);
    complete_memory_write_cycle(&mut cpu, hw.transaction_id, hw.address, hw.data);
    let lw = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected RST low write, got {other:?}"),
    };
    assert_eq!((lw.address, lw.data), (0xCFFE, 0x01));
    complete_memory_write_cycle(&mut cpu, lw.transaction_id, lw.address, lw.data);
    assert_eq!(cpu.registers().pc, 0x0018);
    assert_eq!(cpu.architectural_state().wz, Some(0x0018));
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert_eq!(cpu.architectural_state().f, 0xA5);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xDF));
}

#[test]
fn rst_vectors_cover_all_eight_encodings() {
    for opcode in [0xC7u8, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF] {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState::synthetic_zeroed(),
        );
        complete_instruction_m1(&mut cpu, opcode);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        for _ in 0..2 {
            let w = match cpu.next_action().unwrap() {
                Z80Action::MemoryWrite(pins) => pins,
                other => panic!("expected RST write, got {other:?}"),
            };
            complete_memory_write_cycle(&mut cpu, w.transaction_id, w.address, w.data);
        }
        assert_eq!(
            cpu.registers().pc,
            u16::from(opcode & 0x38),
            "opcode {opcode:#04x}"
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode));
    }
}

#[test]
fn accumulator_rotates_take_f3_f5_from_new_accumulator() {
    // Discriminating matrix: all four accumulator rotates, values that exercise
    // carry-in, preservation of S/Z/PV, and F3/F5 from the new accumulator.
    // Contract: H=N=0; S/Z/PV preserved; C from the shifted-out bit.
    let accumulator_values = [0x00_u8, 0x01, 0x28, 0x80, 0xA5, 0xFF];
    let initial_flags = [0x00_u8, 0xC4, 0x28, 0xE5];

    for opcode in [0x07_u8, 0x0F, 0x17, 0x1F] {
        for accumulator in accumulator_values {
            for flags in initial_flags {
                let carry_in = flags & 0x01;
                let (expected_a, expected_carry) = match opcode {
                    0x07 => (accumulator.rotate_left(1), accumulator >> 7),
                    0x0F => (accumulator.rotate_right(1), accumulator & 0x01),
                    0x17 => ((accumulator << 1) | carry_in, accumulator >> 7),
                    0x1F => ((accumulator >> 1) | (carry_in << 7), accumulator & 0x01),
                    _ => unreachable!(),
                };
                let expected_flags = (flags & 0xC4) | (expected_a & 0x28) | expected_carry;
                let mut cpu = Z80::new_with_architectural_state(
                    Z80Registers {
                        a: accumulator,
                        ..Z80Registers::default()
                    },
                    Z80ArchitecturalState {
                        f: flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );

                execute_single_m1_register_instruction(&mut cpu, opcode);

                assert_eq!(
                    cpu.registers().a,
                    expected_a,
                    "opcode={opcode:02X}, A={accumulator:02X}, F={flags:02X}"
                );
                assert_eq!(
                    cpu.architectural_state().f,
                    expected_flags,
                    "opcode={opcode:02X}, A={accumulator:02X}, F={flags:02X}"
                );
            }
        }
    }
}

#[test]
fn ex_de_hl_swaps_de_and_hl_only() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            de: 0x1234,
            hl: 0x9ABC,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState::synthetic_zeroed(),
    );
    execute_single_m1_register_instruction(&mut cpu, 0xEB);
    assert_eq!(cpu.registers().de, 0x9ABC);
    assert_eq!(cpu.registers().hl, 0x1234);
    assert_eq!(cpu.registers().sp, 0xD000);
}

#[test]
fn ld_sp_hl_uses_six_tstates_and_preserves_flags() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            hl: 0xC123,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0xA5,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    complete_instruction_m1(&mut cpu, 0xF9);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::InternalTState {
            opcode: 0xF9,
            phase: InternalTStatePhase::T5
        })
    ));
    let snap = cpu.snapshot();
    assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(cpu.registers().sp, 0xD000); // SP so muda ao fim do 2o T interno
    let snap = cpu.snapshot();
    assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(cpu.registers().sp, 0xC123);
    assert_eq!(cpu.architectural_state().f, 0xA5);
    assert_eq!(cpu.registers().pc, 0x4001);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xF9));
}
#[test]
fn call_nn_pushes_return_pc_high_then_low_and_uses_seventeen_tstates() {
    let initial_flags = 0xA5;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            a: 0x5A,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: initial_flags,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let mut elapsed_tstates = 0;
    complete_instruction_m1(&mut cpu, 0xCD);
    elapsed_tstates += 4;

    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0x4001);
            pins.transaction_id
        }
        other => panic!("expected CALL low-address read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x34);
    elapsed_tstates += 3;

    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0x4002);
            pins.transaction_id
        }
        other => panic!("expected CALL high-address read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, high_id, 0x12);
    elapsed_tstates += 3;

    let m3_t4 = cpu.snapshot();
    assert_eq!(Z80::restore(m3_t4).unwrap().snapshot(), m3_t4);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::MemoryRead(pins)) if pins.phase == MemoryReadPhase::T4
    ));
    cpu = Z80::restore(m3_t4).unwrap();
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    elapsed_tstates += 1;

    let high_write = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL high stack write, got {other:?}"),
    };
    assert_eq!(high_write.address, 0xCFFF);
    assert_eq!(high_write.data, 0x40);
    assert_eq!(cpu.registers().sp, 0xCFFF);
    let high_write_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(high_write_snapshot).unwrap().snapshot(),
        high_write_snapshot
    );
    cpu = Z80::restore(high_write_snapshot).unwrap();
    complete_memory_write_cycle(
        &mut cpu,
        high_write.transaction_id,
        high_write.address,
        high_write.data,
    );
    elapsed_tstates += 3;

    let low_write = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL low stack write, got {other:?}"),
    };
    assert_eq!(low_write.address, 0xCFFE);
    assert_eq!(low_write.data, 0x03);
    assert_eq!(cpu.registers().sp, 0xCFFE);
    let low_write_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(low_write_snapshot).unwrap().snapshot(),
        low_write_snapshot
    );
    cpu = Z80::restore(low_write_snapshot).unwrap();
    complete_memory_write_cycle(
        &mut cpu,
        low_write.transaction_id,
        low_write.address,
        low_write.data,
    );
    elapsed_tstates += 3;

    assert_eq!(elapsed_tstates, 17);
    assert_eq!(cpu.registers().pc, 0x1234);
    assert_eq!(cpu.architectural_state().wz, Some(0x1234));
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert_eq!(cpu.registers().bc, 0x1234);
    assert_eq!(cpu.registers().de, 0x5678);
    assert_eq!(cpu.registers().hl, 0x9ABC);
    assert_eq!(cpu.registers().a, 0x5A);
    assert_eq!(cpu.registers().r, 0x81);
    assert_eq!(cpu.architectural_state().f, initial_flags);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0xCD })
    );
    let boundary = cpu.snapshot();
    assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCD));
}

#[test]
fn ret_pops_stack_low_then_high_and_uses_ten_tstates() {
    let initial_flags = 0x5A;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x1234,
            r: 0x80,
            a: 0xA5,
            bc: 0x2345,
            de: 0x6789,
            hl: 0xABCD,
            sp: 0xCFFE,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: initial_flags,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let mut elapsed_tstates = 0;
    complete_instruction_m1(&mut cpu, 0xC9);
    elapsed_tstates += 4;

    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0xCFFE);
            pins.transaction_id
        }
        other => panic!("expected RET low stack read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x03);
    elapsed_tstates += 3;
    assert_eq!(cpu.registers().sp, 0xCFFF);

    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => {
            assert_eq!(pins.address, 0xCFFF);
            pins.transaction_id
        }
        other => panic!("expected RET high stack read, got {other:?}"),
    };
    let high_read_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(high_read_snapshot).unwrap().snapshot(),
        high_read_snapshot
    );
    cpu = Z80::restore(high_read_snapshot).unwrap();
    complete_memory_read_cycle(&mut cpu, high_id, 0x40);
    elapsed_tstates += 3;

    assert_eq!(elapsed_tstates, 10);
    assert_eq!(cpu.registers().pc, 0x4003);
    assert_eq!(cpu.architectural_state().wz, Some(0x4003));
    assert_eq!(cpu.registers().sp, 0xD000);
    assert_eq!(cpu.registers().bc, 0x2345);
    assert_eq!(cpu.registers().de, 0x6789);
    assert_eq!(cpu.registers().hl, 0xABCD);
    assert_eq!(cpu.registers().a, 0xA5);
    assert_eq!(cpu.registers().r, 0x81);
    assert_eq!(cpu.architectural_state().f, initial_flags);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0xC9 })
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC9));
}

#[test]
fn ed_retn_aliases_restore_iff1_from_iff2_and_pop_stack_in_fourteen_tstates() {
    for subopcode in [0x45_u8, 0x55, 0x65, 0x75] {
        for iff2 in [false, true] {
            let initial_flags = 0xA5;
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x1234,
                    r: 0x80,
                    a: 0x5A,
                    bc: 0x2345,
                    de: 0x6789,
                    hl: 0xABCD,
                    sp: 0xCFFE,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    iff1: !iff2,
                    iff2,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let mut elapsed_tstates = 0;

            let prefix_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(prefix_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(prefix_id, 0xED)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 4;

            let subopcode_id = match cpu.next_action().unwrap() {
                Z80Action::M1(pins) => pins.transaction_id,
                other => panic!("expected ED subopcode M1, got {other:?}"),
            };
            assert_eq!(subopcode_id, prefix_id + 1);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(subopcode_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(subopcode_id, subopcode))
                .unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 4;

            let low_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, 0xCFFE);
                    pins.transaction_id
                }
                other => panic!("expected RETN low stack read, got {other:?}"),
            };
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
            cpu = Z80::restore(low_snapshot).unwrap();
            complete_memory_read_cycle(&mut cpu, low_id, 0x03);
            elapsed_tstates += 3;
            assert_eq!(cpu.registers().sp, 0xCFFF);

            let high_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, 0xCFFF);
                    pins.transaction_id
                }
                other => panic!("expected RETN high stack read, got {other:?}"),
            };
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );
            cpu = Z80::restore(high_snapshot).unwrap();
            complete_memory_read_cycle(&mut cpu, high_id, 0x40);
            elapsed_tstates += 3;

            assert_eq!(elapsed_tstates, 14);
            assert_eq!(cpu.registers().pc, 0x4003);
            assert_eq!(cpu.registers().sp, 0xD000);
            assert_eq!(cpu.registers().r, 0x82);
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.registers().bc, 0x2345);
            assert_eq!(cpu.registers().de, 0x6789);
            assert_eq!(cpu.registers().hl, 0xABCD);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(cpu.architectural_state().iff1, iff2);
            assert_eq!(cpu.architectural_state().iff2, iff2);
            let boundary = cpu.snapshot();
            assert_eq!(
                boundary.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode: subopcode,
                }
            );
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary { opcode: subopcode })
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
        }
    }
}

#[test]
fn ed_reti_aliases_restore_iff1_from_iff2_in_fourteen_tstates() {
    for subopcode in [0x4D_u8, 0x5D, 0x6D, 0x7D] {
        for iff2 in [false, true] {
            let initial_flags = 0xA5;
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x1234,
                    r: 0x80,
                    a: 0x5A,
                    bc: 0x2345,
                    de: 0x6789,
                    hl: 0xABCD,
                    sp: 0xCFFE,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    iff1: !iff2,
                    iff2,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let mut elapsed_tstates = 0;

            let prefix_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(prefix_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(prefix_id, 0xED)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 4;

            let subopcode_id = match cpu.next_action().unwrap() {
                Z80Action::M1(pins) => pins.transaction_id,
                other => panic!("expected ED subopcode M1, got {other:?}"),
            };
            assert_eq!(subopcode_id, prefix_id + 1);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(subopcode_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(subopcode_id, subopcode))
                .unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 4;

            let low_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, 0xCFFE);
                    pins.transaction_id
                }
                other => panic!("expected RETI low stack read, got {other:?}"),
            };
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
            cpu = Z80::restore(low_snapshot).unwrap();
            complete_memory_read_cycle(&mut cpu, low_id, 0x03);
            elapsed_tstates += 3;
            assert_eq!(cpu.registers().sp, 0xCFFF);

            let high_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, 0xCFFF);
                    pins.transaction_id
                }
                other => panic!("expected RETI high stack read, got {other:?}"),
            };
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );
            cpu = Z80::restore(high_snapshot).unwrap();
            complete_memory_read_cycle(&mut cpu, high_id, 0x40);
            elapsed_tstates += 3;

            assert_eq!(elapsed_tstates, 14);
            assert_eq!(cpu.registers().pc, 0x4003);
            assert_eq!(cpu.registers().sp, 0xD000);
            assert_eq!(cpu.registers().r, 0x82);
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.registers().bc, 0x2345);
            assert_eq!(cpu.registers().de, 0x6789);
            assert_eq!(cpu.registers().hl, 0xABCD);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(cpu.architectural_state().iff1, iff2);
            assert_eq!(cpu.architectural_state().iff2, iff2);
            let boundary = cpu.snapshot();
            assert_eq!(
                boundary.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode: subopcode,
                }
            );
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary { opcode: subopcode })
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
        }
    }
}

#[test]
fn call_high_stack_write_wait_is_resumable_without_repeating_sp_decrement() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        sp: 0xD000,
        ..Z80Registers::default()
    });
    complete_instruction_m1(&mut cpu, 0xCD);
    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL low-address read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x34);
    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL high-address read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, high_id, 0x12);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();

    let write = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL high stack write, got {other:?}"),
    };
    assert_eq!(cpu.registers().sp, 0xCFFF);
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_write_tstate(write_wait(
        write.transaction_id,
        write.address,
        write.data,
        0,
        true,
    ))
    .unwrap();
    let waiting = cpu.snapshot();
    assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
    cpu = Z80::restore(waiting).unwrap();
    assert_eq!(cpu.registers().sp, 0xCFFF);
    cpu.complete_memory_write_tstate(write_wait(
        write.transaction_id,
        write.address,
        write.data,
        1,
        false,
    ))
    .unwrap();
    cpu.complete_memory_write_tstate(memory_write_receipt(
        write.transaction_id,
        write.address,
        write.data,
    ))
    .unwrap();
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::MemoryWrite(pins))
            if pins.address == 0xCFFE && pins.data == 0x03
    ));
}

#[test]
fn call_ret_snapshots_reject_mutated_operands_stack_addresses_and_ids() {
    let mut cpu = Z80::new(Z80Registers {
        pc: 0x4000,
        sp: 0xD000,
        ..Z80Registers::default()
    });
    complete_instruction_m1(&mut cpu, 0xCD);

    let mut malformed = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
        panic!("expected CALL low operand continuation");
    };
    read.address = read.address.wrapping_add(1);
    malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));

    let low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL low operand read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, low_id, 0x34);
    let mut malformed = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
        panic!("expected CALL high operand continuation");
    };
    read.address = read.address.wrapping_add(1);
    malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));

    let high_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected CALL high operand read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, high_id, 0x12);
    let mut malformed = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
        panic!("expected CALL M3 T4 continuation");
    };
    read.phase = MemoryReadPhase::T3;
    malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    let high_write = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL high stack write, got {other:?}"),
    };
    let mut malformed = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryWrite(mut write) = malformed.execution else {
        panic!("expected CALL high stack-write continuation");
    };
    write.data ^= 0x01;
    malformed.execution = Z80ExecutionSnapshot::MemoryWrite(write);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));

    complete_memory_write_cycle(
        &mut cpu,
        high_write.transaction_id,
        high_write.address,
        high_write.data,
    );
    let mut malformed = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryWrite(mut write) = malformed.execution else {
        panic!("expected CALL low stack-write continuation");
    };
    write.address = write.address.wrapping_add(1);
    malformed.execution = Z80ExecutionSnapshot::MemoryWrite(write);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));

    let low_write = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected CALL low stack write, got {other:?}"),
    };
    complete_memory_write_cycle(
        &mut cpu,
        low_write.transaction_id,
        low_write.address,
        low_write.data,
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCD));

    cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    let ret_m1_id = match cpu.snapshot().execution {
        Z80ExecutionSnapshot::M1(m1) => m1.transaction_id,
        other => panic!("expected RET M1, got {other:?}"),
    };
    cpu.complete_m1_tstate(wait(ret_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(ret_m1_id, 0xC9)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let mut malformed = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
        panic!("expected RET low stack-read continuation");
    };
    read.address = read.address.wrapping_add(1);
    malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));

    let ret_low_id = match cpu.next_action().unwrap() {
        Z80Action::MemoryRead(pins) => pins.transaction_id,
        other => panic!("expected RET low stack read, got {other:?}"),
    };
    complete_memory_read_cycle(&mut cpu, ret_low_id, 0x03);
    let mut malformed = cpu.snapshot();
    malformed.registers.sp = malformed.registers.sp.wrapping_add(1);
    assert!(matches!(
        Z80::restore(malformed),
        Err(Z80Error::InvalidSnapshot)
    ));
}

#[test]
fn inc_dec_hl_use_three_mcycles_and_eleven_tstates() {
    let cases = [
        (0x34, 0x7F, 0x29, 0x80, 0xBD),
        (0x35, 0x80, 0x29, 0x7F, 0x3F),
        (0x34, 0xFF, 0x01, 0x00, 0x51),
        (0x35, 0x00, 0x28, 0xFF, 0xBA),
    ];

    for (opcode_byte, original, initial_flags, expected_data, expected_flags) in cases {
        let address = 0xC123;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                hl: address,
                a: 0xA5,
                pc: 0x4000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let mut t_states = 0;
        let m1_id = cpu.begin_instruction().unwrap();

        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        t_states += 1;
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        t_states += 1;
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        t_states += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        t_states += 1;

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected INC/DEC (HL) memory-read T1");
        };
        assert_eq!(
            (read_t1.phase, read_t1.address),
            (MemoryReadPhase::T1, address)
        );
        let read_id = read_t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;

        let Z80Action::MemoryRead(read_t2) = cpu.next_action().unwrap() else {
            panic!("expected INC/DEC (HL) memory-read T2");
        };
        assert!(read_t2.wait_sample);
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        t_states += 1;

        let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
            panic!("expected INC/DEC (HL) memory-read T3");
        };
        assert!(read_t3.data_sample);
        assert!(!read_t3.transaction_complete);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        cpu.complete_memory_read_tstate(memory(read_id, original))
            .unwrap();
        t_states += 1;

        let Z80Action::MemoryRead(read_t4) = cpu.next_action().unwrap() else {
            panic!("expected INC/DEC (HL) internal T4");
        };
        assert_eq!(read_t4.phase, MemoryReadPhase::T4);
        assert!(read_t4.transaction_complete);
        assert!(!read_t4.data_sample && !read_t4.wait_sample);
        assert!(read_t4.mreq_n && read_t4.rd_n);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;

        assert_eq!(cpu.architectural_state().f, expected_flags);
        let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
            panic!("expected INC/DEC (HL) memory-write T1");
        };
        assert_eq!((write_t1.address, write_t1.data), (address, expected_data));
        let write_id = write_t1.transaction_id;
        cpu.complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        t_states += 1;
        cpu.complete_memory_write_tstate(write_wait(write_id, address, expected_data, 0, false))
            .unwrap();
        t_states += 1;

        let Z80Action::MemoryWrite(write_t3) = cpu.next_action().unwrap() else {
            panic!("expected INC/DEC (HL) memory-write T3");
        };
        assert!(write_t3.commit_boundary);
        cpu.complete_memory_write_tstate(memory_write_receipt(write_id, address, expected_data))
            .unwrap();
        t_states += 1;

        assert_eq!(t_states, 11);
        assert_eq!(cpu.registers().hl, address);
        assert_eq!(cpu.registers().a, 0xA5);
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(cpu.architectural_state().f, expected_flags);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn inc_dec_hl_multi_tw_wait_and_snapshot_restore_preserve_read_modify_write_continuation() {
    let address = 0xC234;
    let mut uninterrupted = Z80::new_with_architectural_state(
        Z80Registers {
            hl: address,
            pc: 0x4100,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x29,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let m1_id = uninterrupted.begin_instruction().unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(opcode(m1_id, 0x34))
        .unwrap();
    uninterrupted
        .complete_m1_tstate(Z80TStateInput::default())
        .unwrap();

    let Z80Action::MemoryRead(read_t1) = uninterrupted.next_action().unwrap() else {
        panic!("expected INC (HL) read");
    };
    let read_id = read_t1.transaction_id;
    uninterrupted
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    uninterrupted
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();

    let read_wait_snapshot = uninterrupted.snapshot();
    let mut restored = Z80::restore(read_wait_snapshot).unwrap();
    assert_eq!(restored.next_action(), uninterrupted.next_action());
    let hold_read_wait = wait(read_id, 1, WaitBoundary::TwFalling, true);
    uninterrupted
        .complete_memory_read_tstate(hold_read_wait)
        .unwrap();
    restored
        .complete_memory_read_tstate(hold_read_wait)
        .unwrap();
    let held_read_snapshot = uninterrupted.snapshot();
    restored = Z80::restore(held_read_snapshot).unwrap();
    assert_eq!(restored.next_action(), uninterrupted.next_action());
    let release_read_wait = wait(read_id, 2, WaitBoundary::TwFalling, false);
    uninterrupted
        .complete_memory_read_tstate(release_read_wait)
        .unwrap();
    restored
        .complete_memory_read_tstate(release_read_wait)
        .unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());

    let sample = memory(read_id, 0x7F);
    uninterrupted.complete_memory_read_tstate(sample).unwrap();
    restored.complete_memory_read_tstate(sample).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.architectural_state().f, 0x29);

    let pending_internal = uninterrupted.snapshot();
    let mut invalid_hl = pending_internal;
    invalid_hl.registers.hl ^= 1;
    assert_eq!(Z80::restore(invalid_hl), Err(Z80Error::InvalidSnapshot));
    let mut invalid_result = pending_internal;
    let Z80ExecutionSnapshot::MemoryRead(ref mut state) = invalid_result.execution else {
        panic!("expected pending INC (HL) internal T4");
    };
    let super::MemoryReadPurpose::IncDecIndirectHlPendingWrite { ref mut result, .. } =
        state.purpose
    else {
        panic!("expected pending INC (HL) write data");
    };
    *result ^= 1;
    assert_eq!(Z80::restore(invalid_result), Err(Z80Error::InvalidSnapshot));

    let mut restored = Z80::restore(pending_internal).unwrap();
    uninterrupted
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    restored
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(restored.architectural_state().f, 0xBD);

    let Z80Action::MemoryWrite(write_t1) = uninterrupted.next_action().unwrap() else {
        panic!("expected INC (HL) write");
    };
    let write_id = write_t1.transaction_id;
    uninterrupted
        .complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    restored
        .complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    let wait_write = write_wait(write_id, address, 0x80, 0, true);
    uninterrupted
        .complete_memory_write_tstate(wait_write)
        .unwrap();
    restored.complete_memory_write_tstate(wait_write).unwrap();
    let hold_write_wait = write_wait(write_id, address, 0x80, 1, true);
    uninterrupted
        .complete_memory_write_tstate(hold_write_wait)
        .unwrap();
    restored
        .complete_memory_write_tstate(hold_write_wait)
        .unwrap();

    let pending_write_wait = uninterrupted.snapshot();
    let mut invalid_write_hl = pending_write_wait;
    invalid_write_hl.registers.hl ^= 1;
    assert_eq!(
        Z80::restore(invalid_write_hl),
        Err(Z80Error::InvalidSnapshot)
    );
    let mut restored = Z80::restore(pending_write_wait).unwrap();
    let release_write_wait = write_wait(write_id, address, 0x80, 2, false);
    uninterrupted
        .complete_memory_write_tstate(release_write_wait)
        .unwrap();
    restored
        .complete_memory_write_tstate(release_write_wait)
        .unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());

    let receipt = memory_write_receipt(write_id, address, 0x80);
    uninterrupted.complete_memory_write_tstate(receipt).unwrap();
    restored.complete_memory_write_tstate(receipt).unwrap();
    assert_eq!(restored.snapshot(), uninterrupted.snapshot());
    assert_eq!(
        restored.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0x34 })
    );
    assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x34));
}

#[test]
fn absolute_data_transfer_requests_round_trip_snapshots() {
    let initial_flags = 0xA5;

    for opcode_byte in [0x22, 0x2A, 0x32, 0x3A] {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x2000,
                a: 0x56,
                hl: 0x1234,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        // Both address bytes are separate memory transactions and each
        // pending request must survive a CPU-local snapshot round trip.
        for (address, value) in [(0x2001, 0x00), (0x2002, 0xC0)] {
            let pins = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => pins,
                other => panic!("expected absolute address read, got {other:?}"),
            };
            assert_eq!(pins.address, address);
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            complete_memory_read_cycle(&mut cpu, pins.transaction_id, value);
        }

        match opcode_byte {
            0x22 => {
                // LD (nn),HL captures HL before fetching nn and writes low/high.
                for (address, data) in [(0xC000, 0x34), (0xC001, 0x12)] {
                    let pins = match cpu.next_action().unwrap() {
                        Z80Action::MemoryWrite(pins) => pins,
                        other => panic!("expected absolute HL write, got {other:?}"),
                    };
                    assert_eq!((pins.address, pins.data), (address, data));
                    let snapshot = cpu.snapshot();
                    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                    complete_memory_write_cycle(
                        &mut cpu,
                        pins.transaction_id,
                        pins.address,
                        pins.data,
                    );
                }
                assert_eq!(cpu.registers().hl, 0x1234);
                assert_eq!(cpu.registers().a, 0x56);
            }
            0x2A => {
                // LD HL,(nn) reads low/high and commits HL after the high sample.
                for (address, value) in [(0xC000, 0xAB), (0xC001, 0xCD)] {
                    let pins = match cpu.next_action().unwrap() {
                        Z80Action::MemoryRead(pins) => pins,
                        other => panic!("expected absolute HL data read, got {other:?}"),
                    };
                    assert_eq!(pins.address, address);
                    let snapshot = cpu.snapshot();
                    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                    complete_memory_read_cycle(&mut cpu, pins.transaction_id, value);
                }
                assert_eq!(cpu.registers().hl, 0xCDAB);
                assert_eq!(cpu.registers().a, 0x56);
            }
            0x32 => {
                let pins = match cpu.next_action().unwrap() {
                    Z80Action::MemoryWrite(pins) => pins,
                    other => panic!("expected absolute A write, got {other:?}"),
                };
                assert_eq!((pins.address, pins.data), (0xC000, 0x56));
                let snapshot = cpu.snapshot();
                assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                complete_memory_write_cycle(&mut cpu, pins.transaction_id, pins.address, pins.data);
                assert_eq!(cpu.registers().hl, 0x1234);
                assert_eq!(cpu.registers().a, 0x56);
            }
            0x3A => {
                let pins = match cpu.next_action().unwrap() {
                    Z80Action::MemoryRead(pins) => pins,
                    other => panic!("expected absolute A data read, got {other:?}"),
                };
                assert_eq!(pins.address, 0xC000);
                let snapshot = cpu.snapshot();
                assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                complete_memory_read_cycle(&mut cpu, pins.transaction_id, 0xAB);
                assert_eq!(cpu.registers().hl, 0x1234);
                assert_eq!(cpu.registers().a, 0xAB);
            }
            _ => unreachable!(),
        }

        let expected_wz = match opcode_byte {
            0x22 | 0x2A | 0x3A => 0xC001,
            0x32 => 0x5601,
            _ => unreachable!(),
        };
        assert_eq!(cpu.architectural_state().wz, Some(expected_wz));
        assert_eq!(cpu.registers().pc, 0x2003);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary {
                opcode: opcode_byte
            })
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn absolute_accumulator_wz_wraps_and_store_only_increments_low_address_byte() {
    for (opcode_byte, expected_wz) in [(0x32_u8, 0xA500_u16), (0x3A, 0x0000)] {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0xFFFD,
            a: 0xA5,
            ..Z80Registers::default()
        });
        complete_instruction_m1(&mut cpu, opcode_byte);

        let low = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected absolute low address read, got {other:?}"),
        };
        assert_eq!(low.address, 0xFFFE);
        complete_memory_read_cycle(&mut cpu, low.transaction_id, 0xFF);

        let high = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected absolute high address read, got {other:?}"),
        };
        assert_eq!(high.address, 0xFFFF);
        complete_memory_read_cycle(&mut cpu, high.transaction_id, 0xFF);

        if opcode_byte == 0x32 {
            let write = match cpu.next_action().unwrap() {
                Z80Action::MemoryWrite(pins) => pins,
                other => panic!("expected absolute accumulator write, got {other:?}"),
            };
            assert_eq!((write.address, write.data), (0xFFFF, 0xA5));
            complete_memory_write_cycle(&mut cpu, write.transaction_id, write.address, write.data);
        } else {
            let read = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => pins,
                other => panic!("expected absolute accumulator read, got {other:?}"),
            };
            assert_eq!(read.address, 0xFFFF);
            complete_memory_read_cycle(&mut cpu, read.transaction_id, 0x5A);
        }

        assert_eq!(cpu.architectural_state().wz, Some(expected_wz));
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary {
                opcode: opcode_byte
            })
        );
    }
}

#[test]
fn ex_af_af_prime_swaps_only_a_and_f_banks() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0x12,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0xA5,
            alternate: Z80AlternateRegisters {
                a: 0x34,
                f: 0x5A,
                bc: 0xCDEF,
                de: 0x0123,
                hl: 0x4567,
            },
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x08);
    assert_eq!(cpu.registers().a, 0x34);
    assert_eq!(cpu.architectural_state().f, 0x5A);
    assert_eq!(cpu.architectural_state().alternate.a, 0x12);
    assert_eq!(cpu.architectural_state().alternate.f, 0xA5);
    assert_eq!(
        (cpu.registers().bc, cpu.registers().de, cpu.registers().hl),
        (0x1234, 0x5678, 0x9ABC)
    );
    assert_eq!(
        (
            cpu.architectural_state().alternate.bc,
            cpu.architectural_state().alternate.de,
            cpu.architectural_state().alternate.hl,
        ),
        (0xCDEF, 0x0123, 0x4567)
    );
}

#[test]
fn exx_swaps_only_the_bc_de_hl_register_banks() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            alternate: Z80AlternateRegisters {
                bc: 0xCDEF,
                de: 0x0123,
                hl: 0x4567,
                ..Z80AlternateRegisters::default()
            },
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );

    execute_single_m1_register_instruction(&mut cpu, 0xD9);

    assert_eq!(
        (cpu.registers().bc, cpu.registers().de, cpu.registers().hl),
        (0xCDEF, 0x0123, 0x4567)
    );
    assert_eq!(
        (
            cpu.architectural_state().alternate.bc,
            cpu.architectural_state().alternate.de,
            cpu.architectural_state().alternate.hl,
        ),
        (0x1234, 0x5678, 0x9ABC)
    );
    assert_eq!(cpu.registers().a, 0);
    assert_eq!(cpu.architectural_state().f, 0);
}

#[test]
fn cpl_takes_f3_f5_from_complemented_accumulator() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0xD7,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0xED,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x2F);
    assert_eq!(cpu.registers().a, 0x28);
    assert_eq!(cpu.architectural_state().f, 0xFF);
}

#[test]
fn daa_completes_on_one_m1_and_preserves_unrelated_cpu_state() {
    let architectural_state = Z80ArchitecturalState {
        f: 0x38,
        iff1: true,
        iff2: true,
        interrupt_lines: Z80InterruptLines {
            int_level: true,
            nmi_level: false,
            nmi_edge_pending: false,
        },
        wz: None,
        q: None,
        q_previous: None,
        ..Z80ArchitecturalState::synthetic_zeroed()
    };
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x0000,
            r: 0x00,
            a: 0x3C,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
            sp: 0xDFF0,
            ..Z80Registers::default()
        },
        architectural_state,
    );

    execute_single_m1_register_instruction(&mut cpu, 0x27);

    assert_eq!(cpu.registers().a, 0x42);
    assert_eq!(cpu.architectural_state().f, 0x3C);
    assert_eq!(cpu.registers().pc, 0x0001);
    assert_eq!(cpu.registers().r, 0x01);
    assert_eq!(cpu.registers().bc, 0x1234);
    assert_eq!(cpu.registers().de, 0x5678);
    assert_eq!(cpu.registers().hl, 0x9ABC);
    assert_eq!(cpu.registers().sp, 0xDFF0);
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert!(cpu.architectural_state().int_accept_pending);
    assert_eq!(
        cpu.architectural_state().interrupt_lines,
        Z80InterruptLines {
            int_level: true,
            nmi_level: false,
            nmi_edge_pending: false,
        }
    );
    assert_eq!(cpu.architectural_state().wz, None);
    assert_eq!(cpu.architectural_state().q, Some(0x3C));
    assert_eq!(cpu.architectural_state().q_previous, None);
    let boundary = cpu.snapshot();
    assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
}

#[test]
fn nmi_entry_is_eleven_tstates_and_pushes_current_pc_to_0066() {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xA5;
    architectural_state.iff1 = true;
    architectural_state.iff2 = true;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        architectural_state,
    );

    // The edge is published while an instruction boundary is pending.
    complete_instruction_m1(&mut cpu, 0x00);
    assert_eq!(cpu.registers().pc, 0x4001);
    cpu.set_interrupt_lines(true, true);
    assert_eq!(
        cpu.begin_instruction(),
        Err(Z80Error::InstructionBoundaryPending)
    );
    assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));

    // NMI takes priority over asserted INT and is accepted at this boundary.
    let nmi_m1_id = cpu.begin_instruction().unwrap();
    assert!(!cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    let ack_pins = match cpu.next_action().unwrap() {
        Z80Action::M1(pins) => pins,
        other => panic!("expected NMI acknowledge M1, got {other:?}"),
    };
    assert_eq!(ack_pins.transaction_id, nmi_m1_id);
    assert_eq!(ack_pins.address, 0x4001);

    let mut nmi_tstates = 0;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    nmi_tstates += 1;
    cpu.complete_m1_tstate(wait(nmi_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    nmi_tstates += 1;
    // 0x76 is deliberately sampled: NMI acknowledge ignores the byte.
    cpu.complete_m1_tstate(opcode(nmi_m1_id, 0x76)).unwrap();
    nmi_tstates += 1;
    let m1_snapshot = cpu.snapshot();
    assert!(matches!(
        m1_snapshot.execution,
        Z80ExecutionSnapshot::M1(M1Snapshot {
            purpose: M1Purpose::NmiAcknowledge,
            ..
        })
    ));
    cpu = Z80::restore(m1_snapshot).unwrap();
    assert_eq!(cpu.snapshot(), m1_snapshot);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    nmi_tstates += 1;
    assert_eq!(cpu.registers().pc, 0x4001);
    assert_eq!(cpu.registers().r, 0x82);

    let prewrite_snapshot = cpu.snapshot();
    assert!(matches!(
        prewrite_snapshot.execution,
        Z80ExecutionSnapshot::RstPreWrite(RstPreWriteSnapshot {
            is_nmi: true,
            return_pc: 0x4001,
            target_pc: 0x0066,
            ..
        })
    ));
    cpu = Z80::restore(prewrite_snapshot).unwrap();
    assert_eq!(cpu.snapshot(), prewrite_snapshot);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::NmiInternalTState {
            phase: InternalTStatePhase::T5
        })
    );
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    nmi_tstates += 1;

    let high = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected NMI return-PC high write, got {other:?}"),
    };
    assert_eq!((high.address, high.data), (0xCFFF, 0x40));
    let high_snapshot = cpu.snapshot();
    assert!(matches!(
        high_snapshot.execution,
        Z80ExecutionSnapshot::MemoryWrite(MemoryWriteSnapshot {
            purpose: MemoryWritePurpose::RstReturnHigh { is_nmi: true, .. },
            ..
        })
    ));
    cpu = Z80::restore(high_snapshot).unwrap();
    assert_eq!(cpu.snapshot(), high_snapshot);
    complete_memory_write_cycle(&mut cpu, high.transaction_id, high.address, high.data);
    nmi_tstates += 3;

    let low = match cpu.next_action().unwrap() {
        Z80Action::MemoryWrite(pins) => pins,
        other => panic!("expected NMI return-PC low write, got {other:?}"),
    };
    assert_eq!((low.address, low.data), (0xCFFE, 0x01));
    let low_snapshot = cpu.snapshot();
    assert!(matches!(
        low_snapshot.execution,
        Z80ExecutionSnapshot::MemoryWrite(MemoryWriteSnapshot {
            purpose: MemoryWritePurpose::RstReturnLow { is_nmi: true, .. },
            ..
        })
    ));
    cpu = Z80::restore(low_snapshot).unwrap();
    assert_eq!(cpu.snapshot(), low_snapshot);
    complete_memory_write_cycle(&mut cpu, low.transaction_id, low.address, low.data);
    nmi_tstates += 3;

    assert_eq!(nmi_tstates, 11);
    assert_eq!(cpu.registers().pc, 0x0066);
    assert_eq!(cpu.architectural_state().wz, Some(0x0066));
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert_eq!(cpu.registers().r, 0x82);
    assert_eq!(cpu.architectural_state().f, 0xA5);
    assert!(!cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert!(cpu.architectural_state().interrupt_lines.int_level);
    assert!(cpu.architectural_state().interrupt_lines.nmi_level);
    assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);

    // The NMI entry is not reported as an ordinary instruction boundary.
    let isr_m1_id = cpu.begin_instruction().unwrap();
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::M1(pins)) if pins.transaction_id == isr_m1_id && pins.address == 0x0066
    ));
}

#[test]
fn nmi_exits_halt_only_on_repeated_m1_t4_and_resumes_acknowledge() {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.iff1 = true;
    architectural_state.iff2 = true;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            sp: 0xD000,
            ..Z80Registers::default()
        },
        architectural_state,
    );

    complete_instruction_m1(&mut cpu, 0x76);
    assert_eq!(cpu.registers().pc, 0x4001);
    assert!(cpu.architectural_state().halted);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x76));

    // The first repeated HALT M1 completes without an interrupt and must
    // leave the CPU halted while preserving the already-advanced PC.
    let first_halt_m1 = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first_halt_m1, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first_halt_m1, 0x3E)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert!(cpu.architectural_state().halted);
    assert_eq!(cpu.registers().pc, 0x4001);
    assert_eq!(cpu.registers().r, 0x82);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));

    // Publish NMI during the second repeated M1, after T3 but before T4.
    // It is sampled at T4, not at line publication or at the next API call.
    let second_halt_m1 = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(second_halt_m1, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second_halt_m1, 0x3E))
        .unwrap();
    cpu.set_interrupt_lines(false, true);
    assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    let before_t4 = cpu.snapshot();
    assert_eq!(Z80::restore(before_t4).unwrap().snapshot(), before_t4);

    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert!(!cpu.architectural_state().halted);
    assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    assert_eq!(cpu.registers().pc, 0x4001);
    assert_eq!(cpu.registers().r, 0x83);
    assert_eq!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0x00 })
    );

    let after_t4 = cpu.snapshot();
    assert_eq!(Z80::restore(after_t4).unwrap().snapshot(), after_t4);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));

    // The next M1 is the NMI acknowledge cycle. Acceptance clears IFF1,
    // preserves IFF2 and consumes exactly the latched edge.
    let nmi_m1 = cpu.begin_instruction().unwrap();
    assert!(!cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    assert!(matches!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::M1(M1Snapshot {
            purpose: M1Purpose::NmiAcknowledge,
            ..
        })
    ));
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::M1(pins)) if pins.transaction_id == nmi_m1 && pins.address == 0x4001
    ));
}

#[test]
fn nmi_is_accepted_even_when_iff1_is_clear() {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.iff1 = false;
    architectural_state.iff2 = false;
    architectural_state.interrupt_lines.nmi_edge_pending = true;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x2345,
            ..Z80Registers::default()
        },
        architectural_state,
    );

    cpu.begin_instruction().unwrap();

    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::M1(pins)) if pins.address == 0x2345
    ));
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
}

#[test]
fn cpl_complements_a_and_sets_h_n_and_result_xy_preserving_szpv() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            a: 0x0F,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0xC5,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x2F);
    assert_eq!(cpu.registers().a, 0xF0);
    assert_eq!(cpu.architectural_state().f, 0xD7); // F3/F5 copied from result 0xF0
}

#[test]
fn base_alu_flags_update_q_and_capture_previous_q() {
    let registers = Z80Registers {
        a: 0x10,
        bc: 0x0100,
        ..Z80Registers::default()
    };
    let state = Z80ArchitecturalState {
        q: Some(0xA5),
        q_previous: Some(0x3C),
        ..Z80ArchitecturalState::synthetic_zeroed()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, state);

    execute_single_m1_register_instruction(&mut cpu, 0x80); // ADD A,B

    assert_eq!(cpu.registers().a, 0x11);
    assert_eq!(cpu.architectural_state().q_previous, Some(0xA5));
    assert_eq!(
        cpu.architectural_state().q,
        Some(cpu.architectural_state().f)
    );
}

#[test]
fn scf_ccf_use_q_previous_for_undocumented_xy_when_known() {
    let registers = Z80Registers::default();
    let state = Z80ArchitecturalState {
        f: 0x28,
        q: Some(0x28),
        q_previous: Some(0x77),
        ..Z80ArchitecturalState::synthetic_zeroed()
    };
    let mut scf = Z80::new_with_architectural_state(registers, state);
    execute_single_m1_register_instruction(&mut scf, 0x37);
    assert_eq!(scf.architectural_state().q_previous, Some(0x28));
    assert_eq!(scf.architectural_state().f, 0x01);
    assert_eq!(scf.architectural_state().q, Some(0x01));

    let state = Z80ArchitecturalState {
        f: 0x29,
        q: Some(0x29),
        q_previous: Some(0x77),
        ..Z80ArchitecturalState::synthetic_zeroed()
    };
    let mut ccf = Z80::new_with_architectural_state(registers, state);
    execute_single_m1_register_instruction(&mut ccf, 0x3F);
    assert_eq!(ccf.architectural_state().q_previous, Some(0x29));
    assert_eq!(ccf.architectural_state().f, 0x10);
    assert_eq!(ccf.architectural_state().q, Some(0x10));
}

#[test]
fn scf_sets_carry_and_clears_h_and_n() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            f: 0xD2,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x37);
    assert_eq!(cpu.architectural_state().f, 0xC1);
    // F3/F5 preserved verbatim (UNKNOWN policy), not cleared.
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            f: 0xFF,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x37);
    assert_eq!(cpu.architectural_state().f, 0xED);
}

#[test]
fn ccf_toggles_carry_and_copies_previous_carry_to_h() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            f: 0xC1,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x3F);
    assert_eq!(cpu.architectural_state().f, 0xD0);

    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            f: 0xC4,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x3F);
    assert_eq!(cpu.architectural_state().f, 0xC5);
}

fn execute_cb_register_instruction(cpu: &mut Z80, subopcode: u8) {
    let first_m1_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first_m1_id, 0xCB)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
        panic!("CB prefix must start a second M1 fetch");
    };
    assert_eq!(second_t1.phase, M1Phase::T1);
    assert_eq!(second_t1.transaction_id, first_m1_id + 1);
    let second_m1_id = second_t1.transaction_id;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second_m1_id, subopcode))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
}

#[test]
fn cb_rotate_shift_register_matrix_updates_result_and_flags() {
    // (subopcode, register, value_before, f_before, value_after, f_after)
    // F3/F5 follow the result (V1 OBSERVATION); H=N=0; S/Z/PV from result; C = bit out.
    let cases: &[(u8, super::Z80Register8, u8, u8, u8, u8)] = &[
        // RLC B: 0x81 -> 0x03, C=1; PV: 0x03 has even parity (2 bits) -> 1
        (0x00, super::Z80Register8::B, 0x81, 0xEA, 0x03, 0x05),
        // RLC C: 0x00 -> 0x00, C=0, Z=1, PV=1 (zero has even parity)
        (0x01, super::Z80Register8::C, 0x00, 0x28, 0x00, 0x44),
        // RRC D: 0x81 -> 0xC0, C=1, S=1; 0xC0 has 2 bits -> PV=1
        (0x0A, super::Z80Register8::D, 0x81, 0x28, 0xC0, 0x85),
        // RL E with C-in=1: 0x80 -> 0x01, C=1 (old bit7); 0x01 odd parity -> PV=0
        (0x13, super::Z80Register8::E, 0x80, 0x29, 0x01, 0x01),
        // RL H with C-in=0: 0x01 -> 0x02, C=0; 0x02 odd parity -> PV=0
        (0x14, super::Z80Register8::H, 0x01, 0x28, 0x02, 0x00),
        // RR L with C-in=1: 0x00 -> 0x80, C=0, S=1; 0x80 odd -> PV=0
        (0x1D, super::Z80Register8::L, 0x00, 0x29, 0x80, 0x80),
        // RR A with C-in=0: 0x03 -> 0x01, C=1; 0x01 odd -> PV=0
        (0x1F, super::Z80Register8::A, 0x03, 0x28, 0x01, 0x01),
        // SLA B: 0x40 -> 0x80, C=0, S=1; odd -> PV=0
        (0x20, super::Z80Register8::B, 0x40, 0x28, 0x80, 0x80),
        // SLA C: 0xFF -> 0xFE, C=1, S=1; 0xFE has 7 bits -> PV=0
        (0x21, super::Z80Register8::C, 0xFF, 0x28, 0xFE, 0xA9),
        // SRA D: 0x81 -> 0xC0, C=1, S=1 (bit7 preserved); 0xC0 even -> PV=1
        (0x2A, super::Z80Register8::D, 0x81, 0x28, 0xC0, 0x85),
        // SRA E: 0x02 -> 0x01, C=0; odd -> PV=0
        (0x2B, super::Z80Register8::E, 0x02, 0x28, 0x01, 0x00),
        // SLL B (V1 OBSERVATION): 0x80 -> 0x01, bit 0 forced, C=1.
        (0x30, super::Z80Register8::B, 0x80, 0x28, 0x01, 0x01),
        // SLL C (V1 OBSERVATION): 0x40 -> 0x81, C=0, even parity.
        (0x31, super::Z80Register8::C, 0x40, 0x28, 0x81, 0x84),
        // SRL H: 0x03 -> 0x01, C=1; odd -> PV=0
        (0x3C, super::Z80Register8::H, 0x03, 0x28, 0x01, 0x01),
        // SRL L: 0x00 -> 0x00, C=0, Z=1, PV=1
        (0x3D, super::Z80Register8::L, 0x00, 0x28, 0x00, 0x44),
    ];
    for &(subopcode, register, before, f_before, after, f_after) in cases {
        let mut registers = super::Z80Registers {
            pc: 0x4000,
            r: 0x80,
            ..super::Z80Registers::default()
        };
        registers.write_register8(register, before);
        let mut cpu = Z80::new_with_architectural_state(
            registers,
            super::Z80ArchitecturalState {
                f: f_before,
                ..super::Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_cb_register_instruction(&mut cpu, subopcode);
        assert_eq!(
            cpu.registers().read_register8(register),
            after,
            "CB {subopcode:#04x} result"
        );
        assert_eq!(
            cpu.architectural_state().f,
            f_after,
            "CB {subopcode:#04x} flags"
        );
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: subopcode }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
    }
}

#[test]
fn cb2_bit_register_matrix_updates_documented_flags_and_preserves_unknown_flags() {
    let register_fields = [0_u8, 1, 2, 3, 4, 5, 7];
    let flag_inputs = [0x00_u8, 0x01, 0x28, 0x29, 0xC4, 0xE5];

    for register_field in register_fields {
        let register = Z80Register8::from_opcode_field(register_field).unwrap();
        for bit in 0_u8..8 {
            for bit_set in [false, true] {
                let value = if bit_set { 1_u8 << bit } else { 0 };
                let subopcode = 0x40 | (bit << 3) | register_field;
                for flags_before in flag_inputs {
                    let mut registers = Z80Registers {
                        pc: 0x4000,
                        r: 0x80,
                        ..Z80Registers::default()
                    };
                    registers.write_register8(register, value);
                    let mut cpu = Z80::new_with_architectural_state(
                        registers,
                        Z80ArchitecturalState {
                            f: flags_before,
                            ..Z80ArchitecturalState::synthetic_zeroed()
                        },
                    );

                    execute_cb_register_instruction(&mut cpu, subopcode);

                    let mut expected_flags = (flags_before & 0x01) | 0x10 | (value & 0x28);
                    if !bit_set {
                        expected_flags |= 0x44;
                    }
                    if bit == 7 && bit_set {
                        expected_flags |= 0x80;
                    }
                    assert_eq!(
                        cpu.registers().read_register8(register),
                        value,
                        "BIT {bit}, register_field={register_field}, value={value:02X}"
                    );
                    assert_eq!(
                        cpu.architectural_state().f,
                        expected_flags,
                        "BIT {bit}, register_field={register_field}, value={value:02X}, F={flags_before:02X}"
                    );
                    assert_eq!(cpu.registers().pc, 0x4002);
                    assert_eq!(cpu.registers().r, 0x82);
                    assert_eq!(
                        cpu.next_action().unwrap(),
                        Z80Action::InstructionBoundary { opcode: subopcode }
                    );
                    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
                }
            }
        }
    }
}

#[test]
fn cb2_reset_set_register_matrix_updates_values_and_preserves_all_flags() {
    let register_fields = [0_u8, 1, 2, 3, 4, 5, 7];
    let values = [0x00_u8, 0xFF, 0xA5, 0x5A];
    let flag_inputs = [0x00_u8, 0x29, 0xD7, 0xFF];

    for register_field in register_fields {
        let register = Z80Register8::from_opcode_field(register_field).unwrap();
        for bit in 0_u8..8 {
            for value in values {
                for flags_before in flag_inputs {
                    for (base, expected_value) in [
                        (0x80_u8, value & !(1_u8 << bit)),
                        (0xC0_u8, value | (1_u8 << bit)),
                    ] {
                        let subopcode = base | (bit << 3) | register_field;
                        let mut registers = Z80Registers {
                            pc: 0x4000,
                            r: 0x80,
                            ..Z80Registers::default()
                        };
                        registers.write_register8(register, value);
                        let mut cpu = Z80::new_with_architectural_state(
                            registers,
                            Z80ArchitecturalState {
                                f: flags_before,
                                ..Z80ArchitecturalState::synthetic_zeroed()
                            },
                        );

                        execute_cb_register_instruction(&mut cpu, subopcode);

                        assert_eq!(
                            cpu.registers().read_register8(register),
                            expected_value,
                            "CB {subopcode:02X}, register_field={register_field}, value={value:02X}"
                        );
                        assert_eq!(
                            cpu.architectural_state().f,
                            flags_before,
                            "CB {subopcode:02X} must preserve all flags"
                        );
                        assert_eq!(cpu.registers().pc, 0x4002);
                        assert_eq!(
                            cpu.next_action().unwrap(),
                            Z80Action::InstructionBoundary { opcode: subopcode }
                        );
                        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
                    }
                }
            }
        }
    }
}

#[test]
fn cb2_all_168_bit_res_set_register_encodings_complete_on_second_m1() {
    for subopcode in 0x40_u8..=0xFF {
        if subopcode & 0x07 == 0x06 {
            continue;
        }
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                a: 0x81,
                bc: 0x4201,
                de: 0x8402,
                hl: 0x1803,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState::synthetic_zeroed(),
        );
        execute_cb_register_instruction(&mut cpu, subopcode);
        assert_eq!(cpu.registers().pc, 0x4002, "CB {subopcode:02X}");
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: subopcode },
            "CB {subopcode:02X}"
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
    }
}

fn begin_cb_rmw_hl(cpu: &mut Z80, subopcode: u8) -> (u64, u64, u16, usize) {
    let address = cpu.registers().hl;
    let first_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first_id, 0xCB)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
        panic!("CB prefix must start a second M1 fetch");
    };
    assert_eq!(second_t1.phase, M1Phase::T1);
    assert_eq!(second_t1.transaction_id, first_id + 1);
    let second_id = second_t1.transaction_id;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(second_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second_id, subopcode))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("CB RMW (HL) must enter a memory-read cycle");
    };
    assert_eq!(read_t1.phase, MemoryReadPhase::T1);
    assert_eq!(read_t1.address, address);
    assert_eq!(read_t1.transaction_id, second_id + 1);
    (read_t1.transaction_id, second_id + 2, address, 8)
}

fn expected_cb_rmw_hl(subopcode: u8, value: u8, previous_flags: u8) -> (u8, u8) {
    match subopcode >> 6 {
        0 => {
            let carry_in = previous_flags & 0x01;
            let (result, carry_out) = match subopcode & 0x38 {
                0x00 => (value.rotate_left(1), value >> 7),
                0x08 => (value.rotate_right(1), value & 0x01),
                0x10 => ((value << 1) | carry_in, value >> 7),
                0x18 => ((value >> 1) | (carry_in << 7), value & 0x01),
                0x20 => (value << 1, value >> 7),
                0x28 => ((value >> 1) | (value & 0x80), value & 0x01),
                0x30 => ((value << 1) | 0x01, value >> 7),
                0x38 => (value >> 1, value & 0x01),
                _ => unreachable!(),
            };
            let mut flags = result & 0x28;
            if result & 0x80 != 0 {
                flags |= 0x80;
            }
            if result == 0 {
                flags |= 0x40;
            }
            if result.count_ones() % 2 == 0 {
                flags |= 0x04;
            }
            flags |= carry_out;
            (result, flags)
        }
        2 => {
            let mask = 1_u8 << ((subopcode >> 3) & 0x07);
            (value & !mask, previous_flags)
        }
        3 => {
            let mask = 1_u8 << ((subopcode >> 3) & 0x07);
            (value | mask, previous_flags)
        }
        _ => unreachable!("BIT (HL) is read-only and not an RMW operation"),
    }
}

fn execute_cb_rmw_hl(
    cpu: &mut Z80,
    subopcode: u8,
    sampled_value: u8,
    expected_result: u8,
    expected_flags: u8,
) -> usize {
    let previous_flags = cpu.architectural_state().f;
    let (read_id, write_id, address, mut t_states) = begin_cb_rmw_hl(cpu, subopcode);

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    t_states += 1;
    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    t_states += 1;
    let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
        panic!("CB RMW (HL) must expose read T3");
    };
    assert!(read_t3.data_sample);
    assert!(!read_t3.transaction_complete);
    cpu.complete_memory_read_tstate(memory(read_id, sampled_value))
        .unwrap();
    t_states += 1;
    assert_eq!(cpu.architectural_state().f, previous_flags);

    let Z80Action::MemoryRead(read_t4) = cpu.next_action().unwrap() else {
        panic!("CB RMW (HL) must retain read M-cycle through T4");
    };
    assert_eq!(read_t4.phase, MemoryReadPhase::T4);
    assert!(read_t4.transaction_complete);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    t_states += 1;
    assert_eq!(cpu.architectural_state().f, expected_flags);

    let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
        panic!("CB RMW (HL) must enter a memory-write cycle");
    };
    assert_eq!(write_t1.phase, MemoryWritePhase::T1);
    assert_eq!(
        (write_t1.address, write_t1.data),
        (address, expected_result)
    );
    assert_eq!(write_t1.transaction_id, write_id);
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    t_states += 1;
    cpu.complete_memory_write_tstate(write_wait(write_id, address, expected_result, 0, false))
        .unwrap();
    t_states += 1;

    let Z80Action::MemoryWrite(write_t3) = cpu.next_action().unwrap() else {
        panic!("CB RMW (HL) must expose write T3");
    };
    assert_eq!(write_t3.phase, MemoryWritePhase::T3);
    assert_eq!(
        (write_t3.address, write_t3.data),
        (address, expected_result)
    );
    assert!(write_t3.commit_boundary);
    cpu.complete_memory_write_tstate(memory_write_receipt(write_id, address, expected_result))
        .unwrap();
    t_states += 1;

    assert_eq!(
        t_states, 15,
        "CB {subopcode:02X} must use 15 nominal T-states"
    );
    assert_eq!(cpu.registers().hl, address);
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(cpu.registers().r, 0x82);
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: subopcode }
    );
    t_states
}

fn assert_cb_snapshot_restore(cpu: &Z80, restored: &mut Z80) {
    let snapshot = cpu.snapshot();
    *restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.snapshot(), snapshot);
    assert_eq!(restored.next_action(), cpu.next_action());
}

#[test]
fn cb_rmw_hl_all_24_encodings_update_memory_and_flags_in_15_tstates() {
    let values = [0x00_u8, 0x01, 0x7F, 0x80, 0xFF, 0xA5];
    let rotate_flags = [0x00_u8, 0x01, 0x28, 0x29, 0xC4, 0xE5];
    let bit_flags = [0x00_u8, 0x29, 0xD7, 0xFF, 0xC4, 0xE5];

    // Eight rotate/shift operations, including SLL (HL) as V1 OBSERVATION.
    for base in [0x00_u8, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38] {
        let subopcode = base | 0x06;
        for (index, value) in values.into_iter().enumerate() {
            let flags_before = rotate_flags[index];
            let (expected_result, expected_flags) =
                expected_cb_rmw_hl(subopcode, value, flags_before);
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x4000,
                    r: 0x80,
                    hl: 0xC123,
                    a: 0x5A,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: flags_before,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            assert_eq!(
                execute_cb_rmw_hl(&mut cpu, subopcode, value, expected_result, expected_flags),
                15
            );
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
        }
    }

    // All eight RES and eight SET bit positions; edge values and flag patterns.
    for base in [0x80_u8, 0xC0] {
        for bit in 0_u8..8 {
            let subopcode = base | (bit << 3) | 0x06;
            for (index, value) in values.into_iter().enumerate() {
                let flags_before = bit_flags[index];
                let (expected_result, expected_flags) =
                    expected_cb_rmw_hl(subopcode, value, flags_before);
                let mut cpu = Z80::new_with_architectural_state(
                    Z80Registers {
                        pc: 0x4000,
                        r: 0x80,
                        hl: 0xC123,
                        a: 0x5A,
                        ..Z80Registers::default()
                    },
                    Z80ArchitecturalState {
                        f: flags_before,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                assert_eq!(
                    execute_cb_rmw_hl(&mut cpu, subopcode, value, expected_result, expected_flags),
                    15
                );
                assert_eq!(cpu.registers().a, 0x5A);
                assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
            }
        }
    }
}

#[test]
fn cb_rmw_hl_wait_and_snapshot_restore_resume_deterministically() {
    let address = 0xC234;
    let subopcode = 0x06;
    let sampled_value = 0x81;
    let expected_result = 0x03;
    let expected_flags = 0x05;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4100,
            r: 0x80,
            hl: address,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState {
            f: 0x28,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let (read_id, write_id, _, mut t_states) = begin_cb_rmw_hl(&mut cpu, subopcode);
    let mut restored = Z80::restore(cpu.snapshot()).unwrap();
    assert_cb_snapshot_restore(&cpu, &mut restored); // read T1

    let mut invalid_hl = cpu.snapshot();
    invalid_hl.registers.hl ^= 1;
    assert_eq!(Z80::restore(invalid_hl), Err(Z80Error::InvalidSnapshot));
    let mut invalid_pc = cpu.snapshot();
    invalid_pc.registers.pc ^= 1;
    assert_eq!(Z80::restore(invalid_pc), Err(Z80Error::InvalidSnapshot));
    let mut invalid_next_id = cpu.snapshot();
    invalid_next_id.next_transaction_id += 1;
    assert_eq!(
        Z80::restore(invalid_next_id),
        Err(Z80Error::InvalidSnapshot)
    );

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    restored
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    restored
        .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_read_tstate(wait(read_id, 1, WaitBoundary::TwFalling, true))
        .unwrap();
    restored
        .complete_memory_read_tstate(wait(read_id, 1, WaitBoundary::TwFalling, true))
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_read_tstate(wait(read_id, 2, WaitBoundary::TwFalling, false))
        .unwrap();
    restored
        .complete_memory_read_tstate(wait(read_id, 2, WaitBoundary::TwFalling, false))
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_read_tstate(memory(read_id, sampled_value))
        .unwrap();
    restored
        .complete_memory_read_tstate(memory(read_id, sampled_value))
        .unwrap();
    t_states += 1;
    assert_eq!(cpu.architectural_state().f, 0x28);
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored); // T4 pending

    let mut invalid_pending = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryRead(ref mut read_state) = invalid_pending.execution else {
        panic!("expected CB pending read snapshot");
    };
    let super::MemoryReadPurpose::CbMemoryPending { result, .. } = &mut read_state.purpose else {
        panic!("expected CB RMW pending purpose");
    };
    *result ^= 0x01;
    assert_eq!(
        Z80::restore(invalid_pending),
        Err(Z80Error::InvalidSnapshot)
    );

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    restored
        .complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    t_states += 1;
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored); // write T1

    let mut invalid_write_payload = cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryWrite(ref mut write_state) = invalid_write_payload.execution
    else {
        panic!("expected CB RMW write snapshot");
    };
    write_state.data ^= 0x01;
    assert_eq!(
        Z80::restore(invalid_write_payload),
        Err(Z80Error::InvalidSnapshot)
    );
    let mut invalid_write_flags = cpu.snapshot();
    invalid_write_flags.architectural_state.f ^= 0x01;
    assert_eq!(
        Z80::restore(invalid_write_flags),
        Err(Z80Error::InvalidSnapshot)
    );

    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    restored
        .complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_write_tstate(write_wait(write_id, address, expected_result, 0, true))
        .unwrap();
    restored
        .complete_memory_write_tstate(write_wait(write_id, address, expected_result, 0, true))
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_write_tstate(write_wait(write_id, address, expected_result, 1, true))
        .unwrap();
    restored
        .complete_memory_write_tstate(write_wait(write_id, address, expected_result, 1, true))
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    cpu.complete_memory_write_tstate(write_wait(write_id, address, expected_result, 2, false))
        .unwrap();
    restored
        .complete_memory_write_tstate(write_wait(write_id, address, expected_result, 2, false))
        .unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored); // write T3

    let receipt = memory_write_receipt(write_id, address, expected_result);
    cpu.complete_memory_write_tstate(receipt).unwrap();
    restored.complete_memory_write_tstate(receipt).unwrap();
    t_states += 1;
    assert_eq!(restored.snapshot(), cpu.snapshot());
    assert_cb_snapshot_restore(&cpu, &mut restored);

    assert_eq!(t_states, 19);
    assert_eq!(cpu.registers().hl, address);
    assert_eq!(cpu.registers().pc, 0x4102);
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: subopcode }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
}

#[test]
fn cb_completed_boundary_snapshot_preserves_prefix_provenance() {
    for subopcode in [0x00_u8, 0x40, 0x80, 0xC0] {
        let mut cpu = Z80::new_with_architectural_state(
            super::Z80Registers {
                pc: 0x4000,
                bc: 0x8100,
                ..super::Z80Registers::default()
            },
            super::Z80ArchitecturalState::synthetic_zeroed(),
        );
        execute_cb_register_instruction(&mut cpu, subopcode);
        let snapshot = cpu.snapshot();
        assert_eq!(
            snapshot.execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: M1Prefix::Cb,
                opcode: subopcode,
            }
        );
        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
    }
}

#[test]
fn cb1_all_56_register_subopcodes_cover_result_and_flag_matrix() {
    let values = [0x00_u8, 0x01, 0x7F, 0x80, 0x81, 0xA5, 0xFF];
    let flag_inputs = [0x00_u8, 0x01, 0x28, 0x29, 0xC4, 0xE5];
    let operation_bases = [0x00_u8, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38];

    for base in operation_bases {
        for register_field in 0_u8..8 {
            if register_field == 6 {
                continue;
            }
            let subopcode = base | register_field;
            let register = super::Z80Register8::from_opcode_field(register_field).unwrap();
            for value in values {
                for flags_before in flag_inputs {
                    let carry_in = flags_before & 0x01;
                    let (expected_value, carry_out) = match base {
                        0x00 => (value.rotate_left(1), value >> 7),
                        0x08 => (value.rotate_right(1), value & 0x01),
                        0x10 => ((value << 1) | carry_in, value >> 7),
                        0x18 => ((value >> 1) | (carry_in << 7), value & 0x01),
                        0x20 => (value << 1, value >> 7),
                        0x28 => ((value >> 1) | (value & 0x80), value & 0x01),
                        0x30 => ((value << 1) | 0x01, value >> 7),
                        0x38 => (value >> 1, value & 0x01),
                        _ => unreachable!(),
                    };
                    let parity = expected_value.count_ones() % 2 == 0;
                    let mut expected_flags = expected_value & 0x28;
                    if expected_value & 0x80 != 0 {
                        expected_flags |= 0x80;
                    }
                    if expected_value == 0 {
                        expected_flags |= 0x40;
                    }
                    if parity {
                        expected_flags |= 0x04;
                    }
                    expected_flags |= carry_out;

                    let mut registers = super::Z80Registers {
                        pc: 0x4000,
                        r: 0x80,
                        ..super::Z80Registers::default()
                    };
                    registers.write_register8(register, value);
                    let mut cpu = Z80::new_with_architectural_state(
                        registers,
                        super::Z80ArchitecturalState {
                            f: flags_before,
                            ..super::Z80ArchitecturalState::synthetic_zeroed()
                        },
                    );
                    execute_cb_register_instruction(&mut cpu, subopcode);
                    assert_eq!(
                        cpu.registers().read_register8(register),
                        expected_value,
                        "CB {subopcode:02X}, value={value:02X}, F={flags_before:02X}"
                    );
                    assert_eq!(
                        cpu.architectural_state().f,
                        expected_flags,
                        "CB {subopcode:02X}, value={value:02X}, F={flags_before:02X}"
                    );
                    assert_eq!(
                        cpu.snapshot().execution,
                        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Cb,
                            opcode: subopcode,
                        }
                    );
                    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
                }
            }
        }
    }
}

#[test]
fn cb_prefix_second_m1_snapshot_and_wait_extend_without_repeating_effect() {
    let mut cpu = Z80::new_with_architectural_state(
        super::Z80Registers {
            pc: 0x4000,
            r: 0x80,
            bc: 0x8100,
            ..super::Z80Registers::default()
        },
        super::Z80ArchitecturalState {
            f: 0xEA,
            ..super::Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let first_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first_id, 0xCB)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert_eq!(cpu.registers().pc, 0x4001);
    assert_eq!(cpu.registers().r, 0x81);

    let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
        panic!("expected CB second M1 T1");
    };
    assert_eq!(second_t1.transaction_id, first_id + 1);
    assert_eq!(second_t1.address, 0x4001);
    let prefix_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(prefix_snapshot).unwrap().snapshot(),
        prefix_snapshot
    );
    let Z80ExecutionSnapshot::M1(prefix_state) = prefix_snapshot.execution else {
        panic!("expected CB prefix M1 snapshot");
    };
    assert_eq!(prefix_state.prefix, M1Prefix::Cb);

    let second_id = second_t1.transaction_id;
    let mut cpu = Z80::restore(prefix_snapshot).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    // WAIT on second M1 T2: extends without changing identity/effect.
    cpu.complete_m1_tstate(wait(second_id, 0, WaitBoundary::T2Falling, true))
        .unwrap();
    cpu.complete_m1_tstate(wait(second_id, 1, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second_id, 0x00)).unwrap();
    let at_t4 = cpu.snapshot();
    assert_eq!(Z80::restore(at_t4).unwrap().snapshot(), at_t4);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    // RLC B 0x81 -> 0x03 exactly once despite WAIT + restore.
    assert_eq!(cpu.registers().read_register8(super::Z80Register8::B), 0x03);
    assert_eq!(cpu.architectural_state().f, 0x05);
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
}

fn execute_m1_instruction_at_current_pc(cpu: &mut Z80, opcode_byte: u8) {
    let id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(id, opcode_byte)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
}

#[test]
fn di_clears_both_interrupt_flip_flops_and_ei_delay_without_changing_flags() {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.iff1 = true;
    architectural_state.iff2 = true;
    architectural_state.ei_delay = true;
    architectural_state.f = 0xA5;
    architectural_state.interrupt_mode = Z80InterruptMode::Mode2;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4100,
            r: 0x80,
            ..Z80Registers::default()
        },
        architectural_state,
    );

    let id = cpu.begin_instruction().unwrap();
    for input in [
        Z80TStateInput::default(),
        wait(id, 0, WaitBoundary::T2Falling, false),
        opcode(id, 0xF3),
        Z80TStateInput::default(),
    ] {
        cpu.complete_m1_tstate(input).unwrap();
    }

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xF3 }
    );
    assert_eq!(cpu.registers().pc, 0x4101);
    assert_eq!(cpu.registers().r, 0x81);
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert!(!cpu.architectural_state().ei_delay);
    assert_eq!(cpu.architectural_state().f, 0xA5);
    assert_eq!(
        cpu.architectural_state().interrupt_mode,
        Z80InterruptMode::Mode2
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xF3));
}

#[test]
fn ei_sets_both_interrupt_flip_flops_and_preserves_one_instruction_inhibit() {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0x5A;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4200,
            ..Z80Registers::default()
        },
        architectural_state,
    );

    execute_m1_instruction_at_current_pc(&mut cpu, 0xFB);
    assert!(cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert!(cpu.architectural_state().ei_delay);
    assert_eq!(cpu.architectural_state().f, 0x5A);

    let snapshot = cpu.snapshot();
    let mut restored = Z80::restore(snapshot).unwrap();
    assert_eq!(restored.snapshot(), snapshot);
    execute_m1_instruction_at_current_pc(&mut restored, 0x00);

    assert!(restored.architectural_state().iff1);
    assert!(restored.architectural_state().iff2);
    assert!(!restored.architectural_state().ei_delay);
    assert_eq!(restored.architectural_state().f, 0x5A);
}

fn execute_cb_instruction_at_current_pc(cpu: &mut Z80, subopcode: u8) {
    let first_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first_id, 0xCB)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let second_id = first_id + 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(second_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second_id, subopcode))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: subopcode }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
}

#[test]
fn ei_delay_is_consumed_after_a_prefixed_instruction() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState::synthetic_zeroed(),
    );

    execute_m1_instruction_at_current_pc(&mut cpu, 0xFB);
    assert!(cpu.architectural_state().ei_delay);
    execute_cb_instruction_at_current_pc(&mut cpu, 0x00);
    assert!(!cpu.architectural_state().ei_delay);
}

#[test]
fn consecutive_ei_instructions_restart_the_one_instruction_inhibit() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState::synthetic_zeroed(),
    );

    execute_m1_instruction_at_current_pc(&mut cpu, 0xFB);
    assert!(cpu.architectural_state().ei_delay);
    execute_m1_instruction_at_current_pc(&mut cpu, 0xFB);
    assert!(cpu.architectural_state().ei_delay);
    execute_m1_instruction_at_current_pc(&mut cpu, 0x00);
    assert!(!cpu.architectural_state().ei_delay);
}

fn run_ed_in_c(opcode_byte: u8, input: u8, initial_flags: u8, extend_wait: bool) -> (Z80, u32) {
    run_ed_in_c_with_port(opcode_byte, input, initial_flags, extend_wait, 0xA5BE)
}

fn run_ed_in_c_with_port(
    opcode_byte: u8,
    input: u8,
    initial_flags: u8,
    extend_wait: bool,
    port_address: u16,
) -> (Z80, u32) {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = initial_flags;
    if opcode_byte == 0x70 {
        architectural_state.q = Some(0x44);
        architectural_state.q_previous = Some(0x22);
        architectural_state.wz = Some(0x1234);
    }
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x4200,
            a: 0xA5,
            bc: port_address,
            de: 0x1234,
            hl: 0x5678,
            ..Z80Registers::default()
        },
        architectural_state,
        1,
        1,
    );
    let mut cycles = 0_u32;

    let prefix_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(io_wait(prefix_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(opcode_io(prefix_id, 0xED)).unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cycles += 1;

    let second_m1_id = prefix_id + 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(opcode_io(second_m1_id, opcode_byte))
        .unwrap();
    cycles += 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cycles += 1;

    let Z80Action::IoRead(io_t1) = cpu.next_action().unwrap() else {
        panic!("ED {opcode_byte:02X}: expected I/O read T1");
    };
    let io_id = io_t1.transaction_id;
    assert_eq!(io_t1.port_address, port_address);
    cpu.complete_io_read_tstate(Z80TStateInput::default())
        .unwrap();
    cycles += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    if extend_wait {
        cpu.complete_io_read_tstate(io_read_wait(io_id, 0, true))
            .unwrap();
        cycles += 1;
        cpu = Z80::restore(cpu.snapshot()).unwrap();
        cpu.complete_io_read_tstate(io_read_wait(io_id, 1, true))
            .unwrap();
        cycles += 1;
        cpu = Z80::restore(cpu.snapshot()).unwrap();
        cpu.complete_io_read_tstate(io_read_wait(io_id, 2, false))
            .unwrap();
        cycles += 1;
        cpu = Z80::restore(cpu.snapshot()).unwrap();
    } else {
        cpu.complete_io_read_tstate(io_read_wait(io_id, 0, false))
            .unwrap();
        cycles += 1;
        cpu = Z80::restore(cpu.snapshot()).unwrap();
        cpu.complete_io_read_tstate(io_read_wait(io_id, 1, false))
            .unwrap();
        cycles += 1;
        cpu = Z80::restore(cpu.snapshot()).unwrap();
    }

    let Z80Action::IoRead(io_t3) = cpu.next_action().unwrap() else {
        panic!("ED {opcode_byte:02X}: expected I/O read T3");
    };
    assert_eq!(io_t3.phase, IoCyclePhase::T3);
    assert!(io_t3.data_sample);
    assert_eq!(
        cpu.architectural_state().wz,
        if opcode_byte == 0x70 {
            Some(0x1234)
        } else {
            None
        },
        "WZ remains unchanged until the I/O sample"
    );
    cpu.complete_io_read_tstate(io_read_sample(io_id, input))
        .unwrap();
    cycles += 1;

    (cpu, cycles)
}

fn begin_ed_in_c_discard_t3() -> Z80 {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xD3;
    architectural_state.q = Some(0x44);
    architectural_state.q_previous = Some(0x22);
    architectural_state.wz = Some(0x1234);
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x4200,
            a: 0xA5,
            bc: 0xA5BE,
            ..Z80Registers::default()
        },
        architectural_state,
        1,
        1,
    );
    let prefix_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(prefix_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(prefix_id, 0xED)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    let second_m1_id = prefix_id + 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(second_m1_id, 0x70))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    let Z80Action::IoRead(io_t1) = cpu.next_action().unwrap() else {
        panic!("ED 70 must start an I/O read");
    };
    let io_id = io_t1.transaction_id;
    cpu.complete_io_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_io_read_tstate(io_read_wait(io_id, 0, false))
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_io_read_tstate(io_read_wait(io_id, 1, false))
        .unwrap();
    Z80::restore(cpu.snapshot()).unwrap()
}

#[test]
fn ed_in_c_discard_snapshot_rejects_port_and_latch_tampering() {
    let cpu = begin_ed_in_c_discard_t3();
    let valid = cpu.snapshot();
    assert_eq!(Z80::restore(valid).unwrap().snapshot(), valid);

    let mut wrong_port = valid;
    if let Z80ExecutionSnapshot::IoRead(mut state) = wrong_port.execution {
        state.port_address ^= 0x0100;
        wrong_port.execution = Z80ExecutionSnapshot::IoRead(state);
    } else {
        panic!("expected pending ED 70 I/O read");
    }
    assert_eq!(Z80::restore(wrong_port), Err(Z80Error::InvalidSnapshot));

    let mut wrong_wz = valid;
    if let Z80ExecutionSnapshot::IoRead(mut state) = wrong_wz.execution {
        if let super::IoReadSource::EdDiscard(mut context) = state.source {
            context.previous_wz = Some(0x5678);
            state.source = super::IoReadSource::EdDiscard(context);
        } else {
            panic!("expected ED 70 discard source");
        }
        wrong_wz.execution = Z80ExecutionSnapshot::IoRead(state);
    } else {
        panic!("expected pending ED 70 I/O read");
    }
    assert_eq!(Z80::restore(wrong_wz), Err(Z80Error::InvalidSnapshot));
}

fn begin_ed_out_c_zero(initial_flags: u8) -> (Z80, u64, u16) {
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = initial_flags;
    architectural_state.q = Some(0x44);
    architectural_state.q_previous = Some(0x22);
    architectural_state.wz = Some(0x1234);
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x5200,
            a: 0xA5,
            bc: 0x7E7F,
            de: 0x1234,
            hl: 0x5678,
            ..Z80Registers::default()
        },
        architectural_state,
        1,
        1,
    );
    let prefix_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(prefix_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(prefix_id, 0xED)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let second_m1_id = prefix_id + 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(second_m1_id, 0x71))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::IoWrite(io_t1) = cpu.next_action().unwrap() else {
        panic!("ED 71 must start an I/O write");
    };
    assert_eq!(io_t1.phase, IoCyclePhase::T1);
    assert_eq!(io_t1.port_address, 0x7E7F);
    assert_eq!(io_t1.data, 0);
    (cpu, io_t1.transaction_id, io_t1.port_address)
}

fn run_ed_out_c_zero(extend_wait: bool) -> (Z80, u32) {
    let (mut cpu, io_id, port) = begin_ed_out_c_zero(0xD7);
    let mut cycles = 8_u32;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_io_write_tstate(Z80TStateInput::default())
        .unwrap();
    cycles += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_io_write_tstate(io_write_wait_for(io_id, port, 0, 0, extend_wait))
        .unwrap();
    cycles += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_io_write_tstate(io_write_wait_for(io_id, port, 0, 1, extend_wait))
        .unwrap();
    cycles += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    if extend_wait {
        cpu.complete_io_write_tstate(io_write_wait_for(io_id, port, 0, 2, false))
            .unwrap();
        cycles += 1;
        cpu = Z80::restore(cpu.snapshot()).unwrap();
    }
    assert!(matches!(
        cpu.next_action().unwrap(),
        Z80Action::IoWrite(action) if action.phase == IoCyclePhase::T3 && action.data == 0
    ));
    cpu.complete_io_write_tstate(io_write_commit_for(io_id, port, 0, io_id + 1))
        .unwrap();
    cycles += 1;
    (cpu, cycles)
}

#[test]
fn ed_in_c_discard_alias_covers_all_input_values_without_register_write() {
    for input in u8::MIN..=u8::MAX {
        for carry in [0_u8, 0x01] {
            let initial_flags = 0xB6 | carry;
            let (cpu, cycles) = run_ed_in_c(0x70, input, initial_flags, false);
            assert_eq!(cycles, 12, "ED 70 input={input:02X}");
            assert_eq!(cpu.registers().a, 0xA5);
            assert_eq!(cpu.registers().bc, 0xA5BE);
            assert_eq!(cpu.registers().de, 0x1234);
            assert_eq!(cpu.registers().hl, 0x5678);
            assert_eq!(cpu.registers().pc, 0x4202);
            assert_eq!(cpu.registers().r, 2);
            let mut expected_flags = carry | (input & 0xA8);
            if input == 0 {
                expected_flags |= 0x40;
            }
            if super::cb_parity_even(input) {
                expected_flags |= 0x04;
            }
            assert_eq!(cpu.architectural_state().f, expected_flags);
            assert_eq!(cpu.architectural_state().q, Some(expected_flags));
            assert_eq!(cpu.architectural_state().q_previous, Some(0x44));
            assert_eq!(cpu.architectural_state().wz, Some(0xA5BF));
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InstructionBoundary { opcode: 0x70 }
            );
        }
    }
}

#[test]
fn ed_in_c_discard_alias_wait_and_snapshot_resume_preserve_context() {
    let (cpu, cycles) = run_ed_in_c(0x70, 0xA5, 0xD3, true);
    assert_eq!(cycles, 13);
    assert_eq!(cpu.registers().bc, 0xA5BE);
    assert_eq!(cpu.architectural_state().f, 0xA5 | 0x01 | 0x04);
    assert_eq!(cpu.architectural_state().wz, Some(0xA5BF));
}

#[test]
fn ed_out_c_zero_alias_commits_zero_and_preserves_flags_with_wait() {
    let (nominal, nominal_cycles) = run_ed_out_c_zero(false);
    assert_eq!(nominal_cycles, 12);
    assert_eq!(nominal.architectural_state().f, 0xD7);
    assert_eq!(nominal.architectural_state().wz, Some(0x7E80));

    let (cpu, cycles) = run_ed_out_c_zero(true);
    assert_eq!(cycles, 13);
    assert_eq!(cpu.registers().bc, 0x7E7F);
    assert_eq!(cpu.registers().pc, 0x5202);
    assert_eq!(cpu.registers().r, 2);
    assert_eq!(cpu.architectural_state().f, 0xD7);
    assert_eq!(cpu.architectural_state().q, Some(0));
    assert_eq!(cpu.architectural_state().q_previous, Some(0x44));
    assert_eq!(cpu.architectural_state().wz, Some(0x7E80));
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x71 }
    );
}

#[test]
fn ed_out_c_zero_snapshot_rejects_nonzero_data_and_wrong_port() {
    let (cpu, _, _) = begin_ed_out_c_zero(0xD7);
    let valid = cpu.snapshot();
    assert_eq!(Z80::restore(valid).unwrap().snapshot(), valid);

    let mut wrong_data = valid;
    if let Z80ExecutionSnapshot::IoWrite(mut state) = wrong_data.execution {
        state.data = 1;
        wrong_data.execution = Z80ExecutionSnapshot::IoWrite(state);
    } else {
        panic!("expected pending ED 71 I/O write");
    }
    assert_eq!(Z80::restore(wrong_data), Err(Z80Error::InvalidSnapshot));

    let mut wrong_port = valid;
    if let Z80ExecutionSnapshot::IoWrite(mut state) = wrong_port.execution {
        state.port_address ^= 0x0100;
        wrong_port.execution = Z80ExecutionSnapshot::IoWrite(state);
    } else {
        panic!("expected pending ED 71 I/O write");
    }
    assert_eq!(Z80::restore(wrong_port), Err(Z80Error::InvalidSnapshot));
}

#[test]
fn ed_in_r_c_covers_all_seven_register_encodings_and_all_input_bytes() {
    let encodings = [
        (0x40_u8, Z80Register8::B),
        (0x48, Z80Register8::C),
        (0x50, Z80Register8::D),
        (0x58, Z80Register8::E),
        (0x60, Z80Register8::H),
        (0x68, Z80Register8::L),
        (0x78, Z80Register8::A),
    ];

    for (opcode_byte, destination) in encodings {
        for input in u8::MIN..=u8::MAX {
            for carry in [0_u8, 0x01] {
                let initial_flags = 0xB6 | carry;
                let (mut cpu, cycles) = run_ed_in_c(opcode_byte, input, initial_flags, false);
                assert_eq!(cycles, 12, "ED {opcode_byte:02X}, input={input:02X}");
                assert_eq!(cpu.registers().pc, 0x4202);
                assert_eq!(cpu.registers().r, 2);

                let mut expected_registers = Z80Registers {
                    pc: 0x4202,
                    a: 0xA5,
                    bc: 0xA5BE,
                    de: 0x1234,
                    hl: 0x5678,
                    r: 2,
                    ..Z80Registers::default()
                };
                match destination {
                    Z80Register8::A => expected_registers.a = input,
                    Z80Register8::B => {
                        expected_registers.bc = (u16::from(input) << 8) | 0x00BE;
                    }
                    Z80Register8::C => {
                        expected_registers.bc = 0xA500 | u16::from(input);
                    }
                    Z80Register8::D => {
                        expected_registers.de = (u16::from(input) << 8) | 0x0034;
                    }
                    Z80Register8::E => {
                        expected_registers.de = 0x1200 | u16::from(input);
                    }
                    Z80Register8::H => {
                        expected_registers.hl = (u16::from(input) << 8) | 0x0078;
                    }
                    Z80Register8::L => {
                        expected_registers.hl = 0x5600 | u16::from(input);
                    }
                }
                assert_eq!(cpu.registers(), expected_registers, "ED {opcode_byte:02X}");
                assert_eq!(
                    cpu.architectural_state().wz,
                    Some(0xA5BF),
                    "ED {opcode_byte:02X} WZ from original BC"
                );

                let mut expected_flags = carry | (input & 0xA8);
                if input == 0 {
                    expected_flags |= 0x40;
                }
                if super::cb_parity_even(input) {
                    expected_flags |= 0x04;
                }
                assert_eq!(
                    cpu.architectural_state().f,
                    expected_flags,
                    "ED {opcode_byte:02X}, input={input:02X}, carry={carry}"
                );
                assert_eq!(
                    cpu.next_action().unwrap(),
                    Z80Action::InstructionBoundary {
                        opcode: opcode_byte
                    }
                );
                assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
            }
        }
    }
}

#[test]
fn ed_in_r_c_wraps_wz_at_ffff_and_uses_the_original_port() {
    let (cpu, cycles) = run_ed_in_c_with_port(0x40, 0xC3, 0xA5, false, 0xFFFF);
    assert_eq!(cycles, 12);
    assert_eq!(cpu.registers().bc, 0xC3FF);
    assert_eq!(cpu.architectural_state().wz, Some(0x0000));
}

#[test]
fn ed_in_r_c_resumes_after_external_wait_and_validates_io_snapshots() {
    for opcode_byte in [0x40_u8, 0x48, 0x50, 0x58, 0x60, 0x68, 0x78] {
        let (cpu, cycles) = run_ed_in_c(opcode_byte, 0xA5, 0xD3, true);
        assert_eq!(cycles, 13, "ED {opcode_byte:02X}");
        assert_eq!(cpu.registers().pc, 0x4202);
        assert_eq!(cpu.architectural_state().wz, Some(0xA5BF));
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
    }
}

#[test]
fn ed_in_r_c_snapshot_rejects_mismatched_port_register_and_flags() {
    let (cpu, _) = run_ed_in_c(0x40, 0xA5, 0xD3, false);
    let mut valid = cpu.snapshot();
    let previous_flags = valid.architectural_state.f;
    valid.execution = super::Z80ExecutionSnapshot::IoRead(super::IoReadSnapshot {
        transaction_id: 2,
        port_address: 0xA5BE,
        phase: IoCyclePhase::T3,
        source: super::IoReadSource::Register(Z80Register8::B),
        previous_flags,
    });
    assert!(Z80::restore(valid).is_ok());

    let mut wrong_port = valid;
    wrong_port.execution = super::Z80ExecutionSnapshot::IoRead(super::IoReadSnapshot {
        transaction_id: 2,
        port_address: 0xA4BE,
        phase: IoCyclePhase::T3,
        source: super::IoReadSource::Register(Z80Register8::B),
        previous_flags,
    });
    assert_eq!(Z80::restore(wrong_port), Err(Z80Error::InvalidSnapshot));

    let mut wrong_flags = valid;
    wrong_flags.execution = super::Z80ExecutionSnapshot::IoRead(super::IoReadSnapshot {
        transaction_id: 2,
        port_address: 0xA5BE,
        phase: IoCyclePhase::T3,
        source: super::IoReadSource::Register(Z80Register8::B),
        previous_flags: previous_flags ^ 0x01,
    });
    assert_eq!(Z80::restore(wrong_flags), Err(Z80Error::InvalidSnapshot));
}

fn maybe_restore_ed_pair_cpu(cpu: &mut Z80, restore_each_tstate: bool) {
    if restore_each_tstate {
        let snapshot = cpu.snapshot();
        *cpu = Z80::restore(snapshot).unwrap_or_else(|error| {
            panic!("ED pair snapshot restore failed: {error:?}; snapshot: {snapshot:#?}")
        });
    }
}

fn complete_ed_pair_prefix(cpu: &mut Z80, opcode_byte: u8, restore_each_tstate: bool) -> u64 {
    let prefix_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(wait(prefix_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(opcode(prefix_id, 0xED)).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let second_m1_id = prefix_id + 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(opcode(second_m1_id, opcode_byte))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    second_m1_id
}

fn complete_ed_pair_memory_read(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    complete_ed_pair_memory_read_with_t3_completion_expectation(
        cpu,
        transaction_id,
        address,
        data,
        wait_tstates,
        restore_each_tstate,
        None,
    )
}

fn complete_ed_pair_memory_read_with_t3_completion_expectation(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
    expected_transaction_complete_at_t3: Option<bool>,
) -> u32 {
    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected ED pair memory-read T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.address, address);
    assert_eq!(t1.phase, MemoryReadPhase::T1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::MemoryRead(t2) = cpu.next_action().unwrap() else {
        panic!("expected ED pair memory-read T2");
    };
    assert_eq!(t2.transaction_id, transaction_id);
    assert_eq!(t2.address, address);
    assert_eq!(t2.phase, MemoryReadPhase::T2);
    cpu.complete_memory_read_tstate(wait(
        transaction_id,
        0,
        WaitBoundary::T2Falling,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    for wait_index in 1..=u32::from(wait_tstates) {
        let Z80Action::MemoryRead(tw) = cpu.next_action().unwrap() else {
            panic!("expected ED pair memory-read WAIT");
        };
        assert_eq!(tw.transaction_id, transaction_id);
        assert_eq!(tw.address, address);
        assert_eq!(tw.phase, MemoryReadPhase::Wait);
        cpu.complete_memory_read_tstate(wait(
            transaction_id,
            wait_index,
            WaitBoundary::TwFalling,
            wait_index < u32::from(wait_tstates),
        ))
        .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }

    let Z80Action::MemoryRead(t3) = cpu.next_action().unwrap() else {
        panic!("expected ED pair memory-read T3");
    };
    assert_eq!(t3.transaction_id, transaction_id);
    assert_eq!(t3.address, address);
    assert_eq!(t3.phase, MemoryReadPhase::T3);
    if let Some(expected) = expected_transaction_complete_at_t3 {
        assert_eq!(
            t3.transaction_complete, expected,
            "memory-read transaction completion at T3"
        );
    }
    cpu.complete_memory_read_tstate(memory(transaction_id, data))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    3 + u32::from(wait_tstates)
}

fn complete_ed_pair_memory_write(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    let Z80Action::MemoryWrite(t1) = cpu.next_action().unwrap() else {
        panic!("expected ED pair memory-write T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.address, address);
    assert_eq!(t1.data, data);
    assert_eq!(t1.phase, MemoryWritePhase::T1);
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::MemoryWrite(t2) = cpu.next_action().unwrap() else {
        panic!("expected ED pair memory-write T2");
    };
    assert_eq!(t2.transaction_id, transaction_id);
    assert_eq!(t2.address, address);
    assert_eq!(t2.data, data);
    assert_eq!(t2.phase, MemoryWritePhase::T2);
    cpu.complete_memory_write_tstate(write_wait(
        transaction_id,
        address,
        data,
        0,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    for wait_index in 1..=u32::from(wait_tstates) {
        let Z80Action::MemoryWrite(tw) = cpu.next_action().unwrap() else {
            panic!("expected ED pair memory-write WAIT");
        };
        assert_eq!(tw.transaction_id, transaction_id);
        assert_eq!(tw.address, address);
        assert_eq!(tw.data, data);
        assert_eq!(tw.phase, MemoryWritePhase::Wait);
        cpu.complete_memory_write_tstate(write_wait(
            transaction_id,
            address,
            data,
            wait_index,
            wait_index < u32::from(wait_tstates),
        ))
        .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }

    let Z80Action::MemoryWrite(t3) = cpu.next_action().unwrap() else {
        panic!("expected ED pair memory-write T3");
    };
    assert_eq!(t3.transaction_id, transaction_id);
    assert_eq!(t3.address, address);
    assert_eq!(t3.data, data);
    assert_eq!(t3.phase, MemoryWritePhase::T3);
    cpu.complete_memory_write_tstate(memory_write_receipt(transaction_id, address, data))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    3 + u32::from(wait_tstates)
}

fn run_ed_absolute_pair_transfer(
    opcode_byte: u8,
    initial_pair_value: u16,
    address: u16,
    memory_word: u16,
    flags: u8,
    waits: [u8; 4],
    restore_each_tstate: bool,
) -> (Z80, u32, Vec<(u16, u8)>) {
    let (pair, direction) = super::ed_absolute_pair_transfer(opcode_byte).unwrap();
    let mut registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        bc: 0x1234,
        de: 0x5678,
        hl: 0x9ABC,
        sp: 0xDEF0,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    super::write_absolute_register_pair(
        &mut registers,
        &mut architectural_state,
        pair,
        initial_pair_value,
    );
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let second_m1_id = complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    let mut elapsed_tstates = 8_u32;
    let mut writes = Vec::new();

    let [address_low, address_high] = address.to_le_bytes();
    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 1,
        0x4002,
        address_low,
        waits[0],
        restore_each_tstate,
    );
    assert_eq!(
        super::read_absolute_register_pair(&cpu.registers(), &cpu.architectural_state(), pair),
        initial_pair_value
    );
    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 2,
        0x4003,
        address_high,
        waits[1],
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().pc, 0x4004);
    assert_eq!(
        super::read_absolute_register_pair(&cpu.registers(), &cpu.architectural_state(), pair),
        initial_pair_value
    );

    match direction {
        super::AbsolutePairDirection::Load => {
            let [low_byte, high_byte] = memory_word.to_le_bytes();
            elapsed_tstates += complete_ed_pair_memory_read(
                &mut cpu,
                second_m1_id + 3,
                address,
                low_byte,
                waits[2],
                restore_each_tstate,
            );
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair
                ),
                initial_pair_value,
                "ED {opcode_byte:02X}: pair remains unchanged after low-byte read"
            );
            elapsed_tstates += complete_ed_pair_memory_read(
                &mut cpu,
                second_m1_id + 4,
                address.wrapping_add(1),
                high_byte,
                waits[3],
                restore_each_tstate,
            );
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair
                ),
                memory_word
            );
        }
        super::AbsolutePairDirection::Store => {
            let [low_byte, high_byte] = initial_pair_value.to_le_bytes();
            elapsed_tstates += complete_ed_pair_memory_write(
                &mut cpu,
                second_m1_id + 3,
                address,
                low_byte,
                waits[2],
                restore_each_tstate,
            );
            writes.push((address, low_byte));
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair
                ),
                initial_pair_value
            );
            elapsed_tstates += complete_ed_pair_memory_write(
                &mut cpu,
                second_m1_id + 4,
                address.wrapping_add(1),
                high_byte,
                waits[3],
                restore_each_tstate,
            );
            writes.push((address.wrapping_add(1), high_byte));
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair
                ),
                initial_pair_value
            );
        }
    }

    assert_eq!(cpu.registers().pc, 0x4004);
    assert_eq!(cpu.registers().r, 0x82);
    assert_eq!(cpu.architectural_state().f, flags);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates, writes)
}

#[derive(Clone, Copy)]
struct IndexPairTransferScenario {
    prefix_byte: u8,
    opcode_byte: u8,
    initial_pair_value: u16,
    address: u16,
    memory_word: u16,
    flags: u8,
    waits: [u8; 4],
    restore_each_tstate: bool,
}

fn run_index_absolute_pair_transfer(
    scenario: IndexPairTransferScenario,
) -> (Z80, u32, Vec<(u16, u8)>) {
    let IndexPairTransferScenario {
        prefix_byte,
        opcode_byte,
        initial_pair_value,
        address,
        memory_word,
        flags,
        waits,
        restore_each_tstate,
    } = scenario;
    let prefix = match prefix_byte {
        0xDD => super::M1Prefix::IndexIx,
        0xFD => super::M1Prefix::IndexIy,
        _ => panic!("invalid index prefix {prefix_byte:02X}"),
    };
    let (pair, direction) = super::index_absolute_pair_transfer(prefix, opcode_byte).unwrap();
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.ix = if prefix == super::M1Prefix::IndexIx {
        initial_pair_value
    } else {
        0x1357
    };
    architectural_state.iy = if prefix == super::M1Prefix::IndexIy {
        initial_pair_value
    } else {
        0x2468
    };
    architectural_state.f = flags;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        bc: 0x1234,
        de: 0x5678,
        hl: 0x9ABC,
        sp: 0xDEF0,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let second_m1_id = complete_index_prefixed_instruction(&mut cpu, prefix_byte, opcode_byte);
    let mut elapsed_tstates = 8_u32;
    let mut writes = Vec::new();
    let [address_low, address_high] = address.to_le_bytes();

    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 1,
        0x4002,
        address_low,
        waits[0],
        restore_each_tstate,
    );
    assert_eq!(
        super::read_absolute_register_pair(&cpu.registers(), &cpu.architectural_state(), pair,),
        initial_pair_value
    );
    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 2,
        0x4003,
        address_high,
        waits[1],
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().pc, 0x4004);
    assert_eq!(
        super::read_absolute_register_pair(&cpu.registers(), &cpu.architectural_state(), pair,),
        initial_pair_value
    );

    match direction {
        super::AbsolutePairDirection::Load => {
            let [low_byte, high_byte] = memory_word.to_le_bytes();
            elapsed_tstates += complete_ed_pair_memory_read(
                &mut cpu,
                second_m1_id + 3,
                address,
                low_byte,
                waits[2],
                restore_each_tstate,
            );
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair,
                ),
                initial_pair_value,
                "DD/FD {opcode_byte:02X}: index pair remains unchanged after low-byte read"
            );
            elapsed_tstates += complete_ed_pair_memory_read(
                &mut cpu,
                second_m1_id + 4,
                address.wrapping_add(1),
                high_byte,
                waits[3],
                restore_each_tstate,
            );
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair,
                ),
                memory_word
            );
        }
        super::AbsolutePairDirection::Store => {
            let [low_byte, high_byte] = initial_pair_value.to_le_bytes();
            elapsed_tstates += complete_ed_pair_memory_write(
                &mut cpu,
                second_m1_id + 3,
                address,
                low_byte,
                waits[2],
                restore_each_tstate,
            );
            writes.push((address, low_byte));
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair,
                ),
                initial_pair_value
            );
            elapsed_tstates += complete_ed_pair_memory_write(
                &mut cpu,
                second_m1_id + 4,
                address.wrapping_add(1),
                high_byte,
                waits[3],
                restore_each_tstate,
            );
            writes.push((address.wrapping_add(1), high_byte));
            assert_eq!(
                super::read_absolute_register_pair(
                    &cpu.registers(),
                    &cpu.architectural_state(),
                    pair,
                ),
                initial_pair_value
            );
        }
    }

    assert_eq!(cpu.registers().pc, 0x4004);
    assert_eq!(cpu.registers().r, 0x82);
    assert_eq!(cpu.architectural_state().f, flags);
    assert_eq!(cpu.architectural_state().wz, Some(address.wrapping_add(1)));
    assert_eq!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
            prefix,
            opcode: opcode_byte,
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates, writes)
}

#[test]
fn dd_fd_absolute_index_pair_load_store_covers_waits_wrap_and_replay() {
    let cases = [
        (
            0xDD_u8,
            0x22_u8,
            super::Z80AbsoluteRegisterPair::IX,
            super::AbsolutePairDirection::Store,
        ),
        (
            0xDD,
            0x2A,
            super::Z80AbsoluteRegisterPair::IX,
            super::AbsolutePairDirection::Load,
        ),
        (
            0xFD,
            0x22,
            super::Z80AbsoluteRegisterPair::IY,
            super::AbsolutePairDirection::Store,
        ),
        (
            0xFD,
            0x2A,
            super::Z80AbsoluteRegisterPair::IY,
            super::AbsolutePairDirection::Load,
        ),
    ];
    for (prefix, opcode_byte, pair, direction) in cases {
        assert_eq!(
            super::index_absolute_pair_transfer(
                if prefix == 0xDD {
                    super::M1Prefix::IndexIx
                } else {
                    super::M1Prefix::IndexIy
                },
                opcode_byte,
            ),
            Some((pair, direction))
        );
        let initial_pair_value = 0xA100 | u16::from(opcode_byte);
        let memory_word = 0x5A3C;
        let scenario = IndexPairTransferScenario {
            prefix_byte: prefix,
            opcode_byte,
            initial_pair_value,
            address: 0xFFFF,
            memory_word,
            flags: 0xD3,
            waits: [1, 0, 1, 1],
            restore_each_tstate: false,
        };
        let continuous = run_index_absolute_pair_transfer(scenario);
        let partitioned = run_index_absolute_pair_transfer(IndexPairTransferScenario {
            restore_each_tstate: true,
            ..scenario
        });
        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
        assert_eq!(continuous.1, partitioned.1);
        assert_eq!(continuous.2, partitioned.2);
        assert_eq!(continuous.1, 23);
        match direction {
            super::AbsolutePairDirection::Load => assert!(continuous.2.is_empty()),
            super::AbsolutePairDirection::Store => {
                assert_eq!(
                    continuous.2,
                    vec![
                        (0xFFFF, initial_pair_value as u8),
                        (0x0000, (initial_pair_value >> 8) as u8),
                    ]
                );
            }
        }
        let unselected = if pair == super::Z80AbsoluteRegisterPair::IX {
            super::Z80AbsoluteRegisterPair::IY
        } else {
            super::Z80AbsoluteRegisterPair::IX
        };
        assert_eq!(
            super::read_absolute_register_pair(
                &continuous.0.registers(),
                &continuous.0.architectural_state(),
                unselected,
            ),
            if unselected == super::Z80AbsoluteRegisterPair::IX {
                0x1357
            } else {
                0x2468
            }
        );
    }
}

fn run_indexed_memory_e4a_case(
    prefix_byte: u8,
    opcode_byte: u8,
    index_base: u16,
    displacement: u8,
    waits: [u8; 3],
    restore_each_tstate: bool,
) -> (Z80, u32, Vec<(u16, u8)>) {
    let prefix = if prefix_byte == 0xDD {
        super::M1Prefix::IndexIx
    } else {
        super::M1Prefix::IndexIy
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = if prefix == super::M1Prefix::IndexIx {
        index_base
    } else {
        0x1357
    };
    arch.iy = if prefix == super::M1Prefix::IndexIy {
        index_base
    } else {
        0x2468
    };
    arch.f = 0xD3;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0xA7,
        bc: 0x1122,
        de: 0x3344,
        hl: 0x5566,
        sp: 0x9000,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, arch);
    let second_m1_id = complete_index_prefixed_instruction(&mut cpu, prefix_byte, opcode_byte);
    let mut elapsed = 8_u32;
    let effective_address = index_base.wrapping_add_signed(i16::from(displacement as i8));
    let mut writes = Vec::new();
    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 1,
        0x4002,
        displacement,
        waits[0],
        restore_each_tstate,
    );

    let internal_count = if opcode_byte == 0x36 { 0 } else { 5 };
    for _ in 0..internal_count {
        let Z80Action::InternalTState { opcode, .. } = cpu.next_action().unwrap() else {
            panic!("expected indexed-memory internal T-state");
        };
        assert_eq!(opcode, opcode_byte);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
    }
    elapsed += internal_count as u32;

    if opcode_byte == 0x36 {
        elapsed += complete_ed_pair_memory_read(
            &mut cpu,
            second_m1_id + 2,
            0x4003,
            0xA5,
            waits[1],
            restore_each_tstate,
        );
        // The immediate operand is followed by two CPU-local T-states.
        for _ in 0..2 {
            let Z80Action::InternalTState { opcode, .. } = cpu.next_action().unwrap() else {
                panic!("expected indexed immediate-store internal T-state");
            };
            assert_eq!(opcode, opcode_byte);
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        }
        elapsed += 2;
        elapsed += complete_ed_pair_memory_write(
            &mut cpu,
            second_m1_id + 3,
            effective_address,
            0xA5,
            waits[2],
            restore_each_tstate,
        );
        writes.push((effective_address, 0xA5));
    } else if let Some(destination) = super::indexed_memory_load_register(opcode_byte) {
        elapsed += complete_ed_pair_memory_read(
            &mut cpu,
            second_m1_id + 2,
            effective_address,
            0x9B,
            waits[2],
            restore_each_tstate,
        );
        assert_eq!(cpu.registers().read_register8(destination), 0x9B);
    } else {
        let source = super::indexed_memory_store_register(opcode_byte).unwrap();
        let value = registers.read_register8(source);
        elapsed += complete_ed_pair_memory_write(
            &mut cpu,
            second_m1_id + 2,
            effective_address,
            value,
            waits[2],
            restore_each_tstate,
        );
        writes.push((effective_address, value));
    }

    assert_eq!(
        cpu.registers().pc,
        if opcode_byte == 0x36 { 0x4004 } else { 0x4003 }
    );
    assert_eq!(cpu.registers().r, 0x82);
    assert_eq!(cpu.architectural_state().f, 0xD3);
    assert_eq!(cpu.architectural_state().wz, Some(effective_address));
    assert_eq!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
            prefix,
            opcode: opcode_byte
        }
    );
    let expected_elapsed = 19
        + u32::from(waits[0])
        + u32::from(waits[2])
        + if opcode_byte == 0x36 {
            u32::from(waits[1])
        } else {
            0
        };
    assert_eq!(elapsed, expected_elapsed);
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed, writes)
}

#[test]
fn dd_fd_indexed_memory_e4a_covers_all_30_encodings_waits_wrap_and_replay() {
    let opcodes = [
        0x46_u8, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x7E, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, 0x36,
    ];
    for prefix in [0xDD_u8, 0xFD] {
        for opcode_byte in opcodes {
            for (base, displacement) in [(0x0000_u16, 0xFF_u8), (0xFFFF, 0x01)] {
                let continuous = run_indexed_memory_e4a_case(
                    prefix,
                    opcode_byte,
                    base,
                    displacement,
                    [0, 0, 0],
                    false,
                );
                let restored = run_indexed_memory_e4a_case(
                    prefix,
                    opcode_byte,
                    base,
                    displacement,
                    [1, 1, 2],
                    true,
                );
                assert_eq!(
                    continuous.0.snapshot(),
                    restored.0.snapshot(),
                    "{prefix:02X} {opcode_byte:02X}"
                );
                assert_eq!(continuous.2, restored.2, "{prefix:02X} {opcode_byte:02X}");
                assert_eq!(continuous.1, 19, "{prefix:02X} {opcode_byte:02X}");
                assert_eq!(restored.1, if opcode_byte == 0x36 { 23 } else { 22 });
            }
        }
    }
}

fn complete_index_prefix_chain(
    cpu: &mut Z80,
    prefixes: &[u8],
    terminal_opcode: u8,
    restore_each_tstate: bool,
) -> u64 {
    assert!(!prefixes.is_empty());
    let mut transaction_id = cpu.begin_instruction().unwrap();
    for prefix in prefixes {
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
        cpu.complete_m1_tstate(wait(transaction_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
        cpu.complete_m1_tstate(opcode(transaction_id, *prefix))
            .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
        transaction_id = match cpu.snapshot().execution {
            Z80ExecutionSnapshot::M1(state) => state.transaction_id,
            other => panic!("expected next prefixed M1 fetch, got {other:?}"),
        };
    }

    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(wait(transaction_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(opcode(transaction_id, terminal_opcode))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    transaction_id
}

struct IndexedAluE4bCase<'a> {
    prefixes: &'a [u8],
    opcode_byte: u8,
    index_base: u16,
    accumulator: u8,
    flags: u8,
    displacement: u8,
    operand: u8,
    waits: [u8; 2],
    restore_each_tstate: bool,
}

fn run_indexed_alu_e4b_case(case: IndexedAluE4bCase<'_>) -> (Z80, u32, u16) {
    let IndexedAluE4bCase {
        prefixes,
        opcode_byte,
        index_base,
        accumulator,
        flags,
        displacement,
        operand,
        waits,
        restore_each_tstate,
    } = case;
    let last_prefix = *prefixes.last().expect("at least one DD/FD prefix");
    let prefix = if last_prefix == 0xDD {
        M1Prefix::IndexIx
    } else {
        M1Prefix::IndexIy
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = if prefix == M1Prefix::IndexIx {
        index_base
    } else {
        0x1002
    };
    arch.iy = if prefix == M1Prefix::IndexIy {
        index_base
    } else {
        0x2002
    };
    arch.f = flags;
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            r: 0x80,
            a: accumulator,
            ..Z80Registers::default()
        },
        arch,
    );
    let terminal_m1_id =
        complete_index_prefix_chain(&mut cpu, prefixes, opcode_byte, restore_each_tstate);
    let prefix_count = prefixes.len() as u32;
    let effective_address = index_base.wrapping_add_signed(i16::from(displacement as i8));
    let mut elapsed = 4 * (prefix_count + 1);

    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        terminal_m1_id + 1,
        0x4001 + prefixes.len() as u16,
        displacement,
        waits[0],
        restore_each_tstate,
    );
    for _ in 0..5 {
        let Z80Action::InternalTState { opcode, .. } = cpu.next_action().unwrap() else {
            panic!("expected E4B indexed-memory internal T-state");
        };
        assert_eq!(opcode, opcode_byte);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
    }
    elapsed += 5;
    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        terminal_m1_id + 2,
        effective_address,
        operand,
        waits[1],
        restore_each_tstate,
    );

    let operation = super::alu8_indirect_hl_operation(opcode_byte).expect("E4B ALU opcode");
    let expected = super::apply_accumulator(operation, accumulator, flags, operand);
    assert_eq!(
        cpu.registers().a,
        expected.accumulator.unwrap_or(accumulator)
    );
    assert_eq!(cpu.architectural_state().f, expected.flags);
    assert_eq!(cpu.registers().pc, 0x4002 + prefixes.len() as u16);
    assert_eq!(
        cpu.registers().r & 0x7F,
        0x80_u8.wrapping_add(prefixes.len() as u8 + 1) & 0x7F
    );
    assert_eq!(cpu.architectural_state().wz, Some(effective_address));
    assert_eq!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
            prefix,
            opcode: opcode_byte,
        }
    );
    assert_eq!(
        elapsed,
        15 + 4 * prefix_count + u32::from(waits[0]) + u32::from(waits[1])
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed, effective_address)
}

fn complete_index_m1_with_wait(
    cpu: &mut Z80,
    transaction_id: u64,
    opcode_byte: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(wait(
        transaction_id,
        0,
        WaitBoundary::T2Falling,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    for wait_index in 1..=u32::from(wait_tstates) {
        cpu.complete_m1_tstate(wait(
            transaction_id,
            wait_index,
            WaitBoundary::TwFalling,
            wait_index < u32::from(wait_tstates),
        ))
        .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }
    cpu.complete_m1_tstate(opcode(transaction_id, opcode_byte))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    4 + u32::from(wait_tstates)
}

fn complete_index_prefix_chain_with_waits(
    cpu: &mut Z80,
    prefixes: &[u8],
    terminal_opcode: u8,
    m1_waits: &[u8],
    restore_each_tstate: bool,
) -> (u64, u32) {
    assert!(!prefixes.is_empty());
    assert_eq!(m1_waits.len(), prefixes.len() + 1);
    let mut transaction_id = cpu.begin_instruction().unwrap();
    let mut elapsed = 0;
    for (index, prefix) in prefixes.iter().enumerate() {
        elapsed += complete_index_m1_with_wait(
            cpu,
            transaction_id,
            *prefix,
            m1_waits[index],
            restore_each_tstate,
        );
        transaction_id = match cpu.snapshot().execution {
            Z80ExecutionSnapshot::M1(state) => state.transaction_id,
            other => panic!("expected next prefixed M1 fetch, got {other:?}"),
        };
    }
    let terminal_m1_transaction_id = transaction_id;
    elapsed += complete_index_m1_with_wait(
        cpu,
        terminal_m1_transaction_id,
        terminal_opcode,
        m1_waits[prefixes.len()],
        restore_each_tstate,
    );
    (terminal_m1_transaction_id, elapsed)
}

struct IndexedIncDecE4cCase<'a> {
    prefixes: &'a [u8],
    opcode_byte: u8,
    index_base: u16,
    flags: u8,
    displacement: u8,
    original_data: u8,
    waits: &'a [u8],
    restore_each_tstate: bool,
}

fn run_indexed_incdec_e4c_case(case: IndexedIncDecE4cCase<'_>) -> (Z80, u32, u16, u8, u8) {
    let IndexedIncDecE4cCase {
        prefixes,
        opcode_byte,
        index_base,
        flags,
        displacement,
        original_data,
        waits,
        restore_each_tstate,
    } = case;
    assert!(matches!(opcode_byte, 0x34 | 0x35));
    assert_eq!(waits.len(), prefixes.len() + 4);
    let last_prefix = *prefixes.last().expect("at least one DD/FD prefix");
    let prefix = if last_prefix == 0xDD {
        M1Prefix::IndexIx
    } else {
        M1Prefix::IndexIy
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = if prefix == M1Prefix::IndexIx {
        index_base
    } else {
        0x1002
    };
    arch.iy = if prefix == M1Prefix::IndexIy {
        index_base
    } else {
        0x2002
    };
    arch.f = flags;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0xA5,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, arch);

    let (terminal_m1_transaction_id, mut elapsed) = complete_index_prefix_chain_with_waits(
        &mut cpu,
        prefixes,
        opcode_byte,
        &waits[..prefixes.len() + 1],
        restore_each_tstate,
    );
    let displacement_transaction_id = terminal_m1_transaction_id + 1;
    let displacement_address = 0x4001_u16.wrapping_add(prefixes.len() as u16);
    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        displacement_transaction_id,
        displacement_address,
        displacement,
        waits[prefixes.len() + 1],
        restore_each_tstate,
    );
    for _ in 0..5 {
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        elapsed += 1;
    }

    let effective_address = index_base.wrapping_add(displacement as i8 as i16 as u16);
    let (result, result_flags) = if opcode_byte == 0x34 {
        super::increment(original_data, flags)
    } else {
        super::decrement(original_data, flags)
    };
    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        displacement_transaction_id + 1,
        effective_address,
        original_data,
        waits[prefixes.len() + 2],
        restore_each_tstate,
    );
    assert!(matches!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::MemoryRead(MemoryReadSnapshot {
            phase: MemoryReadPhase::T4,
            purpose: MemoryReadPurpose::IndexedIncDecPendingWrite { .. },
            ..
        })
    ));
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
    elapsed += 1;

    elapsed += complete_ed_pair_memory_write(
        &mut cpu,
        displacement_transaction_id + 2,
        effective_address,
        result,
        waits[prefixes.len() + 3],
        restore_each_tstate,
    );

    assert_eq!(cpu.registers().a, 0xA5);
    assert_eq!(
        cpu.registers().pc,
        0x4002_u16.wrapping_add(prefixes.len() as u16)
    );
    assert_eq!(
        cpu.registers().r & 0x7F,
        (0x80_u8.wrapping_add(prefixes.len() as u8 + 1)) & 0x7F
    );
    assert_eq!(cpu.architectural_state().f, result_flags);
    assert_eq!(cpu.architectural_state().wz, Some(effective_address));
    assert_eq!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
            prefix,
            opcode: opcode_byte,
        }
    );
    assert_eq!(
        cpu.snapshot().next_transaction_id,
        displacement_transaction_id + 3
    );
    let wait_total: u32 = waits.iter().map(|value| u32::from(*value)).sum();
    assert_eq!(elapsed, 19 + 4 * prefixes.len() as u32 + wait_total);
    (cpu, elapsed, effective_address, result, result_flags)
}

#[test]
fn dd_fd_indexed_alu_e4b_covers_all_16_encodings_waits_wrap_and_replay() {
    let vectors = [
        (0x86_u8, 0x7F, 0x28, 0x01),
        (0x8E, 0x7F, 0x29, 0x00),
        (0x96, 0x00, 0x28, 0x01),
        (0x9E, 0x80, 0x29, 0x7F),
        (0xA6, 0xF0, 0x28, 0x0F),
        (0xAE, 0xAA, 0x28, 0xAA),
        (0xB6, 0x80, 0x28, 0x01),
        // CP copies F3/F5 from its operand.
        (0xBE, 0x10, 0x00, 0x28),
    ];
    for prefix in [0xDD_u8, 0xFD] {
        for (opcode_byte, accumulator, flags, operand) in vectors {
            for (index_base, displacement, expected_address) in
                [(0x0000_u16, 0xFF_u8, 0xFFFF_u16), (0xFFFF, 0x01, 0x0000)]
            {
                let continuous = run_indexed_alu_e4b_case(IndexedAluE4bCase {
                    prefixes: &[prefix],
                    opcode_byte,
                    index_base,
                    accumulator,
                    flags,
                    displacement,
                    operand,
                    waits: [0, 0],
                    restore_each_tstate: false,
                });
                let restored = run_indexed_alu_e4b_case(IndexedAluE4bCase {
                    prefixes: &[prefix],
                    opcode_byte,
                    index_base,
                    accumulator,
                    flags,
                    displacement,
                    operand,
                    waits: [1, 2],
                    restore_each_tstate: true,
                });
                assert_eq!(continuous.0.snapshot(), restored.0.snapshot());
                assert_eq!(continuous.1, 19);
                assert_eq!(restored.1, 22);
                assert_eq!(continuous.2, expected_address);
                if opcode_byte == 0xBE {
                    assert_eq!(continuous.0.registers().a, accumulator);
                    assert_eq!(continuous.0.architectural_state().f & 0x28, operand & 0x28);
                }
            }
        }
    }
}

#[test]
fn dd_fd_indexed_alu_e4b_repeated_and_alternating_prefixes_select_last_index() {
    let prefixes = [
        vec![0xDD, 0xDD],
        vec![0xFD, 0xFD],
        vec![0xDD, 0xFD],
        vec![0xFD, 0xDD],
    ];
    for chain in prefixes {
        let selected_ix = chain.last() == Some(&0xDD);
        let expected_address = if selected_ix { 0x1000 } else { 0x2000 };
        for opcode_byte in [0x86_u8, 0x8E, 0x96, 0x9E, 0xA6, 0xAE, 0xB6, 0xBE] {
            let index_base = if selected_ix { 0x1002 } else { 0x2002 };
            let (cpu, elapsed, address) = run_indexed_alu_e4b_case(IndexedAluE4bCase {
                prefixes: &chain,
                opcode_byte,
                index_base,
                accumulator: 0x10,
                flags: 0x29,
                displacement: 0xFE,
                operand: 0x02,
                waits: [0, 0],
                restore_each_tstate: true,
            });
            assert_eq!(address, expected_address);
            assert_eq!(cpu.architectural_state().wz, Some(expected_address));
            assert_eq!(elapsed, 15 + 4 * chain.len() as u32);
        }
    }
}

#[test]
fn dd_fd_indexed_inc_dec_e4c_covers_all_4_encodings_waits_flags_and_replay() {
    let vectors = [
        (0x34_u8, 0x01, 0x7F, 0x80, 0x95),
        (0x34, 0x01, 0xFF, 0x00, 0x51),
        // X/Y are preserved from the prior F value (zero here), not synthesized from result.
        (0x34, 0x00, 0x27, 0x28, 0x00),
        (0x35, 0x01, 0x80, 0x7F, 0x17),
        (0x35, 0x01, 0x00, 0xFF, 0x93),
        (0x35, 0x00, 0x28, 0x27, 0x02),
        (0x35, 0x00, 0x01, 0x00, 0x42),
    ];
    let wait_cycles = [1_u8, 2, 3, 4, 5];
    let no_waits = [0_u8; 5];
    for prefix in [0xDD_u8, 0xFD] {
        for (vector_index, (opcode_byte, flags, original_data, expected_data, expected_flags)) in
            vectors.into_iter().enumerate()
        {
            let continuous = run_indexed_incdec_e4c_case(IndexedIncDecE4cCase {
                prefixes: &[prefix],
                opcode_byte,
                index_base: 0x3000,
                flags,
                displacement: 0x02,
                original_data,
                waits: &no_waits,
                restore_each_tstate: false,
            });
            let restored = run_indexed_incdec_e4c_case(IndexedIncDecE4cCase {
                prefixes: &[prefix],
                opcode_byte,
                index_base: 0x3000,
                flags,
                displacement: 0x02,
                original_data,
                waits: if vector_index == 0 {
                    &wait_cycles
                } else {
                    &no_waits
                },
                restore_each_tstate: true,
            });
            assert_eq!(continuous.0.snapshot(), restored.0.snapshot());
            assert_eq!(continuous.2, 0x3002);
            assert_eq!(continuous.3, expected_data);
            assert_eq!(continuous.4, expected_flags);
            assert_eq!(continuous.0.architectural_state().f, expected_flags);
            assert_eq!(continuous.1, 23);
            assert_eq!(restored.1, if vector_index == 0 { 38 } else { 23 });
        }
    }
}

#[test]
fn dd_fd_indexed_inc_dec_e4c_handles_signed_wrap_and_repeated_prefixes() {
    let wrap_cases = [
        (0xDD_u8, 0x34_u8, 0x0000_u16, 0xFF_u8, 0xFFFF_u16, 0xFF_u8),
        (0xFD, 0x35, 0xFFFF, 0x01, 0x0000, 0x00),
        (0xDD, 0x34, 0x2000, 0x80, 0x1F80, 0x7F),
        (0xFD, 0x35, 0x2000, 0x7F, 0x207F, 0x80),
    ];
    let no_waits = [0_u8; 5];
    for (prefix, opcode_byte, index_base, displacement, expected_address, original_data) in
        wrap_cases
    {
        let (_, elapsed, address, _, _) = run_indexed_incdec_e4c_case(IndexedIncDecE4cCase {
            prefixes: &[prefix],
            opcode_byte,
            index_base,
            flags: 0x01,
            displacement,
            original_data,
            waits: &no_waits,
            restore_each_tstate: true,
        });
        assert_eq!(address, expected_address);
        assert_eq!(elapsed, 23);
    }

    let prefixes = [
        vec![0xDD, 0xDD],
        vec![0xFD, 0xFD],
        vec![0xDD, 0xFD],
        vec![0xFD, 0xDD],
        vec![0xDD, 0xFD, 0xDD],
        vec![0xFD, 0xDD, 0xFD],
    ];
    for chain in prefixes {
        let selected_ix = chain.last() == Some(&0xDD);
        let index_base = if selected_ix { 0x1002 } else { 0x2002 };
        let expected_address = if selected_ix { 0x1000 } else { 0x2000 };
        let waits = vec![0_u8; chain.len() + 4];
        for opcode_byte in [0x34_u8, 0x35] {
            let original_data = if opcode_byte == 0x34 { 0x7F } else { 0x80 };
            let (cpu, elapsed, address, _, flags) =
                run_indexed_incdec_e4c_case(IndexedIncDecE4cCase {
                    prefixes: &chain,
                    opcode_byte,
                    index_base,
                    flags: 0x01,
                    displacement: 0xFE,
                    original_data,
                    waits: &waits,
                    restore_each_tstate: true,
                });
            assert_eq!(address, expected_address);
            assert_eq!(cpu.architectural_state().wz, Some(expected_address));
            assert_eq!(flags & 0x01, 0x01);
            assert_eq!(elapsed, 19 + 4 * chain.len() as u32);
        }
    }
}

#[test]
fn ed_absolute_pair_load_store_covers_all_pairs_wrap_and_waits() {
    let cases = [
        (
            0x43_u8,
            Z80AbsoluteRegisterPair::BC,
            super::AbsolutePairDirection::Store,
        ),
        (
            0x4B,
            Z80AbsoluteRegisterPair::BC,
            super::AbsolutePairDirection::Load,
        ),
        (
            0x53,
            Z80AbsoluteRegisterPair::DE,
            super::AbsolutePairDirection::Store,
        ),
        (
            0x5B,
            Z80AbsoluteRegisterPair::DE,
            super::AbsolutePairDirection::Load,
        ),
        (
            0x63,
            Z80AbsoluteRegisterPair::HL,
            super::AbsolutePairDirection::Store,
        ),
        (
            0x6B,
            Z80AbsoluteRegisterPair::HL,
            super::AbsolutePairDirection::Load,
        ),
        (
            0x73,
            Z80AbsoluteRegisterPair::SP,
            super::AbsolutePairDirection::Store,
        ),
        (
            0x7B,
            Z80AbsoluteRegisterPair::SP,
            super::AbsolutePairDirection::Load,
        ),
    ];
    let addresses = [0x0000_u16, 0x00FF, 0x1234, 0xFFFE, 0xFFFF];
    let flags = [0x00_u8, 0xFF, 0xA5];

    for (opcode_byte, pair, direction) in cases {
        assert_eq!(
            super::ed_absolute_pair_transfer(opcode_byte),
            Some((pair, direction))
        );
        for address in addresses {
            for previous_flags in flags {
                let initial_pair_value = 0xA100 | u16::from(opcode_byte);
                let memory_word = 0x5A3C ^ address;
                let (cpu, elapsed_tstates, writes) = run_ed_absolute_pair_transfer(
                    opcode_byte,
                    initial_pair_value,
                    address,
                    memory_word,
                    previous_flags,
                    [0, 1, 0, 1],
                    true,
                );
                assert_eq!(elapsed_tstates, 22, "ED {opcode_byte:02X} at {address:04X}");
                assert_eq!(cpu.architectural_state().f, previous_flags);
                assert_eq!(cpu.architectural_state().wz, Some(address.wrapping_add(1)));
                match direction {
                    super::AbsolutePairDirection::Load => assert!(writes.is_empty()),
                    super::AbsolutePairDirection::Store => {
                        assert_eq!(
                            writes,
                            vec![
                                (address, initial_pair_value as u8),
                                (address.wrapping_add(1), (initial_pair_value >> 8) as u8),
                            ]
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ed_absolute_pair_load_store_replay_is_partition_invariant() {
    for opcode_byte in [0x43_u8, 0x4B, 0x73, 0x7B] {
        let continuous = run_ed_absolute_pair_transfer(
            opcode_byte,
            0xBEEF,
            0xFFFF,
            0xA55A,
            0xD3,
            [1, 0, 1, 0],
            false,
        );
        let partitioned = run_ed_absolute_pair_transfer(
            opcode_byte,
            0xBEEF,
            0xFFFF,
            0xA55A,
            0xD3,
            [1, 0, 1, 0],
            true,
        );
        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
        assert_eq!(continuous.1, partitioned.1);
        assert_eq!(continuous.2, partitioned.2);
    }
}

#[test]
fn ed_absolute_pair_snapshot_rejects_pc_pair_and_store_payload_mismatch() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            bc: 0x1234,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState::synthetic_zeroed(),
    );
    complete_ed_pair_prefix(&mut cpu, 0x43, false);
    let valid_read = cpu.snapshot();

    let mut wrong_pc = valid_read;
    wrong_pc.registers.pc = wrong_pc.registers.pc.wrapping_add(1);
    assert_eq!(Z80::restore(wrong_pc), Err(Z80Error::InvalidSnapshot));

    let mut wrong_pair = valid_read;
    wrong_pair.registers.bc ^= 1;
    assert_eq!(Z80::restore(wrong_pair), Err(Z80Error::InvalidSnapshot));

    let mut wrong_opcode = valid_read;
    let super::Z80ExecutionSnapshot::MemoryRead(mut state) = wrong_opcode.execution else {
        panic!("expected pending ED pair address read");
    };
    let super::MemoryReadPurpose::AbsolutePairAddressLow(mut transfer) = state.purpose else {
        panic!("expected ED pair address-low purpose");
    };
    transfer.opcode = 0x4B;
    state.purpose = super::MemoryReadPurpose::AbsolutePairAddressLow(transfer);
    wrong_opcode.execution = super::Z80ExecutionSnapshot::MemoryRead(state);
    assert_eq!(Z80::restore(wrong_opcode), Err(Z80Error::InvalidSnapshot));

    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers {
            pc: 0x4000,
            bc: 0x1234,
            ..Z80Registers::default()
        },
        Z80ArchitecturalState::synthetic_zeroed(),
    );
    let second_m1_id = complete_ed_pair_prefix(&mut cpu, 0x43, false);
    complete_ed_pair_memory_read(&mut cpu, second_m1_id + 1, 0x4002, 0x00, 0, false);
    complete_ed_pair_memory_read(&mut cpu, second_m1_id + 2, 0x4003, 0x80, 0, false);
    let valid_write = cpu.snapshot();

    let mut wrong_payload = valid_write;
    let super::Z80ExecutionSnapshot::MemoryWrite(mut state) = wrong_payload.execution else {
        panic!("expected pending ED pair memory write");
    };
    state.data ^= 1;
    wrong_payload.execution = super::Z80ExecutionSnapshot::MemoryWrite(state);
    assert_eq!(Z80::restore(wrong_payload), Err(Z80Error::InvalidSnapshot));
}

fn complete_ed_m1_with_wait(
    cpu: &mut Z80,
    transaction_id: u64,
    opcode_byte: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) {
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(wait(
        transaction_id,
        0,
        WaitBoundary::T2Falling,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    if wait_tstates != 0 {
        cpu.complete_m1_tstate(wait(transaction_id, 1, WaitBoundary::TwFalling, false))
            .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }
    cpu.complete_m1_tstate(opcode(transaction_id, opcode_byte))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
}

fn complete_ed_special_prefix_with_waits(
    cpu: &mut Z80,
    opcode_byte: u8,
    waits: [u8; 2],
    restore_each_tstate: bool,
) -> u32 {
    let prefix_id = cpu.begin_instruction().unwrap();
    complete_ed_m1_with_wait(cpu, prefix_id, 0xED, waits[0], restore_each_tstate);
    complete_ed_m1_with_wait(
        cpu,
        prefix_id + 1,
        opcode_byte,
        waits[1],
        restore_each_tstate,
    );
    8 + u32::from(waits[0]) + u32::from(waits[1])
}

fn run_ed_load_special_register(
    opcode_byte: u8,
    accumulator: u8,
    initial_i: u8,
    initial_r: u8,
    flags: u8,
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let target = super::ed_load_special_register_target(opcode_byte).unwrap();
    let registers = Z80Registers {
        pc: 0x4000,
        a: accumulator,
        i: initial_i,
        r: initial_r,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.iff1 = true;
    architectural_state.iff2 = false;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let mut elapsed_tstates = 8_u32;
    complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    let refreshed_r = cpu.registers().r;
    let expected_refreshed_r = (initial_r & 0x80) | (initial_r.wrapping_add(2) & 0x7F);
    assert_eq!(refreshed_r, expected_refreshed_r);
    assert_eq!(cpu.registers().i, initial_i);
    assert_eq!(cpu.registers().r, refreshed_r);

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: opcode_byte,
            phase: InternalTStatePhase::T5,
        }
    );
    let internal_snapshot = cpu.snapshot();
    assert_eq!(
        Z80::restore(internal_snapshot).unwrap().snapshot(),
        internal_snapshot
    );
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    elapsed_tstates += 1;
    maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);

    let loaded_special = match target {
        super::EdLoadSpecialRegisterTarget::AccumulatorFromI => Some(initial_i),
        super::EdLoadSpecialRegisterTarget::AccumulatorFromR => Some(refreshed_r),
        _ => None,
    };
    let expected_a = loaded_special.unwrap_or(accumulator);
    let expected_i = match target {
        super::EdLoadSpecialRegisterTarget::I => accumulator,
        _ => initial_i,
    };
    let expected_r = match target {
        super::EdLoadSpecialRegisterTarget::R => accumulator,
        _ => refreshed_r,
    };
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(cpu.registers().a, expected_a);
    assert_eq!(cpu.registers().i, expected_i);
    assert_eq!(cpu.registers().r, expected_r);
    let expected_flags = if let Some(value) = loaded_special {
        (flags & 0x01) | (value & 0xA8) | if value == 0 { 0x40 } else { 0 }
    } else {
        flags
    };
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert!(cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates)
}

#[test]
fn ed_load_special_register_family_covers_all_accumulator_values_and_flags() {
    let refresh_values = [0x00_u8, 0x7E, 0x80, 0xFE, 0xFF];
    for opcode_byte in [0x47_u8, 0x4F, 0x57, 0x5F] {
        for accumulator in 0_u16..=255 {
            let accumulator = accumulator as u8;
            let initial_i = accumulator ^ 0x5A;
            let initial_r = refresh_values[usize::from(accumulator) % refresh_values.len()];
            let flags = accumulator ^ 0xA5;
            let (_cpu, elapsed_tstates) = run_ed_load_special_register(
                opcode_byte,
                accumulator,
                initial_i,
                initial_r,
                flags,
                true,
            );
            assert_eq!(elapsed_tstates, 9);
        }
    }
}

#[test]
fn ed_ld_a_i_and_ld_a_r_set_sign_zero_xy_and_pv_from_iff2() {
    for (opcode_byte, special_value) in [(0x57_u8, 0x00_u8), (0x5F, 0x80)] {
        for iff2 in [false, true] {
            let registers = Z80Registers {
                pc: 0x4000,
                a: 0xA5,
                i: if opcode_byte == 0x57 {
                    special_value
                } else {
                    0x3C
                },
                r: if opcode_byte == 0x5F { 0xFE } else { 0x80 },
                ..Z80Registers::default()
            };
            let mut state = Z80ArchitecturalState::synthetic_zeroed();
            state.f = 0x29;
            state.iff2 = iff2;
            let mut cpu = Z80::new_with_architectural_state(registers, state);
            complete_ed_pair_prefix(&mut cpu, opcode_byte, true);
            let value = if opcode_byte == 0x57 {
                special_value
            } else {
                0x80
            };
            assert_eq!(
                cpu.registers().r,
                if opcode_byte == 0x57 { 0x82 } else { 0x80 }
            );
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            assert_eq!(cpu.registers().a, value);
            let expected = (0x29 & 0x01)
                | (value & 0xA8)
                | if value == 0 { 0x40 } else { 0 }
                | if iff2 { 0x04 } else { 0 };
            assert_eq!(cpu.architectural_state().f, expected);
        }
    }
}

#[test]
fn ed_load_special_register_family_extends_only_the_two_existing_m1_waits() {
    for opcode_byte in [0x47_u8, 0x4F, 0x57, 0x5F] {
        let registers = Z80Registers {
            pc: 0x4000,
            a: 0xA5,
            i: 0x3C,
            r: 0xFE,
            ..Z80Registers::default()
        };
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.f = 0xD3;
        let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
        let mut elapsed_tstates =
            complete_ed_special_prefix_with_waits(&mut cpu, opcode_byte, [1, 1], true);
        let refreshed_r = cpu.registers().r;
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: opcode_byte,
                phase: InternalTStatePhase::T5,
            }
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;
        maybe_restore_ed_pair_cpu(&mut cpu, true);
        assert_eq!(elapsed_tstates, 11);
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(
            cpu.registers().i,
            if opcode_byte == 0x47 { 0xA5 } else { 0x3C }
        );
        assert_eq!(
            cpu.registers().r,
            if opcode_byte == 0x4F {
                0xA5
            } else {
                refreshed_r
            }
        );
        assert_eq!(
            cpu.registers().a,
            match opcode_byte {
                0x57 => 0x3C,
                0x5F => refreshed_r,
                _ => 0xA5,
            }
        );
        assert_eq!(
            cpu.architectural_state().f,
            if matches!(opcode_byte, 0x57 | 0x5F) {
                (0xD3 & 0x01)
                    | (cpu.registers().a & 0xA8)
                    | if cpu.registers().a == 0 { 0x40 } else { 0 }
            } else {
                0xD3
            }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn ed_load_special_register_family_replay_is_partition_invariant() {
    for opcode_byte in [0x47_u8, 0x4F, 0x57, 0x5F] {
        let continuous = run_ed_load_special_register(opcode_byte, 0xA5, 0x3C, 0xFE, 0xD3, false);
        let partitioned = run_ed_load_special_register(opcode_byte, 0xA5, 0x3C, 0xFE, 0xD3, true);
        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
        assert_eq!(continuous.1, partitioned.1);
    }
}

#[test]
fn ed_ld_i_a_and_ld_r_a_snapshots_reject_source_target_opcode_and_pc_mismatch() {
    let registers = Z80Registers {
        pc: 0x4000,
        a: 0xA5,
        i: 0x3C,
        r: 0x80,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xD3;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    complete_ed_pair_prefix(&mut cpu, 0x47, false);
    let valid = cpu.snapshot();

    let mut wrong_pc = valid;
    wrong_pc.registers.pc = wrong_pc.registers.pc.wrapping_add(1);
    assert_eq!(Z80::restore(wrong_pc), Err(Z80Error::InvalidSnapshot));

    let mut wrong_source = valid;
    wrong_source.registers.a ^= 1;
    assert_eq!(Z80::restore(wrong_source), Err(Z80Error::InvalidSnapshot));

    let mut wrong_target = valid;
    wrong_target.registers.i ^= 1;
    assert_eq!(Z80::restore(wrong_target), Err(Z80Error::InvalidSnapshot));

    let mut wrong_opcode = valid;
    let super::Z80ExecutionSnapshot::EdLoadSpecialRegister(mut state) = wrong_opcode.execution
    else {
        panic!("expected ED special-register internal state");
    };
    state.opcode = 0x4F;
    wrong_opcode.execution = super::Z80ExecutionSnapshot::EdLoadSpecialRegister(state);
    assert_eq!(Z80::restore(wrong_opcode), Err(Z80Error::InvalidSnapshot));

    let mut wrong_target_selector = valid;
    let super::Z80ExecutionSnapshot::EdLoadSpecialRegister(mut state) =
        wrong_target_selector.execution
    else {
        panic!("expected ED special-register internal state");
    };
    state.target = super::EdLoadSpecialRegisterTarget::R;
    wrong_target_selector.execution = super::Z80ExecutionSnapshot::EdLoadSpecialRegister(state);
    assert_eq!(
        Z80::restore(wrong_target_selector),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut wrong_transaction = valid;
    wrong_transaction.next_transaction_id = wrong_transaction.next_transaction_id.wrapping_add(1);
    assert_eq!(
        Z80::restore(wrong_transaction),
        Err(Z80Error::InvalidSnapshot)
    );
}

fn run_ed_neg_alias(
    opcode_byte: u8,
    accumulator: u8,
    flags: u8,
    initial_r: u8,
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let registers = Z80Registers {
        pc: 0x4000,
        a: accumulator,
        r: initial_r,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.iff1 = true;
    architectural_state.iff2 = false;
    architectural_state.interrupt_mode = super::Z80InterruptMode::Mode2;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    let expected_r = (initial_r & 0x80) | (initial_r.wrapping_add(2) & 0x7F);
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(cpu.registers().r, expected_r);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, 8)
}

fn run_ed_interrupt_mode_alias(
    opcode_byte: u8,
    flags: u8,
    initial_mode: super::Z80InterruptMode,
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.iff1 = true;
    architectural_state.iff2 = false;
    architectural_state.interrupt_mode = initial_mode;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(cpu.registers().r, 0x80);
    assert_eq!(
        cpu.architectural_state().interrupt_mode,
        super::ed_interrupt_mode(opcode_byte).unwrap()
    );
    assert_eq!(cpu.architectural_state().f, flags);
    assert!(cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, 8)
}

#[test]
fn ed_neg_aliases_match_documented_neg_for_all_accumulator_values() {
    let opcodes = [0x44_u8, 0x4C, 0x54, 0x5C, 0x64, 0x6C, 0x74, 0x7C];
    let refresh_values = [0x00_u8, 0x7E, 0x80, 0xFE, 0xFF];

    for opcode_byte in opcodes {
        assert!(super::ed_neg_alias(opcode_byte));
        for accumulator in 0_u16..=255 {
            let accumulator = accumulator as u8;
            let flags = accumulator.rotate_left(1) ^ 0xA5;
            let initial_r = refresh_values[usize::from(accumulator) % refresh_values.len()];
            let (cpu, elapsed_tstates) =
                run_ed_neg_alias(opcode_byte, accumulator, flags, initial_r, true);
            let result = 0_u8.wrapping_sub(accumulator);
            let mut expected_flags = result & 0x28;
            if result & 0x80 != 0 {
                expected_flags |= 0x80;
            }
            if result == 0 {
                expected_flags |= 0x40;
            }
            if accumulator & 0x0F != 0 {
                expected_flags |= 0x10;
            }
            expected_flags |= 0x02;
            if accumulator == 0x80 {
                expected_flags |= 0x04;
            }
            if accumulator != 0 {
                expected_flags |= 0x01;
            }
            assert_eq!(elapsed_tstates, 8);
            assert_eq!(cpu.registers().a, result, "ED {opcode_byte:02X}");
            assert_eq!(
                cpu.architectural_state().f,
                expected_flags,
                "ED {opcode_byte:02X}, A={accumulator:02X}"
            );
            assert_eq!(
                cpu.architectural_state().interrupt_mode,
                super::Z80InterruptMode::Mode2
            );
        }
    }
}

#[test]
fn ed_interrupt_mode_aliases_set_modes_without_changing_flags_or_iffs() {
    let cases = [
        (0x46_u8, super::Z80InterruptMode::Mode0),
        (0x4E, super::Z80InterruptMode::Mode0),
        (0x66, super::Z80InterruptMode::Mode0),
        (0x6E, super::Z80InterruptMode::Mode0),
        (0x56, super::Z80InterruptMode::Mode1),
        (0x76, super::Z80InterruptMode::Mode1),
        (0x5E, super::Z80InterruptMode::Mode2),
        (0x7E, super::Z80InterruptMode::Mode2),
    ];
    for (opcode_byte, expected_mode) in cases {
        assert_eq!(super::ed_interrupt_mode(opcode_byte), Some(expected_mode));
        for flags in [0x00_u8, 0xA5, 0xFF] {
            let (cpu, elapsed_tstates) = run_ed_interrupt_mode_alias(
                opcode_byte,
                flags,
                super::Z80InterruptMode::Mode2,
                true,
            );
            assert_eq!(elapsed_tstates, 8);
            assert_eq!(cpu.architectural_state().interrupt_mode, expected_mode);
            assert_eq!(cpu.architectural_state().f, flags);
        }
    }
}

#[test]
fn ed_neg_and_interrupt_mode_aliases_extend_only_m1_waits() {
    let registers = Z80Registers {
        pc: 0x4000,
        a: 0x80,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xD3;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let elapsed = complete_ed_special_prefix_with_waits(&mut cpu, 0x4C, [1, 1], true);
    assert_eq!(elapsed, 10);
    assert_eq!(cpu.registers().a, 0x80);
    assert_eq!(cpu.architectural_state().f, 0x87);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x4C }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x4C));

    let registers = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.interrupt_mode = super::Z80InterruptMode::Mode2;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let elapsed = complete_ed_special_prefix_with_waits(&mut cpu, 0x66, [1, 1], true);
    assert_eq!(elapsed, 10);
    assert_eq!(
        cpu.architectural_state().interrupt_mode,
        super::Z80InterruptMode::Mode0
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x66));
}

#[test]
fn ed_interrupt_mode_alias_snapshot_rejects_opcode_mode_mismatch() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.interrupt_mode = super::Z80InterruptMode::Mode2;
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    complete_ed_pair_prefix(&mut cpu, 0x4E, false);
    let valid = cpu.snapshot();

    let mut wrong_mode = valid;
    wrong_mode.architectural_state.interrupt_mode = super::Z80InterruptMode::Mode1;
    assert_eq!(Z80::restore(wrong_mode), Err(Z80Error::InvalidSnapshot));

    let mut wrong_opcode = valid;
    let super::Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix, opcode: _ } =
        wrong_opcode.execution
    else {
        panic!("expected ED interrupt-mode boundary");
    };
    wrong_opcode.execution = super::Z80ExecutionSnapshot::PrefixedInstructionBoundary {
        prefix,
        opcode: 0x76,
    };
    assert_eq!(Z80::restore(wrong_opcode), Err(Z80Error::InvalidSnapshot));
}

#[test]
fn ed_neg_and_interrupt_mode_alias_replay_is_partition_invariant() {
    for opcode_byte in [0x4C_u8, 0x7C] {
        let continuous = run_ed_neg_alias(opcode_byte, 0x80, 0xD3, 0xFE, false);
        let partitioned = run_ed_neg_alias(opcode_byte, 0x80, 0xD3, 0xFE, true);
        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
        assert_eq!(continuous.1, partitioned.1);
    }
    for opcode_byte in [0x4E_u8, 0x66, 0x6E, 0x76, 0x7E] {
        let continuous =
            run_ed_interrupt_mode_alias(opcode_byte, 0xA5, super::Z80InterruptMode::Mode2, false);
        let partitioned =
            run_ed_interrupt_mode_alias(opcode_byte, 0xA5, super::Z80InterruptMode::Mode2, true);
        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
        assert_eq!(continuous.1, partitioned.1);
    }
}

fn run_ed_nibble_rotate(
    opcode_byte: u8,
    accumulator: u8,
    memory_value: u8,
    hl: u16,
    flags: u8,
    waits: [u8; 2],
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        a: accumulator,
        hl,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.wz = Some(0xBEEF);
    architectural_state.q = Some(0x12);
    architectural_state.q_previous = Some(0x34);
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);

    let second_m1_id = complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    let mut elapsed_tstates = 8_u32;
    let (result_a, result_memory, result_flags) =
        super::ed_nibble_rotate_result(opcode_byte, accumulator, memory_value, flags).unwrap();

    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 1,
        hl,
        memory_value,
        waits[0],
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().a, accumulator);
    assert_eq!(cpu.architectural_state().f, flags);
    assert_eq!(cpu.architectural_state().wz, Some(0xBEEF));

    for (remaining, phase) in [
        (4, InternalTStatePhase::T12),
        (3, InternalTStatePhase::T13),
        (2, InternalTStatePhase::T14),
        (1, InternalTStatePhase::T15),
    ] {
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: opcode_byte,
                phase,
            }
        );
        assert_eq!(super::ed_nibble_rotate_phase(remaining), Some(phase));
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
    }

    assert_eq!(cpu.registers().a, result_a);
    assert_eq!(cpu.architectural_state().f, result_flags);
    assert_eq!(cpu.architectural_state().wz, Some(hl.wrapping_add(1)));
    assert_eq!(cpu.architectural_state().q, Some(result_flags));
    assert_eq!(cpu.architectural_state().q_previous, Some(0x12));

    elapsed_tstates += complete_ed_pair_memory_write(
        &mut cpu,
        second_m1_id + 2,
        hl,
        result_memory,
        waits[1],
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().pc, 0x4002);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates)
}

#[test]
fn ed_rrd_rld_nibble_transform_and_flags_cover_all_byte_pairs() {
    for opcode_byte in [0x67_u8, 0x6F] {
        for accumulator in 0_u16..=255 {
            for memory_value in 0_u16..=255 {
                for carry in [0_u8, 1] {
                    let accumulator = accumulator as u8;
                    let memory_value = memory_value as u8;
                    let previous_flags = 0xFE | carry;
                    let (result_a, result_memory) = match opcode_byte {
                        0x67 => (
                            (accumulator & 0xF0) | (memory_value & 0x0F),
                            ((accumulator & 0x0F) << 4) | (memory_value >> 4),
                        ),
                        0x6F => (
                            (accumulator & 0xF0) | (memory_value >> 4),
                            (memory_value << 4) | (accumulator & 0x0F),
                        ),
                        _ => unreachable!(),
                    };
                    let mut expected_flags = (previous_flags & 0x01) | (result_a & 0xA8);
                    if result_a == 0 {
                        expected_flags |= 0x40;
                    }
                    if result_a.count_ones() % 2 == 0 {
                        expected_flags |= 0x04;
                    }
                    assert_eq!(
                        super::ed_nibble_rotate_result(
                            opcode_byte,
                            accumulator,
                            memory_value,
                            previous_flags,
                        ),
                        Some((result_a, result_memory, expected_flags)),
                        "ED {opcode_byte:02X}, A={accumulator:02X}, (HL)={memory_value:02X}, C={carry}"
                    );
                }
            }
        }
    }
}

#[test]
fn ed_rrd_rld_are_eighteen_tstates_and_resume_wait_snapshot_restore() {
    for opcode_byte in [0x67_u8, 0x6F] {
        for accumulator in [0x00_u8, 0x5A, 0xFF] {
            for memory_value in [0x00_u8, 0x01, 0x7E, 0x80, 0xFF] {
                for hl in [0x0000_u16, 0x7FFF, 0x8000, 0xFFFF] {
                    for carry in [false, true] {
                        let flags = if carry { 0xD5 } else { 0xD4 };
                        let nominal = run_ed_nibble_rotate(
                            opcode_byte,
                            accumulator,
                            memory_value,
                            hl,
                            flags,
                            [0, 0],
                            false,
                        );
                        let continuous = run_ed_nibble_rotate(
                            opcode_byte,
                            accumulator,
                            memory_value,
                            hl,
                            flags,
                            [1, 1],
                            false,
                        );
                        let partitioned = run_ed_nibble_rotate(
                            opcode_byte,
                            accumulator,
                            memory_value,
                            hl,
                            flags,
                            [1, 1],
                            true,
                        );
                        assert_eq!(nominal.1, 18);
                        assert_eq!(continuous.1, 20);
                        assert_eq!(partitioned.1, 20);
                        assert_eq!(nominal.0.snapshot(), continuous.0.snapshot());
                        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
                    }
                }
            }
        }
    }
}

#[test]
fn ed_rrd_rld_internal_and_write_snapshots_reject_mutated_results() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x5A,
        hl: 0xFFFF,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xA5;
    architectural_state.wz = Some(0x1234);
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let second_m1_id = complete_ed_pair_prefix(&mut cpu, 0x67, true);
    complete_ed_pair_memory_read(&mut cpu, second_m1_id + 1, 0xFFFF, 0xC3, 0, true);

    let mut invalid_internal = cpu.snapshot();
    let Z80ExecutionSnapshot::EdNibbleRotate(mut internal) = invalid_internal.execution else {
        panic!("expected RRD internal continuation");
    };
    internal.result_memory ^= 1;
    invalid_internal.execution = Z80ExecutionSnapshot::EdNibbleRotate(internal);
    assert_eq!(
        Z80::restore(invalid_internal),
        Err(Z80Error::InvalidSnapshot)
    );

    for _ in 0..4 {
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
    }
    assert_eq!(cpu.architectural_state().q, Some(0x05));
    assert_eq!(cpu.architectural_state().q_previous, None);
    let valid_write = cpu.snapshot();
    assert_eq!(Z80::restore(valid_write).unwrap().snapshot(), valid_write);
    let Z80ExecutionSnapshot::MemoryWrite(mut write) = valid_write.execution else {
        panic!("expected RRD memory-write continuation");
    };
    write.data ^= 1;
    let mut invalid_write = valid_write;
    invalid_write.execution = Z80ExecutionSnapshot::MemoryWrite(write);
    assert_eq!(Z80::restore(invalid_write), Err(Z80Error::InvalidSnapshot));
}

#[derive(Debug, Clone, Copy)]
struct EdBlockTransferTestCase {
    opcode_byte: u8,
    hl: u16,
    de: u16,
    bc: u16,
    accumulator: u8,
    flags: u8,
    previous_wz: Option<u16>,
    previous_q: Option<u8>,
    value: u8,
}

fn run_ed_block_transfer(
    case: EdBlockTransferTestCase,
    waits: [u8; 2],
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let EdBlockTransferTestCase {
        opcode_byte,
        hl,
        de,
        bc,
        accumulator,
        flags,
        previous_wz,
        previous_q,
        value,
    } = case;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        a: accumulator,
        hl,
        de,
        bc,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.wz = previous_wz;
    architectural_state.q = previous_q;
    architectural_state.q_previous = Some(0xA5);
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);

    let second_m1_id = complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    assert_eq!(cpu.architectural_state().q, Some(0));
    assert_eq!(cpu.architectural_state().q_previous, previous_q);
    let (next_hl, next_de, next_bc, result_flags, repeat, result_wz) =
        super::ed_block_transfer_result(super::EdBlockTransferOperands {
            opcode: opcode_byte,
            instruction_address: 0x4000,
            original_hl: hl,
            original_de: de,
            original_bc: bc,
            accumulator,
            value,
            previous_flags: flags,
            previous_wz,
        })
        .unwrap();

    let mut elapsed_tstates = 8_u32;
    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 1,
        hl,
        value,
        waits[0],
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().hl, hl);
    assert_eq!(cpu.registers().de, de);
    assert_eq!(cpu.registers().bc, bc);
    assert_eq!(cpu.architectural_state().f, flags);
    assert_eq!(cpu.architectural_state().q, Some(0));

    elapsed_tstates += complete_ed_pair_memory_write(
        &mut cpu,
        second_m1_id + 2,
        de,
        value,
        waits[1],
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().hl, hl);
    assert_eq!(cpu.registers().de, de);
    assert_eq!(cpu.registers().bc, bc);
    assert_eq!(cpu.architectural_state().f, flags);
    assert_eq!(cpu.architectural_state().q, Some(0));

    for (remaining, phase) in [(2, InternalTStatePhase::T15), (1, InternalTStatePhase::T16)] {
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: opcode_byte,
                phase,
            }
        );
        assert_eq!(
            super::ed_block_transfer_phase(
                super::EdBlockTransferInternalStage::WriteTail,
                remaining,
            ),
            Some(phase)
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        if remaining == 2 {
            assert_eq!(cpu.registers().hl, hl);
            assert_eq!(cpu.registers().de, de);
            assert_eq!(cpu.registers().bc, bc);
            assert_eq!(cpu.architectural_state().f, flags);
            assert_eq!(cpu.architectural_state().q, Some(0));
        }
    }

    assert_eq!(cpu.registers().hl, next_hl);
    assert_eq!(cpu.registers().de, next_de);
    assert_eq!(cpu.registers().bc, next_bc);
    assert_eq!(cpu.architectural_state().f, result_flags);
    assert_eq!(cpu.architectural_state().q, Some(result_flags));
    assert_eq!(cpu.architectural_state().q_previous, previous_q);
    assert_eq!(cpu.architectural_state().wz, result_wz);
    assert_eq!(cpu.registers().pc, if repeat { 0x4000 } else { 0x4002 });

    if repeat {
        for (remaining, phase) in [
            (5, InternalTStatePhase::T17),
            (4, InternalTStatePhase::T18),
            (3, InternalTStatePhase::T19),
            (2, InternalTStatePhase::T20),
            (1, InternalTStatePhase::T21),
        ] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            assert_eq!(
                super::ed_block_transfer_phase(
                    super::EdBlockTransferInternalStage::RepeatInternal,
                    remaining,
                ),
                Some(phase)
            );
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        }
    }

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates)
}

#[test]
fn ed_block_transfer_all_four_forms_match_v1_semantics_and_timing() {
    let cases = [
        // LDI/LDD always execute one transfer, including BC wrap from zero.
        // Expected F values are independent ZiLOG/V1-derived fixtures.
        (
            0xA0_u8, 0xFFFF_u16, 0x0000_u16, 0x0000_u16, 0x12_u8, 0xD5_u8, false, 0xCD_u8,
        ),
        (0xA8, 0x0000, 0xFFFF, 0x0001, 0xE7, 0xA3, false, 0xA9),
        // LDIR/LDDR repeat only while the decremented BC remains non-zero.
        (0xB0, 0xFFFF, 0xFFFF, 0x0002, 0x7F, 0xC1, true, 0xC5),
        (0xB8, 0x0000, 0x0000, 0x0000, 0x80, 0x5A, true, 0x44),
        (0xB0, 0x1234, 0xABCD, 0x0001, 0xFF, 0xD7, false, 0xE1),
        (0xB8, 0x8000, 0x0000, 0x0001, 0x01, 0x42, false, 0x48),
    ];

    for (opcode_byte, hl, de, bc, accumulator, flags, repeat_expected, expected_flags) in cases {
        let (cpu, elapsed) = run_ed_block_transfer(
            EdBlockTransferTestCase {
                opcode_byte,
                hl,
                de,
                bc,
                accumulator,
                flags,
                previous_wz: Some(0xBEEF),
                previous_q: Some(0x12),
                value: 0xA7,
            },
            [0, 0],
            true,
        );
        assert_eq!(elapsed, if repeat_expected { 21 } else { 16 });
        assert_eq!(cpu.architectural_state().f, expected_flags);
        assert_eq!(cpu.architectural_state().q, Some(expected_flags));
        assert_eq!(
            cpu.registers().pc,
            if repeat_expected { 0x4000 } else { 0x4002 }
        );
    }
}

#[test]
fn ed_block_transfer_wait_snapshot_restore_and_partitioning_are_invariant() {
    for opcode_byte in [0xA0_u8, 0xA8, 0xB0, 0xB8] {
        for bc in [0x0000_u16, 0x0001, 0x0002] {
            let case = EdBlockTransferTestCase {
                opcode_byte,
                hl: 0xFFFF,
                de: 0x0000,
                bc,
                accumulator: 0x5A,
                flags: 0xD3,
                previous_wz: Some(0x9876),
                previous_q: Some(0x34),
                value: 0xC7,
            };
            let continuous = run_ed_block_transfer(case, [1, 1], false);
            let partitioned = run_ed_block_transfer(case, [1, 1], true);
            let expected_repeat = matches!(opcode_byte, 0xB0 | 0xB8) && bc.wrapping_sub(1) != 0;
            assert_eq!(continuous.1, if expected_repeat { 23 } else { 18 });
            assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
            assert_eq!(continuous.1, partitioned.1);
        }
    }
}

#[test]
fn ed_block_transfer_snapshots_reject_mutated_read_write_and_internal_state() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x5A,
        hl: 0xFFFF,
        de: 0x0000,
        bc: 0x0002,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xA5;
    architectural_state.wz = Some(0x1234);
    architectural_state.q = Some(0x56);
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let second_m1_id = complete_ed_pair_prefix(&mut cpu, 0xB0, false);

    let valid_read = cpu.snapshot();
    assert_eq!(Z80::restore(valid_read).unwrap().snapshot(), valid_read);
    let mut invalid_read = valid_read;
    let super::Z80ExecutionSnapshot::MemoryRead(mut read) = invalid_read.execution else {
        panic!("expected ED block-transfer memory read");
    };
    let super::MemoryReadPurpose::EdBlockTransfer { original_de, .. } = read.purpose else {
        panic!("expected ED block-transfer read purpose");
    };
    read.purpose = super::MemoryReadPurpose::EdBlockTransfer {
        instruction_address: 0x4000,
        opcode: 0xB0,
        original_hl: 0xFFFF,
        original_de: original_de.wrapping_add(1),
        original_bc: 0x0002,
        original_a: 0x5A,
        previous_flags: 0xA5,
        previous_q: Some(0x56),
        previous_wz: Some(0x1234),
        second_m1_transaction_id: second_m1_id,
        write_transaction_id: second_m1_id + 2,
        refresh_after_m1: 0x82,
    };
    invalid_read.execution = super::Z80ExecutionSnapshot::MemoryRead(read);
    assert_eq!(Z80::restore(invalid_read), Err(Z80Error::InvalidSnapshot));

    complete_ed_pair_memory_read(&mut cpu, second_m1_id + 1, 0xFFFF, 0xC3, 0, false);
    let valid_write = cpu.snapshot();
    assert_eq!(Z80::restore(valid_write).unwrap().snapshot(), valid_write);
    let mut invalid_write = valid_write;
    let super::Z80ExecutionSnapshot::MemoryWrite(mut write) = invalid_write.execution else {
        panic!("expected ED block-transfer memory write");
    };
    write.data ^= 1;
    invalid_write.execution = super::Z80ExecutionSnapshot::MemoryWrite(write);
    assert_eq!(Z80::restore(invalid_write), Err(Z80Error::InvalidSnapshot));

    complete_ed_pair_memory_write(&mut cpu, second_m1_id + 2, 0x0000, 0xC3, 0, false);
    let valid_internal = cpu.snapshot();
    assert_eq!(
        Z80::restore(valid_internal).unwrap().snapshot(),
        valid_internal
    );
    let mut invalid_internal = valid_internal;
    let super::Z80ExecutionSnapshot::EdBlockTransferInternal(mut internal) =
        invalid_internal.execution
    else {
        panic!("expected ED block-transfer write-tail continuation");
    };
    internal.next_hl ^= 1;
    invalid_internal.execution = super::Z80ExecutionSnapshot::EdBlockTransferInternal(internal);
    assert_eq!(
        Z80::restore(invalid_internal),
        Err(Z80Error::InvalidSnapshot)
    );

    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let valid_repeat = cpu.snapshot();
    let super::Z80ExecutionSnapshot::EdBlockTransferInternal(mut repeat) = valid_repeat.execution
    else {
        panic!("expected ED block-transfer repeat continuation");
    };
    repeat.remaining_tstates = 0;
    let mut invalid_repeat = valid_repeat;
    invalid_repeat.execution = super::Z80ExecutionSnapshot::EdBlockTransferInternal(repeat);
    assert_eq!(Z80::restore(invalid_repeat), Err(Z80Error::InvalidSnapshot));
}

#[derive(Debug, Clone, Copy)]
struct EdBlockCompareTestCase {
    opcode_byte: u8,
    hl: u16,
    bc: u16,
    accumulator: u8,
    flags: u8,
    previous_wz: Option<u16>,
    previous_q: Option<u8>,
    value: u8,
    expected_flags: u8,
    expected_repeat: bool,
    expected_wz: Option<u16>,
}

fn run_ed_block_compare(
    case: EdBlockCompareTestCase,
    wait_cycles: u8,
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let EdBlockCompareTestCase {
        opcode_byte,
        hl,
        bc,
        accumulator,
        flags,
        previous_wz,
        previous_q,
        value,
        expected_flags,
        expected_repeat,
        expected_wz,
    } = case;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        a: accumulator,
        hl,
        bc,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.wz = previous_wz;
    architectural_state.q = previous_q;
    architectural_state.q_previous = Some(0xA5);
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);

    let second_m1_id = complete_ed_pair_prefix(&mut cpu, opcode_byte, restore_each_tstate);
    assert_eq!(cpu.architectural_state().q, Some(0));
    assert_eq!(cpu.architectural_state().q_previous, previous_q);

    let mut elapsed_tstates = 8_u32;
    elapsed_tstates += complete_ed_pair_memory_read(
        &mut cpu,
        second_m1_id + 1,
        hl,
        value,
        wait_cycles,
        restore_each_tstate,
    );
    assert_eq!(cpu.registers().hl, hl);
    assert_eq!(cpu.registers().bc, bc);
    assert_eq!(cpu.registers().a, accumulator);
    assert_eq!(cpu.architectural_state().f, flags);
    assert_eq!(cpu.architectural_state().q, Some(0));
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: opcode_byte,
            phase: InternalTStatePhase::T12,
        }
    );

    for (remaining, phase) in [
        (5, InternalTStatePhase::T12),
        (4, InternalTStatePhase::T13),
        (3, InternalTStatePhase::T14),
        (2, InternalTStatePhase::T15),
        (1, InternalTStatePhase::T16),
    ] {
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: opcode_byte,
                phase,
            }
        );
        assert_eq!(
            super::ed_block_compare_phase(
                super::EdBlockCompareInternalStage::CompareTail,
                remaining,
            ),
            Some(phase)
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        if remaining > 1 {
            assert_eq!(cpu.registers().hl, hl);
            assert_eq!(cpu.registers().bc, bc);
            assert_eq!(cpu.registers().a, accumulator);
            assert_eq!(cpu.architectural_state().f, flags);
            assert_eq!(cpu.architectural_state().q, Some(0));
        }
    }

    let direction = if matches!(opcode_byte, 0xA9 | 0xB9) {
        -1_i16
    } else {
        1_i16
    };
    let next_hl = hl.wrapping_add_signed(direction);
    let next_bc = bc.wrapping_sub(1);
    assert_eq!(cpu.registers().hl, next_hl);
    assert_eq!(cpu.registers().bc, next_bc);
    assert_eq!(cpu.registers().a, accumulator);
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert_eq!(cpu.architectural_state().q, Some(expected_flags));
    assert_eq!(cpu.architectural_state().q_previous, previous_q);
    assert_eq!(cpu.architectural_state().wz, expected_wz);
    assert_eq!(
        cpu.registers().pc,
        if expected_repeat { 0x4000 } else { 0x4002 }
    );

    if expected_repeat {
        for (remaining, phase) in [
            (5, InternalTStatePhase::T17),
            (4, InternalTStatePhase::T18),
            (3, InternalTStatePhase::T19),
            (2, InternalTStatePhase::T20),
            (1, InternalTStatePhase::T21),
        ] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            assert_eq!(
                super::ed_block_compare_phase(
                    super::EdBlockCompareInternalStage::RepeatInternal,
                    remaining,
                ),
                Some(phase)
            );
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        }
    }

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates)
}

#[test]
fn ed_block_compare_all_four_forms_match_v1_flags_wz_and_timing() {
    let cases = [
        // CPI equality terminates with BC=0 and preserves carry.
        EdBlockCompareTestCase {
            opcode_byte: 0xA1,
            hl: 0xFFFF,
            bc: 0x0001,
            accumulator: 0x3B,
            flags: 0x01,
            previous_wz: Some(0xFFFF),
            previous_q: Some(0x12),
            value: 0x3B,
            expected_flags: 0x43,
            expected_repeat: false,
            expected_wz: Some(0x0000),
        },
        // CPD exercises half-borrow, adjusted X/Y, and WZ decrement wrap.
        EdBlockCompareTestCase {
            opcode_byte: 0xA9,
            hl: 0x0000,
            bc: 0x0002,
            accumulator: 0x10,
            flags: 0x01,
            previous_wz: Some(0x0000),
            previous_q: Some(0x34),
            value: 0x01,
            expected_flags: 0x3F,
            expected_repeat: false,
            expected_wz: Some(0xFFFF),
        },
        // CPIR repeats on mismatch while decremented BC remains non-zero.
        EdBlockCompareTestCase {
            opcode_byte: 0xB1,
            hl: 0xC100,
            bc: 0x0002,
            accumulator: 0x50,
            flags: 0x01,
            previous_wz: Some(0x1234),
            previous_q: Some(0x56),
            value: 0x10,
            expected_flags: 0x07,
            expected_repeat: true,
            expected_wz: Some(0x4001),
        },
        // CPDR terminates on equality even when decremented BC is non-zero.
        EdBlockCompareTestCase {
            opcode_byte: 0xB9,
            hl: 0xC101,
            bc: 0x0002,
            accumulator: 0x50,
            flags: 0x01,
            previous_wz: Some(0x1234),
            previous_q: Some(0x78),
            value: 0x50,
            expected_flags: 0x47,
            expected_repeat: false,
            expected_wz: Some(0x1233),
        },
        // BC=0 wraps to FFFF; CPIR still repeats when the comparison mismatches.
        EdBlockCompareTestCase {
            opcode_byte: 0xB1,
            hl: 0xFFFF,
            bc: 0x0000,
            accumulator: 0x00,
            flags: 0x00,
            previous_wz: Some(0xAAAA),
            previous_q: Some(0x9A),
            value: 0x01,
            expected_flags: 0x96,
            expected_repeat: true,
            expected_wz: Some(0x4001),
        },
        // BC=0 wraps to FFFF, but CPDR still stops immediately on equality.
        EdBlockCompareTestCase {
            opcode_byte: 0xB9,
            hl: 0x0000,
            bc: 0x0000,
            accumulator: 0x22,
            flags: 0x01,
            previous_wz: Some(0x0000),
            previous_q: Some(0xBC),
            value: 0x22,
            expected_flags: 0x47,
            expected_repeat: false,
            expected_wz: Some(0xFFFF),
        },
        // CPIR with BC=1 and mismatch terminates because the decremented count is zero.
        EdBlockCompareTestCase {
            opcode_byte: 0xB1,
            hl: 0x7FFF,
            bc: 0x0001,
            accumulator: 0x55,
            flags: 0x00,
            previous_wz: Some(0x8000),
            previous_q: Some(0xDE),
            value: 0xAA,
            expected_flags: 0xBA,
            expected_repeat: false,
            expected_wz: Some(0x8001),
        },
        // CPDR repeats on mismatch and decrements HL with wraparound.
        EdBlockCompareTestCase {
            opcode_byte: 0xB9,
            hl: 0x0000,
            bc: 0x0002,
            accumulator: 0x80,
            flags: 0x01,
            previous_wz: Some(0x0000),
            previous_q: Some(0xEF),
            value: 0x01,
            expected_flags: 0x17,
            expected_repeat: true,
            expected_wz: Some(0x4001),
        },
    ];

    for case in cases {
        let expected_elapsed = if case.expected_repeat { 21 } else { 16 };
        let (cpu, elapsed) = run_ed_block_compare(case, 0, true);
        assert_eq!(elapsed, expected_elapsed);
        assert_eq!(cpu.architectural_state().f, case.expected_flags);
        assert_eq!(cpu.architectural_state().q, Some(case.expected_flags));
        assert_eq!(
            cpu.registers().pc,
            if case.expected_repeat { 0x4000 } else { 0x4002 }
        );
    }
}

#[test]
fn ed_block_compare_wait_snapshot_restore_and_partitioning_are_invariant() {
    for opcode_byte in [0xA1_u8, 0xA9, 0xB1, 0xB9] {
        for bc in [0x0000_u16, 0x0001, 0x0002] {
            let hl = if matches!(opcode_byte, 0xA9 | 0xB9) {
                0x0000
            } else {
                0xFFFF
            };
            let case = EdBlockCompareTestCase {
                opcode_byte,
                hl,
                bc,
                accumulator: 0x5A,
                flags: 0xD3,
                previous_wz: Some(0x9876),
                previous_q: Some(0x34),
                value: 0xC7,
                expected_flags: 0,
                expected_repeat: false,
                expected_wz: None,
            };
            let (next_hl, next_bc, result_flags, repeat, result_wz) =
                super::ed_block_compare_result(super::EdBlockCompareOperands {
                    opcode: opcode_byte,
                    instruction_address: 0x4000,
                    original_hl: hl,
                    original_bc: bc,
                    accumulator: case.accumulator,
                    value: case.value,
                    previous_flags: case.flags,
                    previous_wz: case.previous_wz,
                })
                .unwrap();
            let case = EdBlockCompareTestCase {
                expected_flags: result_flags,
                expected_repeat: repeat,
                expected_wz: result_wz,
                ..case
            };
            let continuous = run_ed_block_compare(case, 1, false);
            let partitioned = run_ed_block_compare(case, 1, true);
            assert_eq!(continuous.0.registers().hl, next_hl);
            assert_eq!(continuous.0.registers().bc, next_bc);
            assert_eq!(continuous.1, if repeat { 22 } else { 17 });
            assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
            assert_eq!(continuous.1, partitioned.1);
        }
    }
}

#[test]
fn ed_block_compare_snapshots_reject_mutated_read_and_internal_state() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x50,
        hl: 0xFFFF,
        bc: 0x0002,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xA5;
    architectural_state.wz = Some(0x1234);
    architectural_state.q = Some(0x56);
    let mut cpu = Z80::new_with_architectural_state(registers, architectural_state);
    let second_m1_id = complete_ed_pair_prefix(&mut cpu, 0xB1, false);

    let valid_read = cpu.snapshot();
    assert_eq!(Z80::restore(valid_read).unwrap().snapshot(), valid_read);
    let mut invalid_read = valid_read;
    let super::Z80ExecutionSnapshot::MemoryRead(mut read) = invalid_read.execution else {
        panic!("expected ED block-compare memory read");
    };
    let super::MemoryReadPurpose::EdBlockCompare { original_bc, .. } = read.purpose else {
        panic!("expected ED block-compare read purpose");
    };
    read.purpose = super::MemoryReadPurpose::EdBlockCompare {
        instruction_address: 0x4000,
        opcode: 0xB1,
        original_hl: 0xFFFF,
        original_bc: original_bc.wrapping_add(1),
        original_a: 0x50,
        previous_flags: 0xA5,
        previous_q: Some(0x56),
        previous_wz: Some(0x1234),
        second_m1_transaction_id: second_m1_id,
        refresh_after_m1: 0x82,
    };
    invalid_read.execution = super::Z80ExecutionSnapshot::MemoryRead(read);
    assert_eq!(Z80::restore(invalid_read), Err(Z80Error::InvalidSnapshot));

    complete_ed_pair_memory_read(&mut cpu, second_m1_id + 1, 0xFFFF, 0x10, 0, false);
    let valid_internal = cpu.snapshot();
    assert_eq!(
        Z80::restore(valid_internal).unwrap().snapshot(),
        valid_internal
    );
    let mut invalid_internal = valid_internal;
    let super::Z80ExecutionSnapshot::EdBlockCompareInternal(mut internal) =
        invalid_internal.execution
    else {
        panic!("expected ED block-compare internal continuation");
    };
    internal.next_bc ^= 1;
    invalid_internal.execution = super::Z80ExecutionSnapshot::EdBlockCompareInternal(internal);
    assert_eq!(
        Z80::restore(invalid_internal),
        Err(Z80Error::InvalidSnapshot)
    );

    for _ in 0..5 {
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
    }
    let valid_repeat = cpu.snapshot();
    let super::Z80ExecutionSnapshot::EdBlockCompareInternal(mut repeat) = valid_repeat.execution
    else {
        panic!("expected ED block-compare repeat continuation");
    };
    repeat.remaining_tstates = 0;
    let mut invalid_repeat = valid_repeat;
    invalid_repeat.execution = super::Z80ExecutionSnapshot::EdBlockCompareInternal(repeat);
    assert_eq!(Z80::restore(invalid_repeat), Err(Z80Error::InvalidSnapshot));
}

fn ed_block_io_read_wait_for(
    transaction_id: u64,
    port_address: u16,
    sample_id: u32,
    asserted: bool,
) -> Z80TStateInput {
    let transaction_key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::io_read_authorized(
        transaction_key,
        port_address,
        io_read_authorization(
            transaction_key.owner,
            transaction_key.generation,
            port_address,
        ),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        if index == 1 {
            ledger.record_automatic_tw(transaction_key, 0).unwrap();
        }
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == 0 {
                        false
                    } else if index == sample_id {
                        asserted
                    } else {
                        true
                    },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        ..Z80TStateInput::default()
    }
}

fn ed_block_io_read_sample_for(
    transaction_id: u64,
    port_address: u16,
    value: u8,
    wait_tstates: u8,
) -> Z80TStateInput {
    let transaction_key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::io_read_authorized(
        transaction_key,
        port_address,
        io_read_authorization(
            transaction_key.owner,
            transaction_key.generation,
            port_address,
        ),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    ledger
        .record_wait_sample(
            transaction_key,
            0,
            WaitSource::Fixture,
            WaitBoundary::T2Falling,
            false,
        )
        .unwrap();
    ledger.record_automatic_tw(transaction_key, 0).unwrap();
    for index in 1..=u32::from(wait_tstates) + 1 {
        ledger
            .record_wait_sample(
                transaction_key,
                index,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                index <= u32::from(wait_tstates),
            )
            .unwrap();
    }
    let sample = ledger
        .sample(
            transaction_key,
            0,
            BusBoundary::IoReadT3Inference,
            u64::from(value),
        )
        .unwrap();
    Z80TStateInput {
        io_sample: Some(sample),
        ..Z80TStateInput::default()
    }
}

fn ed_block_io_write_wait_for(
    transaction_id: u64,
    port_address: u16,
    data: u8,
    sample_id: u32,
    asserted: bool,
) -> Z80TStateInput {
    let transaction_key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::io_write(
        transaction_key,
        port_address,
        data,
        io_write_plan_for(port_address),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        if index == 1 {
            ledger.record_automatic_tw(transaction_key, 0).unwrap();
        }
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == 0 {
                        false
                    } else if index == sample_id {
                        asserted
                    } else {
                        true
                    },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        ..Z80TStateInput::default()
    }
}

fn ed_block_io_write_commit_for(
    transaction_id: u64,
    port_address: u16,
    data: u8,
    wait_tstates: u8,
    effect_id: u64,
) -> Z80TStateInput {
    let transaction_key = io_key(transaction_id);
    let plan = io_write_plan_for(port_address);
    let descriptor =
        TransactionDescriptor::io_write(transaction_key, port_address, data, plan).unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    ledger
        .record_wait_sample(
            transaction_key,
            0,
            WaitSource::Fixture,
            WaitBoundary::T2Falling,
            false,
        )
        .unwrap();
    ledger.record_automatic_tw(transaction_key, 0).unwrap();
    for index in 1..=u32::from(wait_tstates) + 1 {
        ledger
            .record_wait_sample(
                transaction_key,
                index,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                index <= u32::from(wait_tstates),
            )
            .unwrap();
    }
    let receipt = ledger
        .commit_with(transaction_key, 0, plan.boundary, effect_id, || {
            Ok::<(), ()>(())
        })
        .unwrap();
    Z80TStateInput {
        io_commit: Some(receipt),
        ..Z80TStateInput::default()
    }
}

fn complete_ed_block_io_read_cycle(
    cpu: &mut Z80,
    transaction_id: u64,
    port_address: u16,
    value: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    let Z80Action::IoRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-read T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.port_address, port_address);
    assert_eq!(t1.phase, IoCyclePhase::T1);
    cpu.complete_io_read_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::IoRead(t2) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-read T2");
    };
    assert_eq!(t2.phase, IoCyclePhase::T2);
    cpu.complete_io_read_tstate(ed_block_io_read_wait_for(
        transaction_id,
        port_address,
        0,
        false,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::IoRead(tw) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-read automatic wait state");
    };
    assert_eq!(tw.phase, IoCyclePhase::TwAutomatic);
    cpu.complete_io_read_tstate(ed_block_io_read_wait_for(
        transaction_id,
        port_address,
        1,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    for wait_index in 1..=wait_tstates {
        let Z80Action::IoRead(tw) = cpu.next_action().unwrap() else {
            panic!("expected ED block I/O port-read external wait state");
        };
        assert_eq!(tw.phase, IoCyclePhase::TwExternal);
        cpu.complete_io_read_tstate(ed_block_io_read_wait_for(
            transaction_id,
            port_address,
            u32::from(wait_index) + 1,
            wait_index < wait_tstates,
        ))
        .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }

    let Z80Action::IoRead(t3) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-read T3");
    };
    assert_eq!(t3.phase, IoCyclePhase::T3);
    cpu.complete_io_read_tstate(ed_block_io_read_sample_for(
        transaction_id,
        port_address,
        value,
        wait_tstates,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    4 + u32::from(wait_tstates)
}

fn complete_ed_block_io_write_cycle(
    cpu: &mut Z80,
    transaction_id: u64,
    port_address: u16,
    value: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    let Z80Action::IoWrite(t1) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-write T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.port_address, port_address);
    assert_eq!(t1.data, value);
    assert_eq!(t1.phase, IoCyclePhase::T1);
    cpu.complete_io_write_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::IoWrite(t2) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-write T2");
    };
    assert_eq!(t2.phase, IoCyclePhase::T2);
    cpu.complete_io_write_tstate(ed_block_io_write_wait_for(
        transaction_id,
        port_address,
        value,
        0,
        false,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::IoWrite(tw) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-write automatic wait state");
    };
    assert_eq!(tw.phase, IoCyclePhase::TwAutomatic);
    cpu.complete_io_write_tstate(ed_block_io_write_wait_for(
        transaction_id,
        port_address,
        value,
        1,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    for wait_index in 1..=wait_tstates {
        let Z80Action::IoWrite(tw) = cpu.next_action().unwrap() else {
            panic!("expected ED block I/O port-write external wait state");
        };
        assert_eq!(tw.phase, IoCyclePhase::TwExternal);
        cpu.complete_io_write_tstate(ed_block_io_write_wait_for(
            transaction_id,
            port_address,
            value,
            u32::from(wait_index) + 1,
            wait_index < wait_tstates,
        ))
        .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }

    let Z80Action::IoWrite(t3) = cpu.next_action().unwrap() else {
        panic!("expected ED block I/O port-write T3");
    };
    assert_eq!(t3.phase, IoCyclePhase::T3);
    cpu.complete_io_write_tstate(ed_block_io_write_commit_for(
        transaction_id,
        port_address,
        value,
        wait_tstates,
        (u64::from(port_address) << 8) | u64::from(value),
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    4 + u32::from(wait_tstates)
}

#[derive(Debug, Clone, Copy)]
struct EdBlockIoTestCase {
    opcode_byte: u8,
    bc: u16,
    hl: u16,
    accumulator: u8,
    flags: u8,
    previous_wz: Option<u16>,
    previous_q: Option<u8>,
    value: u8,
    expected_flags: u8,
    expected_repeat: bool,
    expected_wz: u16,
}

fn complete_ed_block_io_prefix(cpu: &mut Z80, opcode_byte: u8, restore_each_tstate: bool) -> u64 {
    let prefix_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(io_wait(prefix_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(opcode_io(prefix_id, 0xED)).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let second_m1_id = prefix_id + 1;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(opcode_io(second_m1_id, opcode_byte))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    second_m1_id
}

fn ed_block_io_memory_write_wait(
    transaction_id: u64,
    address: u16,
    data: u8,
    sample_id: u32,
    asserted: bool,
) -> Z80TStateInput {
    let transaction_key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::memory_write(transaction_key, address, data).unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        observation = Some(
            ledger
                .record_wait_sample(
                    transaction_key,
                    index,
                    WaitSource::Fixture,
                    if index == 0 {
                        WaitBoundary::T2Falling
                    } else {
                        WaitBoundary::TwFalling
                    },
                    if index == sample_id { asserted } else { true },
                )
                .unwrap(),
        );
    }
    Z80TStateInput {
        wait_observation: observation,
        ..Z80TStateInput::default()
    }
}

fn ed_block_io_memory_write_receipt(transaction_id: u64, address: u16, data: u8) -> Z80TStateInput {
    let transaction_key = io_key(transaction_id);
    let descriptor = TransactionDescriptor::memory_write(transaction_key, address, data).unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();
    let receipt = ledger
        .commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            (u64::from(address) << 8) | u64::from(data),
            || Ok::<(), ()>(()),
        )
        .unwrap();
    Z80TStateInput {
        memory_commit: Some(receipt),
        ..Z80TStateInput::default()
    }
}

fn complete_ed_block_io_memory_read(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected ED block-I/O memory-read T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.address, address);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::MemoryRead(t2) = cpu.next_action().unwrap() else {
        panic!("expected ED block-I/O memory-read T2");
    };
    assert_eq!(t2.phase, MemoryReadPhase::T2);
    cpu.complete_memory_read_tstate(io_wait(
        transaction_id,
        0,
        WaitBoundary::T2Falling,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    if wait_tstates != 0 {
        let Z80Action::MemoryRead(tw) = cpu.next_action().unwrap() else {
            panic!("expected ED block-I/O memory-read WAIT");
        };
        assert_eq!(tw.phase, MemoryReadPhase::Wait);
        cpu.complete_memory_read_tstate(io_wait(transaction_id, 1, WaitBoundary::TwFalling, false))
            .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }

    let Z80Action::MemoryRead(t3) = cpu.next_action().unwrap() else {
        panic!("expected ED block-I/O memory-read T3");
    };
    assert_eq!(t3.phase, MemoryReadPhase::T3);
    cpu.complete_memory_read_tstate(memory_io(transaction_id, data))
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    3 + u32::from(wait_tstates)
}

fn complete_ed_block_io_memory_write(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
    restore_each_tstate: bool,
) -> u32 {
    let Z80Action::MemoryWrite(t1) = cpu.next_action().unwrap() else {
        panic!("expected ED block-I/O memory-write T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.address, address);
    assert_eq!(t1.data, data);
    cpu.complete_memory_write_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    let Z80Action::MemoryWrite(t2) = cpu.next_action().unwrap() else {
        panic!("expected ED block-I/O memory-write T2");
    };
    assert_eq!(t2.phase, MemoryWritePhase::T2);
    cpu.complete_memory_write_tstate(ed_block_io_memory_write_wait(
        transaction_id,
        address,
        data,
        0,
        wait_tstates != 0,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);

    if wait_tstates != 0 {
        let Z80Action::MemoryWrite(tw) = cpu.next_action().unwrap() else {
            panic!("expected ED block-I/O memory-write WAIT");
        };
        assert_eq!(tw.phase, MemoryWritePhase::Wait);
        cpu.complete_memory_write_tstate(ed_block_io_memory_write_wait(
            transaction_id,
            address,
            data,
            1,
            false,
        ))
        .unwrap();
        maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    }

    let Z80Action::MemoryWrite(t3) = cpu.next_action().unwrap() else {
        panic!("expected ED block-I/O memory-write T3");
    };
    assert_eq!(t3.phase, MemoryWritePhase::T3);
    cpu.complete_memory_write_tstate(ed_block_io_memory_write_receipt(
        transaction_id,
        address,
        data,
    ))
    .unwrap();
    maybe_restore_ed_pair_cpu(cpu, restore_each_tstate);
    3 + u32::from(wait_tstates)
}

fn run_ed_block_io(
    case: EdBlockIoTestCase,
    wait_tstates: [u8; 2],
    restore_each_tstate: bool,
) -> (Z80, u32) {
    let EdBlockIoTestCase {
        opcode_byte,
        bc,
        hl,
        accumulator,
        flags,
        previous_wz,
        previous_q,
        value,
        expected_flags,
        expected_repeat,
        expected_wz,
    } = case;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        a: accumulator,
        hl,
        bc,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = flags;
    architectural_state.wz = previous_wz;
    architectural_state.q = previous_q;
    architectural_state.q_previous = Some(0xA5);
    let mut cpu =
        Z80::new_with_identity_and_architectural_state(registers, architectural_state, 1, 1);
    let second_m1_id = complete_ed_block_io_prefix(&mut cpu, opcode_byte, restore_each_tstate);

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: opcode_byte,
            phase: InternalTStatePhase::T9,
        }
    );
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
    let mut elapsed_tstates = 9_u32;

    let input = matches!(opcode_byte, 0xA2 | 0xAA | 0xB2 | 0xBA);
    let direction = if matches!(opcode_byte, 0xAA | 0xAB | 0xBA | 0xBB) {
        -1_i16
    } else {
        1_i16
    };
    let next_b = ((bc >> 8) as u8).wrapping_sub(1);
    let next_bc = (u16::from(next_b) << 8) | (bc & 0x00FF);
    let next_hl = hl.wrapping_add_signed(direction);
    let port_address = if input { bc } else { next_bc };

    assert_eq!(cpu.registers().bc, next_bc);
    assert_eq!(cpu.registers().hl, hl);
    if input {
        elapsed_tstates += complete_ed_block_io_read_cycle(
            &mut cpu,
            second_m1_id + 1,
            port_address,
            value,
            wait_tstates[0],
            restore_each_tstate,
        );
        elapsed_tstates += complete_ed_block_io_memory_write(
            &mut cpu,
            second_m1_id + 2,
            hl,
            value,
            wait_tstates[1],
            restore_each_tstate,
        );
    } else {
        elapsed_tstates += complete_ed_block_io_memory_read(
            &mut cpu,
            second_m1_id + 1,
            hl,
            value,
            wait_tstates[0],
            restore_each_tstate,
        );
        assert_eq!(cpu.registers().hl, next_hl);
        elapsed_tstates += complete_ed_block_io_write_cycle(
            &mut cpu,
            second_m1_id + 2,
            port_address,
            value,
            wait_tstates[1],
            restore_each_tstate,
        );
    }

    assert_eq!(cpu.registers().hl, next_hl);
    assert_eq!(cpu.registers().bc, next_bc);
    assert_eq!(cpu.registers().a, accumulator);
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert_eq!(cpu.architectural_state().q, Some(expected_flags));
    assert_eq!(cpu.architectural_state().q_previous, previous_q);
    assert_eq!(cpu.architectural_state().wz, Some(expected_wz));
    assert_eq!(
        cpu.registers().pc,
        if expected_repeat { 0x4000 } else { 0x4002 }
    );

    if expected_repeat {
        for (remaining, phase) in [
            (5, InternalTStatePhase::T17),
            (4, InternalTStatePhase::T18),
            (3, InternalTStatePhase::T19),
            (2, InternalTStatePhase::T20),
            (1, InternalTStatePhase::T21),
        ] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;
            maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
            assert_eq!(super::ed_block_io_repeat_phase(remaining), Some(phase));
        }
    }

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary {
            opcode: opcode_byte
        }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
    (cpu, elapsed_tstates)
}

fn ed_block_io_cases() -> [EdBlockIoTestCase; 8] {
    [
        EdBlockIoTestCase {
            opcode_byte: 0xA2,
            bc: 0x01FF,
            hl: 0x12FF,
            accumulator: 0x37,
            flags: 0xA5,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0x12),
            value: 0xFF,
            expected_flags: 0x42,
            expected_repeat: false,
            expected_wz: 0x0200,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xAA,
            bc: 0x0200,
            hl: 0x1200,
            accumulator: 0x48,
            flags: 0x5A,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0x34),
            value: 0x02,
            expected_flags: 0x15,
            expected_repeat: false,
            expected_wz: 0x01FF,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xB2,
            bc: 0x02FE,
            hl: 0x1200,
            accumulator: 0x59,
            flags: 0xA5,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0x56),
            value: 0x81,
            expected_flags: 0x03,
            expected_repeat: true,
            expected_wz: 0x4001,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xBA,
            bc: 0x0201,
            hl: 0x1200,
            accumulator: 0x6A,
            flags: 0x5A,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0x78),
            value: 0x7F,
            expected_flags: 0x00,
            expected_repeat: true,
            expected_wz: 0x4001,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xA3,
            bc: 0x0200,
            hl: 0x12FE,
            accumulator: 0x7B,
            flags: 0xA5,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0x9A),
            value: 0x01,
            expected_flags: 0x11,
            expected_repeat: false,
            expected_wz: 0x0101,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xAB,
            bc: 0x0100,
            hl: 0x1200,
            accumulator: 0x8C,
            flags: 0x5A,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0xBC),
            value: 0x81,
            expected_flags: 0x57,
            expected_repeat: false,
            expected_wz: 0xFFFF,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xB3,
            bc: 0x0200,
            hl: 0x12FE,
            accumulator: 0x9D,
            flags: 0xA5,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0xDE),
            value: 0x80,
            expected_flags: 0x07,
            expected_repeat: true,
            expected_wz: 0x4001,
        },
        EdBlockIoTestCase {
            opcode_byte: 0xBB,
            bc: 0x0200,
            hl: 0x1200,
            accumulator: 0xAE,
            flags: 0x5A,
            previous_wz: Some(0xBEEF),
            previous_q: Some(0xEF),
            value: 0x7F,
            expected_flags: 0x05,
            expected_repeat: true,
            expected_wz: 0x4001,
        },
    ]
}

#[test]
fn ed_block_io_all_eight_forms_match_v1_flags_ports_wz_and_timing() {
    for case in ed_block_io_cases() {
        let expected_elapsed = if case.expected_repeat { 21 } else { 16 };
        let (cpu, elapsed) = run_ed_block_io(case, [0, 0], true);
        assert_eq!(elapsed, expected_elapsed);
        assert_eq!(cpu.architectural_state().f, case.expected_flags);
        assert_eq!(cpu.architectural_state().q, Some(case.expected_flags));
        assert_eq!(
            cpu.registers().pc,
            if case.expected_repeat { 0x4000 } else { 0x4002 }
        );
    }
}

#[test]
fn ed_block_io_repeat_termination_and_counter_wrap_match_v1() {
    let cases = [
        // INIR stops when B decrements from one to zero; HL wraps upward.
        EdBlockIoTestCase {
            opcode_byte: 0xB2,
            bc: 0x0100,
            hl: 0xFFFF,
            accumulator: 0x31,
            flags: 0xA5,
            previous_wz: Some(0x1234),
            previous_q: Some(0x21),
            value: 0x80,
            expected_flags: 0x42,
            expected_repeat: false,
            expected_wz: 0x0101,
        },
        // OTIR wraps B from zero to FF and therefore continues repeating.
        EdBlockIoTestCase {
            opcode_byte: 0xB3,
            bc: 0x0000,
            hl: 0x0000,
            accumulator: 0x42,
            flags: 0x5A,
            previous_wz: Some(0x2345),
            previous_q: Some(0x43),
            value: 0x80,
            expected_flags: 0x86,
            expected_repeat: true,
            expected_wz: 0x4001,
        },
        // OTDR wraps B and HL downward; carry-dependent H/PV adjustments are retained.
        EdBlockIoTestCase {
            opcode_byte: 0xBB,
            bc: 0x0000,
            hl: 0x0000,
            accumulator: 0x53,
            flags: 0xA5,
            previous_wz: Some(0x3456),
            previous_q: Some(0x65),
            value: 0x7F,
            expected_flags: 0x95,
            expected_repeat: true,
            expected_wz: 0x4001,
        },
    ];

    for case in cases {
        let expected_elapsed = if case.expected_repeat { 21 } else { 16 };
        let (cpu, elapsed) = run_ed_block_io(case, [0, 0], true);
        assert_eq!(elapsed, expected_elapsed);
        assert_eq!(cpu.architectural_state().f, case.expected_flags);
        assert_eq!(cpu.architectural_state().wz, Some(case.expected_wz));
        assert_eq!(
            cpu.registers().pc,
            if case.expected_repeat { 0x4000 } else { 0x4002 }
        );
    }
}

#[test]
fn ed_block_io_wait_snapshot_restore_and_partitioning_are_invariant() {
    for case in ed_block_io_cases() {
        let continuous = run_ed_block_io(case, [1, 1], false);
        let partitioned = run_ed_block_io(case, [1, 1], true);
        assert_eq!(continuous.1, if case.expected_repeat { 23 } else { 18 });
        assert_eq!(continuous.1, partitioned.1);
        assert_eq!(continuous.0.snapshot(), partitioned.0.snapshot());
    }
}

#[test]
fn ed_block_io_snapshots_reject_mutated_port_and_transfer_payloads() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x50,
        hl: 0x1234,
        bc: 0x0201,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xA5;
    architectural_state.wz = Some(0x4321);
    architectural_state.q = Some(0x56);

    let mut input_cpu =
        Z80::new_with_identity_and_architectural_state(registers, architectural_state, 1, 1);
    let input_second_m1 = complete_ed_block_io_prefix(&mut input_cpu, 0xA2, false);
    input_cpu
        .complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let valid_io_read = input_cpu.snapshot();
    let Z80ExecutionSnapshot::IoRead(mut io_read) = valid_io_read.execution else {
        panic!("expected ED block I/O input port-read state");
    };
    io_read.port_address ^= 1;
    let mut invalid_io_read = valid_io_read;
    invalid_io_read.execution = Z80ExecutionSnapshot::IoRead(io_read);
    assert_eq!(
        Z80::restore(invalid_io_read),
        Err(Z80Error::InvalidSnapshot)
    );

    complete_ed_block_io_read_cycle(&mut input_cpu, input_second_m1 + 1, 0x0201, 0x33, 0, false);
    let valid_memory_write = input_cpu.snapshot();
    let Z80ExecutionSnapshot::MemoryWrite(mut memory_write) = valid_memory_write.execution else {
        panic!("expected ED block I/O input memory-write state");
    };
    memory_write.data ^= 1;
    let mut invalid_memory_write = valid_memory_write;
    invalid_memory_write.execution = Z80ExecutionSnapshot::MemoryWrite(memory_write);
    assert_eq!(
        Z80::restore(invalid_memory_write),
        Err(Z80Error::InvalidSnapshot)
    );

    let mut output_cpu =
        Z80::new_with_identity_and_architectural_state(registers, architectural_state, 1, 1);
    let output_second_m1 = complete_ed_block_io_prefix(&mut output_cpu, 0xA3, false);
    output_cpu
        .complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    complete_ed_block_io_memory_read(
        &mut output_cpu,
        output_second_m1 + 1,
        0x1234,
        0x33,
        0,
        false,
    );
    let valid_io_write = output_cpu.snapshot();
    let Z80ExecutionSnapshot::IoWrite(mut io_write) = valid_io_write.execution else {
        panic!("expected ED block I/O output port-write state");
    };
    io_write.port_address ^= 1;
    let mut invalid_io_write = valid_io_write;
    invalid_io_write.execution = Z80ExecutionSnapshot::IoWrite(io_write);
    assert_eq!(
        Z80::restore(invalid_io_write),
        Err(Z80Error::InvalidSnapshot)
    );
}

#[test]
fn ed_block_io_snapshots_reject_mutated_initial_and_repeat_states() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x50,
        hl: 0x12FE,
        bc: 0x0200,
        ..Z80Registers::default()
    };
    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xA5;
    architectural_state.wz = Some(0x1234);
    architectural_state.q = Some(0x56);
    let mut cpu =
        Z80::new_with_identity_and_architectural_state(registers, architectural_state, 1, 1);
    let second_m1_id = complete_ed_block_io_prefix(&mut cpu, 0xB3, false);

    let valid_initial = cpu.snapshot();
    assert_eq!(
        Z80::restore(valid_initial).unwrap().snapshot(),
        valid_initial
    );
    let mut invalid_initial = valid_initial;
    let Z80ExecutionSnapshot::EdBlockIoInitialInternal(mut initial) = invalid_initial.execution
    else {
        panic!("expected ED block I/O initial internal state");
    };
    initial.context.port_address ^= 1;
    invalid_initial.execution = Z80ExecutionSnapshot::EdBlockIoInitialInternal(initial);
    assert_eq!(
        Z80::restore(invalid_initial),
        Err(Z80Error::InvalidSnapshot)
    );

    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    complete_ed_block_io_memory_read(&mut cpu, second_m1_id + 1, 0x12FE, 0x80, 0, false);
    complete_ed_block_io_write_cycle(&mut cpu, second_m1_id + 2, 0x0100, 0x80, 0, false);
    let valid_repeat = cpu.snapshot();
    let Z80ExecutionSnapshot::EdBlockIoRepeatInternal(mut repeat) = valid_repeat.execution else {
        panic!("expected ED block I/O repeat internal state");
    };
    repeat.remaining_tstates = 0;
    let mut invalid_repeat = valid_repeat;
    invalid_repeat.execution = Z80ExecutionSnapshot::EdBlockIoRepeatInternal(repeat);
    assert_eq!(Z80::restore(invalid_repeat), Err(Z80Error::InvalidSnapshot));
}

#[test]
fn dd_fd_jp_index_register_uses_last_prefix_and_preserves_instruction_boundary() {
    for (prefixes, ix, iy, expected, selected_prefix) in [
        (&[0xDD][..], 0x1234, 0xABCD, 0x1234, M1Prefix::IndexIx),
        (&[0xFD][..], 0x1234, 0xABCD, 0xABCD, M1Prefix::IndexIy),
        (&[0xDD, 0xFD][..], 0x1234, 0xABCD, 0xABCD, M1Prefix::IndexIy),
        (&[0xFD, 0xDD][..], 0x1234, 0xABCD, 0x1234, M1Prefix::IndexIx),
    ] {
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.ix = ix;
        arch.iy = iy;
        let mut cpu = Z80::new_with_architectural_state(Z80Registers::default(), arch);
        let mut id = cpu.begin_instruction().unwrap();

        for (index, prefix) in prefixes.iter().copied().enumerate() {
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(id, prefix)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            let pending = cpu.snapshot();
            let Z80ExecutionSnapshot::M1(next) = pending.execution else {
                panic!("prefix must leave a resumable M1 fetch");
            };
            if index + 1 != prefixes.len() {
                assert_eq!(next.address, (index as u16) + 1);
            }
            id = next.transaction_id;
        }

        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(id, 0xE9)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        assert_eq!(cpu.registers().pc, expected);
        assert!(matches!(
            cpu.snapshot().execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix,
                opcode: 0xE9
            } if prefix == selected_prefix
        ));
        let boundary_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(boundary_snapshot).unwrap().snapshot(),
            boundary_snapshot
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xE9));
    }
}

fn complete_index_prefixed_instruction(cpu: &mut Z80, prefix: u8, terminal_opcode: u8) -> u64 {
    let first_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first_id, prefix)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let second_id = match cpu.snapshot().execution {
        Z80ExecutionSnapshot::M1(state) => state.transaction_id,
        other => panic!("expected terminal index-opcode M1, got {other:?}"),
    };
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(second_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second_id, terminal_opcode))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    second_id
}

#[test]
fn dd_fd_ld_ix_iy_immediate_reads_both_bytes_and_restores_every_boundary() {
    for (prefix, initial, expected, use_ix, low, high) in [
        (0xDD, 0xAAAA, 0x1234, true, 0x34, 0x12),
        (0xFD, 0x5555, 0xFEDC, false, 0xDC, 0xFE),
    ] {
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.ix = if use_ix { initial } else { 0x1111 };
        arch.iy = if use_ix { 0x2222 } else { initial };
        arch.f = 0xD7;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x7000,
                r: 0x80,
                ..Z80Registers::default()
            },
            arch,
        );
        complete_index_prefixed_instruction(&mut cpu, prefix, 0x21);

        let initial_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(initial_snapshot).unwrap().snapshot(),
            initial_snapshot
        );
        let low_id = match initial_snapshot.execution {
            Z80ExecutionSnapshot::MemoryRead(state) => state.transaction_id,
            other => panic!("expected low immediate read, got {other:?}"),
        };

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        let t1_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(t1_snapshot).unwrap().snapshot(), t1_snapshot);
        cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        let t2_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(t2_snapshot).unwrap().snapshot(), t2_snapshot);
        cpu.complete_memory_read_tstate(memory(low_id, low))
            .unwrap();

        let high_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_snapshot).unwrap().snapshot(),
            high_snapshot
        );
        let high_id = match high_snapshot.execution {
            Z80ExecutionSnapshot::MemoryRead(state) => state.transaction_id,
            other => panic!("expected high immediate read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        let high_t1_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_t1_snapshot).unwrap().snapshot(),
            high_t1_snapshot
        );
        cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        let high_t2_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_t2_snapshot).unwrap().snapshot(),
            high_t2_snapshot
        );
        cpu.complete_memory_read_tstate(memory(high_id, high))
            .unwrap();

        let state = cpu.architectural_state();
        assert_eq!(if use_ix { state.ix } else { state.iy }, expected);
        assert_eq!(
            if use_ix { state.iy } else { state.ix },
            if use_ix { 0x2222 } else { 0x1111 }
        );
        assert_eq!(state.f, 0xD7);
        assert_eq!(cpu.registers().pc, 0x7004);
        assert_eq!(cpu.registers().r, 0x82);
        assert!(
            matches!(
                cpu.snapshot().execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix: M1Prefix::IndexIx, opcode: 0x21 }
                    if use_ix
            ) || matches!(
                cpu.snapshot().execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix: M1Prefix::IndexIy, opcode: 0x21 }
                    if !use_ix
            )
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x21));
    }
}

#[test]
fn dd_fd_inc_dec_ix_iy_use_two_internal_tstates_and_preserve_flags() {
    for (prefix, opcode_byte, initial, expected, use_ix) in [
        (0xDD, 0x23, 0xFFFF, 0x0000, true),
        (0xDD, 0x2B, 0x0000, 0xFFFF, true),
        (0xFD, 0x23, 0x7FFF, 0x8000, false),
        (0xFD, 0x2B, 0x8000, 0x7FFF, false),
    ] {
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.f = 0xD7;
        if use_ix {
            arch.ix = initial;
        } else {
            arch.iy = initial;
        }
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                ..Z80Registers::default()
            },
            arch,
        );
        complete_index_prefixed_instruction(&mut cpu, prefix, opcode_byte);

        for phase in [InternalTStatePhase::T9, InternalTStatePhase::T10] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            let mut invalid = snapshot;
            let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid.execution else {
                panic!("expected resumable internal-state snapshot");
            };
            state.result ^= 1;
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
        }

        let state = cpu.architectural_state();
        assert_eq!(if use_ix { state.ix } else { state.iy }, expected);
        assert_eq!(state.f, 0xD7);
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(cpu.registers().r, 0x82);
        assert!(
            matches!(
                cpu.snapshot().execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix: M1Prefix::IndexIx, opcode }
                    if use_ix && opcode == opcode_byte
            ) || matches!(
                cpu.snapshot().execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix: M1Prefix::IndexIy, opcode }
                    if !use_ix && opcode == opcode_byte
            )
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn dd_fd_add_ix_iy_register_pairs_use_seven_internal_tstates_and_snapshot() {
    for (
        prefix,
        opcode_byte,
        initial,
        source_pair,
        source_value,
        expected,
        use_ix,
        source_is_index,
    ) in [
        (
            0xDD,
            0x09,
            0x0FFF,
            super::Z80RegisterPair::BC,
            0x0001,
            0x1000,
            true,
            false,
        ),
        (
            0xDD,
            0x29,
            0x8000,
            super::Z80RegisterPair::HL,
            0x8000,
            0x0000,
            true,
            true,
        ),
        (
            0xFD,
            0x19,
            0xFFFF,
            super::Z80RegisterPair::DE,
            0x0001,
            0x0000,
            false,
            false,
        ),
        (
            0xFD,
            0x39,
            0x1234,
            super::Z80RegisterPair::SP,
            0x0100,
            0x1334,
            false,
            false,
        ),
        (
            0xFD,
            0x29,
            0x7FFF,
            super::Z80RegisterPair::HL,
            0x7FFF,
            0xFFFE,
            false,
            true,
        ),
    ] {
        let mut registers = Z80Registers {
            pc: 0x5000,
            r: 0x80,
            ..Z80Registers::default()
        };
        if !source_is_index {
            registers.write_register_pair(source_pair, source_value);
        }
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.f = 0xA5;
        if use_ix {
            arch.ix = initial;
        } else {
            arch.iy = initial;
        }
        let expected_flags = super::add_hl_flags(0xA5, initial, source_value);
        let mut cpu = Z80::new_with_architectural_state(registers, arch);
        complete_index_prefixed_instruction(&mut cpu, prefix, opcode_byte);

        for phase in [
            InternalTStatePhase::T9,
            InternalTStatePhase::T10,
            InternalTStatePhase::T11,
            InternalTStatePhase::T12,
            InternalTStatePhase::T13,
            InternalTStatePhase::T14,
            InternalTStatePhase::T15,
        ] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase,
                }
            );
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            let mut invalid = snapshot;
            let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid.execution else {
                panic!("expected resumable internal-state snapshot");
            };
            state.result ^= 1;
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            if phase != InternalTStatePhase::T15 {
                assert_eq!(cpu.architectural_state().wz, None);
            }
        }

        let state = cpu.architectural_state();
        assert_eq!(if use_ix { state.ix } else { state.iy }, expected);
        assert_eq!(state.wz, Some(initial.wrapping_add(1)));
        assert_eq!(state.f, expected_flags);
        assert_eq!(cpu.registers().pc, 0x5002);
        assert_eq!(cpu.registers().r, 0x82);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }
}

#[test]
fn dd_fd_ld_sp_ix_iy_uses_two_internal_tstates_and_restores() {
    for (prefix, initial, use_ix) in [(0xDD, 0xABCD, true), (0xFD, 0x1234, false)] {
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.f = 0x5A;
        if use_ix {
            arch.ix = initial;
        } else {
            arch.iy = initial;
        }
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x6000,
                r: 0x80,
                sp: 0xEEEE,
                ..Z80Registers::default()
            },
            arch,
        );
        complete_index_prefixed_instruction(&mut cpu, prefix, 0xF9);
        for phase in [InternalTStatePhase::T9, InternalTStatePhase::T10] {
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: 0xF9,
                    phase
                }
            );
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            let mut invalid = snapshot;
            let Z80ExecutionSnapshot::LdSpHl(ref mut state) = invalid.execution else {
                panic!("expected LD SP,IX/IY snapshot");
            };
            state.original_hl ^= 1;
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
        }
        assert_eq!(cpu.registers().sp, initial);
        assert_eq!(cpu.architectural_state().f, 0x5A);
        assert_eq!(cpu.registers().pc, 0x6002);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xF9));
    }
}

struct IndexedCbE5Case<'a> {
    prefixes: &'a [u8],
    index_base: u16,
    displacement: u8,
    subopcode: u8,
    original_data: u8,
    flags: u8,
    waits: &'a [u8],
    restore_each_tstate: bool,
}

fn run_indexed_cb_e5_case(case: IndexedCbE5Case<'_>) -> (Z80, u32, u16, u8, u8, Vec<(u16, u8)>) {
    let IndexedCbE5Case {
        prefixes,
        index_base,
        displacement,
        subopcode,
        original_data,
        flags,
        waits,
        restore_each_tstate,
    } = case;
    assert!(!prefixes.is_empty());
    assert!(prefixes.iter().all(|prefix| matches!(prefix, 0xDD | 0xFD)));
    assert_eq!(waits.len(), prefixes.len() + 5);
    let last_prefix = *prefixes.last().expect("at least one DD/FD prefix");
    let prefix = if last_prefix == 0xDD {
        M1Prefix::IndexIx
    } else {
        M1Prefix::IndexIy
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = if prefix == M1Prefix::IndexIx {
        index_base
    } else {
        0x1357
    };
    arch.iy = if prefix == M1Prefix::IndexIy {
        index_base
    } else {
        0x2468
    };
    arch.f = flags;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x11,
        bc: 0x2233,
        de: 0x4455,
        hl: 0x6677,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, arch);
    let (cb_m1_transaction_id, mut elapsed) = complete_index_prefix_chain_with_waits(
        &mut cpu,
        prefixes,
        0xCB,
        &waits[..prefixes.len() + 1],
        restore_each_tstate,
    );
    let displacement_transaction_id = cb_m1_transaction_id + 1;
    let displacement_address = 0x4000_u16.wrapping_add(prefixes.len() as u16 + 1);
    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        displacement_transaction_id,
        displacement_address,
        displacement,
        waits[prefixes.len() + 1],
        restore_each_tstate,
    );
    elapsed += complete_ed_pair_memory_read(
        &mut cpu,
        displacement_transaction_id + 1,
        displacement_address.wrapping_add(1),
        subopcode,
        waits[prefixes.len() + 2],
        restore_each_tstate,
    );
    for phase in [InternalTStatePhase::T12, InternalTStatePhase::T13] {
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: subopcode,
                phase,
            })
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
        elapsed += 1;
    }

    let effective_address = index_base.wrapping_add_signed(i16::from(displacement as i8));
    elapsed += complete_ed_pair_memory_read_with_t3_completion_expectation(
        &mut cpu,
        displacement_transaction_id + 2,
        effective_address,
        original_data,
        waits[prefixes.len() + 3],
        restore_each_tstate,
        Some(false),
    );
    let Z80Action::MemoryRead(effective_read_t4) = cpu.next_action().unwrap() else {
        panic!("expected indexed-CB effective-read T4");
    };
    assert_eq!(
        effective_read_t4.transaction_id,
        displacement_transaction_id + 2
    );
    assert_eq!(effective_read_t4.address, effective_address);
    assert_eq!(effective_read_t4.phase, MemoryReadPhase::T4);
    assert!(effective_read_t4.transaction_complete);
    assert!(!effective_read_t4.data_sample && !effective_read_t4.wait_sample);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    maybe_restore_ed_pair_cpu(&mut cpu, restore_each_tstate);
    elapsed += 1;

    let (result, result_flags, writes_memory) = if subopcode >> 6 == 1 {
        let (_, result_flags) = super::apply_cb_bit_res_set(
            super::CbBitResSetOperation::Bit((subopcode >> 3) & 0x07),
            original_data,
            flags,
            (effective_address >> 8) as u8,
        );
        (original_data, result_flags, false)
    } else {
        let (result, result_flags) =
            super::cb_memory_result_and_flags(subopcode, original_data, flags)
                .expect("rotate/shift/RES/SET subopcode");
        (result, result_flags, true)
    };
    let mut writes = Vec::new();
    if writes_memory {
        elapsed += complete_ed_pair_memory_write(
            &mut cpu,
            displacement_transaction_id + 3,
            effective_address,
            result,
            waits[prefixes.len() + 4],
            restore_each_tstate,
        );
        writes.push((effective_address, result));
    } else {
        assert_eq!(
            cpu.snapshot().execution,
            Z80ExecutionSnapshot::IndexedCbInstructionBoundary {
                prefix,
                opcode: subopcode,
            }
        );
    }
    (
        cpu,
        elapsed,
        effective_address,
        result,
        result_flags,
        writes,
    )
}

fn expected_indexed_cb_e5(
    subopcode: u8,
    value: u8,
    previous_flags: u8,
    xy_source: u8,
) -> (u8, u8, bool) {
    let group = subopcode >> 6;
    let bit_or_operation = (subopcode >> 3) & 0x07;
    match group {
        0 => {
            let carry_in = previous_flags & 0x01 != 0;
            let (result, carry_out) = match bit_or_operation {
                0 => (value.rotate_left(1), value & 0x80 != 0),
                1 => (value.rotate_right(1), value & 0x01 != 0),
                2 => ((value << 1) | u8::from(carry_in), value & 0x80 != 0),
                3 => ((value >> 1) | (u8::from(carry_in) << 7), value & 0x01 != 0),
                4 => (value << 1, value & 0x80 != 0),
                5 => ((value >> 1) | (value & 0x80), value & 0x01 != 0),
                6 => ((value << 1) | 1, value & 0x80 != 0),
                _ => (value >> 1, value & 0x01 != 0),
            };
            let mut flags = result & 0x28;
            flags |= result & 0x80;
            if result == 0 {
                flags |= 0x40;
            }
            let folded = result ^ (result >> 4);
            let folded = folded ^ (folded >> 2);
            let folded = folded ^ (folded >> 1);
            if folded & 1 == 0 {
                flags |= 0x04;
            }
            if carry_out {
                flags |= 0x01;
            }
            (result, flags, true)
        }
        1 => {
            let bit_set = value & (1 << bit_or_operation) != 0;
            let mut flags = (previous_flags & 0x01) | 0x10 | (xy_source & 0x28);
            if !bit_set {
                flags |= 0x44;
            }
            if bit_or_operation == 7 && bit_set {
                flags |= 0x80;
            }
            (value, flags, false)
        }
        2 => (value & !(1 << bit_or_operation), previous_flags, true),
        _ => (value | (1 << bit_or_operation), previous_flags, true),
    }
}

#[test]
fn dd_fd_indexed_cb_e5_executes_all_512_subopcodes_with_v2_flag_policy() {
    let no_waits = [0_u8; 6];
    for prefix in [0xDD_u8, 0xFD] {
        for subopcode in 0_u8..=u8::MAX {
            let (cpu, elapsed, address, result, _flags, writes) =
                run_indexed_cb_e5_case(IndexedCbE5Case {
                    prefixes: &[prefix],
                    index_base: if prefix == 0xDD { 0x2100 } else { 0x3200 },
                    displacement: 0xFE,
                    subopcode,
                    original_data: 0x96,
                    flags: 0xA5,
                    waits: &no_waits,
                    restore_each_tstate: false,
                });
            assert_eq!(cpu.registers.pc, 0x4004, "{prefix:02X} {subopcode:02X}");
            assert_eq!(cpu.registers.r, 0x82, "{prefix:02X} {subopcode:02X}");
            assert_eq!(cpu.architectural_state.wz, Some(address));
            assert_eq!(
                cpu.architectural_state().ix,
                if prefix == 0xDD { 0x2100 } else { 0x1357 }
            );
            assert_eq!(
                cpu.architectural_state().iy,
                if prefix == 0xFD { 0x3200 } else { 0x2468 }
            );
            let (expected_result, expected_flags, writes_memory) =
                expected_indexed_cb_e5(subopcode, 0x96, 0xA5, (address >> 8) as u8);
            assert_eq!(result, expected_result, "{prefix:02X} {subopcode:02X}");
            assert_eq!(
                cpu.architectural_state.f, expected_flags,
                "{prefix:02X} {subopcode:02X}"
            );
            if writes_memory {
                assert_eq!(writes, vec![(address, expected_result)]);
                assert_eq!(elapsed, 23);
            } else {
                assert!(
                    writes.is_empty(),
                    "BIT must be read-only: {prefix:02X} {subopcode:02X}"
                );
                assert_eq!(result, 0x96);
                assert_eq!(elapsed, 20);
            }
            if let Some(destination) = super::indexed_cb_destination(subopcode) {
                assert_eq!(
                    cpu.registers().read_register8(destination),
                    expected_result,
                    "register copy: {prefix:02X} {subopcode:02X}"
                );
            }
        }
    }
}

#[test]
fn dd_fd_indexed_cb_e5_waits_snapshot_replay_and_prefix_replacement() {
    let waits = [1_u8, 2, 3, 4, 5, 6, 7];
    let no_waits = [0_u8; 7];
    for prefixes in [[0xDD_u8, 0xDD], [0xFD, 0xFD], [0xDD, 0xFD], [0xFD, 0xDD]] {
        let (continuous, elapsed, address, result, _, writes) =
            run_indexed_cb_e5_case(IndexedCbE5Case {
                prefixes: &prefixes,
                index_base: if prefixes[1] == 0xDD { 0x1000 } else { 0x2000 },
                displacement: 0xFF,
                subopcode: 0x06,
                original_data: 0x81,
                flags: 0x01,
                waits: &no_waits[..prefixes.len() + 5],
                restore_each_tstate: false,
            });
        let (restored, restored_elapsed, restored_address, restored_result, _, restored_writes) =
            run_indexed_cb_e5_case(IndexedCbE5Case {
                prefixes: &prefixes,
                index_base: if prefixes[1] == 0xDD { 0x1000 } else { 0x2000 },
                displacement: 0xFF,
                subopcode: 0x06,
                original_data: 0x81,
                flags: 0x01,
                waits: &waits[..prefixes.len() + 5],
                restore_each_tstate: true,
            });
        assert_eq!(continuous.snapshot(), restored.snapshot());
        assert_eq!(address, restored_address);
        assert_eq!(result, restored_result);
        assert_eq!(writes, restored_writes);
        assert_eq!(elapsed, 23 + 4 * (prefixes.len() as u32 - 1));
        assert_eq!(
            restored_elapsed,
            elapsed
                + waits[..prefixes.len() + 5]
                    .iter()
                    .map(|v| u32::from(*v))
                    .sum::<u32>()
        );
    }
}

#[test]
fn dd_fd_indexed_cb_e5_bit_is_read_only_and_signed_address_wraps() {
    let no_waits = [0_u8; 6];
    for (prefix, index_base, displacement, expected_address) in [
        (0xDD_u8, 0x0000_u16, 0x80_u8, 0xFF80_u16),
        (0xFD, 0xFFFF, 0x01, 0x0000),
    ] {
        let (cpu, elapsed, address, _, _, writes) = run_indexed_cb_e5_case(IndexedCbE5Case {
            prefixes: &[prefix],
            index_base,
            displacement,
            subopcode: 0x46,
            original_data: 0x80,
            flags: 0x01,
            waits: &no_waits,
            restore_each_tstate: true,
        });
        assert_eq!(address, expected_address);
        assert_eq!(cpu.registers.pc, 0x4004);
        assert_eq!(cpu.architectural_state.wz, Some(expected_address));
        assert!(writes.is_empty());
        assert_eq!(elapsed, 20);
    }
}

fn indexed_half_ld_read(field: u8, prefix: u8, registers: Z80Registers, ix: u16, iy: u16) -> u8 {
    let selected = if prefix == 0xDD { ix } else { iy };
    match field {
        0 => (registers.bc >> 8) as u8,
        1 => registers.bc as u8,
        2 => (registers.de >> 8) as u8,
        3 => registers.de as u8,
        4 => (selected >> 8) as u8,
        5 => selected as u8,
        7 => registers.a,
        _ => panic!("invalid register-only field {field}"),
    }
}

fn indexed_half_ld_write(
    field: u8,
    value: u8,
    prefix: u8,
    registers: &mut Z80Registers,
    ix: &mut u16,
    iy: &mut u16,
) {
    match field {
        0 => registers.bc = (u16::from(value) << 8) | (registers.bc & 0x00FF),
        1 => registers.bc = (registers.bc & 0xFF00) | u16::from(value),
        2 => registers.de = (u16::from(value) << 8) | (registers.de & 0x00FF),
        3 => registers.de = (registers.de & 0xFF00) | u16::from(value),
        4 => {
            let selected = if prefix == 0xDD { ix } else { iy };
            *selected = (u16::from(value) << 8) | (*selected & 0x00FF);
        }
        5 => {
            let selected = if prefix == 0xDD { ix } else { iy };
            *selected = (*selected & 0xFF00) | u16::from(value);
        }
        7 => registers.a = value,
        _ => panic!("invalid register-only field {field}"),
    }
}

#[test]
fn dd_fd_indexed_half_register_ld_e4d_covers_all_48_register_only_encodings() {
    let initial_registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x76,
        bc: 0x1021,
        de: 0x3243,
        hl: 0x5465,
        ..Z80Registers::default()
    };

    let mut tested = 0;
    for prefix in [0xDD_u8, 0xFD] {
        for opcode_byte in 0x40_u8..=0x7F {
            if opcode_byte == 0x76 {
                continue;
            }
            let destination = (opcode_byte >> 3) & 0x07;
            let source = opcode_byte & 0x07;
            if destination == 6
                || source == 6
                || !(matches!(destination, 4 | 5) || matches!(source, 4 | 5))
            {
                continue;
            }

            let mut arch = Z80ArchitecturalState::synthetic_zeroed();
            arch.ix = 0xABCD;
            arch.iy = 0x9876;
            arch.f = 0xD7;
            let mut cpu = Z80::new_with_architectural_state(initial_registers, arch);
            let (_, elapsed) = complete_index_prefix_chain_with_waits(
                &mut cpu,
                &[prefix],
                opcode_byte,
                &[0, 0],
                true,
            );

            let mut expected_registers = initial_registers;
            let mut expected_ix = 0xABCD;
            let mut expected_iy = 0x9876;
            let value =
                indexed_half_ld_read(source, prefix, expected_registers, expected_ix, expected_iy);
            indexed_half_ld_write(
                destination,
                value,
                prefix,
                &mut expected_registers,
                &mut expected_ix,
                &mut expected_iy,
            );

            assert_eq!(elapsed, 8, "prefix {prefix:02X}, opcode {opcode_byte:02X}");
            assert_eq!(cpu.registers().a, expected_registers.a);
            assert_eq!(cpu.registers().bc, expected_registers.bc);
            assert_eq!(cpu.registers().de, expected_registers.de);
            assert_eq!(
                cpu.registers().hl,
                initial_registers.hl,
                "ordinary HL is not IX/IY"
            );
            assert_eq!(cpu.architectural_state().ix, expected_ix);
            assert_eq!(cpu.architectural_state().iy, expected_iy);
            assert_eq!(cpu.architectural_state().f, 0xD7, "LD preserves flags");
            assert_eq!(cpu.registers().pc, 0x4002);
            assert_eq!(
                cpu.registers().r & 0x7F,
                2,
                "two M1 fetches increment R twice"
            );
            assert_eq!(
                cpu.snapshot().execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: if prefix == 0xDD {
                        M1Prefix::IndexIx
                    } else {
                        M1Prefix::IndexIy
                    },
                    opcode: opcode_byte,
                }
            );
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            tested += 1;
        }
    }
    assert_eq!(tested, 48);
}

#[test]
fn dd_fd_indexed_half_register_ld_e4d_waits_and_last_prefix_wins() {
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = 0x1234;
    arch.iy = 0xABCD;
    arch.f = 0xA5;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x55,
        bc: 0x1021,
        de: 0x3243,
        hl: 0x5465,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, arch);
    let prefixes = [0xDD, 0xFD];
    let (_, elapsed) =
        complete_index_prefix_chain_with_waits(&mut cpu, &prefixes, 0x65, &[1, 2, 3], true);

    assert_eq!(elapsed, 18);
    assert_eq!(cpu.architectural_state().iy, 0xCDCD);
    assert_eq!(cpu.architectural_state().ix, 0x1234);
    assert_eq!(cpu.architectural_state().f, 0xA5);
    assert_eq!(cpu.registers().pc, 0x4003);
    assert_eq!(
        cpu.registers().r & 0x7F,
        3,
        "three M1 fetches increment R three times"
    );
    let snapshot = cpu.snapshot();
    assert_eq!(
        snapshot.execution,
        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
            prefix: M1Prefix::IndexIy,
            opcode: 0x65,
        }
    );
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
}

#[test]
fn dd_fd_indexed_half_register_alu_e4e_covers_all_32_encodings() {
    let initial_registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x69,
        ..Z80Registers::default()
    };
    let initial_ix = 0xA53C;
    let initial_iy = 0x7ED2;
    let initial_flags = 0x15;
    let mut tested = 0;

    for prefix in [0xDD_u8, 0xFD] {
        for opcode in [
            0x84_u8, 0x85, 0x8C, 0x8D, 0x94, 0x95, 0x9C, 0x9D, 0xA4, 0xA5, 0xAC, 0xAD, 0xB4, 0xB5,
            0xBC, 0xBD,
        ] {
            let mut arch = Z80ArchitecturalState::synthetic_zeroed();
            arch.ix = initial_ix;
            arch.iy = initial_iy;
            arch.f = initial_flags;
            let mut cpu = Z80::new_with_architectural_state(initial_registers, arch);
            let (_, elapsed) =
                complete_index_prefix_chain_with_waits(&mut cpu, &[prefix], opcode, &[0, 0], true);

            let selected = if prefix == 0xDD {
                initial_ix
            } else {
                initial_iy
            };
            let operand = if opcode & 0x07 == 4 {
                (selected >> 8) as u8
            } else {
                selected as u8
            };
            let (operation, _) = super::alu8_register_operation(opcode).unwrap();
            let expected =
                super::apply_accumulator(operation, initial_registers.a, initial_flags, operand);

            assert_eq!(elapsed, 8, "prefix {prefix:02X}, opcode {opcode:02X}");
            assert_eq!(
                cpu.registers().a,
                expected.accumulator.unwrap_or(initial_registers.a),
                "accumulator prefix {prefix:02X}, opcode {opcode:02X}"
            );
            assert_eq!(
                cpu.architectural_state().f,
                expected.flags,
                "flags prefix {prefix:02X}, opcode {opcode:02X}"
            );
            assert_eq!(cpu.architectural_state().ix, initial_ix);
            assert_eq!(cpu.architectural_state().iy, initial_iy);
            assert_eq!(cpu.registers().pc, 0x4002);
            assert_eq!(cpu.registers().r & 0x7F, 2);
            let snapshot = cpu.snapshot();
            assert_eq!(
                snapshot.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: if prefix == 0xDD {
                        M1Prefix::IndexIx
                    } else {
                        M1Prefix::IndexIy
                    },
                    opcode,
                }
            );
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
            tested += 1;
        }
    }
    assert_eq!(tested, 32);
}

#[test]
fn dd_fd_indexed_half_register_alu_e4e_waits_and_last_prefix_wins() {
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = 0x1234;
    arch.iy = 0xABCD;
    arch.f = 0x01;
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        a: 0x40,
        ..Z80Registers::default()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, arch);
    let prefixes = [0xDD, 0xFD];
    let (_, elapsed) =
        complete_index_prefix_chain_with_waits(&mut cpu, &prefixes, 0xB5, &[1, 2, 3], true);

    let expected = super::apply_accumulator(super::Alu8Operation::Or, 0x40, 0x01, 0xCD);
    assert_eq!(elapsed, 18);
    assert_eq!(cpu.registers().a, expected.accumulator.unwrap());
    assert_eq!(cpu.architectural_state().f, expected.flags);
    assert_eq!(cpu.architectural_state().ix, 0x1234);
    assert_eq!(cpu.architectural_state().iy, 0xABCD);
    assert_eq!(cpu.registers().pc, 0x4003);
    assert_eq!(cpu.registers().r & 0x7F, 3);
    let snapshot = cpu.snapshot();
    assert_eq!(
        snapshot.execution,
        Z80ExecutionSnapshot::PrefixedInstructionBoundary {
            prefix: M1Prefix::IndexIy,
            opcode: 0xB5,
        }
    );
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
}

#[test]
fn dd_fd_indexed_half_register_f028_inc_dec_covers_all_8_encodings() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        ..Z80Registers::default()
    };
    let initial_ix = 0x7F10;
    let initial_iy = 0x80EF;
    let initial_flags = 0x01;

    for prefix in [0xDD_u8, 0xFD] {
        for opcode in [0x24_u8, 0x25, 0x2C, 0x2D] {
            let mut arch = Z80ArchitecturalState::synthetic_zeroed();
            arch.ix = initial_ix;
            arch.iy = initial_iy;
            arch.f = initial_flags;
            let mut cpu = Z80::new_with_architectural_state(registers, arch);
            let (_, elapsed) =
                complete_index_prefix_chain_with_waits(&mut cpu, &[prefix], opcode, &[0, 0], true);

            let field = if opcode & 0x08 == 0 { 4 } else { 5 };
            let selected = if prefix == 0xDD {
                initial_ix
            } else {
                initial_iy
            };
            let original = if field == 4 {
                (selected >> 8) as u8
            } else {
                selected as u8
            };
            let (expected, flags) = if matches!(opcode, 0x24 | 0x2C) {
                super::increment(original, initial_flags)
            } else {
                super::decrement(original, initial_flags)
            };
            let expected_index = if field == 4 {
                (u16::from(expected) << 8) | (selected & 0x00FF)
            } else {
                (selected & 0xFF00) | u16::from(expected)
            };

            assert_eq!(elapsed, 8, "prefix {prefix:02X}, opcode {opcode:02X}");
            assert_eq!(
                if prefix == 0xDD {
                    cpu.architectural_state().ix
                } else {
                    cpu.architectural_state().iy
                },
                expected_index
            );
            assert_eq!(cpu.architectural_state().f, flags);
            assert_eq!(cpu.registers().pc, 0x4002);
            assert_eq!(cpu.registers().r & 0x7F, 2);
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
        }
    }
}

#[test]
fn dd_fd_indexed_half_register_f028_immediate_load_covers_all_4_encodings_with_wait_and_restore() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        ..Z80Registers::default()
    };
    let initial_ix = 0x1234;
    let initial_iy = 0xABCD;

    for prefix in [0xDD_u8, 0xFD] {
        for (opcode, immediate, field) in [(0x26_u8, 0xE7_u8, 4_u8), (0x2E, 0x91, 5)] {
            let mut arch = Z80ArchitecturalState::synthetic_zeroed();
            arch.ix = initial_ix;
            arch.iy = initial_iy;
            arch.f = 0xA5;
            let mut cpu = Z80::new_with_architectural_state(registers, arch);
            let (terminal_m1_id, mut elapsed) =
                complete_index_prefix_chain_with_waits(&mut cpu, &[prefix], opcode, &[1, 2], true);
            elapsed += complete_ed_pair_memory_read(
                &mut cpu,
                terminal_m1_id + 1,
                0x4002,
                immediate,
                2,
                true,
            );

            let selected = if prefix == 0xDD {
                initial_ix
            } else {
                initial_iy
            };
            let expected = if field == 4 {
                (u16::from(immediate) << 8) | (selected & 0x00FF)
            } else {
                (selected & 0xFF00) | u16::from(immediate)
            };
            assert_eq!(elapsed, 16);
            assert_eq!(
                if prefix == 0xDD {
                    cpu.architectural_state().ix
                } else {
                    cpu.architectural_state().iy
                },
                expected
            );
            assert_eq!(cpu.architectural_state().f, 0xA5);
            assert_eq!(cpu.registers().pc, 0x4003);
            assert_eq!(cpu.registers().r & 0x7F, 2);
            let snapshot = cpu.snapshot();
            assert_eq!(
                snapshot.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: if prefix == 0xDD {
                        M1Prefix::IndexIx
                    } else {
                        M1Prefix::IndexIy
                    },
                    opcode,
                }
            );
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
        }
    }
}

#[test]
fn dd_fd_indexed_half_register_f028_repeated_prefixes_use_last_index() {
    let registers = Z80Registers {
        pc: 0x4000,
        r: 0x80,
        ..Z80Registers::default()
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = 0x1234;
    arch.iy = 0x7FCD;
    arch.f = 0x01;
    let mut cpu = Z80::new_with_architectural_state(registers, arch);
    let prefixes = [0xDD, 0xFD];
    let (_, elapsed) =
        complete_index_prefix_chain_with_waits(&mut cpu, &prefixes, 0x24, &[1, 2, 3], true);
    let (expected_high, expected_flags) = super::increment(0x7F, 0x01);

    assert_eq!(elapsed, 18);
    assert_eq!(cpu.architectural_state().ix, 0x1234);
    assert_eq!(
        cpu.architectural_state().iy,
        (u16::from(expected_high) << 8) | 0x00CD
    );
    assert_eq!(cpu.architectural_state().f, expected_flags);
    assert_eq!(cpu.registers().pc, 0x4003);
    assert_eq!(cpu.registers().r & 0x7F, 3);
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);

    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = 0xAB12;
    arch.iy = 0x3456;
    arch.f = 0xA5;
    let mut cpu = Z80::new_with_architectural_state(registers, arch);
    let prefixes = [0xFD, 0xDD];
    let (terminal_m1_id, mut elapsed) =
        complete_index_prefix_chain_with_waits(&mut cpu, &prefixes, 0x2E, &[0, 0, 0], true);
    elapsed += complete_ed_pair_memory_read(&mut cpu, terminal_m1_id + 1, 0x4003, 0xE1, 1, true);
    assert_eq!(elapsed, 16);
    assert_eq!(cpu.architectural_state().ix, 0xABE1);
    assert_eq!(cpu.architectural_state().iy, 0x3456);
    assert_eq!(cpu.architectural_state().f, 0xA5);
    assert_eq!(cpu.registers().pc, 0x4004);
    let snapshot = cpu.snapshot();
    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
}

// Z80-07B/07C: accepted INT is latched independently of the external line;
// begin_instruction consumes the latch and starts the resumable INTACK sequence.
#[test]
fn int_is_accepted_at_instruction_boundary_and_survives_line_deassertion() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            iff1: true,
            iff2: true,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    cpu.set_interrupt_lines(true, false);
    execute_single_m1_register_instruction(&mut cpu, 0x00);

    let accepted = cpu.snapshot();
    assert!(accepted.architectural_state.int_accept_pending);
    assert!(!accepted.architectural_state.iff1);
    assert!(!accepted.architectural_state.iff2);
    assert!(!accepted.architectural_state.halted);
    assert!(accepted.architectural_state.interrupt_lines.int_level);
    assert_eq!(accepted.execution, Z80ExecutionSnapshot::Ready);

    cpu.set_interrupt_lines(false, false);
    assert!(!cpu.architectural_state().interrupt_lines.int_level);
    assert!(cpu.architectural_state().int_accept_pending);

    let before = cpu.snapshot();
    let intack_id = cpu.begin_instruction().unwrap();
    assert!(!cpu.architectural_state().int_accept_pending);
    assert!(matches!(
        cpu.next_action().unwrap(),
        Z80Action::InterruptAcknowledge(pins)
            if pins.transaction_id == intack_id
                && pins.phase == InterruptAcknowledgePhase::T1
    ));
    assert_ne!(cpu.snapshot(), before);

    let mut restored = Z80::restore(before).unwrap();
    assert_eq!(restored.snapshot(), before);
    let restored_intack_id = restored.begin_instruction().unwrap();
    assert_eq!(restored_intack_id, intack_id);
    assert!(matches!(
        restored.next_action().unwrap(),
        Z80Action::InterruptAcknowledge(pins)
            if pins.transaction_id == restored_intack_id
                && pins.phase == InterruptAcknowledgePhase::T1
    ));

    let mut invalid_restore = before;
    invalid_restore.architectural_state.iff2 = true;
    assert_eq!(
        Z80::restore(invalid_restore),
        Err(Z80Error::InvalidSnapshot)
    );
}

#[test]
fn int_is_not_accepted_when_iff1_is_clear_even_if_iff2_is_set() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            iff1: false,
            iff2: true,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    cpu.set_interrupt_lines(true, false);
    execute_single_m1_register_instruction(&mut cpu, 0x00);

    assert!(!cpu.architectural_state().int_accept_pending);
    assert!(!cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert!(matches!(
        cpu.next_action(),
        Err(Z80Error::NoInstructionActive)
    ));
    assert!(cpu.begin_instruction().is_ok());
}

#[test]
fn ei_inhibits_int_through_the_following_complete_instruction() {
    let mut cpu = Z80::new(Z80Registers::default());
    cpu.set_interrupt_lines(true, false);

    execute_single_m1_register_instruction(&mut cpu, 0xFB);
    assert!(cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert!(cpu.architectural_state().ei_delay);
    assert!(!cpu.architectural_state().int_accept_pending);

    execute_single_m1_register_instruction(&mut cpu, 0x00);
    assert!(!cpu.architectural_state().ei_delay);
    assert!(cpu.architectural_state().int_accept_pending);
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
}

#[test]
fn di_prevents_int_acceptance_when_int_is_already_asserted() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            iff1: true,
            iff2: true,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    cpu.set_interrupt_lines(true, false);
    execute_single_m1_register_instruction(&mut cpu, 0xF3);

    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert!(!cpu.architectural_state().ei_delay);
    assert!(!cpu.architectural_state().int_accept_pending);
}

#[test]
fn nmi_edge_has_priority_over_int_at_the_same_instruction_boundary() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            iff1: true,
            iff2: true,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    let instruction_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(instruction_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(instruction_id, 0x00))
        .unwrap();
    cpu.set_interrupt_lines(true, true);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::InstructionBoundary { opcode: 0x00 })
    ));
    cpu.acknowledge_instruction_boundary().unwrap();

    assert!(!cpu.architectural_state().int_accept_pending);
    assert!(cpu.architectural_state().interrupt_lines.int_level);
    assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);

    let nmi_ack = cpu.begin_instruction().unwrap();
    assert!(matches!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::M1(M1Snapshot {
            purpose: M1Purpose::NmiAcknowledge,
            ..
        })
    ));
    assert!(matches!(
        cpu.next_action(),
        Ok(Z80Action::M1(pins)) if pins.address == 1 && pins.phase == M1Phase::T1
    ));
    assert!(!cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().interrupt_lines.int_level);
    assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    assert!(nmi_ack > 0);
}

#[test]
fn int_is_accepted_at_halt_refresh_boundary_and_exits_halt() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            iff1: true,
            iff2: true,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    execute_single_m1_register_instruction(&mut cpu, 0x76);
    assert!(cpu.architectural_state().halted);

    cpu.set_interrupt_lines(true, false);
    let halt_id = cpu.begin_instruction().unwrap();
    assert!(matches!(
        cpu.snapshot().execution,
        Z80ExecutionSnapshot::M1(M1Snapshot {
            purpose: M1Purpose::HaltFetch,
            ..
        })
    ));
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(halt_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(halt_id, 0x00)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x00 }
    );
    assert!(cpu.architectural_state().halted);

    cpu.acknowledge_instruction_boundary().unwrap();
    assert!(!cpu.architectural_state().halted);
    assert!(cpu.architectural_state().int_accept_pending);
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
}

#[test]
fn ei_delay_expires_after_a_prefixed_instruction_before_int_acceptance() {
    let mut cpu = Z80::new(Z80Registers::default());
    cpu.set_interrupt_lines(true, false);
    execute_single_m1_register_instruction(&mut cpu, 0xFB);
    assert!(cpu.architectural_state().ei_delay);

    let first = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(first, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(first, 0xED)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    let Z80Action::M1(second_pins) = cpu.next_action().unwrap() else {
        panic!("ED instruction must request its second M1");
    };
    let second = second_pins.transaction_id;
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait(second, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode(second, 0x46)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x46 }
    );
    assert!(cpu.architectural_state().ei_delay);
    cpu.acknowledge_instruction_boundary().unwrap();
    assert!(!cpu.architectural_state().ei_delay);
    assert!(cpu.architectural_state().int_accept_pending);
}

fn sms1_intack_authorization(
    transaction_key: TransactionKey,
) -> sun_device_contracts::InterruptAcknowledgeAuthorization {
    let selector = InterruptAcknowledgeAuthorizationSelector::new(
        ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
        SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
        DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown).unwrap(),
        IoOperationId::new("sms1.vdp.interrupt-acknowledge").unwrap(),
    );
    let runtime =
        IoCommitRuntimeIdentity::new(transaction_key.owner, transaction_key.generation).unwrap();
    resolve_software_compatibility_interrupt_acknowledge_authorization(selector, runtime).unwrap()
}

#[test]
fn im2_service_preserves_raw_vector_wraps_table_and_snapshots_all_phases() {
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x1000,
            sp: 0xD000,
            i: 0xFF,
            r: 0xFD,
            ..Z80Registers::default()
        },
        1,
        1,
    );
    cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode2;
    cpu.architectural_state.iff1 = true;
    cpu.architectural_state.iff2 = true;
    cpu.set_interrupt_lines(true, false);

    let opcode_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(opcode_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(opcode_id, 0x00)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.acknowledge_instruction_boundary().unwrap();

    let intack_id = cpu.begin_instruction().unwrap();
    let mut elapsed_tstates = 0;
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(io_key(intack_id), 0, WaitBoundary::T2Falling, false),
        None,
    )
    .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(io_key(intack_id), 1, WaitBoundary::TwFalling, false),
        None,
    )
    .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(io_key(intack_id), 2, WaitBoundary::TwFalling, false),
        None,
    )
    .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        Z80TStateInput::default(),
        Some(im2_interrupt_vector_sample(intack_id, 0xFF)),
    )
    .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    let Z80Action::InterruptAcknowledge(t4) = cpu.next_action().unwrap() else {
        panic!("INTACK T4 refresh tail expected");
    };
    assert_eq!(t4.phase, InterruptAcknowledgePhase::T4);
    assert_eq!(t4.refresh_address, 0xFFFF);
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: 0xFF,
            phase: InternalTStatePhase::T5,
        }
    );
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    elapsed_tstates += 1;
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    complete_stack_write(&mut cpu, intack_id + 1, 0xCFFF, 0x10);
    elapsed_tstates += 3;
    complete_stack_write(&mut cpu, intack_id + 2, 0xCFFE, 0x01);
    elapsed_tstates += 3;
    assert_eq!(cpu.registers().sp, 0xCFFE);

    // Raw FF is not masked: I:vector = FFFF, and the high-byte read wraps
    // from FFFF to 0000 at the 16-bit boundary.
    complete_im2_memory_read_cycle(&mut cpu, intack_id + 3, 0xFFFF, 0x34);
    elapsed_tstates += 3;
    complete_im2_memory_read_cycle(&mut cpu, intack_id + 4, 0x0000, 0x12);
    elapsed_tstates += 3;

    assert_eq!(elapsed_tstates, 19);
    assert_eq!(cpu.registers().pc, 0x1234);
    assert_eq!(cpu.architectural_state().wz, Some(0x1234));
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert_eq!(cpu.registers().i, 0xFF);
    assert_eq!(cpu.registers().r, 0xFF);
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xFF }
    );
}

#[test]
fn accepted_sms1_im1_intack_runs_six_states_and_snapshots_each_phase() {
    let mut cpu = Z80::new_with_identity(
        Z80Registers {
            pc: 0x1000,
            i: 0x12,
            r: 0xFE,
            ..Z80Registers::default()
        },
        1,
        1,
    );
    cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode1;
    cpu.architectural_state.iff1 = true;
    cpu.architectural_state.iff2 = true;
    cpu.set_interrupt_lines(true, false);

    // Complete a NOP, then accept INT at its instruction boundary.
    let opcode_id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(opcode_id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(opcode_id, 0x00)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x00 }
    );
    cpu.acknowledge_instruction_boundary().unwrap();
    assert!(cpu.architectural_state().int_accept_pending);
    assert!(!cpu.architectural_state().iff1);
    assert!(!cpu.architectural_state().iff2);

    let pc_after_instruction = cpu.registers().pc;
    let r_after_instruction = cpu.registers().r;
    let intack_id = cpu.begin_instruction().unwrap();
    assert!(!cpu.architectural_state().int_accept_pending);
    let transaction_key = io_key(intack_id);
    let descriptor = TransactionDescriptor::interrupt_acknowledge_authorized(
        transaction_key,
        pc_after_instruction,
        1,
        sms1_intack_authorization(transaction_key),
    )
    .unwrap();
    let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
    ledger.begin().unwrap();

    let t2 = ledger
        .record_wait_sample(
            transaction_key,
            0,
            WaitSource::SoftwareProfile,
            WaitBoundary::T2Falling,
            false,
        )
        .unwrap();
    let tw1 = ledger
        .record_wait_sample(
            transaction_key,
            1,
            WaitSource::SoftwareProfile,
            WaitBoundary::TwFalling,
            false,
        )
        .unwrap();
    let tw2 = ledger
        .record_wait_sample(
            transaction_key,
            2,
            WaitSource::SoftwareProfile,
            WaitBoundary::TwFalling,
            false,
        )
        .unwrap();

    let Z80Action::InterruptAcknowledge(t1_pins) = cpu.next_action().unwrap() else {
        panic!("INTACK T1 expected");
    };
    assert_eq!(t1_pins.phase, InterruptAcknowledgePhase::T1);
    assert!(!t1_pins.m1_n);
    assert!(t1_pins.iorq_n);
    assert!(t1_pins.mreq_n);
    assert!(t1_pins.rd_n);
    assert!(t1_pins.wr_n);
    assert_eq!(t1_pins.address, pc_after_instruction);
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    let Z80Action::InterruptAcknowledge(t2_pins) = cpu.next_action().unwrap() else {
        panic!("INTACK T2 expected");
    };
    assert_eq!(t2_pins.phase, InterruptAcknowledgePhase::T2);
    assert!(t2_pins.wait_sample);
    assert!(t2_pins.iorq_n);
    cpu.complete_interrupt_acknowledge_tstate(
        Z80TStateInput {
            wait_observation: Some(t2),
            ..Z80TStateInput::default()
        },
        None,
    )
    .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    let Z80Action::InterruptAcknowledge(tw1_pins) = cpu.next_action().unwrap() else {
        panic!("INTACK TW1 expected");
    };
    assert_eq!(tw1_pins.phase, InterruptAcknowledgePhase::Tw1);
    assert!(!tw1_pins.iorq_n);
    assert!(tw1_pins.wait_sample);
    cpu.complete_interrupt_acknowledge_tstate(
        Z80TStateInput {
            wait_observation: Some(tw1),
            ..Z80TStateInput::default()
        },
        None,
    )
    .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    let Z80Action::InterruptAcknowledge(tw2_pins) = cpu.next_action().unwrap() else {
        panic!("INTACK TW2 expected");
    };
    assert_eq!(tw2_pins.phase, InterruptAcknowledgePhase::Tw2);
    assert!(!tw2_pins.iorq_n);
    assert!(tw2_pins.wait_sample);
    cpu.complete_interrupt_acknowledge_tstate(
        Z80TStateInput {
            wait_observation: Some(tw2),
            ..Z80TStateInput::default()
        },
        None,
    )
    .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    let Z80Action::InterruptAcknowledge(t3_pins) = cpu.next_action().unwrap() else {
        panic!("INTACK T3 expected");
    };
    assert_eq!(t3_pins.phase, InterruptAcknowledgePhase::T3);
    assert!(!t3_pins.iorq_n);
    assert!(!t3_pins.vector_sample);
    assert!(!t3_pins.refresh_on_completion);
    assert_eq!(t3_pins.address, pc_after_instruction);
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    assert_eq!(cpu.registers().pc, pc_after_instruction);
    assert_eq!(cpu.registers().r, r_after_instruction);
    let Z80Action::InterruptAcknowledge(t4_pins) = cpu.next_action().unwrap() else {
        panic!("INTACK T4 refresh expected");
    };
    assert_eq!(t4_pins.phase, InterruptAcknowledgePhase::T4);
    assert!(t4_pins.m1_n);
    assert!(t4_pins.iorq_n);
    assert!(!t4_pins.mreq_n);
    assert!(!t4_pins.rfsh_n);
    assert!(!t4_pins.wait_sample);
    assert!(!t4_pins.vector_sample);
    assert!(t4_pins.refresh_on_completion);
    assert_eq!(t4_pins.address, pc_after_instruction);
    assert_eq!(t4_pins.refresh_address, 0x1280);
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();

    assert_eq!(cpu.registers().pc, pc_after_instruction);
    assert_eq!(
        cpu.registers().r,
        (r_after_instruction & 0x80) | (r_after_instruction.wrapping_add(1) & 0x7F)
    );
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: 0xFF,
            phase: InternalTStatePhase::T5,
        }
    );
    assert_eq!(
        cpu.begin_instruction(),
        Err(Z80Error::InstructionAlreadyActive)
    );
    ledger.complete().unwrap();

    // IM1 now enters the normal, resumable RST 38h stack path. SP wraps
    // through 0000h; high then low return-PC bytes are committed independently.
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    complete_stack_write(
        &mut cpu,
        intack_id + 1,
        0xFFFF,
        (pc_after_instruction >> 8) as u8,
    );
    assert_eq!(cpu.registers().sp, 0xFFFE);
    complete_stack_write(&mut cpu, intack_id + 2, 0xFFFE, 0x01);
    assert_eq!(cpu.registers().sp, 0xFFFE);
    assert_eq!(cpu.registers().pc, 0x0038);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xFF }
    );
}

#[test]
fn intack_mode1_exposes_t2_wait_sample_without_requesting_a_vector() {
    let mut cpu = Z80::new_with_identity(Z80Registers::default(), 1, 1);
    cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode1;
    cpu.architectural_state.iff1 = true;
    cpu.architectural_state.iff2 = true;
    cpu.set_interrupt_lines(true, false);
    let id = cpu.begin_instruction().unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(io_wait(id, 0, WaitBoundary::T2Falling, false))
        .unwrap();
    cpu.complete_m1_tstate(opcode_io(id, 0x00)).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.acknowledge_instruction_boundary().unwrap();
    let _ = cpu.begin_instruction().unwrap();
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    let action = cpu.next_action().unwrap();
    assert!(matches!(
        action,
        Z80Action::InterruptAcknowledge(pins)
            if pins.phase == InterruptAcknowledgePhase::T2
    ));
}

#[test]
fn im1_int_acceptance_preflights_both_stack_transaction_ids_atomically() {
    let mut cpu = Z80::new_with_architectural_state(
        Z80Registers::default(),
        Z80ArchitecturalState {
            interrupt_mode: Z80InterruptMode::Mode1,
            int_accept_pending: true,
            ..Z80ArchitecturalState::synthetic_zeroed()
        },
    );
    cpu.next_transaction_id = u64::MAX - 1;
    let before = cpu.snapshot();

    assert_eq!(cpu.begin_instruction(), Err(Z80Error::RequestIdExhausted));
    assert_eq!(cpu.snapshot(), before);
}

fn complete_im0_acknowledge(cpu: &mut Z80, injected_opcode: u8) -> u64 {
    complete_im0_acknowledge_with_wait(cpu, injected_opcode, 0)
}

fn complete_im0_acknowledge_with_wait(cpu: &mut Z80, injected_opcode: u8, wait_tstates: u8) -> u64 {
    assert!(wait_tstates <= 2);
    let transaction_id = cpu.begin_instruction().unwrap();
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(
            io_key(transaction_id),
            0,
            WaitBoundary::T2Falling,
            wait_tstates >= 1,
        ),
        None,
    )
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(
            io_key(transaction_id),
            1,
            WaitBoundary::TwFalling,
            wait_tstates >= 2,
        ),
        None,
    )
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(io_key(transaction_id), 2, WaitBoundary::TwFalling, false),
        None,
    )
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        Z80TStateInput::default(),
        Some(im2_interrupt_vector_sample(transaction_id, injected_opcode)),
    )
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    // The T4 tail publishes the IM0 handoff state. Exercise the snapshot
    // validator at this boundary before the injected byte enters the decoder.
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    transaction_id
}

fn im0_pending_cpu(registers: Z80Registers) -> Z80 {
    let mut cpu = Z80::new_with_identity(registers, 1, 1);
    cpu.architectural_state = Z80ArchitecturalState {
        interrupt_mode: Z80InterruptMode::Mode0,
        int_accept_pending: true,
        ..Z80ArchitecturalState::synthetic_zeroed()
    };
    cpu
}

#[test]
fn im0_injected_nop_executes_without_incrementing_pc_and_refreshes_once() {
    let initial = Z80Registers {
        pc: 0x4000,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    complete_im0_acknowledge(&mut cpu, 0x00);

    assert_eq!(cpu.registers().pc, initial.pc);
    assert_eq!(cpu.registers().r, 0xFF);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x00 }
    );
    assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
}

#[test]
fn im0_injected_immediate_opcode_reads_operand_from_unchanged_pc() {
    let initial = Z80Registers {
        pc: 0x4567,
        r: 0x7F,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    let intack_id = complete_im0_acknowledge(&mut cpu, 0x3E);

    assert_eq!(cpu.registers().pc, initial.pc);
    assert_eq!(cpu.registers().r, 0x00);
    let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
        panic!("expected injected LD A,n operand memory read");
    };
    assert_eq!(read_t1.transaction_id, intack_id + 1);
    assert_eq!(read_t1.address, initial.pc);
    assert_eq!(read_t1.phase, MemoryReadPhase::T1);

    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_memory_read_tstate(wait_for_key(
        io_key(read_t1.transaction_id),
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_memory_read_tstate(memory_io(read_t1.transaction_id, 0xA7))
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    assert_eq!(cpu.registers().a, 0xA7);
    assert_eq!(cpu.registers().pc, initial.pc.wrapping_add(1));
    assert_eq!(cpu.registers().r, 0x00);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x3E }
    );
}

#[test]
fn im0_injected_ed_prefix_fetches_terminal_opcode_from_memory() {
    let initial = Z80Registers {
        pc: 0x5000,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    complete_im0_acknowledge(&mut cpu, 0xED);

    assert_eq!(cpu.registers().pc, initial.pc);
    assert!(matches!(
        cpu.next_action().unwrap(),
        Z80Action::M1(pins)
            if pins.address == initial.pc && pins.phase == M1Phase::T1
    ));

    let terminal_m1 = match cpu.next_action().unwrap() {
        Z80Action::M1(pins) => pins.transaction_id,
        other => panic!("expected terminal ED opcode M1, got {other:?}"),
    };
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    cpu.complete_m1_tstate(wait_for_key(
        io_key(terminal_m1),
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    cpu.complete_m1_tstate(opcode_io(terminal_m1, 0x46))
        .unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

    assert_eq!(cpu.registers().pc, initial.pc.wrapping_add(1));
    assert_eq!(cpu.registers().r, 0x80);
    assert_eq!(
        cpu.architectural_state().interrupt_mode,
        Z80InterruptMode::Mode0
    );
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x46 }
    );
}

fn complete_im0_memory_m1(cpu: &mut Z80, transaction_id: u64, opcode_byte: u8) {
    let Z80Action::M1(t1) = cpu.next_action().unwrap() else {
        panic!("expected continuation M1 T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.phase, M1Phase::T1);
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_m1_tstate(wait_for_key(
        io_key(transaction_id),
        0,
        WaitBoundary::T2Falling,
        false,
    ))
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_m1_tstate(opcode_io(transaction_id, opcode_byte))
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
    cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
}

#[test]
fn im0_injected_cb_prefix_executes_memory_fetched_terminal_opcode() {
    let initial = Z80Registers {
        pc: 0x5100,
        r: 0xFE,
        bc: 0x8100,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    let intack_id = complete_im0_acknowledge(&mut cpu, 0xCB);
    complete_im0_memory_m1(&mut cpu, intack_id + 1, 0x00); // RLC B

    assert_eq!(cpu.registers().bc >> 8, 0x03);
    assert_eq!(cpu.registers().pc, initial.pc.wrapping_add(1));
    assert_eq!(cpu.registers().r, 0x80);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x00 }
    );
}

#[test]
fn im0_injected_index_prefix_uses_terminal_opcode_from_memory() {
    for (injected_prefix, ix, iy, expected_pc) in [
        (0xDD, 0x1234, 0x5678, 0x1234),
        (0xFD, 0x1234, 0x5678, 0x5678),
    ] {
        let initial = Z80Registers {
            pc: 0x5200,
            r: 0xFE,
            ..Z80Registers::default()
        };
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.ix = ix;
        arch.iy = iy;
        let mut cpu = Z80::new_with_identity(initial, 1, 1);
        cpu.architectural_state = arch;
        cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode0;
        cpu.architectural_state.int_accept_pending = true;

        let intack_id = complete_im0_acknowledge(&mut cpu, injected_prefix);
        complete_im0_memory_m1(&mut cpu, intack_id + 1, 0xE9); // JP (IX)/(IY)

        assert_eq!(cpu.registers().pc, expected_pc);
        assert_eq!(cpu.registers().r, 0x80);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0xE9 }
        );
    }
}

#[test]
fn im0_injected_repeated_index_prefix_uses_last_prefix_from_memory() {
    for (first_prefix, second_prefix, expected_pc) in [(0xDD, 0xFD, 0x5678), (0xFD, 0xDD, 0x1234)] {
        let initial = Z80Registers {
            pc: 0x5300,
            r: 0xFC,
            ..Z80Registers::default()
        };
        let mut arch = Z80ArchitecturalState::synthetic_zeroed();
        arch.ix = 0x1234;
        arch.iy = 0x5678;
        let mut cpu = Z80::new_with_identity(initial, 1, 1);
        cpu.architectural_state = arch;
        cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode0;
        cpu.architectural_state.int_accept_pending = true;

        let intack_id = complete_im0_acknowledge(&mut cpu, first_prefix);
        complete_im0_memory_m1(&mut cpu, intack_id + 1, second_prefix);
        complete_im0_memory_m1(&mut cpu, intack_id + 2, 0xE9);

        assert_eq!(cpu.registers().pc, expected_pc);
        assert_eq!(cpu.registers().r, 0xFF);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0xE9 }
        );
    }
}

#[test]
fn im0_injected_index_prefix_is_overridden_by_memory_fetched_ed_prefix() {
    let initial = Z80Registers {
        pc: 0x5400,
        r: 0xFB,
        a: 0x01,
        ..Z80Registers::default()
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = 0x1234;
    let mut cpu = Z80::new_with_identity(initial, 1, 1);
    cpu.architectural_state = arch;
    cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode0;
    cpu.architectural_state.int_accept_pending = true;

    let intack_id = complete_im0_acknowledge(&mut cpu, 0xDD);
    complete_im0_memory_m1(&mut cpu, intack_id + 1, 0xED);
    complete_im0_memory_m1(&mut cpu, intack_id + 2, 0x44); // NEG

    assert_eq!(cpu.registers().a, 0xFF);
    assert_eq!(cpu.registers().pc, initial.pc.wrapping_add(2));
    assert_eq!(cpu.registers().r, 0xFE);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x44 }
    );
}

fn complete_im0_memory_read_cycle(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
) {
    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected IM0 continuation memory-read T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.address, address);
    assert_eq!(t1.phase, MemoryReadPhase::T1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();

    cpu.complete_memory_read_tstate(wait_for_key(
        io_key(transaction_id),
        0,
        WaitBoundary::T2Falling,
        wait_tstates != 0,
    ))
    .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();

    for wait_index in 1..=u32::from(wait_tstates) {
        cpu.complete_memory_read_tstate(wait_for_key(
            io_key(transaction_id),
            wait_index,
            WaitBoundary::TwFalling,
            wait_index < u32::from(wait_tstates),
        ))
        .unwrap();
        *cpu = Z80::restore(cpu.snapshot()).unwrap();
    }

    cpu.complete_memory_read_tstate(memory_io(transaction_id, data))
        .unwrap();
    *cpu = Z80::restore(cpu.snapshot()).unwrap();
}

#[test]
fn im0_injected_rst_pushes_original_pc_and_jumps_to_device_selected_vector() {
    let initial = Z80Registers {
        pc: 0x6100,
        r: 0xFE,
        sp: 0xD000,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    let intack_id = complete_im0_acknowledge(&mut cpu, 0xCF); // RST 08h

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: 0xCF,
            phase: InternalTStatePhase::T5,
        }
    );
    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    complete_stack_write(&mut cpu, intack_id + 1, 0xCFFF, 0x61);
    complete_stack_write(&mut cpu, intack_id + 2, 0xCFFE, 0x00);

    assert_eq!(cpu.registers().pc, 0x0008);
    assert_eq!(cpu.registers().sp, 0xCFFE);
    assert_eq!(cpu.registers().r, 0xFF);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xCF }
    );
}

#[test]
fn im0_injected_jp_nn_reads_two_operands_with_wait_and_restores() {
    let initial = Z80Registers {
        pc: 0x6200,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    let intack_id = complete_im0_acknowledge(&mut cpu, 0xC3);

    complete_im0_memory_read_cycle(&mut cpu, intack_id + 1, initial.pc, 0x34, 2);
    complete_im0_memory_read_cycle(&mut cpu, intack_id + 2, initial.pc.wrapping_add(1), 0x12, 0);

    assert_eq!(cpu.registers().pc, 0x1234);
    assert_eq!(cpu.registers().r, 0xFF);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0xC3 }
    );
}

#[test]
fn im0_injected_index_prefix_continues_through_memory_fetched_indexed_cb() {
    let initial = Z80Registers {
        pc: 0x5500,
        r: 0xFA,
        sp: 0xD000,
        ..Z80Registers::default()
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.ix = 0x2000;
    let mut cpu = Z80::new_with_identity(initial, 1, 1);
    cpu.architectural_state = arch;
    cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode0;
    cpu.architectural_state.int_accept_pending = true;

    let intack_id = complete_im0_acknowledge(&mut cpu, 0xDD);
    complete_im0_memory_m1(&mut cpu, intack_id + 1, 0xCB);
    complete_im0_memory_read_cycle(&mut cpu, intack_id + 2, initial.pc.wrapping_add(1), 0xFF, 0);
    complete_im0_memory_read_cycle(&mut cpu, intack_id + 3, initial.pc.wrapping_add(2), 0x06, 0);

    for phase in [InternalTStatePhase::T12, InternalTStatePhase::T13] {
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: 0x06,
                phase
            }
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        cpu = Z80::restore(cpu.snapshot()).unwrap();
    }

    complete_im0_memory_read_cycle(&mut cpu, intack_id + 4, 0x1FFF, 0x81, 0);
    let Z80Action::MemoryRead(effective_read_t4) = cpu.next_action().unwrap() else {
        panic!("expected indexed-CB effective-read T4");
    };
    assert_eq!(effective_read_t4.transaction_id, intack_id + 4);
    assert_eq!(effective_read_t4.address, 0x1FFF);
    assert_eq!(effective_read_t4.phase, MemoryReadPhase::T4);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    complete_stack_write(&mut cpu, intack_id + 5, 0x1FFF, 0x03);

    assert_eq!(cpu.registers().pc, initial.pc.wrapping_add(3));
    assert_eq!(cpu.registers().r, 0xFC);
    assert_eq!(cpu.architectural_state().ix, 0x2000);
    assert_eq!(cpu.architectural_state().wz, Some(0x1FFF));
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x06 }
    );
}

#[test]
fn im0_injected_nop_survives_two_intack_wait_states_and_snapshot_restore() {
    let initial = Z80Registers {
        pc: 0x6600,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut cpu = im0_pending_cpu(initial);
    complete_im0_acknowledge_with_wait(&mut cpu, 0x00, 2);

    assert_eq!(cpu.registers().pc, initial.pc);
    assert_eq!(cpu.registers().r, 0xFF);
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x00 }
    );
}

#[test]
fn im0_injected_fd_prefix_continues_through_memory_fetched_indexed_cb() {
    let initial = Z80Registers {
        pc: 0x5600,
        r: 0xFA,
        sp: 0xD000,
        ..Z80Registers::default()
    };
    let mut arch = Z80ArchitecturalState::synthetic_zeroed();
    arch.iy = 0x3000;
    let mut cpu = Z80::new_with_identity(initial, 1, 1);
    cpu.architectural_state = arch;
    cpu.architectural_state.interrupt_mode = Z80InterruptMode::Mode0;
    cpu.architectural_state.int_accept_pending = true;

    // V1 prefix resolution uses the last DD/FD prefix. The injected FD is
    // followed by CB, displacement and subopcode fetched from the original PC.
    let intack_id = complete_im0_acknowledge(&mut cpu, 0xFD);
    complete_im0_memory_m1(&mut cpu, intack_id + 1, 0xCB);
    complete_im0_memory_read_cycle(&mut cpu, intack_id + 2, initial.pc.wrapping_add(1), 0x01, 0);
    complete_im0_memory_read_cycle(&mut cpu, intack_id + 3, initial.pc.wrapping_add(2), 0x06, 0);

    for phase in [InternalTStatePhase::T12, InternalTStatePhase::T13] {
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: 0x06,
                phase
            }
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        cpu = Z80::restore(cpu.snapshot()).unwrap();
    }

    complete_im0_memory_read_cycle(&mut cpu, intack_id + 4, 0x3001, 0x81, 0);
    let Z80Action::MemoryRead(effective_read_t4) = cpu.next_action().unwrap() else {
        panic!("expected indexed-CB effective-read T4");
    };
    assert_eq!(effective_read_t4.transaction_id, intack_id + 4);
    assert_eq!(effective_read_t4.address, 0x3001);
    assert_eq!(effective_read_t4.phase, MemoryReadPhase::T4);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu = Z80::restore(cpu.snapshot()).unwrap();

    complete_stack_write(&mut cpu, intack_id + 5, 0x3001, 0x03);

    assert_eq!(cpu.registers().pc, initial.pc.wrapping_add(3));
    assert_eq!(cpu.registers().r, 0xFC);
    assert_eq!(cpu.architectural_state().iy, 0x3000);
    assert_eq!(cpu.architectural_state().wz, Some(0x3001));
    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InstructionBoundary { opcode: 0x06 }
    );
}

fn complete_im0_acknowledge_without_restore(
    cpu: &mut Z80,
    injected_opcode: u8,
    wait_tstates: u8,
) -> u64 {
    assert!(wait_tstates <= 2);
    let transaction_id = cpu.begin_instruction().unwrap();
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(
            io_key(transaction_id),
            0,
            WaitBoundary::T2Falling,
            wait_tstates >= 1,
        ),
        None,
    )
    .unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(
            io_key(transaction_id),
            1,
            WaitBoundary::TwFalling,
            wait_tstates >= 2,
        ),
        None,
    )
    .unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        wait_for_key(io_key(transaction_id), 2, WaitBoundary::TwFalling, false),
        None,
    )
    .unwrap();
    cpu.complete_interrupt_acknowledge_tstate(
        Z80TStateInput::default(),
        Some(im2_interrupt_vector_sample(transaction_id, injected_opcode)),
    )
    .unwrap();
    cpu.complete_interrupt_acknowledge_tstate(Z80TStateInput::default(), None)
        .unwrap();
    transaction_id
}

fn complete_im0_memory_read_cycle_without_restore(
    cpu: &mut Z80,
    transaction_id: u64,
    address: u16,
    data: u8,
    wait_tstates: u8,
) {
    let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
        panic!("expected IM0 continuation memory-read T1");
    };
    assert_eq!(t1.transaction_id, transaction_id);
    assert_eq!(t1.address, address);
    assert_eq!(t1.phase, MemoryReadPhase::T1);
    cpu.complete_memory_read_tstate(Z80TStateInput::default())
        .unwrap();
    cpu.complete_memory_read_tstate(wait_for_key(
        io_key(transaction_id),
        0,
        WaitBoundary::T2Falling,
        wait_tstates != 0,
    ))
    .unwrap();
    for wait_index in 1..=u32::from(wait_tstates) {
        cpu.complete_memory_read_tstate(wait_for_key(
            io_key(transaction_id),
            wait_index,
            WaitBoundary::TwFalling,
            wait_index < u32::from(wait_tstates),
        ))
        .unwrap();
    }
    cpu.complete_memory_read_tstate(memory_io(transaction_id, data))
        .unwrap();
}

#[test]
fn im0_injected_jp_nn_partitioned_restore_matches_uninterrupted_execution() {
    let initial = Z80Registers {
        pc: 0x6700,
        r: 0xFE,
        ..Z80Registers::default()
    };
    let mut uninterrupted = im0_pending_cpu(initial);
    let mut restored = uninterrupted;

    let uninterrupted_intack =
        complete_im0_acknowledge_without_restore(&mut uninterrupted, 0xC3, 2);
    let restored_intack = complete_im0_acknowledge_with_wait(&mut restored, 0xC3, 2);
    assert_eq!(uninterrupted_intack, restored_intack);
    assert_eq!(uninterrupted.snapshot(), restored.snapshot());

    complete_im0_memory_read_cycle_without_restore(
        &mut uninterrupted,
        uninterrupted_intack + 1,
        initial.pc,
        0x34,
        2,
    );
    complete_im0_memory_read_cycle(&mut restored, restored_intack + 1, initial.pc, 0x34, 2);
    assert_eq!(uninterrupted.snapshot(), restored.snapshot());

    complete_im0_memory_read_cycle_without_restore(
        &mut uninterrupted,
        uninterrupted_intack + 2,
        initial.pc.wrapping_add(1),
        0x12,
        0,
    );
    complete_im0_memory_read_cycle(
        &mut restored,
        restored_intack + 2,
        initial.pc.wrapping_add(1),
        0x12,
        0,
    );
    assert_eq!(uninterrupted.snapshot(), restored.snapshot());
    assert_eq!(uninterrupted.registers().pc, 0x1234);

    assert_eq!(
        uninterrupted.acknowledge_instruction_boundary(),
        restored.acknowledge_instruction_boundary()
    );
    assert_eq!(uninterrupted.snapshot(), restored.snapshot());
}

#[test]
fn instruction_fetch_shifts_q_into_previous_and_clears_q() {
    let initial_state = Z80ArchitecturalState {
        q: Some(0xA5),
        q_previous: Some(0x3C),
        ..Z80ArchitecturalState::default()
    };
    let mut cpu = Z80::new_with_architectural_state(Z80Registers::default(), initial_state);

    cpu.begin_instruction().unwrap();

    let expected = Z80ArchitecturalState {
        q: Some(0),
        q_previous: Some(0xA5),
        ..initial_state
    };
    assert_eq!(cpu.architectural_state, expected);
}

#[test]
fn cb_flag_writers_update_q_and_res_set_leave_q_clear() {
    let registers = Z80Registers {
        bc: 0x8000,
        ..Z80Registers::default()
    };
    let state = Z80ArchitecturalState {
        q: Some(0x44),
        q_previous: Some(0x55),
        ..Z80ArchitecturalState::synthetic_zeroed()
    };
    let mut cpu = Z80::new_with_architectural_state(registers, state);

    execute_cb_register_instruction(&mut cpu, 0x00); // RLC B
    assert_eq!(cpu.registers().bc, 0x0100);
    assert_eq!(cpu.architectural_state().q_previous, Some(0x44));
    assert_eq!(
        cpu.architectural_state().q,
        Some(cpu.architectural_state().f)
    );

    let previous_q = cpu.architectural_state().q;
    cpu.acknowledge_instruction_boundary().unwrap();
    execute_cb_register_instruction(&mut cpu, 0x80); // RES 0,B
    assert_eq!(cpu.registers().bc, 0x0000);
    assert_eq!(cpu.architectural_state().q_previous, previous_q);
    assert_eq!(cpu.architectural_state().q, Some(0));
}

#[test]
fn reset_applies_documented_state_and_holds_three_tstates() {
    let registers = Z80Registers {
        pc: 0xFFFF,
        a: 0x12,
        bc: 0x3456,
        de: 0x789A,
        hl: 0xBCDE,
        sp: 0x9ABC,
        i: 0xA5,
        r: 0x7F,
    };
    let architectural_state = Z80ArchitecturalState {
        f: 0xD3,
        alternate: Z80AlternateRegisters {
            a: 0x56,
            f: 0x78,
            bc: 0x9ABC,
            de: 0xDEF0,
            hl: 0x1234,
        },
        ix: 0x2468,
        iy: 0x1357,
        iff1: true,
        iff2: true,
        interrupt_mode: Z80InterruptMode::Mode2,
        halted: true,
        ei_delay: true,
        int_accept_pending: true,
        interrupt_lines: Z80InterruptLines {
            int_level: true,
            nmi_level: true,
            nmi_edge_pending: true,
        },
        wz: Some(0xCAFE),
        q: Some(0xA5),
        q_previous: Some(0x5A),
    };
    let mut cpu =
        Z80::new_with_identity_and_architectural_state(registers, architectural_state, 7, 4);

    cpu.begin_reset(5, Z80ResetPolicy::unknown_extension_state())
        .unwrap();

    let reset_registers = cpu.registers();
    assert_eq!(reset_registers.pc, 0);
    assert_eq!(reset_registers.i, 0);
    assert_eq!(reset_registers.r, 0);
    assert_eq!(reset_registers.a, registers.a);
    assert_eq!(reset_registers.bc, registers.bc);
    assert_eq!(reset_registers.de, registers.de);
    assert_eq!(reset_registers.hl, registers.hl);
    assert_eq!(reset_registers.sp, registers.sp);

    let reset_architecture = cpu.architectural_state();
    assert_eq!(reset_architecture.f, architectural_state.f);
    assert_eq!(reset_architecture.alternate, architectural_state.alternate);
    assert_eq!(reset_architecture.ix, architectural_state.ix);
    assert_eq!(reset_architecture.iy, architectural_state.iy);
    assert!(!reset_architecture.iff1);
    assert!(!reset_architecture.iff2);
    assert_eq!(reset_architecture.interrupt_mode, Z80InterruptMode::Mode0);
    assert!(!reset_architecture.halted);
    assert!(!reset_architecture.ei_delay);
    assert!(!reset_architecture.int_accept_pending);
    assert!(reset_architecture.interrupt_lines.int_level);
    assert!(reset_architecture.interrupt_lines.nmi_level);
    assert!(!reset_architecture.interrupt_lines.nmi_edge_pending);
    assert_eq!(reset_architecture.wz, None);
    assert_eq!(reset_architecture.q, None);
    assert_eq!(reset_architecture.q_previous, None);
    assert_eq!(cpu.snapshot().generation, 5);

    assert_eq!(
        cpu.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: 0,
            phase: InternalTStatePhase::ResetT1,
        }
    );
    assert_eq!(cpu.begin_instruction(), Err(Z80Error::ResetInProgress));

    cpu.complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    let mid_reset = cpu.snapshot();
    assert_eq!(
        mid_reset.execution,
        Z80ExecutionSnapshot::ResetHold {
            remaining_tstates: 2,
        }
    );
    let mut restored = Z80::restore(mid_reset).unwrap();
    assert_eq!(
        restored.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: 0,
            phase: InternalTStatePhase::ResetT2,
        }
    );
    restored
        .complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(
        restored.next_action().unwrap(),
        Z80Action::InternalTState {
            opcode: 0,
            phase: InternalTStatePhase::ResetT3,
        }
    );
    restored
        .complete_internal_tstate(Z80TStateInput::default())
        .unwrap();
    assert_eq!(restored.next_action(), Err(Z80Error::NoInstructionActive));
    assert_eq!(restored.snapshot().version, Z80_SNAPSHOT_VERSION);
}

#[test]
fn reset_requires_a_strictly_newer_generation_without_mutation() {
    let mut cpu = Z80::new_with_identity(Z80Registers::default(), 7, 4);
    let before = cpu.snapshot();

    assert_eq!(
        cpu.begin_reset(4, Z80ResetPolicy::unknown_extension_state()),
        Err(Z80Error::InvalidResetGeneration)
    );
    assert_eq!(cpu.snapshot(), before);
}
