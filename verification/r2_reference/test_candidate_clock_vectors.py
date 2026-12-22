"""Cross-language fixture integrity tests for the CHRONOS time candidate."""
from pathlib import Path
import unittest

from clock_domain_vectors import render_vectors

HERE = Path(__file__).resolve().parent


class R2CandidateClockVectorTests(unittest.TestCase):
    def test_committed_vectors_are_generated_by_the_independent_r2_model(self):
        fixture = HERE / "clock_domain_vectors.csv"
        self.assertEqual(fixture.read_text(encoding="utf-8"), render_vectors())

    def test_vector_matrix_covers_all_declared_ratio_phase_target_cases(self):
        lines = (HERE / "clock_domain_vectors.csv").read_text(encoding="utf-8").splitlines()
        self.assertEqual(len(lines) - 1, 96)


if __name__ == "__main__":
    unittest.main()
