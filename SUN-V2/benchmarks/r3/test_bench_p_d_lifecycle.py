"""Smoke tests for the focused P-A/P-D lifecycle benchmark harness."""
from __future__ import annotations

import unittest

from bench_p_d_lifecycle import run_lifecycle_point, run_microstep_point


class PaPdLifecycleBenchmarkTests(unittest.TestCase):
    def test_all_lifecycle_operations_are_measured_with_equivalent_outputs(self):
        points = run_lifecycle_point(
            domains=2,
            deadlines=4,
            density="dense",
            warmup=0,
            repeats=2,
            cpu_enabled=False,
        )

        self.assertEqual(
            [point["operation"] for point in points],
            [
                "publish_with_context",
                "cancel_admission",
                "cancel_arbitration",
                "dispatch_event",
                "complete_event",
            ],
        )
        for point in points:
            with self.subTest(operation=point["operation"]):
                self.assertEqual(point["sample_count"], 2)
                self.assertTrue(point["equivalent_output"])
                self.assertEqual(len(point["p_a"]["samples_wall_ns"]), 2)
                self.assertEqual(len(point["p_d"]["samples_wall_ns"]), 2)
                self.assertIn("p50", point["p_a"]["summary_wall_ns"])
                self.assertIn("p95", point["p_d"]["summary_wall_ns"])
                self.assertIn("p99", point["p_a"]["summary_wall_ns"])
                self.assertIn("max", point["p_d"]["summary_wall_ns"])
                self.assertIn("peak_tracemalloc_bytes_separate_probe", point["p_a"])
                self.assertIn("net_positive_traced_blocks_separate_probe", point["p_d"])

    def test_microstep_admission_measures_success_and_limit_boundary(self):
        accepted = run_microstep_point(
            depth=4, warmup=0, repeats=2, cpu_enabled=False
        )
        exhausted = run_microstep_point(
            depth=32, warmup=0, repeats=2, cpu_enabled=False
        )

        self.assertEqual(accepted["operation"], "schedule_microstep")
        self.assertEqual(accepted["parameters"]["expected_result"], "Accepted")
        self.assertTrue(accepted["equivalent_output"])
        self.assertEqual(exhausted["parameters"]["expected_result"], "ResourceExhausted")
        self.assertTrue(exhausted["equivalent_output"])
        self.assertEqual(len(exhausted["p_a"]["samples_wall_ns"]), 2)
        self.assertEqual(len(exhausted["p_d"]["samples_wall_ns"]), 2)



if __name__ == "__main__":
    unittest.main()
