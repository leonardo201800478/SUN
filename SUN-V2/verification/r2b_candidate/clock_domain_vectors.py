"""Generate checked-in Rust candidate vectors from the independent R2 clock model.

The model uses Fraction and maps local cycles to common time. It deliberately
does not import or reuse the Rust candidate representation.
"""
from __future__ import annotations

import csv
import io
from fractions import Fraction

from chronos_reference import ClockDomain

SCENARIOS = (
    (1, 1, (0,), 0),
    (2, 3, (0, 2), 0),
    (3, 2, (0, 1), 0),
    (7, 12, (0, 11), 13),
    (5, 7, (0, 6), 9),
    (1, 10, (0, 9), 2),
    (2, 1, (0,), 4),
)
TARGET_OFFSETS = (0, 1, 7, 10_003)
EDGE_INDICES = (1, 2)
HEADER = (
    "numerator",
    "denominator",
    "initial_phase",
    "start",
    "target",
    "expected_cycles",
    "expected_phase",
    "edge_index",
    "edge_whole",
    "edge_numerator",
    "edge_denominator",
)


def render_vectors() -> str:
    """Render exact candidate expectations using only the R2 reference model."""
    output = io.StringIO()
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(HEADER)

    for numerator, denominator, phases, start in SCENARIOS:
        local_to_common = Fraction(denominator, numerator)
        for initial_phase in phases:
            initial_progress = Fraction(initial_phase, denominator)
            common_offset = Fraction(start) - initial_progress * local_to_common
            reference = ClockDomain(
                domain_id="cpu",
                local_to_common=local_to_common,
                common_offset=common_offset,
                progress_local=initial_progress,
                horizon_local=initial_progress
                + Fraction(10_003 * numerator, denominator),
            )
            for offset in TARGET_OFFSETS:
                target = Fraction(start + offset)
                progress = reference.local_at_common(target)
                expected_cycles = progress.numerator // progress.denominator
                fractional = progress - expected_cycles
                expected_phase = fractional * denominator
                if expected_phase.denominator != 1:
                    raise AssertionError("reference phase is not representable by the candidate ratio")

                for edge_index in EDGE_INDICES:
                    edge_local = expected_cycles + edge_index
                    edge_common = common_offset + edge_local * local_to_common
                    edge_whole = edge_common.numerator // edge_common.denominator
                    edge_fraction = edge_common - edge_whole
                    writer.writerow(
                        (
                            numerator,
                            denominator,
                            initial_phase,
                            start,
                            start + offset,
                            expected_cycles,
                            int(expected_phase),
                            edge_index,
                            edge_whole,
                            edge_fraction.numerator,
                            edge_fraction.denominator,
                        )
                    )
    return output.getvalue()
