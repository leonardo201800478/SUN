"""Isolated Python allocation probe for disposable CHRONOS R3 benchmarks."""
from __future__ import annotations

import tracemalloc
from collections.abc import Callable
from typing import Any


def measure_traced_allocations(operation: Callable[[], Any]) -> tuple[Any, dict[str, int]]:
    """Run one operation outside latency samples and report retained/peak traced memory.

    The snapshot delta counts net-positive traced blocks/bytes retained at the end
    of the operation. It is not a count of every transient allocation event.
    Peak/current values cover Python allocations tracked by tracemalloc, not native
    allocations or process RSS.
    """
    if tracemalloc.is_tracing():
        raise RuntimeError("allocation probe requires tracemalloc to be stopped")

    tracemalloc.start()
    try:
        before = tracemalloc.take_snapshot()
        output = operation()
        after = tracemalloc.take_snapshot()
        current_bytes, peak_bytes = tracemalloc.get_traced_memory()
        differences = after.compare_to(before, "traceback")
        net_positive_blocks = sum(max(0, item.count_diff) for item in differences)
        net_positive_bytes = sum(max(0, item.size_diff) for item in differences)
        return output, {
            "peak_tracemalloc_bytes_separate_probe": peak_bytes,
            "current_tracemalloc_bytes_separate_probe": current_bytes,
            "net_positive_traced_blocks_separate_probe": net_positive_blocks,
            "net_positive_traced_bytes_separate_probe": net_positive_bytes,
        }
    finally:
        tracemalloc.stop()
