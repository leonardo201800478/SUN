"""Focused R4 discriminants for TransactionBook S8 and S9.

S8 checks terminal cancellation records for residual active frontier/WAIT data.
S9 checks that explicit recovery preserves the historical failure diagnostic.
These tests exercise disposable R3 prototypes only; they do not modify R1/R2
or authorize production CHRONOS/V2 code.
"""
from __future__ import annotations

from dataclasses import replace

from r3_candidate_snapshots import (
    SnapshotArtifact,
    SnapshotCode,
    _canonical_payload,
    capture,
    restore,
)
from r3_transaction_core import TxCode, TxState, recover
from test_r4_adversarial_characterization import snapshot_state


def _assert_capture_and_restore_rejects(state):
    captured = capture(
        "P-D",
        state,
        profile="SMS-NTSC",
        model_version="P-D-R3-W09-1",
        input_cursor=0,
    )
    assert captured.code is SnapshotCode.INVALID_INPUT
    assert captured.artifact is None

    payload = _canonical_payload(
        "P-D", "SMS-NTSC", "P-D-R3-W09-1", 0, state
    )
    artifact = SnapshotArtifact(
        "P-D", "SMS-NTSC", "P-D-R3-W09-1", 0,
        payload, __import__("hashlib").sha256(payload).hexdigest(),
    )
    active = type(state)()
    restored = restore(
        active,
        artifact,
        expected_candidate="P-D",
        expected_profile="SMS-NTSC",
        expected_version="P-D-R3-W09-1",
    )
    assert restored.code is SnapshotCode.INCOMPATIBLE
    assert restored.active_state is active
    assert restored.restored_state is None


def test_s8_cancelled_with_ready_frontier_is_rejected_atomically():
    state = snapshot_state(TxState.CANCELLED, ready_marker="sample")
    _assert_capture_and_restore_rejects(state)


def test_s8_cancelled_with_wait_source_is_rejected_atomically():
    state = snapshot_state(TxState.CANCELLED, wait_source="external")
    _assert_capture_and_restore_rejects(state)


def test_s9_explicit_recovery_preserves_failure_history_and_partial_effects():
    failed = snapshot_state(
        TxState.FAILED,
        failure="transient transport failure",
        committed=("commit",),
    )
    result = recover(failed.transactions, "tx-state")

    assert result.code is TxCode.OK
    assert result.transaction is not None
    assert result.transaction.state is TxState.IN_PROGRESS
    assert result.transaction.failure == "transient transport failure"
    assert result.transaction.committed == ("commit",)
    assert result.transaction.recoveries == 1

    recovered = replace(failed, transactions=result.book)
    captured = capture(
        "P-D",
        recovered,
        profile="SMS-NTSC",
        model_version="P-D-R3-W09-1",
        input_cursor=0,
    )
    assert captured.code is SnapshotCode.OK
    assert captured.artifact is not None

    active = type(recovered)()
    restored = restore(
        active,
        captured.artifact,
        expected_candidate="P-D",
        expected_profile="SMS-NTSC",
        expected_version="P-D-R3-W09-1",
    )
    assert restored.code is SnapshotCode.OK
    assert restored.restored_state is not None
    tx = restored.restored_state.transactions.transactions[0]
    assert tx.state is TxState.IN_PROGRESS
    assert tx.failure == "transient transport failure"
    assert tx.committed == ("commit",)
    assert tx.recoveries == 1
