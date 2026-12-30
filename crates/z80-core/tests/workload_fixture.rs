//! Fixture externo de workload do núcleo Z80 (P0.1 da auditoria 2026-12-22).
//!
//! Dirige o `Z80` público T-state a T-state contra uma RAM sintética de 64 KiB,
//! respondendo a cada `Z80Action` com samples/commits montados via `sun-bus-core`
//! — o mesmo protocolo usado pelos testes internos de `lib.rs`, aqui exposto como
//! harness reutilizável e nomeado. Não usa CHRONOS, não usa ROM comercial e não
//! alega timing físico de SMS: o escopo é exclusivamente "quais opcodes o core
//! executa, com quais ciclos de barramento, e onde ele falha explicitamente".
//!
//! Protocolo de identidade (espelha os testes internos de I/O de `lib.rs`):
//! a CPU do fixture é construída com `new_with_identity(regs, 1, 1)`, logo
//! `cpu.transaction_key(id)` = `{owner:1, id, generation:1}` para TODAS as
//! operações (M1, memória e I/O). As autorizações de I/O de fixture usam
//! `IoCommitRuntimeIdentity(1, 1)`, casando com `io_commit_plan_valid` /
//! `io_read_authorization_valid` do bus-core.
//!
//! Observações de WAIT: `PendingBusTransaction::record_wait_sample` exige
//! sequência contígua de sample_ids (0, 1, 2, …) no MESMO ledger, com
//! `record_automatic_tw` entre o sample 0 (T2) e o sample 1 (Tw) nas operações
//! de I/O. Por isso cada helper abaixo reconstrói a sequência completa a partir
//! do sample 0 e devolve apenas a observação do sample pedido — exatamente como
//! `wait_for_key`/`io_write_wait_for` nos testes internos. O caminho padrão do
//! fixture não afirma WAIT externo; os testes E5 de DDCB/FDCB habilitam
//! explicitamente um WAIT por transação de memória para validar suspensão e
//! retomada com snapshot.
//!
//! Duas peças:
//! 1. `sms_boot_workload_runs_to_completion` — programa sintético em estilo de
//!    boot inicial de SMS (pilha, registradores VDP via OUT, limpeza de VRAM por
//!    loop `(HL)`, CALL/RET, DJNZ, JP) executado até a fronteira final.
//! 2. `opcode_probe_classifies_every_base_and_ed_byte` — sonda opcode a opcode:
//!    para cada byte base (e cada segundo byte ED) registra se o core conclui a
//!    instrução, falha com `UnsupportedOpcode` ou bloqueia por outro motivo.
//!    O resultado alimenta a matriz de cobertura em
//!    `docs/sms/Z80_COVERAGE_MATRIX_20261222.md`.

use std::collections::BTreeMap;

use sha1::{Digest, Sha1};

use sun_bus_core::{
    BusBoundary, BusOperation, CommitPlan, EvidenceClass, PendingBusTransaction, SamplePlan,
    TransactionDescriptor, TransactionKey, WaitBoundary, WaitObservation, WaitSource,
};
use sun_device_contracts::{
    DeviceIdentity, DeviceRevision, EvidenceClass as DeviceEvidenceClass, IoCommitAuthorization,
    IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection, IoOperationId,
    IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
    IoReadEffectDisposition, IoReadOperationContract, IoReadSampleBoundary, PortMatch,
    ProfileIdentity, SoftwareDeviceModelIdentity, TestEvidence,
};
use sun_z80_core::{
    IoCyclePhase, M1Phase, MemoryReadPhase, MemoryWritePhase, Z80, Z80Action,
    Z80AlternateRegisters, Z80ArchitecturalState, Z80Error, Z80Registers, Z80TStateInput,
};

/// Identidade da CPU do fixture (owner/generation), idêntica à dos testes
/// internos de I/O: `Z80::new_with_identity(regs, 1, 1)`.
const CPU_OWNER: u64 = 1;
const CPU_GENERATION: u64 = 1;

const ED_IMPLEMENTED_OPCODES: [u8; 78] = [
    0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F,
    0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F,
    0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x6F,
    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0xA0, 0xA1,
    0xA2, 0xA3, 0xA8, 0xA9, 0xAA, 0xAB, 0xB0, 0xB1, 0xB2, 0xB3, 0xB8, 0xB9, 0xBA, 0xBB,
];

fn key(id: u64) -> TransactionKey {
    TransactionKey {
        owner: CPU_OWNER,
        id,
        generation: CPU_GENERATION,
    }
}

fn new_cpu(registers: Z80Registers) -> Z80 {
    Z80::new_with_identity(registers, CPU_OWNER, CPU_GENERATION)
}

/// Reconstrói a sequência de samples de WAIT até `sample_id` num ledger novo e
/// devolve a observação final. `make_descriptor` fornece o descritor da
/// operação; `automatic_tw` indica operação de I/O (Tw automático obrigatório
/// entre o sample 0 e o sample 1).
fn wait_observation(
    make_descriptor: impl FnOnce() -> TransactionDescriptor,
    transaction_key: TransactionKey,
    sample_id: u32,
    automatic_tw: bool,
) -> WaitObservation {
    wait_observation_with_final_assertion(
        make_descriptor,
        transaction_key,
        sample_id,
        automatic_tw,
        false,
    )
}

fn wait_observation_with_final_assertion(
    make_descriptor: impl FnOnce() -> TransactionDescriptor,
    transaction_key: TransactionKey,
    sample_id: u32,
    automatic_tw: bool,
    final_asserted: bool,
) -> WaitObservation {
    let mut ledger = PendingBusTransaction::new(make_descriptor()).unwrap();
    ledger.begin().unwrap();
    let mut observation = None;
    for index in 0..=sample_id {
        if automatic_tw && index == 1 {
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
                    if index == sample_id {
                        final_asserted
                    } else {
                        true
                    },
                )
                .unwrap(),
        );
    }
    observation.unwrap()
}

fn wait_input(
    make_descriptor: impl FnOnce() -> TransactionDescriptor,
    transaction_key: TransactionKey,
    sample_id: u32,
    automatic_tw: bool,
) -> Z80TStateInput {
    Z80TStateInput {
        wait_observation: Some(wait_observation(
            make_descriptor,
            transaction_key,
            sample_id,
            automatic_tw,
        )),
        ..Z80TStateInput::default()
    }
}

fn wait_input_with_final_assertion(
    make_descriptor: impl FnOnce() -> TransactionDescriptor,
    transaction_key: TransactionKey,
    sample_id: u32,
    automatic_tw: bool,
    final_asserted: bool,
) -> Z80TStateInput {
    Z80TStateInput {
        wait_observation: Some(wait_observation_with_final_assertion(
            make_descriptor,
            transaction_key,
            sample_id,
            automatic_tw,
            final_asserted,
        )),
        ..Z80TStateInput::default()
    }
}

/// WAIT de M1 / leitura de memória (ledger MemoryRead, sem Tw automático).
fn wait_input_memory(transaction_key: TransactionKey, sample_id: u32) -> Z80TStateInput {
    wait_input_memory_with_final_assertion(transaction_key, sample_id, false)
}

fn wait_input_memory_with_final_assertion(
    transaction_key: TransactionKey,
    sample_id: u32,
    final_asserted: bool,
) -> Z80TStateInput {
    wait_input_with_final_assertion(
        || {
            TransactionDescriptor::new(
                transaction_key,
                BusOperation::MemoryRead,
                0,
                None,
                &[SamplePlan {
                    marker_id: 0,
                    boundary: BusBoundary::MemoryReadT3,
                    evidence: EvidenceClass::Inference,
                }],
                &[],
                false,
            )
            .unwrap()
        },
        transaction_key,
        sample_id,
        false,
        final_asserted,
    )
}

/// WAIT de escrita em memória (ledger MemoryWrite).
fn wait_input_memory_write(
    transaction_key: TransactionKey,
    address: u16,
    data: u8,
    sample_id: u32,
) -> Z80TStateInput {
    wait_input_memory_write_with_final_assertion(transaction_key, address, data, sample_id, false)
}

fn wait_input_memory_write_with_final_assertion(
    transaction_key: TransactionKey,
    address: u16,
    data: u8,
    sample_id: u32,
    final_asserted: bool,
) -> Z80TStateInput {
    wait_input_with_final_assertion(
        || TransactionDescriptor::memory_write(transaction_key, address, data).unwrap(),
        transaction_key,
        sample_id,
        false,
        final_asserted,
    )
}

/// WAIT de leitura de I/O (ledger IoRead autorizado, com Tw automático).
fn wait_input_io_read(
    transaction_key: TransactionKey,
    port_address: u16,
    sample_id: u32,
) -> Z80TStateInput {
    wait_input(
        || {
            TransactionDescriptor::io_read_authorized(
                transaction_key,
                port_address,
                io_read_authorization(port_address),
            )
            .unwrap()
        },
        transaction_key,
        sample_id,
        true,
    )
}

/// WAIT de escrita de I/O (ledger IoWrite, com Tw automático).
fn wait_input_io_write(
    transaction_key: TransactionKey,
    port_address: u16,
    data: u8,
    sample_id: u32,
) -> Z80TStateInput {
    wait_input(
        || {
            TransactionDescriptor::io_write(
                transaction_key,
                port_address,
                data,
                io_write_plan(port_address),
            )
            .unwrap()
        },
        transaction_key,
        sample_id,
        true,
    )
}

fn opcode_input(transaction_key: TransactionKey, byte: u8) -> Z80TStateInput {
    let mut ledger = PendingBusTransaction::new(
        TransactionDescriptor::opcode_fetch(transaction_key, 0).unwrap(),
    )
    .unwrap();
    ledger.begin().unwrap();
    let sample = ledger
        .sample(transaction_key, 0, BusBoundary::M1OpcodeT3, u64::from(byte))
        .unwrap();
    Z80TStateInput {
        opcode_sample: Some(sample),
        ..Z80TStateInput::default()
    }
}

fn memory_read_input(transaction_key: TransactionKey, byte: u8) -> Z80TStateInput {
    let mut ledger =
        PendingBusTransaction::new(TransactionDescriptor::memory_read(transaction_key, 0).unwrap())
            .unwrap();
    ledger.begin().unwrap();
    let sample = ledger
        .sample(
            transaction_key,
            0,
            BusBoundary::MemoryReadT3,
            u64::from(byte),
        )
        .unwrap();
    Z80TStateInput {
        memory_sample: Some(sample),
        ..Z80TStateInput::default()
    }
}

fn memory_write_input(transaction_key: TransactionKey, address: u16, data: u8) -> Z80TStateInput {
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

fn io_read_authorization(port_address: u16) -> IoReadAuthorization {
    IoReadAuthorization::test_fixture(
        IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-z80-workload-fixture", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-z80-workload-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-workload-fixture", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("sms1.vdp.read-data-fixture").unwrap(),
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
            source_locator: "test://z80/workload-fixture",
            source_revision: "workload-fixture-1",
            observation_scenario: Some("fixture-port-read"),
        },
        IoCommitRuntimeIdentity::new(CPU_OWNER, CPU_GENERATION).unwrap(),
    )
    .unwrap()
}

fn io_write_plan(port_address: u16) -> CommitPlan {
    let authorization = IoCommitAuthorization::test_fixture(
        IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-z80-workload-fixture", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-z80-workload-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-workload-fixture", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("sms1.vdp.write-fixture").unwrap(),
            PortMatch::new(port_address, u16::MAX).unwrap(),
            IoDirection::Write,
        ),
        TestEvidence {
            digest: [0xA5; 32],
            class: DeviceEvidenceClass::Observation,
            source_locator: "test://z80/workload-fixture",
            source_revision: "workload-fixture-1",
            observation_scenario: Some("fixture-port-write"),
        },
        IoCommitRuntimeIdentity::new(CPU_OWNER, CPU_GENERATION).unwrap(),
    )
    .unwrap();
    CommitPlan {
        marker_id: 0,
        boundary: BusBoundary::IoWriteOperationCompletion,
        evidence: EvidenceClass::Observation,
        authorization: Some(authorization),
    }
}

fn io_read_input(transaction_key: TransactionKey, port_address: u16, byte: u8) -> Z80TStateInput {
    let descriptor = TransactionDescriptor::io_read_authorized(
        transaction_key,
        port_address,
        io_read_authorization(port_address),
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
            u64::from(byte),
        )
        .unwrap();
    Z80TStateInput {
        io_sample: Some(sample),
        ..Z80TStateInput::default()
    }
}

fn io_write_input(transaction_key: TransactionKey, port_address: u16, data: u8) -> Z80TStateInput {
    let plan = io_write_plan(port_address);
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
    let effect_id = (u64::from(port_address) << 8) | u64::from(data);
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

/// RAM sintética + trilhas de leitura/escrita de memória e I/O do fixture.
#[derive(Default)]
struct FixtureBus {
    ram: BTreeMap<u16, u8>,
    io_writes: Vec<(u16, u8)>,
    io_read_byte: u8,
    tstates: u64,
    /// Próximo sample_id de WAIT por chave de transação (fases Tw).
    wait_samples: BTreeMap<(u64, u64, u64), u32>,
    memory_reads: Vec<u16>,
    memory_writes: Vec<(u16, u8)>,
    executed: Vec<(u16, u8)>, // (endereço, opcode) de cada instrução concluída
}

impl FixtureBus {
    fn load(&mut self, origin: u16, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.ram.insert(origin.wrapping_add(i as u16), *b);
        }
    }
    fn read(&self, address: u16) -> u8 {
        self.ram.get(&address).copied().unwrap_or(0)
    }
    fn next_wait_sample(&mut self, transaction_key: TransactionKey) -> u32 {
        let k = (
            transaction_key.owner,
            transaction_key.id,
            transaction_key.generation,
        );
        let id = self.wait_samples.entry(k).or_insert(1);
        let sample_id = *id;
        *id += 1;
        sample_id
    }
}

/// Executa UMA instrução completa do início à fronteira, respondendo a cada ação.
/// Retorna o opcode concluído. Propaga `UnsupportedOpcode` e demais erros.
fn run_one_instruction(cpu: &mut Z80, bus: &mut FixtureBus) -> Result<u8, Z80Error> {
    run_one_instruction_inner(cpu, bus, false, false)
}

fn run_one_instruction_with_snapshot_roundtrip(
    cpu: &mut Z80,
    bus: &mut FixtureBus,
) -> Result<u8, Z80Error> {
    run_one_instruction_inner(cpu, bus, true, false)
}

fn run_one_instruction_with_memory_wait(
    cpu: &mut Z80,
    bus: &mut FixtureBus,
) -> Result<u8, Z80Error> {
    run_one_instruction_inner(cpu, bus, false, true)
}

fn run_one_instruction_with_memory_wait_and_snapshot_roundtrip(
    cpu: &mut Z80,
    bus: &mut FixtureBus,
) -> Result<u8, Z80Error> {
    run_one_instruction_inner(cpu, bus, true, true)
}

fn run_one_instruction_inner(
    cpu: &mut Z80,
    bus: &mut FixtureBus,
    snapshot_roundtrip: bool,
    wait_memory_transactions: bool,
) -> Result<u8, Z80Error> {
    cpu.begin_instruction()?;
    let mut guard = 0u32;
    loop {
        guard += 1;
        assert!(guard < 10_000, "instrução não terminou (loop de fixture)");
        if snapshot_roundtrip {
            let snapshot = cpu.snapshot();
            match Z80::restore(snapshot) {
                Ok(restored) => *cpu = restored,
                Err(error) => {
                    eprintln!(
                        "snapshot restore failed before next action: {error:?}; snapshot={snapshot:#?}"
                    );
                    return Err(error);
                }
            }
        }
        let dbg_action = cpu.next_action();
        if std::env::var("Z80_FIXTURE_DEBUG").is_ok() {
            eprintln!(
                "step={} action={:?} pc={:#06x}",
                guard,
                dbg_action,
                cpu.registers().pc
            );
        }
        match dbg_action? {
            Z80Action::InstructionBoundary { opcode } => {
                let pc = cpu.registers().pc;
                bus.executed.push((pc, opcode));
                return cpu.acknowledge_instruction_boundary();
            }
            Z80Action::M1(pins) => {
                bus.tstates += 1;
                let input = match pins.phase {
                    M1Phase::T1 | M1Phase::T4 => Z80TStateInput::default(),
                    M1Phase::T2 => wait_input_memory(key(pins.transaction_id), 0),
                    M1Phase::Wait => {
                        let sid = bus.next_wait_sample(key(pins.transaction_id));
                        wait_input_memory(key(pins.transaction_id), sid)
                    }
                    M1Phase::T3 => opcode_input(key(pins.transaction_id), bus.read(pins.address)),
                };
                cpu.complete_m1_tstate(input)?;
            }
            Z80Action::MemoryRead(pins) => {
                bus.tstates += 1;
                let input = match pins.phase {
                    MemoryReadPhase::T1 | MemoryReadPhase::T4 => Z80TStateInput::default(),
                    MemoryReadPhase::T2 => {
                        let final_asserted = wait_memory_transactions;
                        wait_input_memory_with_final_assertion(
                            key(pins.transaction_id),
                            0,
                            final_asserted,
                        )
                    }
                    MemoryReadPhase::Wait => {
                        let sid = bus.next_wait_sample(key(pins.transaction_id));
                        wait_input_memory_with_final_assertion(key(pins.transaction_id), sid, false)
                    }
                    MemoryReadPhase::T3 => {
                        bus.memory_reads.push(pins.address);
                        memory_read_input(key(pins.transaction_id), bus.read(pins.address))
                    }
                };
                cpu.complete_memory_read_tstate(input)?;
            }
            Z80Action::MemoryWrite(pins) => {
                bus.tstates += 1;
                let input = match pins.phase {
                    MemoryWritePhase::T1 => Z80TStateInput::default(),
                    MemoryWritePhase::T2 => {
                        if wait_memory_transactions {
                            wait_input_memory_write_with_final_assertion(
                                key(pins.transaction_id),
                                pins.address,
                                pins.data,
                                0,
                                true,
                            )
                        } else {
                            wait_input_memory_write(
                                key(pins.transaction_id),
                                pins.address,
                                pins.data,
                                0,
                            )
                        }
                    }
                    MemoryWritePhase::Wait => {
                        let sid = bus.next_wait_sample(key(pins.transaction_id));
                        wait_input_memory_write_with_final_assertion(
                            key(pins.transaction_id),
                            pins.address,
                            pins.data,
                            sid,
                            false,
                        )
                    }
                    MemoryWritePhase::T3 => {
                        bus.memory_writes.push((pins.address, pins.data));
                        bus.ram.insert(pins.address, pins.data);
                        memory_write_input(key(pins.transaction_id), pins.address, pins.data)
                    }
                };
                cpu.complete_memory_write_tstate(input)?;
            }
            Z80Action::IoRead(pins) => {
                bus.tstates += 1;
                let input = match pins.phase {
                    IoCyclePhase::T1 => Z80TStateInput::default(),
                    IoCyclePhase::T3 => io_read_input(
                        key(pins.transaction_id),
                        pins.port_address,
                        bus.io_read_byte,
                    ),
                    IoCyclePhase::T2 => {
                        wait_input_io_read(key(pins.transaction_id), pins.port_address, 0)
                    }
                    IoCyclePhase::TwAutomatic | IoCyclePhase::TwExternal => {
                        let sid = bus.next_wait_sample(key(pins.transaction_id));
                        wait_input_io_read(key(pins.transaction_id), pins.port_address, sid)
                    }
                };
                cpu.complete_io_read_tstate(input)?;
            }
            Z80Action::IoWrite(pins) => {
                bus.tstates += 1;
                let input = match pins.phase {
                    IoCyclePhase::T1 => Z80TStateInput::default(),
                    IoCyclePhase::T2 => wait_input_io_write(
                        key(pins.transaction_id),
                        pins.port_address,
                        pins.data,
                        0,
                    ),
                    IoCyclePhase::TwAutomatic | IoCyclePhase::TwExternal => {
                        let sid = bus.next_wait_sample(key(pins.transaction_id));
                        wait_input_io_write(
                            key(pins.transaction_id),
                            pins.port_address,
                            pins.data,
                            sid,
                        )
                    }
                    IoCyclePhase::T3 => {
                        bus.io_writes.push((pins.port_address, pins.data));
                        io_write_input(key(pins.transaction_id), pins.port_address, pins.data)
                    }
                };
                cpu.complete_io_write_tstate(input)?;
            }
            Z80Action::InterruptAcknowledge(_) | Z80Action::InterruptAcknowledgeComplete { .. } => {
                return Err(Z80Error::InterruptServicePending);
            }
            Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. } => {
                bus.tstates += 1;
                cpu.complete_internal_tstate(Z80TStateInput::default())?;
            }
        }
    }
}

/// Executa até `max_instructions` fronteiras ou até o primeiro erro; devolve o erro.
fn run_program(
    cpu: &mut Z80,
    bus: &mut FixtureBus,
    max_instructions: usize,
) -> Result<usize, Z80Error> {
    let mut done = 0;
    while done < max_instructions {
        run_one_instruction(cpu, bus)?;
        done += 1;
    }
    Ok(done)
}

/// Programa sintético em estilo de boot SMS (sem ROM comercial, sem BIOS):
///
/// ```text
/// 0000  LD SP,0xDFF0        31 F0 DF
/// 0003  LD A,0x00            3E 00
/// 0005  OUT (0xBF),A         D3 BF     ; controle VDP (limpa latch)
/// 0007  LD HL,0x8000         21 00 80
/// 000A  LD B,16              06 10
/// 000C  LD (HL),A            77        ; limpa VRAM via loop
/// 000D  INC HL               23
/// 000E  DJNZ 0x000C          10 FC
/// 0010  CALL 0x0022          CD 22 00
/// 0013  LD A,(0x8018)        3A 18 80  ; lê marcador gravado pela sub-rotina
/// 0016  JP 0x0019            C3 19 00
/// 0019  JP 0x0019            C3 19 00  ; laço final (executado 1x aqui)
/// 001C  NOP                  00        ; padding até 0x0022 (nunca executado)
/// 001D  NOP                  00
/// 001E  NOP                  00
/// 001F  NOP                  00
/// 0020  NOP                  00
/// 0021  NOP                  00
/// 0022  LD (0x8018),A        32 18 80  ; sub-rotina: grava marcador
/// 0025  INC A                3C
/// 0026  RET                  C9
/// ```
///
/// A região "VRAM" limpa pelo loop fica em 0x8000..0x8010 (fora do código, para
/// não auto-apagar o programa); o marcador da sub-rotina fica em 0x8018, logo
/// além da região limpa, gravado depois dela.
/// Contagem: LD SP + LD A + OUT + LD HL + LD B = 5; loop 16×(LD (HL),A +
/// INC HL + DJNZ) = 48; CALL + LD (nn),A + INC A + RET = 4; LD A,(nn) = 1;
/// JP = 1. Total 59 instruções.
const BOOT_PROGRAM: &[u8] = &[
    0x31, 0xF0, 0xDF, // LD SP,0xDFF0
    0x3E, 0x00, // LD A,0
    0xD3, 0xBF, // OUT (0xBF),A
    0x21, 0x00, 0x80, // LD HL,0x8000
    0x06, 0x10, // LD B,16
    0x77, // loop: LD (HL),A
    0x23, // INC HL
    0x10, 0xFC, // DJNZ loop
    0xCD, 0x22, 0x00, // CALL 0x0022
    0x3A, 0x18, 0x80, // LD A,(0x8018)
    0xC3, 0x19, 0x00, // JP 0x0019
    0xC3, 0x19, 0x00, // 0x0019: JP 0x0019
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // padding NOP até 0x0022 (nunca executado)
    0x32, 0x18, 0x80, // 0x0022: LD (0x8018),A
    0x3C, // INC A
    0xC9, // RET
];

#[test]
fn sms_boot_workload_runs_to_completion() {
    let mut bus = FixtureBus::default();
    bus.load(0x0000, BOOT_PROGRAM);
    let mut cpu = new_cpu(Z80Registers {
        pc: 0x0000,
        sp: 0x0000,
        ..Z80Registers::default()
    });

    // LD SP + LD A + OUT + LD HL + LD B = 5; loop 16x(LD(HL),A + INC HL + DJNZ)=48;
    // CALL + LD(nn),A + INC A + RET = 4; LD A,(nn) = 1; JP = 1. Total 59.
    let done = run_program(&mut cpu, &mut bus, 59).expect("workload de boot deve concluir");

    assert_eq!(done, 59);
    assert_eq!(cpu.registers().sp, 0xDFF0);
    assert_eq!(cpu.registers().hl, 0x8010);
    assert_eq!(cpu.registers().bc, 0);
    // A=0 gravado por LD (0x8018),A; INC A -> 1; RET; LD A,(0x8018) recarrega 0.
    assert_eq!(bus.read(0x8018), 0);
    assert_eq!(cpu.registers().a, 0);
    assert_eq!(cpu.registers().pc, 0x0019);
    assert_eq!(bus.io_writes, vec![(0x00BF, 0x00)]);
    for addr in 0x8000..0x8010u16 {
        assert_eq!(bus.read(addr), 0, "VRAM limpa em {addr:#06x}");
    }
    assert!(
        bus.tstates >= 59 * 4,
        "cada instrução consome ao menos o M1 de 4T"
    );
}

#[test]
fn sms_boot_workload_opcode_histogram() {
    let mut bus = FixtureBus::default();
    bus.load(0x0000, BOOT_PROGRAM);
    let mut cpu = new_cpu(Z80Registers {
        pc: 0x0000,
        ..Z80Registers::default()
    });
    run_program(&mut cpu, &mut bus, 59).unwrap();

    let mut hist: BTreeMap<u8, usize> = BTreeMap::new();
    for (_, opcode) in &bus.executed {
        *hist.entry(*opcode).or_default() += 1;
    }
    // Conjunto exato exercitado pelo workload sintético de boot.
    let expected: BTreeMap<u8, usize> = [
        (0x31, 1),  // LD SP,nn
        (0x3E, 1),  // LD A,n
        (0xD3, 1),  // OUT (n),A
        (0x21, 1),  // LD HL,nn
        (0x06, 1),  // LD B,n
        (0x77, 16), // LD (HL),A
        (0x23, 16), // INC HL
        (0x10, 16), // DJNZ
        (0xCD, 1),  // CALL
        (0x32, 1),  // LD (nn),A
        (0x3C, 1),  // INC A
        (0xC9, 1),  // RET
        (0x3A, 1),  // LD A,(nn)
        (0xC3, 1),  // JP
    ]
    .into_iter()
    .collect();
    assert_eq!(hist, expected);
    assert_eq!(bus.executed.len(), 59);
}

#[test]
fn ex_sp_hl_snapshot_roundtrips_every_microstate() {
    let mut bus = FixtureBus::default();
    bus.load(0x8000, &[0xE3]);
    bus.ram.insert(0xFFFF, 0xCD);
    bus.ram.insert(0x0000, 0xAB);

    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xD5;
    architectural_state.wz = Some(0xBEEF);
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x8000,
            sp: 0xFFFF,
            hl: 0x1234,
            ..Z80Registers::default()
        },
        architectural_state,
        CPU_OWNER,
        CPU_GENERATION,
    );

    let start_tstates = bus.tstates;
    run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
        .expect("cada microestado de EX (SP),HL deve restaurar");
    assert_eq!(bus.tstates - start_tstates, 19);
    assert_eq!(cpu.registers().hl, 0xABCD);
    assert_eq!(cpu.registers().sp, 0xFFFF);
    assert_eq!(cpu.architectural_state().f, 0xD5);
    assert_eq!(cpu.architectural_state().wz, Some(0xABCD));
    assert_eq!(bus.read(0xFFFF), 0x34);
    assert_eq!(bus.read(0x0000), 0x12);
}

#[test]
fn ex_sp_hl_exchanges_word_in_19_tstates_with_stack_wrap() {
    let mut bus = FixtureBus::default();
    bus.load(0x8000, &[0xE3]);
    bus.ram.insert(0xFFFF, 0xCD);
    bus.ram.insert(0x0000, 0xAB);

    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xD5;
    architectural_state.wz = Some(0xBEEF);
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x8000,
            sp: 0xFFFF,
            hl: 0x1234,
            ..Z80Registers::default()
        },
        architectural_state,
        CPU_OWNER,
        CPU_GENERATION,
    );

    let start_tstates = bus.tstates;
    run_one_instruction(&mut cpu, &mut bus).expect("EX (SP),HL deve concluir");
    assert_eq!(bus.tstates - start_tstates, 19);
    assert_eq!(cpu.registers().hl, 0xABCD);
    assert_eq!(cpu.registers().sp, 0xFFFF);
    assert_eq!(cpu.architectural_state().f, 0xD5);
    assert_eq!(cpu.architectural_state().wz, Some(0xABCD));
    assert_eq!(bus.read(0xFFFF), 0x34);
    assert_eq!(bus.read(0x0000), 0x12);
    assert_eq!(bus.executed.last(), Some(&(0x8001, 0xE3)));
}

#[test]
fn halt_repeats_m1_refresh_without_advancing_pc_and_roundtrips_snapshots() {
    let mut bus = FixtureBus::default();
    bus.load(0x8000, &[0x76, 0x3E, 0x42]);

    let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
    architectural_state.f = 0xD5;
    architectural_state.iff1 = true;
    architectural_state.iff2 = true;
    architectural_state.ei_delay = true;
    let mut cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x8000,
            a: 0x11,
            ..Z80Registers::default()
        },
        architectural_state,
        CPU_OWNER,
        CPU_GENERATION,
    );

    let start_tstates = bus.tstates;
    run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
        .expect("HALT deve ser decodificado e concluir M1");
    assert_eq!(bus.tstates - start_tstates, 4);
    assert_eq!(cpu.registers().pc, 0x8001);
    assert_eq!(cpu.registers().r, 1);
    assert!(cpu.architectural_state().halted);
    assert!(!cpu.architectural_state().ei_delay);
    assert!(cpu.architectural_state().iff1);
    assert!(cpu.architectural_state().iff2);
    assert_eq!(cpu.architectural_state().f, 0xD5);
    assert_eq!(cpu.registers().a, 0x11);
    assert_eq!(bus.executed.last(), Some(&(0x8001, 0x76)));

    let second_m1_start = bus.tstates;
    run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
        .expect("HALT deve repetir M1 com refresh");
    assert_eq!(bus.tstates - second_m1_start, 4);
    assert_eq!(cpu.registers().pc, 0x8001);
    assert_eq!(cpu.registers().r, 2);
    assert!(cpu.architectural_state().halted);
    assert_eq!(
        cpu.registers().a,
        0x11,
        "byte 0x3E do M1 repetido deve ser ignorado"
    );
    assert_eq!(bus.executed.last(), Some(&(0x8001, 0x00)));

    let third_m1_start = bus.tstates;
    run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
        .expect("HALT deve continuar repetindo M1");
    assert_eq!(bus.tstates - third_m1_start, 4);
    assert_eq!(cpu.registers().pc, 0x8001);
    assert_eq!(cpu.registers().r, 3);
    assert!(cpu.architectural_state().halted);
    assert_eq!(cpu.registers().a, 0x11);
}

/// Classificação de um opcode pela sonda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProbeOutcome {
    /// A instrução concluiu (atingiu a fronteira) com operandos do fixture.
    Implemented,
    /// O core rejeitou explicitamente (`UnsupportedOpcode`).
    Unsupported,
    /// O byte foi aceito como prefixo e deixou a CPU em continuação M1.
    PrefixPending,
    /// Outro erro (ex.: operandos/espera) — registrar, não esconder.
    OtherError,
}

fn probe_base_opcode(opcode: u8) -> ProbeOutcome {
    // RAM com padrão que evita saltos para longe. HALT conclui sua decodificação
    // e entra no ciclo repetido de M1; a saída por INT/NMI fica para Z80-07.
    let mut bus = FixtureBus::default();
    let program = vec![opcode, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    // ED como segundo byte já vem no programa quando opcode==0xED.
    bus.load(0x8000, &program);
    let mut cpu = new_cpu(Z80Registers {
        pc: 0x8000,
        sp: 0xDFF0,
        hl: 0x9000,
        bc: 0x00BF,
        de: 0x4000,
        a: 0x5A,
        ..Z80Registers::default()
    });
    match run_one_instruction(&mut cpu, &mut bus) {
        Ok(_) if matches!(opcode, 0xDD | 0xFD) => ProbeOutcome::PrefixPending,
        Ok(_) => ProbeOutcome::Implemented,
        Err(Z80Error::UnsupportedOpcode { .. }) => ProbeOutcome::Unsupported,
        Err(_) => ProbeOutcome::OtherError,
    }
}

#[test]
fn opcode_probe_classifies_every_base_and_ed_byte() {
    let mut implemented: Vec<u8> = Vec::new();
    let mut unsupported: Vec<u8> = Vec::new();
    let mut other: Vec<u8> = Vec::new();
    let mut prefix_pending: Vec<u8> = Vec::new();
    for opcode in 0u16..=0xFF {
        let opcode = opcode as u8;
        match probe_base_opcode(opcode) {
            ProbeOutcome::Implemented => implemented.push(opcode),
            ProbeOutcome::Unsupported => unsupported.push(opcode),
            ProbeOutcome::PrefixPending => prefix_pending.push(opcode),
            ProbeOutcome::OtherError => other.push(opcode),
        }
    }

    // ED: sonda o segundo byte com operandos nulos.
    let mut ed_implemented: Vec<u8> = Vec::new();
    let mut ed_unsupported: Vec<u8> = Vec::new();
    let mut ed_other: Vec<u8> = Vec::new();
    for second in 0u16..=0xFF {
        let second = second as u8;
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &[0xED, second, 0x00, 0x00]);
        let mut cpu = new_cpu(Z80Registers {
            pc: 0x8000,
            sp: 0xDFF0,
            hl: 0x9000,
            bc: 0x00BF,
            ..Z80Registers::default()
        });
        let outcome = match run_one_instruction(&mut cpu, &mut bus) {
            Ok(_) => ProbeOutcome::Implemented,
            Err(Z80Error::UnsupportedOpcode { .. }) => ProbeOutcome::Unsupported,
            Err(_) => ProbeOutcome::OtherError,
        };
        match outcome {
            ProbeOutcome::Implemented => ed_implemented.push(second),
            ProbeOutcome::Unsupported => ed_unsupported.push(second),
            ProbeOutcome::PrefixPending => ed_other.push(second),
            ProbeOutcome::OtherError => ed_other.push(second),
        }
    }

    // CB: sonda o segundo byte com operandos nulos (HL aponta para fixture RAM).
    let mut cb_implemented: Vec<u8> = Vec::new();
    let mut cb_unsupported: Vec<u8> = Vec::new();
    let mut cb_other: Vec<u8> = Vec::new();
    for second in 0u16..=0xFF {
        let second = second as u8;
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &[0xCB, second, 0x00, 0x00]);
        let mut cpu = new_cpu(Z80Registers {
            pc: 0x8000,
            sp: 0xDFF0,
            hl: 0x9000,
            ..Z80Registers::default()
        });
        let outcome = match run_one_instruction(&mut cpu, &mut bus) {
            Ok(_) => ProbeOutcome::Implemented,
            Err(Z80Error::UnsupportedOpcode { .. }) => ProbeOutcome::Unsupported,
            Err(_) => ProbeOutcome::OtherError,
        };
        match outcome {
            ProbeOutcome::Implemented => cb_implemented.push(second),
            ProbeOutcome::Unsupported => cb_unsupported.push(second),
            ProbeOutcome::PrefixPending => cb_other.push(second),
            ProbeOutcome::OtherError => cb_other.push(second),
        }
    }

    // DD/FD agora são aceitos como prefixos retomáveis: o helper de uma
    // instrução conclui somente o M1 inicial e deixa a continuação pendente.
    // Não devem ser contabilizados como instruções BASE completas.
    assert_eq!(prefix_pending, vec![0xDD, 0xFD]);
    assert!(!implemented.contains(&0xDD));
    assert!(!implemented.contains(&0xFD));
    // O CB abre um segundo M1 (fatia CB-1) e é classificado pelo segundo byte
    // abaixo; como byte base isolado ele não conclui fronteira por si só.
    // CB-1: rotações/shifts e SLL observado na V1 em registradores.
    // CB-2: BIT/RES/SET em registradores e BIT (HL) somente leitura.
    // CB-3: oito rotações/shifts e 16 RES/SET read-modify-write em (HL).
    let expected_cb1: Vec<u8> = [0x00u8, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38]
        .iter()
        .flat_map(|base| (0u8..=7).filter(|r| *r != 6).map(move |r| base + r))
        .collect();
    let expected_cb2: Vec<u8> = [0x40u8, 0x80, 0xC0]
        .iter()
        .flat_map(|base| {
            (0u8..=7).flat_map(move |bit| {
                (0u8..=7)
                    .filter(move |register| *register != 6 || *base == 0x40)
                    .map(move |register| base | (bit << 3) | register)
            })
        })
        .collect();
    let expected_cb3: Vec<u8> = [0x00u8, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38]
        .iter()
        .map(|base| *base | 0x06)
        .chain(
            [0x80u8, 0xC0]
                .into_iter()
                .flat_map(|base| (0u8..8).map(move |bit| base | (bit << 3) | 0x06)),
        )
        .collect();
    let mut expected_cb: Vec<u8> = expected_cb1
        .into_iter()
        .chain(expected_cb2)
        .chain(expected_cb3)
        .collect();
    expected_cb.sort_unstable();
    assert_eq!(cb_implemented, expected_cb);
    assert_eq!(cb_implemented.len(), 256);
    assert!(cb_unsupported.is_empty());
    assert!(
        cb_other.is_empty(),
        "CB other deve ser vazio: {cb_other:02X?}"
    );
    // HALT (0x76) conclui a decodificação e repete M1/refresh; a saída por
    // INT/NMI permanece reservada para Z80-07. EX (SP),HL usa 19 T-states.
    assert!(
        implemented.contains(&0x76),
        "HALT base deve concluir sua fronteira de instrução"
    );
    assert!(
        implemented.contains(&0xE3),
        "EX (SP),HL deve concluir a microsequência de 19 T-states"
    );

    // ED implementados: todos os 256 encodings concluem (78 documentados/aliases
    // + 178 reservados executados como NOP de 8 T-states).
    assert_eq!(ed_implemented.len(), 256);
    assert!(ed_unsupported.is_empty());
    assert!(
        ed_other.is_empty(),
        "nenhum byte ED pode terminar como PrefixPending ou OtherError: {ed_other:?}"
    );

    eprintln!(
        "BASE implemented={} unsupported={} other={}",
        implemented.len(),
        unsupported.len(),
        other.len()
    );
    eprintln!(
        "BASE implemented: {}",
        implemented
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    eprintln!(
        "BASE other: {}",
        other
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    eprintln!(
        "ED implemented={} unsupported={} other={}",
        ed_implemented.len(),
        ed_unsupported.len(),
        ed_other.len()
    );
    eprintln!(
        "ED other: {}",
        ed_other
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    eprintln!(
        "CB implemented={} unsupported={} other={}",
        cb_implemented.len(),
        cb_unsupported.len(),
        cb_other.len()
    );
    eprintln!(
        "CB implemented: {}",
        cb_implemented
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    );

    // Salvaguardas de regressão do subconjunto (matriz completa no doc).
    for opcode in [
        0x00, 0x31, 0x3E, 0xD3, 0x21, 0x06, 0x77, 0x23, 0x27, 0x10, 0xCD, 0x32, 0x3C, 0xC9, 0x3A,
        0xC3, 0xE3, 0x76,
        // RET cc / CALL cc (fatia 2026-12-22): com F=0 da sonda, NZ/NC/PO/P são tomados
        // e Z/C/PE/M não-tomados; ambos os caminhos concluem fronteira.
        0xC0, 0xC8, 0xD0, 0xD8, 0xE0, 0xE8, 0xF0, 0xF8, 0xC4, 0xCC, 0xD4, 0xDC, 0xE4, 0xEC, 0xF4,
        0xFC, 0xC7, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF,
    ] {
        assert!(
            implemented.contains(&opcode),
            "opcode {opcode:#04x} do workload deve ser Implemented"
        );
    }
    for opcode in [0xDD, 0xFD] {
        assert!(
            prefix_pending.contains(&opcode),
            "opcode {opcode:#04x} deve permanecer como prefixo M1 retomável"
        );
    }
    assert!(
        implemented.contains(&0xED),
        "opcode 0xed seguido de 0x00 agora conclui como NOP reservado de 8 T-states"
    );
    // DI/EI (0xF3/0xFB): ambos completam em um único M1; EI preserva
    // o inhibit até a fronteira da instrução seguinte.
    for opcode in [0xF3, 0xFB] {
        assert!(
            implemented.contains(&opcode),
            "opcode {opcode:#04x} deve ser Implemented"
        );
    }
    assert_eq!(implemented.len(), 254);
    assert!(unsupported.is_empty());
    assert_eq!(prefix_pending, vec![0xDD, 0xFD]);
    assert!(other.is_empty(), "base other deve ser vazio: {other:02X?}");

    // Fatia EX AF,AF' / CPL / SCF / CCF (0x08/0x2F/0x37/0x3F): M1 único,
    // fronteira ao final do M1, como NOP/EXX.
    for opcode in [0x08, 0x2F, 0x37, 0x3F] {
        assert!(
            implemented.contains(&opcode),
            "opcode {opcode:#04x} da fatia EX AF/CPL/SCF/CCF deve ser Implemented"
        );
    }
    // Fatia de rotações do acumulador, EX DE,HL e LD SP,HL.
    // LD SP,HL consome os dois T-states internos T5/T6 após M1.
    for opcode in [0x07, 0x0F, 0x17, 0x1F, 0xEB, 0xF9] {
        assert!(
            implemented.contains(&opcode),
            "opcode {opcode:#04x} da fatia de rotações/transferências deve ser Implemented"
        );
    }

    // Fatia EXX (0xD9): M1 único, fronteira ao final do M1, como NOP/EX AF,AF'.
    assert!(
        implemented.contains(&0xD9),
        "opcode 0xd9 da fatia EXX deve ser Implemented"
    );
}

#[test]
fn cb_bit_hl_all_eight_bit_positions_read_only_and_roundtrip_12_tstates() {
    const INITIAL_FLAGS: u8 = 0xA5;

    for bit in 0u8..8 {
        let subopcode = 0x46 | (bit << 3);
        let mask = 1u8 << bit;
        for value in [0, mask] {
            let mut bus = FixtureBus::default();
            bus.load(0x8000, &[0xCB, subopcode]);
            bus.load(0x9000, &[value]);

            let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
            architectural_state.f = INITIAL_FLAGS;
            let mut cpu = Z80::new_with_identity_and_architectural_state(
                Z80Registers {
                    pc: 0x8000,
                    hl: 0x9000,
                    a: 0x5A,
                    ..Z80Registers::default()
                },
                architectural_state,
                CPU_OWNER,
                CPU_GENERATION,
            );

            let start_tstates = bus.tstates;
            assert_eq!(
                run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
                    .expect("BIT b,(HL) deve concluir"),
                subopcode
            );

            let xy_source = (0x9000u16 >> 8) as u8;
            let mut expected_flags = (INITIAL_FLAGS & 0x01) | 0x10 | (xy_source & 0x28);
            if value & mask == 0 {
                expected_flags |= 0x44;
            }
            if bit == 7 && value & mask != 0 {
                expected_flags |= 0x80;
            }
            assert_eq!(bus.tstates - start_tstates, 12);
            assert_eq!(cpu.registers().pc, 0x8002);
            assert_eq!(cpu.registers().r, 2);
            assert_eq!(cpu.registers().hl, 0x9000);
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.architectural_state().f, expected_flags);
            assert_eq!(
                bus.read(0x9000),
                value,
                "BIT (HL) não pode escrever memória"
            );
            assert_eq!(bus.executed.last(), Some(&(0x8002, subopcode)));
        }
    }
}

#[test]
fn cb_rmw_hl_all_24_encodings_commit_results_to_memory() {
    let mut subopcodes: Vec<u8> = [0x00u8, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38]
        .iter()
        .map(|base| *base | 0x06)
        .collect();
    for base in [0x80u8, 0xC0] {
        for bit in 0u8..8 {
            subopcodes.push(base | (bit << 3) | 0x06);
        }
    }

    for subopcode in subopcodes {
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &[0xCB, subopcode]);
        bus.load(0x9000, &[0x81, 0x5A]);

        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.f = 0x01; // carry-in for RL/RR (HL)
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x8000,
                hl: 0x9000,
                ..Z80Registers::default()
            },
            architectural_state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        let expected = match subopcode {
            0x06 => 0x03, // RLC
            0x0E => 0xC0, // RRC
            0x16 => 0x03, // RL with carry-in
            0x1E => 0xC0, // RR with carry-in
            0x26 => 0x02, // SLA
            0x2E => 0xC0, // SRA
            0x36 => 0x03, // SLL (V1 observation)
            0x3E => 0x40, // SRL
            _ if subopcode & 0xC0 == 0x80 => 0x81 & !(1u8 << ((subopcode >> 3) & 0x07)),
            _ => 0x81 | (1u8 << ((subopcode >> 3) & 0x07)), // SET
        };

        assert_eq!(
            run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
                .expect("CB RMW (HL) deve concluir"),
            subopcode
        );
        assert_eq!(bus.read(0x9000), expected, "subopcode {subopcode:02X}");
        assert_eq!(bus.read(0x9001), 0x5A, "write must not escape HL");
        assert_eq!(cpu.registers().hl, 0x9000);
        assert_eq!(cpu.registers().pc, 0x8002);
        assert_eq!(bus.executed.last(), Some(&(0x8002, subopcode)));
    }
}

#[test]
fn ed_reserved_opcodes_execute_as_8t_nop_without_device_side_effects() {
    let reserved_ed: Vec<u8> = (0..=u8::MAX)
        .filter(|opcode| !ED_IMPLEMENTED_OPCODES.contains(opcode))
        .collect();
    assert_eq!(reserved_ed.len(), 178);

    for opcode in reserved_ed {
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &[0xED, opcode, 0x00, 0x00]);
        let original_ram = bus.ram.clone();
        let initial_regs = Z80Registers {
            pc: 0x8000,
            sp: 0xDFF0,
            hl: 0x9000,
            bc: 0x00BF,
            de: 0x1234,
            a: 0x5A,
            ..Z80Registers::default()
        };
        let mut cpu = new_cpu(initial_regs);
        let initial_flags = cpu.architectural_state().f;

        let result = run_one_instruction(&mut cpu, &mut bus);
        assert_eq!(
            result,
            Ok(opcode),
            "ED {opcode:02X} must execute as an 8T NOP; got {result:?}"
        );

        // Two M1 fetches complete (8T); no operand, memory-write, register,
        // flag, or I/O side effect occurs for a reserved ED encoding.
        assert_eq!(cpu.registers().pc, 0x8002, "ED {opcode:02X}");
        assert_eq!(cpu.registers().r & 0x7F, 2, "ED {opcode:02X}");
        assert_eq!(cpu.registers().a, initial_regs.a, "ED {opcode:02X}");
        assert_eq!(cpu.registers().bc, initial_regs.bc, "ED {opcode:02X}");
        assert_eq!(cpu.registers().de, initial_regs.de, "ED {opcode:02X}");
        assert_eq!(cpu.registers().hl, initial_regs.hl, "ED {opcode:02X}");
        assert_eq!(cpu.registers().sp, initial_regs.sp, "ED {opcode:02X}");
        assert_eq!(
            cpu.architectural_state().f,
            initial_flags,
            "ED {opcode:02X}"
        );
        assert_eq!(bus.tstates, 8, "ED {opcode:02X}");
        assert_eq!(bus.ram, original_ram, "ED {opcode:02X}");
        assert!(bus.io_writes.is_empty(), "ED {opcode:02X}");

        // Subsequent instructions must continue cleanly without latching a fault.
        assert_eq!(run_one_instruction(&mut cpu, &mut bus), Ok(0x00));
        assert_eq!(cpu.registers().pc, 0x8003, "ED {opcode:02X}");
        assert_eq!(bus.tstates, 12, "ED {opcode:02X}");
    }
}

#[test]
fn repeated_index_prefix_operand_regressions_select_the_last_prefix_and_keep_all_tstates() {
    let cases = [
        ([0xDD, 0xDD, 0x21, 0x34, 0x12], 0x1234, 0xB2B2),
        ([0xDD, 0xFD, 0x21, 0x34, 0x12], 0xA1A1, 0x1234),
        ([0xFD, 0xDD, 0x21, 0x34, 0x12], 0x1234, 0xB2B2),
        ([0xFD, 0xFD, 0x21, 0x34, 0x12], 0xA1A1, 0x1234),
    ];

    for (program, expected_ix, expected_iy) in cases {
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &program);
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.ix = 0xA1A1;
        architectural_state.iy = 0xB2B2;
        architectural_state.f = 0xD5;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x8000,
                hl: 0xCAFE,
                ..Z80Registers::default()
            },
            architectural_state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
            .expect("LD IX/IY,nn deve aceitar a última seleção DD/FD");

        assert_eq!(bus.tstates, 18, "dois prefixos DD/FD devem custar 18T");
        assert_eq!(cpu.registers().pc, 0x8005);
        assert_eq!(
            cpu.registers().r,
            3,
            "cada um dos três M1 deve incrementar R"
        );
        assert_eq!(cpu.architectural_state().ix, expected_ix);
        assert_eq!(cpu.architectural_state().iy, expected_iy);
        assert_eq!(cpu.registers().hl, 0xCAFE);
        assert_eq!(cpu.architectural_state().f, 0xD5);
        assert!(bus.io_writes.is_empty());
    }
}

#[test]
fn dd_fd_ed_fallback_regressions_reach_the_ed_decoder() {
    // DD ED 44: the DD prefix is ignored and ED NEG executes (12T total).
    let mut neg_bus = FixtureBus::default();
    neg_bus.load(0x8000, &[0xDD, 0xED, 0x44]);
    let mut neg_state = Z80ArchitecturalState::synthetic_zeroed();
    neg_state.ix = 0xA1A1;
    neg_state.iy = 0xB2B2;
    let mut neg_cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x8000,
            a: 0x01,
            ..Z80Registers::default()
        },
        neg_state,
        CPU_OWNER,
        CPU_GENERATION,
    );
    run_one_instruction_with_snapshot_roundtrip(&mut neg_cpu, &mut neg_bus)
        .expect("DD ED 44 deve executar NEG");
    assert_eq!(neg_bus.tstates, 12);
    assert_eq!(neg_cpu.registers().pc, 0x8003);
    assert_eq!(neg_cpu.registers().r, 3);
    assert_eq!(neg_cpu.registers().a, 0xFF);
    assert_eq!(neg_cpu.architectural_state().ix, 0xA1A1);
    assert_eq!(neg_cpu.architectural_state().iy, 0xB2B2);
    assert!(neg_bus.io_writes.is_empty());

    // FD ED 4D: the FD prefix is ignored and ED RETI pops the return address (18T).
    let mut reti_bus = FixtureBus::default();
    reti_bus.load(0x8000, &[0xFD, 0xED, 0x4D]);
    reti_bus.load(0x9000, &[0x78, 0x56]);
    let mut reti_state = Z80ArchitecturalState::synthetic_zeroed();
    reti_state.iff2 = true;
    let mut reti_cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: 0x8000,
            sp: 0x9000,
            ..Z80Registers::default()
        },
        reti_state,
        CPU_OWNER,
        CPU_GENERATION,
    );
    run_one_instruction_with_snapshot_roundtrip(&mut reti_cpu, &mut reti_bus)
        .expect("FD ED 4D deve executar RETI");
    assert_eq!(reti_bus.tstates, 18);
    assert_eq!(reti_cpu.registers().pc, 0x5678);
    assert_eq!(reti_cpu.registers().sp, 0x9002);
    assert_eq!(reti_cpu.registers().r, 3);
    assert!(reti_cpu.architectural_state().iff1);
    assert!(reti_bus.io_writes.is_empty());
}

#[test]
fn dd_fd_ignored_ex_de_hl_regressions_keep_base_semantics() {
    for prefix in [0xDD, 0xFD] {
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &[prefix, 0xEB]);
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.ix = 0x5678;
        architectural_state.iy = 0x9876;
        architectural_state.f = 0xD5;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x8000,
                de: 0x1234,
                hl: 0xABCD,
                ..Z80Registers::default()
            },
            architectural_state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
            .expect("DD/FD EB deve preservar EX DE,HL do BASE");
        assert_eq!(bus.tstates, 8);
        assert_eq!(cpu.registers().pc, 0x8002);
        assert_eq!(cpu.registers().r, 2);
        assert_eq!(cpu.registers().de, 0xABCD);
        assert_eq!(cpu.registers().hl, 0x1234);
        assert_eq!(cpu.architectural_state().ix, 0x5678);
        assert_eq!(cpu.architectural_state().iy, 0x9876);
        assert_eq!(cpu.architectural_state().f, 0xD5);
        assert!(bus.io_writes.is_empty());
    }
}

#[test]
fn dd_fd_prefixed_halt_regressions_enter_halt_after_the_prefix() {
    for prefix in [0xDD, 0xFD] {
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &[prefix, 0x76, 0x3E, 0x42]);
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.f = 0xD5;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x8000,
                a: 0x11,
                ..Z80Registers::default()
            },
            architectural_state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
            .expect("DD/FD 76 deve executar HALT");
        assert_eq!(bus.tstates, 8);
        assert_eq!(cpu.registers().pc, 0x8002);
        assert_eq!(cpu.registers().r, 2);
        assert!(cpu.architectural_state().halted);
        assert_eq!(cpu.architectural_state().f, 0xD5);
        assert_eq!(cpu.registers().a, 0x11);

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
            .expect("HALT deve manter o M1 de refresh sem consumir o byte seguinte");
        assert_eq!(bus.tstates, 12);
        assert_eq!(cpu.registers().pc, 0x8002);
        assert_eq!(cpu.registers().r, 3);
        assert_eq!(cpu.registers().a, 0x11);
        assert!(bus.io_writes.is_empty());
    }
}

#[test]
fn repeated_index_prefix_nop_fallback_regressions_retain_prefix_overhead() {
    for program in [[0xDD, 0xDD, 0x00], [0xFD, 0xDD, 0x00]] {
        let mut bus = FixtureBus::default();
        bus.load(0x8000, &program);
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.ix = 0xA1A1;
        architectural_state.iy = 0xB2B2;
        architectural_state.f = 0xD5;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x8000,
                a: 0x42,
                de: 0x1234,
                hl: 0xABCD,
                ..Z80Registers::default()
            },
            architectural_state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus)
            .expect("prefixos DD/FD repetidos devem cair no NOP BASE");
        assert_eq!(bus.tstates, 12);
        assert_eq!(cpu.registers().pc, 0x8003);
        assert_eq!(cpu.registers().r, 3);
        assert_eq!(cpu.registers().a, 0x42);
        assert_eq!(cpu.registers().de, 0x1234);
        assert_eq!(cpu.registers().hl, 0xABCD);
        assert_eq!(cpu.architectural_state().ix, 0xA1A1);
        assert_eq!(cpu.architectural_state().iy, 0xB2B2);
        assert_eq!(cpu.architectural_state().f, 0xD5);
        assert!(bus.io_writes.is_empty());
    }
}

const Z80_OPCODE_MATRIX_TEXT: &str =
    include_str!("../../../docs/z80/Z80_OPCODE_MATRIX_20261225.tsv");
const DD_FD_BASE_FALLBACK_TEST: &str =
    "dd_fd_base_fallback_matrix_matches_base_semantics_with_one_prefix_m1";

fn dd_fd_base_fallback_opcodes(space: &str) -> Vec<u8> {
    Z80_OPCODE_MATRIX_TEXT
        .lines()
        .skip(1)
        .filter_map(|line| {
            let columns: Vec<_> = line.split('\t').collect();
            (columns.len() == 16 && columns[0] == space && columns[14] == DD_FD_BASE_FALLBACK_TEST)
                .then(|| {
                    u8::from_str_radix(columns[1].trim_start_matches("0x"), 16)
                        .expect("opcode matrix contains a hexadecimal opcode")
                })
        })
        .collect()
}

fn dd_fd_fallback_architectural_state() -> Z80ArchitecturalState {
    let mut state = Z80ArchitecturalState::synthetic_zeroed();
    state.f = 0x00;
    state.alternate = Z80AlternateRegisters {
        a: 0xA5,
        f: 0x5A,
        bc: 0x1122,
        de: 0x3344,
        hl: 0x5566,
    };
    state.ix = 0xCAFE;
    state.iy = 0xBABE;
    state.iff1 = true;
    state.iff2 = true;
    state
}

fn dd_fd_fallback_fixture_bus(prefix: Option<u8>, opcode: u8) -> FixtureBus {
    let mut bus = FixtureBus {
        io_read_byte: 0xA5,
        ..FixtureBus::default()
    };
    bus.load(0x0230, &[0x6C, 0xA7]);
    bus.load(0x3100, &[0x91, 0xC2]);
    bus.load(0x1234, &[0x9A, 0xBC]);
    bus.load(0x4500, &[0x3C, 0xD4]);
    bus.load(0x6000, &[0x78, 0x56, 0xA5, 0x5A]);
    if let Some(prefix) = prefix {
        bus.load(0x4000, &[prefix]);
    }
    bus.load(0x4001, &[opcode, 0x34, 0x12, 0x56, 0x78]);
    bus
}

#[test]
fn dd_fd_base_fallback_matrix_matches_base_semantics_with_one_prefix_m1() {
    let dd_opcodes = dd_fd_base_fallback_opcodes("DD");
    let fd_opcodes = dd_fd_base_fallback_opcodes("FD");
    assert_eq!(dd_opcodes, fd_opcodes);
    assert_eq!(
        dd_opcodes.len(),
        165,
        "the generic fallback matrix excludes only HALT and EX DE,HL, covered by dedicated tests"
    );
    assert!(!dd_opcodes.contains(&0x76));
    assert!(!dd_opcodes.contains(&0xEB));

    for (space, prefix) in [("DD", 0xDD), ("FD", 0xFD)] {
        for opcode in dd_opcodes.iter().copied() {
            let mut base_bus = dd_fd_fallback_fixture_bus(None, opcode);
            let mut prefixed_bus = dd_fd_fallback_fixture_bus(Some(prefix), opcode);
            // OBSERVATION (V1 F-028): DD/FD is the preceding non-flag-modifying
            // instruction for SCF/CCF. Seed the BASE oracle with Q=0 so its
            // q_previous after begin_instruction matches the prefix path's
            // explicit q_previous=0; the prefixed CPU starts from reset UNKNOWN.
            let prefixed_architecture = dd_fd_fallback_architectural_state();
            let mut base_architecture = dd_fd_fallback_architectural_state();
            base_architecture.q = Some(0);

            let base_registers = Z80Registers {
                pc: 0x4001,
                a: 0x5A,
                bc: 0x0230,
                de: 0x3100,
                hl: 0x4500,
                sp: 0x6000,
                r: 0x80,
                i: 0x23,
            };
            let prefixed_registers = Z80Registers {
                pc: 0x4000,
                ..base_registers
            };
            let mut base_cpu = Z80::new_with_identity_and_architectural_state(
                base_registers,
                base_architecture,
                CPU_OWNER,
                CPU_GENERATION,
            );
            let mut prefixed_cpu = Z80::new_with_identity_and_architectural_state(
                prefixed_registers,
                prefixed_architecture,
                CPU_OWNER,
                CPU_GENERATION,
            );

            let base_opcode =
                run_one_instruction_with_snapshot_roundtrip(&mut base_cpu, &mut base_bus)
                    .unwrap_or_else(|error| panic!("{space} base opcode {opcode:02X}: {error:?}"));
            let prefixed_opcode =
                run_one_instruction_with_snapshot_roundtrip(&mut prefixed_cpu, &mut prefixed_bus)
                    .unwrap_or_else(|error| {
                        panic!("{space} prefixed opcode {opcode:02X}: {error:?}")
                    });

            assert_eq!(base_opcode, opcode, "{space} base opcode");
            assert_eq!(prefixed_opcode, opcode, "{space} prefixed opcode");
            assert_eq!(
                prefixed_bus.tstates,
                base_bus.tstates + 4,
                "{space} opcode {opcode:02X}: ignored index prefix must add exactly one 4T M1"
            );
            assert_eq!(
                prefixed_cpu.registers().r,
                base_cpu.registers().r.wrapping_add(1),
                "{space} opcode {opcode:02X}: ignored index prefix must add exactly one M1 refresh"
            );

            let mut prefixed_registers = prefixed_cpu.registers();
            prefixed_registers.r = base_cpu.registers().r;
            assert_eq!(
                prefixed_registers,
                base_cpu.registers(),
                "{space} opcode {opcode:02X}: BASE architectural registers diverged"
            );
            assert_eq!(
                prefixed_cpu.architectural_state(),
                base_cpu.architectural_state(),
                "{space} opcode {opcode:02X}: BASE architectural state diverged"
            );

            let mut prefixed_ram = prefixed_bus.ram.clone();
            prefixed_ram.remove(&0x4000);
            assert_eq!(
                prefixed_ram, base_bus.ram,
                "{space} opcode {opcode:02X}: memory effects diverged"
            );
            assert_eq!(
                prefixed_bus.io_writes, base_bus.io_writes,
                "{space} opcode {opcode:02X}: I/O effects diverged"
            );
            assert_eq!(
                prefixed_bus.executed, base_bus.executed,
                "{space} opcode {opcode:02X}: instruction boundary diverged"
            );
        }
    }
}

// E8 — conformance ROMs are external GPL-2.0 diagnostics, never repository assets.
// Individual SHA-1 values are cross-checked against emuforge/sgemu docs; the official
// v0.21 release archive/tag identity is recorded in docs/testing/EXTERNAL_SMS_DIAGNOSTICS.md.
// The fixture has no VDP; the ROM detects TMS9918 mode and emits its result stream
// through the SDSC debug console ($FD data, $FC command).
const ZEX_ROM_SIZE: usize = 0x1_0000;
const ZEX_ROM_LOAD_SIZE: usize = 0xC000;
const ZEX_EXPECTED_TESTS: usize = 79;
const ZEX_MAX_TSTATES: u64 = 3_579_545 * 3_600 * 28 / 10;

fn run_zex_sms_v021(path_env: &str, expected_sha1: &str, name: &str) -> String {
    if std::hint::black_box(cfg!(debug_assertions)) {
        panic!("{name} is a long conformance run; use cargo test --release");
    }
    let path = std::env::var_os(path_env)
        .unwrap_or_else(|| panic!("set {path_env} to the external {name} v0.21 ROM"));
    let rom = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "cannot read {name} at {}: {error}",
            std::path::Path::new(&path).display()
        )
    });
    assert_eq!(
        rom.len(),
        ZEX_ROM_SIZE,
        "{name} must be the 64 KiB v0.21 image"
    );
    let actual_sha1: String = Sha1::digest(&rom)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        actual_sha1, expected_sha1,
        "{name} does not match the pinned v0.21 diagnostic release"
    );

    let mut bus = FixtureBus {
        io_read_byte: 0, // No VDP/joystick device: force the ROM's TMS9918 text fallback.
        ..FixtureBus::default()
    };
    bus.load(0x0000, &rom[..ZEX_ROM_LOAD_SIZE]);
    let mut cpu = new_cpu(Z80Registers::default());
    let mut text = String::new();
    let mut done = false;
    let mut instructions = 0u64;

    while !done {
        assert!(
            bus.tstates < ZEX_MAX_TSTATES,
            "{name} exceeded the 2.8-hour emulated-time safety limit after {} instructions:\n{text}",
            instructions
        );
        if let Err(error) = run_one_instruction(&mut cpu, &mut bus) {
            panic!(
                "{name} stopped at PC={:#06x}, after {} T-states: {error:?}\n{text}",
                cpu.registers().pc,
                bus.tstates
            );
        }
        instructions += 1;

        for (port, value) in std::mem::take(&mut bus.io_writes) {
            match (port as u8, value) {
                (0xFD, byte) => text.push(char::from(byte)),
                (0xFC, 0x01) => done = true,
                _ => {}
            }
        }

        // Each call returned at an instruction boundary; all transaction-local
        // wait samples and boundary records can now be discarded.
        bus.executed.clear();
        bus.wait_samples.clear();
    }

    println!(
        "{name}: {instructions} instructions, {} T-states\n{text}",
        bus.tstates
    );
    text
}

fn check_zex_sms_v021(name: &str, text: &str, version_label: &str) {
    assert!(
        text.contains(version_label),
        "{name} version label missing:\n{text}"
    );
    assert!(
        text.contains("* TMS9918 Text Mode"),
        "{name} did not select the no-VDP text fallback:\n{text}"
    );
    assert!(
        text.contains("Tests complete"),
        "{name} did not finish:\n{text}"
    );

    let lines: Vec<&str> = text.lines().collect();
    let mut failed = Vec::new();
    let mut tests = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if line.trim_end().ends_with(" OK") {
            tests += 1;
        } else if line.starts_with(" CRC ") {
            tests += 1;
            let label = index
                .checked_sub(1)
                .map(|at| lines[at])
                .unwrap_or("<missing label>");
            failed.push(format!("{label}:{line}"));
        }
    }
    assert_eq!(tests, ZEX_EXPECTED_TESTS, "{name} test count:\n{text}");
    assert!(
        failed.is_empty(),
        "{name}: {} of {tests} CRC groups failed:\n{}",
        failed.len(),
        failed.join("\n")
    );

    let counts = text
        .split("SCF/CCF tests:")
        .nth(1)
        .unwrap_or_else(|| panic!("{name} did not print SCF/CCF counts:\n{text}"));
    let counts: Vec<&str> = counts.split_whitespace().take(24).collect();
    assert_eq!(counts.len(), 24, "{name} SCF/CCF count vector:\n{text}");
    assert!(
        counts.iter().all(|count| matches!(*count, "0000" | "1fff")),
        "{name} SCF/CCF flags were not stable: {counts:?}"
    );
}

#[test]
#[ignore = "requires external GPL-2.0 ZEXDOC v0.21 ROM; never commit the ROM"]
fn zexdoc_v021_documented_flags_full_conformance() {
    let text = run_zex_sms_v021(
        "SUN_ZEXDOC_ROM",
        "23e895db089b03d11ea7b448e3f61c4b427279b1",
        "ZEXDOC",
    );
    check_zex_sms_v021("ZEXDOC", &text, "Documented flags version");
}

#[test]
#[ignore = "requires external GPL-2.0 ZEXALL v0.21 ROM; never commit the ROM"]
fn zexall_v021_undocumented_flags_full_conformance() {
    let text = run_zex_sms_v021(
        "SUN_ZEXALL_ROM",
        "3cdb58bfe62d5374fd8d7cd3df35c2b4f806924c",
        "ZEXALL",
    );
    check_zex_sms_v021("ZEXALL", &text, "Undocumented flags version");
}

// Modelo de referência exclusivo dos testes: não chama os helpers de produção
// de cb_decode.rs e calcula resultado/flags diretamente por grupo de opcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IndexedCbReference {
    result: u8,
    flags: u8,
    writes_memory: bool,
    destination: Option<u8>,
}

fn indexed_cb_reference(
    opcode: u8,
    value: u8,
    previous_flags: u8,
    effective_address: u16,
) -> IndexedCbReference {
    let group = opcode >> 6;
    let operation = (opcode >> 3) & 0x07;
    let destination = opcode & 0x07;
    let mask = 1_u8 << operation;

    let (result, flags, writes_memory) = match group {
        0 => {
            let carry_in = previous_flags & 0x01;
            let (result, carry_out) = match operation {
                0 => (value.rotate_left(1), value & 0x80 != 0),
                1 => (value.rotate_right(1), value & 0x01 != 0),
                2 => ((value << 1) | carry_in, value & 0x80 != 0),
                3 => ((value >> 1) | (carry_in << 7), value & 0x01 != 0),
                4 => (value << 1, value & 0x80 != 0),
                5 => ((value >> 1) | (value & 0x80), value & 0x01 != 0),
                6 => ((value << 1) | 0x01, value & 0x80 != 0),
                7 => (value >> 1, value & 0x01 != 0),
                _ => unreachable!(),
            };
            let mut flags = result & 0xA8;
            if result == 0 {
                flags |= 0x40;
            }
            if result.count_ones() % 2 == 0 {
                flags |= 0x04;
            }
            if carry_out {
                flags |= 0x01;
            }
            (result, flags, true)
        }
        1 => {
            let bit_set = value & mask != 0;
            let mut flags =
                (previous_flags & 0x01) | 0x10 | ((effective_address >> 8) as u8 & 0x28);
            if !bit_set {
                flags |= 0x44;
            }
            if operation == 7 && bit_set {
                flags |= 0x80;
            }
            (value, flags, false)
        }
        2 => (value & !mask, previous_flags, true),
        3 => (value | mask, previous_flags, true),
        _ => unreachable!(),
    };

    IndexedCbReference {
        result,
        flags,
        writes_memory,
        destination: (group != 1 && destination != 6).then_some(destination),
    }
}

fn indexed_cb_write_register(registers: &mut Z80Registers, code: u8, value: u8) {
    match code {
        0 => registers.bc = (u16::from(value) << 8) | (registers.bc & 0x00FF),
        1 => registers.bc = (registers.bc & 0xFF00) | u16::from(value),
        2 => registers.de = (u16::from(value) << 8) | (registers.de & 0x00FF),
        3 => registers.de = (registers.de & 0xFF00) | u16::from(value),
        4 => registers.hl = (u16::from(value) << 8) | (registers.hl & 0x00FF),
        5 => registers.hl = (registers.hl & 0xFF00) | u16::from(value),
        7 => registers.a = value,
        _ => unreachable!("indexed-CB destination 6 is memory, not a register"),
    }
}

#[test]
fn dd_fd_indexed_cb_e5_executes_all_512_subopcodes_with_v2_flag_policy() {
    const ORIGIN: u16 = 0x8000;
    const DISPLACEMENT: u8 = 0xFE;

    for prefix in [0xDD, 0xFD] {
        let index_base: u16 = if prefix == 0xDD { 0xA100 } else { 0xB200 };
        let effective_address = index_base.wrapping_add_signed(i16::from(DISPLACEMENT as i8));
        let other_index = if prefix == 0xDD { 0xB200 } else { 0xA100 };

        for opcode in 0_u8..=u8::MAX {
            let value = opcode.wrapping_mul(37).rotate_left(1) ^ prefix ^ 0x96;
            let previous_flags = opcode.wrapping_mul(13) ^ prefix;
            let reference = indexed_cb_reference(opcode, value, previous_flags, effective_address);
            let initial_registers = Z80Registers {
                pc: ORIGIN,
                a: 0x77,
                bc: 0x1122,
                de: 0x3344,
                hl: 0x5566,
                sp: 0xD000,
                i: 0x5A,
                r: 0xFE,
            };
            let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
            architectural_state.ix = if prefix == 0xDD {
                index_base
            } else {
                other_index
            };
            architectural_state.iy = if prefix == 0xFD {
                index_base
            } else {
                other_index
            };
            architectural_state.f = previous_flags;
            architectural_state.wz = Some(0xC0DE);

            let mut cpu = Z80::new_with_identity_and_architectural_state(
                initial_registers,
                architectural_state,
                CPU_OWNER,
                CPU_GENERATION,
            );
            let mut bus = FixtureBus::default();
            bus.load(ORIGIN, &[prefix, 0xCB, DISPLACEMENT, opcode]);
            bus.ram.insert(effective_address, value);

            run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus).unwrap_or_else(
                |error| panic!("{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: {error:?}"),
            );

            let mut expected_registers = initial_registers;
            expected_registers.pc = ORIGIN + 4;
            // DD and CB are the two M1 fetches; displacement and subopcode are memory reads.
            expected_registers.r = 0x80;
            if let Some(destination) = reference.destination {
                indexed_cb_write_register(&mut expected_registers, destination, reference.result);
            }

            assert_eq!(
                cpu.registers(),
                expected_registers,
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: registers"
            );
            assert_eq!(
                cpu.architectural_state().f,
                reference.flags,
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: flags"
            );
            assert_eq!(
                cpu.architectural_state().wz,
                Some(effective_address),
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: WZ"
            );
            assert_eq!(
                cpu.architectural_state().ix,
                architectural_state.ix,
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: IX"
            );
            assert_eq!(
                cpu.architectural_state().iy,
                architectural_state.iy,
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: IY"
            );
            assert_eq!(
                bus.tstates,
                if reference.writes_memory { 23 } else { 20 },
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: T-states"
            );
            assert_eq!(
                bus.memory_reads,
                vec![ORIGIN + 2, ORIGIN + 3, effective_address],
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: memory reads"
            );
            let expected_writes = if reference.writes_memory {
                vec![(effective_address, reference.result)]
            } else {
                Vec::new()
            };
            assert_eq!(
                bus.memory_writes, expected_writes,
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: memory writes"
            );
            assert_eq!(
                bus.read(effective_address),
                if reference.writes_memory {
                    reference.result
                } else {
                    value
                },
                "{prefix:02X} CB {DISPLACEMENT:02X} {opcode:02X}: effective memory"
            );
            assert!(bus.io_writes.is_empty());
            assert_eq!(bus.executed.len(), 1);
        }
    }
}

#[test]
fn dd_fd_indexed_cb_e5_waits_snapshot_replay_and_prefix_replacement() {
    const ORIGIN: u16 = 0x8000;
    const DISPLACEMENT: u8 = 0xFE;
    const SUBOPCODE: u8 = 0x00; // RLC (IX/IY+d),B

    // A single external WAIT is asserted at T2 and released at Tw for each
    // displacement, subopcode, effective-memory read and memory write.
    let mut uninterrupted_bus = FixtureBus::default();
    uninterrupted_bus.load(ORIGIN, &[0xDD, 0xCB, DISPLACEMENT, SUBOPCODE]);
    uninterrupted_bus.ram.insert(0xA0FE, 0x81);
    let mut uninterrupted_state = Z80ArchitecturalState::synthetic_zeroed();
    uninterrupted_state.ix = 0xA100;
    let mut uninterrupted_cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: ORIGIN,
            bc: 0x1122,
            r: 0xFE,
            ..Z80Registers::default()
        },
        uninterrupted_state,
        CPU_OWNER,
        CPU_GENERATION,
    );
    run_one_instruction_with_memory_wait(&mut uninterrupted_cpu, &mut uninterrupted_bus).unwrap();

    let mut replay_bus = FixtureBus::default();
    replay_bus.load(ORIGIN, &[0xDD, 0xCB, DISPLACEMENT, SUBOPCODE]);
    replay_bus.ram.insert(0xA0FE, 0x81);
    let mut replay_state = Z80ArchitecturalState::synthetic_zeroed();
    replay_state.ix = 0xA100;
    let mut replay_cpu = Z80::new_with_identity_and_architectural_state(
        Z80Registers {
            pc: ORIGIN,
            bc: 0x1122,
            r: 0xFE,
            ..Z80Registers::default()
        },
        replay_state,
        CPU_OWNER,
        CPU_GENERATION,
    );
    run_one_instruction_with_memory_wait_and_snapshot_roundtrip(&mut replay_cpu, &mut replay_bus)
        .unwrap();

    assert_eq!(uninterrupted_cpu.snapshot(), replay_cpu.snapshot());
    assert_eq!(uninterrupted_bus.ram, replay_bus.ram);
    assert_eq!(uninterrupted_bus.memory_reads, replay_bus.memory_reads);
    assert_eq!(uninterrupted_bus.memory_writes, replay_bus.memory_writes);
    assert_eq!(uninterrupted_bus.wait_samples, replay_bus.wait_samples);
    assert_eq!(uninterrupted_bus.tstates, 27);
    assert_eq!(replay_bus.tstates, 27);
    assert_eq!(uninterrupted_bus.wait_samples.len(), 4);
    assert!(
        uninterrupted_bus
            .wait_samples
            .values()
            .all(|&samples| samples == 2)
    );
    assert_eq!(
        uninterrupted_bus.memory_reads,
        vec![ORIGIN + 2, ORIGIN + 3, 0xA0FE]
    );
    assert_eq!(uninterrupted_bus.memory_writes, vec![(0xA0FE, 0x03)]);
    assert_eq!(uninterrupted_cpu.registers().bc, 0x0322);
    assert_eq!(uninterrupted_cpu.registers().pc, ORIGIN + 4);
    assert_eq!(uninterrupted_cpu.registers().r, 0x80);
    assert_eq!(uninterrupted_cpu.architectural_state().wz, Some(0xA0FE));

    // The last DD/FD prefix selects IX/IY. Both sequences must retain their
    // signed displacement and the same 4-T-state prefix replacement penalty.
    for (program, expected_address, expected_ix, expected_iy) in [
        (
            [0xDD, 0xFD, 0xCB, DISPLACEMENT, SUBOPCODE],
            0xB1FE,
            0xA100,
            0xB200,
        ),
        (
            [0xFD, 0xDD, 0xCB, DISPLACEMENT, SUBOPCODE],
            0xA0FE,
            0xA100,
            0xB200,
        ),
    ] {
        let mut bus = FixtureBus::default();
        bus.load(ORIGIN, &program);
        bus.ram.insert(expected_address, 0x81);
        let decoy_address = if expected_address == 0xA0FE {
            0xB1FE
        } else {
            0xA0FE
        };
        bus.ram.insert(decoy_address, 0x40);
        let mut state = Z80ArchitecturalState::synthetic_zeroed();
        state.ix = expected_ix;
        state.iy = expected_iy;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: ORIGIN,
                bc: 0x1122,
                r: 0xFE,
                ..Z80Registers::default()
            },
            state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus).unwrap();

        assert_eq!(bus.tstates, 27);
        assert_eq!(cpu.registers().pc, ORIGIN + 5);
        assert_eq!(cpu.registers().r, 0x81);
        assert_eq!(cpu.registers().bc, 0x0322);
        assert_eq!(cpu.architectural_state().ix, expected_ix);
        assert_eq!(cpu.architectural_state().iy, expected_iy);
        assert_eq!(cpu.architectural_state().wz, Some(expected_address));
        assert_eq!(
            bus.memory_reads,
            vec![ORIGIN + 3, ORIGIN + 4, expected_address]
        );
        assert_eq!(bus.memory_writes, vec![(expected_address, 0x03)]);
        assert_eq!(bus.read(expected_address), 0x03);
        assert_eq!(bus.read(decoy_address), 0x40);
    }
}

#[test]
fn dd_fd_indexed_cb_e5_bit_is_read_only_and_signed_address_wraps() {
    const ORIGIN: u16 = 0x8000;
    const SUBOPCODE: u8 = 0x5C; // BIT 3,(IX/IY-2), z=H must not copy to H.

    for prefix in [0xDD, 0xFD] {
        let mut bus = FixtureBus::default();
        bus.load(ORIGIN, &[prefix, 0xCB, 0xFE, SUBOPCODE]);
        bus.ram.insert(0xFFFF, 0x08);
        let mut state = Z80ArchitecturalState::synthetic_zeroed();
        state.ix = if prefix == 0xDD { 0x0001 } else { 0x1234 };
        state.iy = if prefix == 0xFD { 0x0001 } else { 0x5678 };
        state.f = 0x01;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: ORIGIN,
                hl: 0x5566,
                r: 0xFE,
                ..Z80Registers::default()
            },
            state,
            CPU_OWNER,
            CPU_GENERATION,
        );

        run_one_instruction_with_snapshot_roundtrip(&mut cpu, &mut bus).unwrap();

        assert_eq!(bus.tstates, 20);
        assert_eq!(bus.memory_reads, vec![ORIGIN + 2, ORIGIN + 3, 0xFFFF]);
        assert!(bus.memory_writes.is_empty());
        assert_eq!(bus.read(0xFFFF), 0x08);
        assert_eq!(cpu.registers().hl, 0x5566);
        assert_eq!(cpu.registers().pc, ORIGIN + 4);
        assert_eq!(cpu.registers().r, 0x80);
        assert_eq!(cpu.architectural_state().f, 0x39);
        assert_eq!(cpu.architectural_state().wz, Some(0xFFFF));
    }
}
