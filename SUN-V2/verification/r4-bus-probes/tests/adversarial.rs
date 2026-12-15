use std::cell::Cell;

use sun_bus_core::{
    BusBoundary, BusOperation, CommitError, CommitPlan, EvidenceClass, PendingBusTransaction,
    SamplePlan, TransactionDescriptor, TransactionError, TransactionKey, TransactionState,
};
use sun_z80_bus_adapter::{AdapterError, Z80BusAdapter};
use sun_z80_core::{MemoryWritePhase, MemoryWritePins, Z80Action};

fn key(id: u64) -> TransactionKey {
    TransactionKey {
        owner: 0x5244,
        id,
        generation: 1,
    }
}

#[test]
fn bus_a01_rejects_later_sample_marker_before_effect_and_restores_prefix() {
    let transaction_key = key(1);
    let plans = [
        SamplePlan {
            marker_id: 0,
            boundary: BusBoundary::DeviceSpecific(0x100),
            evidence: EvidenceClass::Fact,
        },
        SamplePlan {
            marker_id: 1,
            boundary: BusBoundary::DeviceSpecific(0x101),
            evidence: EvidenceClass::Fact,
        },
    ];
    let descriptor = TransactionDescriptor::new(
        transaction_key,
        BusOperation::MemoryRead,
        0x4000,
        None,
        &plans,
        &[],
        false,
    )
    .unwrap();
    let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
    transaction.begin().unwrap();
    let effects = Cell::new(0_u8);

    assert_eq!(
        transaction.sample_with(
            transaction_key,
            1,
            BusBoundary::DeviceSpecific(0x101),
            || {
                effects.set(effects.get() + 1);
                0x22
            },
        ),
        Err(TransactionError::OutOfOrderSampleMarker)
    );
    assert_eq!(effects.get(), 0);

    transaction
        .sample_with(
            transaction_key,
            0,
            BusBoundary::DeviceSpecific(0x100),
            || {
                effects.set(effects.get() + 1);
                0x11
            },
        )
        .unwrap();
    let snapshot = transaction.snapshot();
    let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
    restored
        .sample_with(
            transaction_key,
            1,
            BusBoundary::DeviceSpecific(0x101),
            || {
                effects.set(effects.get() + 1);
                0x22
            },
        )
        .unwrap();
    assert_eq!(effects.get(), 2);
    restored.complete().unwrap();
}

#[test]
fn bus_a01_rejects_later_commit_before_effect_and_restores_prefix() {
    let transaction_key = key(2);
    let plans = [
        CommitPlan {
            marker_id: 0,
            boundary: BusBoundary::DeviceSpecific(0x100),
            evidence: EvidenceClass::Fact,
        },
        CommitPlan {
            marker_id: 1,
            boundary: BusBoundary::DeviceSpecific(0x101),
            evidence: EvidenceClass::Fact,
        },
    ];
    let descriptor = TransactionDescriptor::new(
        transaction_key,
        BusOperation::MemoryWrite,
        0xC000,
        Some(0xA5),
        &[],
        &plans,
        false,
    )
    .unwrap();
    let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
    transaction.begin().unwrap();
    let effects = Cell::new(0_u8);

    assert!(matches!(
        transaction.commit_with(
            transaction_key,
            1,
            BusBoundary::DeviceSpecific(0x101),
            0xB1,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        ),
        Err(CommitError::Transaction(
            TransactionError::OutOfOrderCommitMarker
        ))
    ));
    assert_eq!(effects.get(), 0);

    transaction
        .commit_with(
            transaction_key,
            0,
            BusBoundary::DeviceSpecific(0x100),
            0xB0,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        )
        .unwrap();
    let snapshot = transaction.snapshot();
    let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
    restored
        .commit_with(
            transaction_key,
            1,
            BusBoundary::DeviceSpecific(0x101),
            0xB1,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        )
        .unwrap();
    assert_eq!(effects.get(), 2);
    restored.complete().unwrap();
}

fn memory_write_action(id: u64, address: u16, data: u8) -> Z80Action {
    Z80Action::MemoryWrite(MemoryWritePins {
        transaction_id: id,
        phase: MemoryWritePhase::T3,
        address,
        data,
        m1_n: true,
        mreq_n: false,
        rd_n: true,
        wr_n: false,
        rfsh_n: true,
        wait_sample: false,
        commit_boundary: true,
    })
}

#[test]
fn bus_a04_terminal_retry_returns_result_and_rejects_conflicting_descriptor() {
    let action = memory_write_action(7, 0xC000, 0x5A);
    let mut adapter = Z80BusAdapter::new(0x5244, 1);
    let transaction_key = adapter.admit_action(action).unwrap();

    adapter
        .commit_write(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0x700,
            || Ok::<(), ()>(()),
        )
        .unwrap();
    adapter.complete(transaction_key).unwrap();

    assert_eq!(adapter.admit_action(action), Ok(transaction_key));
    let terminal = adapter.terminal_snapshot(transaction_key).unwrap();
    assert_eq!(terminal.state(), TransactionState::Completed);
    assert!(terminal.is_committed(0));
    assert_eq!(terminal.commit_effect_id(0), Some(0x700));

    let conflicting = memory_write_action(7, 0xC001, 0xA5);
    assert_eq!(
        adapter.admit_action(conflicting),
        Err(AdapterError::InvalidInput)
    );
    assert_eq!(adapter.terminal_snapshot(transaction_key), Some(terminal));

    let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
    assert_eq!(restored.admit_action(action), Ok(transaction_key));
    assert_eq!(
        restored.terminal_snapshot(transaction_key),
        Some(terminal)
    );
    assert_eq!(
        restored.admit_action(conflicting),
        Err(AdapterError::InvalidInput)
    );
}
