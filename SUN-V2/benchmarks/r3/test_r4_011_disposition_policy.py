"""Regression tests for the authorized R4-011 S8/S9/preflight disposition.

Candidate-local R3 only. The tests do not change R1/R2 or define physical
ordering for simultaneous markers.
"""
from __future__ import annotations

import hashlib
import unittest
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_candidate_snapshots import (
    SnapshotArtifact,
    SnapshotCode,
    _canonical_payload,
    capture,
    restore,
)
from r3_transaction_core import (
    MarkerKind,
    Transaction,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    recover,
)


def make_spec(identity: str) -> TxSpec:
    """Build a minimal candidate-local transaction descriptor."""
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="r4-011-disposition",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(0),
        automatic_tws=0,
        external_tws=0,
        markers=(
            TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),
            TxMarker("commit", MarkerKind.COMMIT, Fraction(2), True),
        ),
    )


def invalid_sibling() -> Transaction:
    """A CANCELLED transaction retaining an illegal READY frontier (S8)."""
    return Transaction(
        spec=make_spec("invalid-sibling"),
        state=TxState.CANCELLED,
        ready_marker="sample",
    )


class R4S8S9DispositionTests(unittest.TestCase):
    def test_s8_cancelled_transaction_cannot_retain_ready_or_wait_metadata(self):
        spec = make_spec("cancelled")
        ready = Transaction(
            spec=spec, state=TxState.CANCELLED, ready_marker="sample"
        )
        waiting = Transaction(
            spec=spec, state=TxState.CANCELLED, wait_source="external"
        )
        from r3_transaction_core import _validate_book

        self.assertIn(
            "retains an active frontier",
            _validate_book(TransactionBook((ready,))),
        )
        self.assertIn(
            "retains an active frontier",
            _validate_book(TransactionBook((waiting,))),
        )

    def test_s9_recovered_failure_diagnostic_is_historical_metadata(self):
        spec = make_spec("recovered")
        diagnostic = "transient bus failure before recovery"
        failed = Transaction(
            spec=spec,
            state=TxState.FAILED,
            failure=diagnostic,
        )
        book = TransactionBook((failed,))

        result = recover(book, spec.identity)

        self.assertEqual(result.code, TxCode.OK)
        self.assertEqual(result.transaction.state, TxState.IN_PROGRESS)
        self.assertEqual(result.transaction.recoveries, 1)
        # The field records the last failure; it does not encode lifecycle state.
        self.assertEqual(result.transaction.failure, diagnostic)


class R4GlobalBookPreflightPolicyTests(unittest.TestCase):
    def test_capture_and_restore_validate_the_entire_book_for_pd_and_pe(self):
        book = TransactionBook((
            Transaction(make_spec("valid-target"), state=TxState.IN_PROGRESS),
            invalid_sibling(),
        ))
        cases = (
            ("P-D", AgendaState(transactions=book), "P-D-R3-W09-1", AgendaState()),
            ("P-E", SyncState((), (), transactions=book), "P-E-R3-W09-1", SyncState((), ())),
        )

        for candidate, state, version, active in cases:
            with self.subTest(candidate=candidate):
                captured = capture(
                    candidate,
                    state,
                    profile="SMS-NTSC",
                    model_version=version,
                    input_cursor=5,
                )
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT)
                self.assertIsNone(captured.artifact)

                # Construct a canonical, correctly checksummed envelope directly
                # so restore must independently perform whole-book preflight.
                payload = _canonical_payload(
                    candidate, "SMS-NTSC", version, 5, state
                )
                artifact = SnapshotArtifact(
                    candidate,
                    "SMS-NTSC",
                    version,
                    5,
                    payload,
                    hashlib.sha256(payload).hexdigest(),
                )
                restored = restore(
                    active,
                    artifact,
                    expected_candidate=candidate,
                    expected_profile="SMS-NTSC",
                    expected_version=version,
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertIs(restored.active_state, active)
                self.assertIsNone(restored.restored_state)


if __name__ == "__main__":
    unittest.main(verbosity=2)
