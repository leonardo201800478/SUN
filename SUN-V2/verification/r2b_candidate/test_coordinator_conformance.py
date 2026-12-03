"""Cross-check shared R2 advance vectors against the independent oracle."""

import csv
from fractions import Fraction
from pathlib import Path
import unittest

from chronos_reference import (
    ClockDomain,
    Obligation,
    ResultKind,
    StopReason,
    advance,
    make_state,
)

VECTORS = Path(__file__).with_name("advance_vectors.csv")


class R2CoordinatorSharedVectorTests(unittest.TestCase):
    def test_shared_vectors_match_reference_advance_semantics(self):
        with VECTORS.open(newline="", encoding="utf-8") as source:
            rows = list(csv.DictReader(source))

        self.assertEqual(len(rows), 12)
        for row in rows:
            with self.subTest(case_id=row["case_id"]):
                current = Fraction(int(row["current"]))
                target = Fraction(int(row["target"]))
                horizon = Fraction(int(row["horizon"]))
                obligations = ()
                if row["obligation"]:
                    obligations = (
                        Obligation(
                            obligation_id="causal-1",
                            owner="coordinator-test",
                            at_common=Fraction(int(row["obligation"])),
                        ),
                    )

                state = make_state(
                    domains=(
                        ClockDomain(
                            domain_id="cpu",
                            local_to_common=Fraction(1),
                            progress_local=current,
                            horizon_local=horizon,
                        ),
                    ),
                    obligations=obligations,
                )
                evaluated = advance(state, target)

                expected_kind = ResultKind(row["expected_kind"])
                expected_limit = Fraction(int(row["expected_limit"]))
                self.assertEqual(evaluated.result.kind, expected_kind)
                self.assertEqual(evaluated.result.reached_common, expected_limit)

                if row["expected_reason"] == "safe_horizon":
                    self.assertEqual(evaluated.result.reason, StopReason.SAFE_HORIZON)
                elif row["expected_reason"] == "causal":
                    self.assertEqual(evaluated.result.reason, StopReason.PENDING_OBLIGATION)
                else:
                    self.assertIsNone(evaluated.result.reason)


if __name__ == "__main__":
    unittest.main()
