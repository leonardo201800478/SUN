"""R4-012 characterization of canonical rational encoding in W09 snapshots.

This test records current candidate-local restore behavior. It does not alter
R1/R2 or production code and does not claim a hardware-level defect.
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
    def test_p_e_restore_and_replay_accept_non_reduced_fraction_encoding(self):
        """The shared W09 decoder accepts equivalent non-reduced P-E rationals."""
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
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state, state)
        self.assertNotEqual(
            artifact.payload,
            _canonical_payload(
                "P-E", artifact.profile, artifact.model_version,
                artifact.input_cursor, restored.restored_state,
            ),
        )

        replayed = replay_from_snapshot(
            artifact,
            (),
            expected_candidate="P-E",
            expected_profile="SMS-NTSC",
            expected_version="P-E-R3-W09-1",
            apply=lambda current, operation, arguments: current,
        )
        self.assertEqual(replayed.code, SnapshotCode.OK)
        self.assertEqual(replayed.state, state)
        self.assertEqual(replayed.input_cursor, 7)

    def test_restore_accepts_non_reduced_fraction_encoding(self):
        """FACT: JSON-canonical payload with a non-reduced rational is restored."""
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
        restored = restore(
            type(state)(),
            noncanonical_artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )

        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state, state)
        normalized_payload = _canonical_payload(
            "P-D",
            noncanonical_artifact.profile,
            noncanonical_artifact.model_version,
            noncanonical_artifact.input_cursor,
            restored.restored_state,
        )
        self.assertNotEqual(noncanonical_artifact.payload, normalized_payload)

        replayed = replay_from_snapshot(
            noncanonical_artifact,
            (),
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
            apply=lambda current, operation, arguments: current,
        )
        self.assertEqual(replayed.code, SnapshotCode.OK)
        self.assertEqual(replayed.state, state)
        self.assertEqual(replayed.input_cursor, 3)


if __name__ == "__main__":
    unittest.main(verbosity=2)