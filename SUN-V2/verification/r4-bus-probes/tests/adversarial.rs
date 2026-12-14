use std::cell::Cell;

use sun_bus_core::{
    BusBoundary, BusOperation, CommitPlan, EvidenceClass, PendingBusTransaction, SamplePlan,
    TransactionDescriptor, TransactionKey,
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
fn reproduces_bus_a01_later_sample_marker_is_accepted_before_prefix() {
    let key = key(1);
    let plans = [
        SamplePlan {
            marker_id: 0,
            boundary: BusBoundary::MemoryReadT3,
            evidence: EvidenceClass::Inference,
        },
        SamplePlan {
            marker_id: 1,
            boundary: BusBoundary::MemoryReadT3,
            evidence: EvidenceClass::Inference,
        },
    ];
    let descriptor = TransactionDescriptor::new(
        key,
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

    // This is intentionally the later marker. The R1 ordered-prefix contract
    // requires rejection until marker 0 has been recorded.
    let later = transaction.sample(key, 1, BusBoundary::MemoryReadT3, 0x22);
    assert!(
        later.is_ok(),
        "probe changed: the current candidate no longer accepts marker 1 first"
    );

    let snapshot = transaction.snapshot();
    let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
    restored
        .sample(key, 0, BusBoundary::MemoryReadT3, 0x11)
        .unwrap();
    restored.complete().unwrap();
}

#[test]
fn reproduces_bus_a01_later_commit_marker_survives_snapshot_and_restore() {
    let key = key(2);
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
        key,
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

    transaction
        .commit_with(key, 1, BusBoundary::DeviceSpecific(0x101), 0xB1, || {
            effects.set(effects.get() + 1);
            Ok::<(), ()>(())
        })
        .unwrap();

    let snapshot = transaction.snapshot();
    let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
    restored
        .commit_with(key, 0, BusBoundary::DeviceSpecific(0x100), 0xB0, || {
            effects.set(effects.get() + 1);
            Ok::<(), ()>(())
        })
        .unwrap();
    restored.complete().unwrap();
    assert_eq!(effects.get(), 2);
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
fn reproduces_bus_a04_terminal_retry_loses_original_result_and_descriptor_check() {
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

    // R1 requires an identical terminal retry to return the recorded result.
    // The adapter currently returns only its high-water rejection.
    assert_eq!(
        adapter.admit_action(action),
        Err(AdapterError::TransactionAlreadyTerminal)
    );

    // A conflicting descriptor with the same identity is rejected by the
    // same watermark path, rather than being distinguished as DescriptorMismatch.
    let conflicting = memory_write_action(7, 0xC001, 0xA5);
    assert_eq!(
        adapter.admit_action(conflicting),
        Err(AdapterError::TransactionAlreadyTerminal)
    );

    let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
    assert_eq!(
        restored.admit_action(action),
        Err(AdapterError::TransactionAlreadyTerminal)
    );
}
