use std::cell::Cell;

use sun_bus_core::{
    BusBoundary, BusOperation, CommitError, CommitPlan, EffectKind, EffectPolicyPlan,
    EffectReversibility, EvidenceClass, PendingBusTransaction, SamplePlan, TransactionDescriptor,
    StagedCommit, TransactionError, TransactionKey, TransactionState,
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
    assert_eq!(restored.terminal_snapshot(transaction_key), Some(terminal));
    assert_eq!(
        restored.admit_action(conflicting),
        Err(AdapterError::InvalidInput)
    );
}

#[test]
fn bus_a02_staged_failure_is_atomic_and_ambiguous_effect_is_not_replayed() {
    let transaction_key = key(10);
    let descriptor = TransactionDescriptor::memory_write(transaction_key, 0xC100, 0x5A).unwrap();
    let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
    transaction.begin().unwrap();
    let mut device_state = vec![0_u8];

    let failed = transaction.commit_staged(
        transaction_key,
        StagedCommit::new(
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xA100,
            0xA201,
        ),
        &mut device_state,
        |state| {
            state.push(0x5A);
            Err("known staged failure")
        },
    );
    assert!(matches!(
        failed,
        Err(CommitError::Effect("known staged failure"))
    ));
    assert_eq!(device_state, vec![0]);
    assert_eq!(transaction.state(), TransactionState::Failed);

    let mut restored = PendingBusTransaction::restore(transaction.snapshot()).unwrap();
    restored.recover(transaction_key.owner).unwrap();
    restored
        .commit_staged(
            transaction_key,
            StagedCommit::new(
                0,
                BusBoundary::MemoryWriteWrDeassert,
                0xA100,
                0xA201,
            ),
            &mut device_state,
            |state| {
                state.push(0x5A);
                Ok::<(), ()>(())
            },
        )
        .unwrap();
    assert_eq!(device_state, vec![0, 0x5A]);
    restored.complete().unwrap();

    let ambiguous_key = key(11);
    let ambiguous_descriptor =
        TransactionDescriptor::memory_write(ambiguous_key, 0xC101, 0xA5).unwrap();
    let mut ambiguous = PendingBusTransaction::new(ambiguous_descriptor).unwrap();
    ambiguous.begin().unwrap();
    let effects = Cell::new(0_u8);
    assert!(matches!(
        ambiguous.commit_with(
            ambiguous_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xA101,
            || {
                effects.set(effects.get() + 1);
                Err("effect outcome unknown")
            },
        ),
        Err(CommitError::Effect("effect outcome unknown"))
    ));
    let mut ambiguous_restored = PendingBusTransaction::restore(ambiguous.snapshot()).unwrap();
    assert_eq!(
        ambiguous_restored.recover(ambiguous_key.owner),
        Err(TransactionError::AmbiguousEffect)
    );
    assert!(matches!(
        ambiguous_restored.commit_with(
            ambiguous_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xA101,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        ),
        Err(CommitError::Transaction(TransactionError::InvalidState))
    ));
    assert_eq!(effects.get(), 1);
}

#[test]
fn bus_a03_cancellation_uses_per_marker_reversibility() {
    let reversible_key = key(12);
    let reversible_descriptor = TransactionDescriptor::new(
        reversible_key,
        BusOperation::MemoryWrite,
        0xC120,
        Some(0x11),
        &[],
        &[CommitPlan {
            marker_id: 3,
            boundary: BusBoundary::DeviceSpecific(3),
            evidence: EvidenceClass::Fact,
        }],
        false,
    )
    .unwrap()
    .with_effect_policies(&[EffectPolicyPlan {
        kind: EffectKind::Commit,
        marker_id: 3,
        reversibility: EffectReversibility::Reversible,
    }])
    .unwrap();
    let mut reversible = PendingBusTransaction::new(reversible_descriptor).unwrap();
    reversible.begin().unwrap();
    reversible
        .commit_infallible(
            reversible_key,
            3,
            BusBoundary::DeviceSpecific(3),
            0xA120,
            || {},
        )
        .unwrap();
    assert_eq!(reversible.cancel(), Ok(()));

    let irreversible_key = key(13);
    let irreversible_descriptor = TransactionDescriptor::new(
        irreversible_key,
        BusOperation::MemoryWrite,
        0xC130,
        Some(0x22),
        &[],
        &[CommitPlan {
            marker_id: 4,
            boundary: BusBoundary::DeviceSpecific(4),
            evidence: EvidenceClass::Fact,
        }],
        false,
    )
    .unwrap()
    .with_effect_policies(&[EffectPolicyPlan {
        kind: EffectKind::Commit,
        marker_id: 4,
        reversibility: EffectReversibility::Irreversible,
    }])
    .unwrap();
    let mut irreversible = PendingBusTransaction::new(irreversible_descriptor).unwrap();
    irreversible.begin().unwrap();
    irreversible
        .commit_infallible(
            irreversible_key,
            4,
            BusBoundary::DeviceSpecific(4),
            0xA130,
            || {},
        )
        .unwrap();
    assert_eq!(irreversible.cancel(), Err(TransactionError::LateInput));

    let unknown_key = key(14);
    let mut unknown = PendingBusTransaction::new(
        TransactionDescriptor::memory_write(unknown_key, 0xC140, 0x33).unwrap(),
    )
    .unwrap();
    unknown.begin().unwrap();
    unknown
        .commit_infallible(
            unknown_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xA140,
            || {},
        )
        .unwrap();
    assert_eq!(unknown.cancel(), Err(TransactionError::Blocked));
}

#[test]
fn bus_a05_recovery_is_explicit_owner_authorized_and_preserves_pending_suffix() {
    let action = memory_write_action(15, 0xC150, 0x44);
    let mut adapter = Z80BusAdapter::new(0x5244, 1);
    let transaction_key = adapter.admit_action(action).unwrap();
    adapter
        .fail_transaction(transaction_key, transaction_key.owner, 0xA501)
        .unwrap();

    assert!(matches!(
        adapter.commit_write_infallible(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xA150,
            || {},
        ),
        Err(CommitError::Transaction(TransactionError::InvalidState))
    ));
    let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
    assert_eq!(
        restored.recover_transaction(transaction_key, transaction_key.owner + 1),
        Err(AdapterError::Ledger(TransactionError::OwnerMismatch))
    );
    restored
        .recover_transaction(transaction_key, transaction_key.owner)
        .unwrap();
    restored
        .commit_write_infallible(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            0xA150,
            || {},
        )
        .unwrap();
    restored.complete(transaction_key).unwrap();
}
