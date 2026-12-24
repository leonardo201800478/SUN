use sun_bus_core::WaitSource;
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
use sun_sms_memory::{BusRead, Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_chronos_bridge::{GrantDecision, Z80ChronosBridge};
use sun_z80_core::{
    M1Phase, MemoryReadPhase, MemoryWritePhase, Z80, Z80Action, Z80Registers, Z80TStateInput,
};

fn bridge(registers: Z80Registers) -> Z80ChronosBridge {
    // Fixture-only grid: three common ticks per Z80 T-state; not an SMS clock profile.
    let ratio = ClockRatio::new(1, 3).expect("valid fixture ratio");
    let clock = ClockDomain::new(ratio, MachineTime::ZERO);
    let cpu = Z80::new_with_identity(registers, 0x534D_5301, 0);
    let adapter = Z80BusAdapter::new(0x534D_5301, 0);
    Z80ChronosBridge::new(clock, cpu, adapter)
}

fn read_driven(memory: &SmsMemory, address: u16) -> u8 {
    match memory.read(address) {
        BusRead::Driven(value) => value,
        BusRead::OpenBus => 0xFF,
        BusRead::Unmapped => panic!("fixture accessed unmapped SMS address {address:#06X}"),
    }
}

fn read_register(registers: Z80Registers, field: u8) -> u8 {
    match field {
        0 => (registers.bc >> 8) as u8,
        1 => registers.bc as u8,
        2 => (registers.de >> 8) as u8,
        3 => registers.de as u8,
        4 => (registers.hl >> 8) as u8,
        5 => registers.hl as u8,
        7 => registers.a,
        _ => panic!("field {field} is not an 8-bit register"),
    }
}

fn write_register(registers: &mut Z80Registers, field: u8, value: u8) {
    match field {
        0 => registers.bc = (u16::from(value) << 8) | (registers.bc & 0x00FF),
        1 => registers.bc = (registers.bc & 0xFF00) | u16::from(value),
        2 => registers.de = (u16::from(value) << 8) | (registers.de & 0x00FF),
        3 => registers.de = (registers.de & 0xFF00) | u16::from(value),
        4 => registers.hl = (u16::from(value) << 8) | (registers.hl & 0x00FF),
        5 => registers.hl = (registers.hl & 0xFF00) | u16::from(value),
        7 => registers.a = value,
        _ => panic!("field {field} is not an 8-bit register"),
    }
}

fn execute_one_instruction(memory: &mut SmsMemory, bridge: &mut Z80ChronosBridge) -> u8 {
    bridge.begin_instruction().expect("begin instruction");

    loop {
        if matches!(
            bridge.cpu().next_action().expect("CPU action"),
            Z80Action::InstructionBoundary { .. }
        ) {
            return bridge
                .acknowledge_instruction_boundary()
                .expect("instruction boundary");
        }

        let grant = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .expect("CHRONOS grant")
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("unexpected constrained grant: {other:?}"),
        };

        let mut input = Z80TStateInput::default();
        match grant.action() {
            Z80Action::M1(pins) if pins.phase == M1Phase::T2 || pins.phase == M1Phase::Wait => {
                input.wait_observation = Some(
                    bridge
                        .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                        .expect("M1 WAIT sample"),
                );
            }
            Z80Action::M1(pins) if pins.opcode_sample => {
                let value = read_driven(memory, pins.address);
                input.opcode_sample =
                    Some(bridge.sample_read(grant, value).expect("opcode sample"));
            }
            Z80Action::MemoryRead(pins)
                if pins.phase == MemoryReadPhase::T2 || pins.phase == MemoryReadPhase::Wait =>
            {
                input.wait_observation = Some(
                    bridge
                        .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                        .expect("memory WAIT sample"),
                );
            }
            Z80Action::MemoryRead(pins) if pins.data_sample => {
                let value = read_driven(memory, pins.address);
                input.memory_sample =
                    Some(bridge.sample_read(grant, value).expect("memory sample"));
            }
            Z80Action::MemoryWrite(pins)
                if pins.phase == MemoryWritePhase::T2 || pins.phase == MemoryWritePhase::Wait =>
            {
                input.wait_observation = Some(
                    bridge
                        .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                        .expect("write WAIT sample"),
                );
            }
            Z80Action::MemoryWrite(pins) if pins.commit_boundary => {
                let effect_id = (u64::from(pins.address) << 8) | u64::from(pins.data);
                input.memory_commit = Some(
                    bridge
                        .commit_write_infallible(grant, effect_id, || {
                            memory.write(pins.address, pins.data);
                        })
                        .expect("exactly-once memory write"),
                );
            }
            _ => {}
        }

        bridge
            .complete_grant(grant, input)
            .expect("complete granted T-state");
    }
}

#[test]
fn z80_loads_immediate_operand_from_sms_cartridge_memory() {
    let cartridge = Cartridge::new_linear(vec![0x3E, 0x42]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let mut cpu = bridge(Z80Registers::default());

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x3E);
    assert_eq!(cpu.cpu().registers().a, 0x42);
    assert_eq!(cpu.cpu().registers().pc, 2);
}

#[test]
fn z80_loads_accumulator_indirect_bc_from_sms_system_ram() {
    let cartridge = Cartridge::new_linear(vec![0x0A]).unwrap();
    let mut ram = [0; SYSTEM_RAM_BYTES];
    ram[0x0234] = 0x6D;
    let mut memory = SmsMemory::new(cartridge, MemoryControl::from_port_value(0xAB), ram);
    let registers = Z80Registers {
        bc: 0xC234,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x0A);
    assert_eq!(cpu.cpu().registers().a, 0x6D);
    assert_eq!(cpu.cpu().registers().pc, 1);
    // Seven Z80 T-states on the synthetic 1:3 fixture grid; not an SMS profile.
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(21));
}

#[test]
fn z80_loads_accumulator_indirect_de_from_sms_system_ram() {
    let cartridge = Cartridge::new_linear(vec![0x1A]).unwrap();
    let mut ram = [0; SYSTEM_RAM_BYTES];
    ram[0x0456] = 0x5E;
    let mut memory = SmsMemory::new(cartridge, MemoryControl::from_port_value(0xAB), ram);
    let registers = Z80Registers {
        de: 0xC456,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x1A);
    assert_eq!(cpu.cpu().registers().a, 0x5E);
    assert_eq!(cpu.cpu().registers().pc, 1);
    // Seven Z80 T-states on the synthetic 1:3 fixture grid; not an SMS profile.
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(21));
}

#[test]
fn z80_loads_accumulator_indirect_hl_from_sms_system_ram() {
    let cartridge = Cartridge::new_linear(vec![0x7E]).unwrap();
    let mut ram = [0; SYSTEM_RAM_BYTES];
    ram[0x0123] = 0xA5;
    let mut memory = SmsMemory::new(cartridge, MemoryControl::from_port_value(0xAB), ram);
    let registers = Z80Registers {
        hl: 0xC123,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x7E);
    assert_eq!(cpu.cpu().registers().a, 0xA5);
    assert_eq!(cpu.cpu().registers().pc, 1);
    // Seven Z80 T-states on the synthetic 1:3 fixture grid; not an SMS profile.
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(21));
}

#[test]
fn z80_memory_write_commits_to_mirrored_sms_system_ram() {
    let cartridge = Cartridge::new_linear(vec![0x77]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0xA5,
        hl: 0xC123,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x77);
    assert_eq!(memory.read(0xC123), BusRead::Driven(0xA5));
    assert_eq!(memory.read(0xE123), BusRead::Driven(0xA5));
}

#[test]
fn z80_commits_mapper_register_write_at_wr_deassertion() {
    let mut rom = vec![0; 4 * 0x4000];
    for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
        bytes.fill(bank as u8);
    }
    rom[0] = 0x77;
    let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 3,
        hl: 0xFFFD,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x77);
    assert_eq!(memory.cartridge().sega_bank(0), Some(3));
    assert_eq!(memory.read(0x0400), BusRead::Driven(3));
    assert_eq!(memory.read(0xFFFD), BusRead::Driven(3));
}

#[test]
fn z80_stores_accumulator_indirect_bc_to_sms_system_ram() {
    let cartridge = Cartridge::new_linear(vec![0x02]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0xA6,
        bc: 0xC234,
        de: 0xD345,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x02);
    assert_eq!(memory.read(0xC234), BusRead::Driven(0xA6));
    assert_eq!(memory.read(0xE234), BusRead::Driven(0xA6));
}

#[test]
fn z80_stores_accumulator_indirect_de_to_sms_system_ram() {
    let cartridge = Cartridge::new_linear(vec![0x12]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0x5B,
        bc: 0xC234,
        de: 0xC456,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x12);
    assert_eq!(memory.read(0xC456), BusRead::Driven(0x5B));
    assert_eq!(memory.read(0xE456), BusRead::Driven(0x5B));
}

#[test]
fn z80_loads_all_registers_from_immediate_sms_cartridge_bytes() {
    for (opcode, expected) in [
        (0x06, (0x11, 0xAA33, 0x4455, 0x6677)),
        (0x0E, (0x11, 0x22AA, 0x4455, 0x6677)),
        (0x16, (0x11, 0x2233, 0xAA55, 0x6677)),
        (0x1E, (0x11, 0x2233, 0x44AA, 0x6677)),
        (0x26, (0x11, 0x2233, 0x4455, 0xAA77)),
        (0x2E, (0x11, 0x2233, 0x4455, 0x66AA)),
        (0x3E, (0xAA, 0x2233, 0x4455, 0x6677)),
    ] {
        let cartridge = Cartridge::new_linear(vec![opcode, 0xAA]).unwrap();
        let mut memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let registers = Z80Registers {
            pc: 0,
            a: 0x11,
            bc: 0x2233,
            de: 0x4455,
            hl: 0x6677,
            ..Z80Registers::default()
        };
        let mut cpu = bridge(registers);

        assert_eq!(execute_one_instruction(&mut memory, &mut cpu), opcode);
        let actual = cpu.cpu().registers();
        assert_eq!((actual.a, actual.bc, actual.de, actual.hl), expected);
        assert_eq!(actual.pc, 2);
    }
}

#[test]
fn z80_stores_immediate_operand_to_hl_via_sms_memory() {
    let cartridge = Cartridge::new_linear(vec![0x36, 0xA9]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0x55,
        hl: 0xC345,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x36);
    assert_eq!(memory.read(0xC345), BusRead::Driven(0xA9));
    assert_eq!(memory.read(0xE345), BusRead::Driven(0xA9));
    assert_eq!(cpu.cpu().registers().pc, 2);
    assert_eq!(cpu.cpu().registers().hl, 0xC345);
    assert_eq!(cpu.cpu().registers().a, 0x55);
}

#[test]
fn z80_loads_bc_de_hl_from_little_endian_immediates_in_sms_memory() {
    for (opcode, expected_bc, expected_de, expected_hl) in [
        (0x01, 0x1234, 0xCCDD, 0xEEFF),
        (0x11, 0xAABB, 0x1234, 0xEEFF),
        (0x21, 0xAABB, 0xCCDD, 0x1234),
    ] {
        let cartridge = Cartridge::new_linear(vec![opcode, 0x34, 0x12]).unwrap();
        let mut memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let registers = Z80Registers {
            a: 0x55,
            bc: 0xAABB,
            de: 0xCCDD,
            hl: 0xEEFF,
            ..Z80Registers::default()
        };
        let mut cpu = bridge(registers);

        assert_eq!(execute_one_instruction(&mut memory, &mut cpu), opcode);
        let actual = cpu.cpu().registers();
        assert_eq!(actual.a, 0x55);
        assert_eq!(actual.bc, expected_bc);
        assert_eq!(actual.de, expected_de);
        assert_eq!(actual.hl, expected_hl);
        assert_eq!(actual.pc, 3);
    }
}

#[test]
fn z80_stores_register_bytes_through_hl_to_sms_memory() {
    for (opcode, expected_data) in [
        (0x70, 0x22),
        (0x71, 0x33),
        (0x72, 0x44),
        (0x73, 0x55),
        (0x74, 0xC3),
        (0x75, 0x45),
    ] {
        let cartridge = Cartridge::new_linear(vec![opcode]).unwrap();
        let mut memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let registers = Z80Registers {
            a: 0x5A,
            bc: 0x2233,
            de: 0x4455,
            hl: 0xC345,
            ..Z80Registers::default()
        };
        let mut cpu = bridge(registers);

        assert_eq!(execute_one_instruction(&mut memory, &mut cpu), opcode);
        assert_eq!(memory.read(0xC345), BusRead::Driven(expected_data));
        assert_eq!(memory.read(0xE345), BusRead::Driven(expected_data));
        assert_eq!(cpu.cpu().registers().pc, 1);
        assert_eq!(cpu.cpu().registers().hl, 0xC345);
    }
}

#[test]
fn z80_loads_registers_from_hl_indirect_sms_ram() {
    for (opcode, expected_a, expected_bc, expected_de, expected_hl) in [
        (0x46, 0x5A, 0xA933, 0x4455, 0xC345),
        (0x4E, 0x5A, 0x22A9, 0x4455, 0xC345),
        (0x56, 0x5A, 0x2233, 0xA955, 0xC345),
        (0x5E, 0x5A, 0x2233, 0x44A9, 0xC345),
        (0x66, 0x5A, 0x2233, 0x4455, 0xA945),
        (0x6E, 0x5A, 0x2233, 0x4455, 0xC3A9),
    ] {
        let cartridge = Cartridge::new_linear(vec![opcode]).unwrap();
        let mut ram = [0; SYSTEM_RAM_BYTES];
        ram[0x345] = 0xA9;
        let mut memory = SmsMemory::new(cartridge, MemoryControl::from_port_value(0xAB), ram);
        let registers = Z80Registers {
            a: 0x5A,
            bc: 0x2233,
            de: 0x4455,
            hl: 0xC345,
            ..Z80Registers::default()
        };
        let mut cpu = bridge(registers);

        assert_eq!(execute_one_instruction(&mut memory, &mut cpu), opcode);
        let actual = cpu.cpu().registers();
        assert_eq!(actual.a, expected_a);
        assert_eq!(actual.bc, expected_bc);
        assert_eq!(actual.de, expected_de);
        assert_eq!(actual.hl, expected_hl);
        assert_eq!(actual.pc, 1);
    }
}

#[test]
fn z80_register_to_register_transfers_fetch_from_sms_cartridge_memory() {
    // Z80 register fields: B=0, C=1, D=2, E=3, H=4, L=5, A=7.
    // All 49 register-only opcodes execute through the M1 grant/sample path.
    let register_fields = [0_u8, 1, 2, 3, 4, 5, 7];
    let initial = Z80Registers {
        pc: 0,
        a: 0x78,
        bc: 0x1223,
        de: 0x3445,
        hl: 0x5667,
        sp: 0xF000,
        i: 0x9A,
        r: 0xFF,
    };

    for destination in register_fields {
        for source in register_fields {
            let opcode = 0x40 | (destination << 3) | source;
            let cartridge = Cartridge::new_linear(vec![opcode]).unwrap();
            let mut memory = SmsMemory::new(
                cartridge,
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
            );
            let mut cpu = bridge(initial);

            assert_eq!(
                execute_one_instruction(&mut memory, &mut cpu),
                opcode,
                "opcode {opcode:#04X}"
            );

            let mut expected = initial;
            let source_value = read_register(initial, source);
            write_register(&mut expected, destination, source_value);
            expected.pc = 1;
            expected.r = 0x80;
            assert_eq!(cpu.cpu().registers(), expected, "opcode {opcode:#04X}");
            // M1 is four T-states. This 1:3 grid is a synthetic fixture only.
            assert_eq!(
                cpu.current_time(),
                MachineTime::from_ticks(12),
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu.clock().total_cycles(), 4, "opcode {opcode:#04X}");
            assert!(!cpu.adapter().has_pending_transaction());
            assert_eq!(memory.read(0xC000), BusRead::Driven(0));
            assert_eq!(memory.read(0xE000), BusRead::Driven(0));
        }
    }
}

#[test]
fn z80_register_to_register_fetches_from_selected_sega_mapper_bank() {
    let mut rom = vec![0; 4 * 0x4000];
    rom[0x4000] = 0x78; // LD A,B in cartridge slot 1, selected bank 1.
    let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        pc: 0x4000,
        a: 0x11,
        bc: 0xA9_33,
        de: 0x4455,
        hl: 0x6677,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x78);
    let actual = cpu.cpu().registers();
    assert_eq!(actual.a, 0xA9);
    assert_eq!(actual.bc, 0xA933);
    assert_eq!(actual.de, 0x4455);
    assert_eq!(actual.hl, 0x6677);
    assert_eq!(actual.pc, 0x4001);
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(12));
    assert_eq!(cpu.clock().total_cycles(), 4);
    assert!(!cpu.adapter().has_pending_transaction());
}

#[test]
fn z80_loads_stack_pointer_from_little_endian_sms_cartridge_operands() {
    let cartridge = Cartridge::new_linear(vec![0x31, 0x34, 0x12]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0xA5,
        bc: 0x2233,
        de: 0x4455,
        hl: 0x6677,
        sp: 0xBEEF,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x31);
    let actual = cpu.cpu().registers();
    assert_eq!(actual.sp, 0x1234);
    assert_eq!(actual.a, 0xA5);
    assert_eq!(actual.bc, 0x2233);
    assert_eq!(actual.de, 0x4455);
    assert_eq!(actual.hl, 0x6677);
    assert_eq!(actual.pc, 3);
    let cpu_snapshot = cpu.cpu().snapshot();
    assert_eq!(cpu_snapshot.registers.sp, 0x1234);
    assert!(Z80::restore(cpu_snapshot).is_ok());
    // This is a CPU-component snapshot only, not a composed machine snapshot.
    // M1 + two operand reads: ten T-states on the synthetic 1:3 fixture grid.
    assert_eq!(cpu.clock().total_cycles(), 10);
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(30));
    assert!(!cpu.adapter().has_pending_transaction());
    assert_eq!(memory.read(0xC000), BusRead::Driven(0));
}

#[test]
fn z80_stores_accumulator_to_absolute_sms_ram_address() {
    let cartridge = Cartridge::new_linear(vec![0x32, 0x23, 0xC1]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0xA9,
        bc: 0x2233,
        de: 0x4455,
        hl: 0x6677,
        sp: 0xBEEF,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x32);
    let actual = cpu.cpu().registers();
    assert_eq!(actual.a, 0xA9);
    assert_eq!(actual.bc, 0x2233);
    assert_eq!(actual.de, 0x4455);
    assert_eq!(actual.hl, 0x6677);
    assert_eq!(actual.sp, 0xBEEF);
    assert_eq!(actual.pc, 3);
    assert_eq!(cpu.clock().total_cycles(), 13);
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(39));
    assert!(!cpu.adapter().has_pending_transaction());
    assert_eq!(memory.read(0xC123), BusRead::Driven(0xA9));
    assert_eq!(memory.read(0xE123), BusRead::Driven(0xA9));

    let snapshot = cpu.cpu().snapshot();
    assert_eq!(snapshot.registers.a, 0xA9);
    assert!(sun_z80_core::Z80::restore(snapshot).is_ok());
}

#[test]
fn z80_loads_accumulator_from_absolute_sms_ram_address() {
    let cartridge = Cartridge::new_linear(vec![0x3A, 0x23, 0xC1]).unwrap();
    let mut ram = [0; SYSTEM_RAM_BYTES];
    ram[0x123] = 0xA9;
    let mut memory = SmsMemory::new(cartridge, MemoryControl::from_port_value(0xAB), ram);
    let registers = Z80Registers {
        a: 0x55,
        bc: 0x2233,
        de: 0x4455,
        hl: 0x6677,
        sp: 0xBEEF,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x3A);
    let actual = cpu.cpu().registers();
    assert_eq!(actual.a, 0xA9);
    assert_eq!(actual.bc, 0x2233);
    assert_eq!(actual.de, 0x4455);
    assert_eq!(actual.hl, 0x6677);
    assert_eq!(actual.sp, 0xBEEF);
    assert_eq!(actual.pc, 3);
    assert_eq!(cpu.clock().total_cycles(), 13);
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(39));
    assert!(!cpu.adapter().has_pending_transaction());
    assert_eq!(memory.read(0xC123), BusRead::Driven(0xA9));

    let snapshot = cpu.cpu().snapshot();
    assert_eq!(snapshot.registers.a, 0xA9);
    assert!(sun_z80_core::Z80::restore(snapshot).is_ok());
}

#[test]
fn z80_loads_hl_from_absolute_sms_ram_address() {
    let cartridge = Cartridge::new_linear(vec![0x2A, 0x23, 0xC1]).unwrap();
    let mut ram = [0; SYSTEM_RAM_BYTES];
    ram[0x123] = 0xA9;
    ram[0x124] = 0x5C;
    let mut memory = SmsMemory::new(cartridge, MemoryControl::from_port_value(0xAB), ram);
    let registers = Z80Registers {
        a: 0x55,
        bc: 0x2233,
        de: 0x4455,
        hl: 0x6677,
        sp: 0xBEEF,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x2A);
    let actual = cpu.cpu().registers();
    assert_eq!(actual.hl, 0x5CA9);
    assert_eq!(actual.a, 0x55);
    assert_eq!(actual.bc, 0x2233);
    assert_eq!(actual.de, 0x4455);
    assert_eq!(actual.sp, 0xBEEF);
    assert_eq!(actual.pc, 3);
    assert_eq!(cpu.clock().total_cycles(), 16);
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(48));
    assert!(!cpu.adapter().has_pending_transaction());
    assert_eq!(memory.read(0xC123), BusRead::Driven(0xA9));
    assert_eq!(memory.read(0xC124), BusRead::Driven(0x5C));

    let snapshot = cpu.cpu().snapshot();
    assert_eq!(snapshot.registers.hl, 0x5CA9);
    assert!(sun_z80_core::Z80::restore(snapshot).is_ok());
}

#[test]
fn z80_stores_hl_to_absolute_sms_ram_address() {
    let cartridge = Cartridge::new_linear(vec![0x22, 0x23, 0xC1]).unwrap();
    let mut memory = SmsMemory::new(
        cartridge,
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let registers = Z80Registers {
        a: 0x77,
        bc: 0x2233,
        de: 0x4455,
        hl: 0x5CA9,
        sp: 0xBEEF,
        ..Z80Registers::default()
    };
    let mut cpu = bridge(registers);

    assert_eq!(execute_one_instruction(&mut memory, &mut cpu), 0x22);
    let actual = cpu.cpu().registers();
    assert_eq!(actual.hl, 0x5CA9);
    assert_eq!(actual.a, 0x77);
    assert_eq!(actual.bc, 0x2233);
    assert_eq!(actual.de, 0x4455);
    assert_eq!(actual.sp, 0xBEEF);
    assert_eq!(actual.pc, 3);
    assert_eq!(cpu.clock().total_cycles(), 16);
    assert_eq!(cpu.current_time(), MachineTime::from_ticks(48));
    assert!(!cpu.adapter().has_pending_transaction());
    assert_eq!(memory.read(0xC123), BusRead::Driven(0xA9));
    assert_eq!(memory.read(0xC124), BusRead::Driven(0x5C));
    assert_eq!(memory.read(0xE123), BusRead::Driven(0xA9));
    assert_eq!(memory.read(0xE124), BusRead::Driven(0x5C));

    let snapshot = cpu.cpu().snapshot();
    assert!(Z80::restore(snapshot).is_ok());
}
