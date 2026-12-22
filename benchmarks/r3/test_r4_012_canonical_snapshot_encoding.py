"""R4-012 regression tests for canonical rational encoding in W09 snapshots.

These tests validate candidate-local P-D/P-E snapshot restore and replay only.
They do not alter R1/R2 or claim a full SMS machine snapshot.
"""
from __future__ import annotations

import hashlib
import json
import unittest
from fractions import Fraction

from p_e_sync_on_demand import (
    PairRelation as SyncPairRelation,
    SyncCode,
    SyncConstraint,
    SyncDomain,
    SyncState,
    SyncTransition,
    synchronize,
)
from r3_candidate_snapshots import (
    SnapshotArtifact,
    SnapshotCode,
    _canonical_payload,
    capture,
    replay_from_snapshot,
    restore,
)
from test_r3_candidate_snapshots import pending_pd_state


def _replace_fraction_with_equivalent_non_reduced_pair(value) -> bool:
    """Replace one encoded Fraction pair with an equivalent non-reduced pair."""
    if type(value) is dict:
        pair = value.get("$fraction")
        if (
            set(value) == {"$fraction"}
            and type(pair) is list
            and len(pair) == 2
            and type(pair[0]) is int
            and type(pair[1]) is int
            and pair[1] > 0
        ):
            value["$fraction"] = [pair[0] * 2, pair[1] * 2]
            return True
        return any(
            _replace_fraction_with_equivalent_non_reduced_pair(item)
            for item in value.values()
        )
    if type(value) is list:
        return any(
            _replace_fraction_with_equivalent_non_reduced_pair(item)
            for item in value
        )
    return False


class R4_012CanonicalSnapshotEncoding(unittest.TestCase):
    def test_p_e_restore_and_replay_reject_non_reduced_fraction_encoding(self):
        """P-E restore and replay reject equivalent but noncanonical rationals."""
        initial = SyncState(
            domains=(
                SyncDomain("cpu", Fraction(0), Fraction(10)),
                SyncDomain("vdp", Fraction(0), Fraction(10)),
                SyncDomain("psg", Fraction(0), Fraction(10)),
            ),
            transitions=(
                SyncTransition("cpu-write", "cpu", Fraction(2)),
                SyncTransition("vdp-read", "vdp", Fraction(4), ("cpu-write",)),
                SyncTransition("psg-a", "psg", Fraction(3)),
                SyncTransition("psg-b", "psg", Fraction(3)),
            ),
            constraints=(
                SyncConstraint("psg-a", "psg-b", SyncPairRelation.COMMUTATIVE),
            ),
        )
        synchronized = synchronize(
            initial, requested_domains=("cpu",), target_common=Fraction(2)
        )
        self.assertEqual(synchronized.code, SyncCode.REACHED)
        state = synchronized.state
        captured = capture(
            "P-E",
            state,
            profile="SMS-NTSC",
            model_version="P-E-R3-W09-1",
            input_cursor=7,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        envelope = json.loads(captured.artifact.payload.decode("utf-8"))
        self.assertTrue(_replace_fraction_with_equivalent_non_reduced_pair(envelope))
        payload = json.dumps(
            envelope,
            sort_keys=True,
            separators=(",", ":"),
            ensure_ascii=False,
            allow_nan=False,
        ).encode("utf-8")
        self.assertNotEqual(payload, captured.artifact.payload)
        artifact = SnapshotArtifact(
            candidate="P-E",
            profile="SMS-NTSC",
            model_version="P-E-R3-W09-1",
            input_cursor=7,
            payload=payload,
            digest=hashlib.sha256(payload).hexdigest(),
        )

        restored = restore(
            state,
            artifact,
            expected_candidate="P-E",
            expected_profile="SMS-NTSC",
            expected_version="P-E-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertIs(restored.active_state, state)
        self.assertIsNone(restored.restored_state)
        self.assertIn("noncanonical exact rational", restored.detail)

        applied = []
        replayed = replay_from_snapshot(
            artifact,
            (),
            expected_candidate="P-E",
            expected_profile="SMS-NTSC",
            expected_version="P-E-R3-W09-1",
            apply=lambda current, operation, arguments: applied.append(operation) or current,
        )
        self.assertEqual(replayed.code, SnapshotCode.INCOMPATIBLE)
        self.assertIsNone(replayed.state)
        self.assertEqual(replayed.input_cursor, 0)
        self.assertEqual(applied, [])

    def test_pd_restore_and_replay_reject_non_reduced_fraction_encoding(self):
        """P-D restore and replay reject equivalent but noncanonical rationals."""
        state = pending_pd_state()
        captured = capture(
            "P-D",
            state,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=3,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        envelope = json.loads(captured.artifact.payload.decode("utf-8"))
        self.assertTrue(
            _replace_fraction_with_equivalent_non_reduced_pair(envelope),
            "fixture must contain at least one encoded Fraction",
        )
        payload = json.dumps(
            envelope,
            sort_keys=True,
            separators=(",", ":"),
            ensure_ascii=False,
            allow_nan=False,
        ).encode("utf-8")
        self.assertNotEqual(payload, captured.artifact.payload)

        noncanonical_artifact = SnapshotArtifact(
            candidate=captured.artifact.candidate,
            profile=captured.artifact.profile,
            model_version=captured.artifact.model_version,
            input_cursor=captured.artifact.input_cursor,
            payload=payload,
            digest=hashlib.sha256(payload).hexdigest(),
        )
        active = type(state)()
        restored = restore(
            active,
            noncanonical_artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )

        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertIs(restored.active_state, active)
        self.assertIsNone(restored.restored_state)
        self.assertIn("noncanonical exact rational", restored.detail)

        applied = []
        replayed = replay_from_snapshot(
            noncanonical_artifact,
            (),
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
            apply=lambda current, operation, arguments: applied.append(operation) or current,
        )
        self.assertEqual(replayed.code, SnapshotCode.INCOMPATIBLE)
        self.assertIsNone(replayed.state)
        self.assertEqual(replayed.input_cursor, 0)
        self.assertEqual(applied, [])


if __name__ == "__main__":
    unittest.main(verbosity=2)