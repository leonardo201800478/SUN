"""Tests for the C16 allocation/memory probe used by R3 benchmarks."""
from __future__ import annotations

import tracemalloc
import unittest

from allocation_probe import measure_traced_allocations


class AllocationProbeTests(unittest.TestCase):
    def tearDown(self) -> None:
        if tracemalloc.is_tracing():
            tracemalloc.stop()

    def test_reports_peak_current_and_net_retained_allocations(self) -> None:
        retained: list[bytearray] = []

        def operation() -> list[bytearray]:
            retained.extend(bytearray(1024) for _ in range(4))
            return retained

        output, metrics = measure_traced_allocations(operation)

        self.assertIs(output, retained)
        self.assertGreater(metrics["peak_tracemalloc_bytes_separate_probe"], 0)
        self.assertGreater(metrics["current_tracemalloc_bytes_separate_probe"], 0)
        self.assertGreaterEqual(
            metrics["peak_tracemalloc_bytes_separate_probe"],
            metrics["current_tracemalloc_bytes_separate_probe"],
        )
        self.assertGreater(metrics["net_positive_traced_blocks_separate_probe"], 0)
        self.assertGreater(metrics["net_positive_traced_bytes_separate_probe"], 0)
        self.assertFalse(tracemalloc.is_tracing())

    def test_stops_tracing_when_operation_raises(self) -> None:
        def operation() -> None:
            raise ValueError("probe failure")

        with self.assertRaisesRegex(ValueError, "probe failure"):
            measure_traced_allocations(operation)
        self.assertFalse(tracemalloc.is_tracing())

    def test_rejects_nested_tracing_without_stopping_callers_probe(self) -> None:
        tracemalloc.start()
        try:
            with self.assertRaisesRegex(RuntimeError, "requires tracemalloc to be stopped"):
                measure_traced_allocations(lambda: None)
            self.assertTrue(tracemalloc.is_tracing())
        finally:
            tracemalloc.stop()


if __name__ == "__main__":
    unittest.main()
