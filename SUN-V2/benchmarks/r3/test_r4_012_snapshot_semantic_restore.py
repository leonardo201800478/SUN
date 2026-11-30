"""R4-012 negative coverage for semantic TransactionBook corruption on restore."""
from __future__ import annotations

import hashlib
import json
import unittest
from dataclasses import replace

from r3_candidate_snapshots import SnapshotCode, capture, restore
from test_r3_candidate_snapshots import pending_pd_state


def _corrupt_first_transaction_duration(encoded_state: object) -> bool:
    """Make one transaction semantically invalid without breaking its encoding."""
    if isinstance(encoded_state, dict):
        if str(encoded_state.get("$record", "")).endswith(".TransactionBook"):
            encoded_transactions = encoded_state["fields"]["transactions"]["$tuple"]
            first_transaction = encoded_transactions[0]
            first_transaction["fields"]["base_consumed"] = {"$fraction": [999, 1]}
            return True
        return any(
            _corrupt_first_transaction_duration(value)
            for value in encoded_state.values()
        )
    if isinstance(encoded_state, list):
        return any(_corrupt_first_transaction_duration(value) for value in encoded_state)
    return False


class SnapshotSemanticRestoreTests(unittest.TestCase):
    def test_restore_rejects_semantically_invalid_transaction_book_with_valid_digest(self):
        active = pending_pd_state()
        captured = capture(
            "P-D",
            active,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=3,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        envelope = json.loads(captured.artifact.payload.decode("utf-8"))
        self.assertTrue(_corrupt_first_transaction_duration(envelope["state"]))
        payload = json.dumps(
            envelope,
            sort_keys=True,
            separators=(",", ":"),
            ensure_ascii=False,
            allow_nan=False,
        ).encode("utf-8")
        forged = replace(
            captured.artifact,
            payload=payload,
            digest=hashlib.sha256(payload).hexdigest(),
        )

        result = restore(
            active,
            forged,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )

        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertIs(result.active_state, active)
        self.assertIsNone(result.restored_state)
        self.assertIn("duration ledger", result.detail)


if __name__ == "__main__":
    unittest.main()
