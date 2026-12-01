"""Generate u128/u64 boundary vectors from the independent R2 clock model."""
from __future__ import annotations

import csv
import io
from fractions import Fraction

from chronos_reference import ClockDomain

U64_MAX = (1 << 64) - 1
U128_MAX = (1 << 128) - 1

# Each row probes a distinct representability boundary. Ratios are already
# reduced; phases are valid remainders for the corresponding denominator.
SCENARIOS = (
    ("identity_u128_max", 1, 1, 0, 0, U128_MAX, 1),
    ("double_clock_overflow", 2, 1, 0, 0, U128_MAX, 1),
    ("max_ratio_exact_u128_max", U64_MAX, 1, 0, 0, (1 << 64) + 1, (1 << 64) + 1),
    ("max_ratio_overflow", U64_MAX, 1, 0, 0, (1 << 64) + 2, U128_MAX),
    ("slow_clock_edge_intermediate_overflow", 1, U64_MAX, U64_MAX - 1, 0, 0, U128_MAX),
    ("near_time_max_fractional_edge", U64_MAX, U64_MAX - 1, U64_MAX - 2, U128_MAX - 100, U128_MAX, 1),
    ("edge_at_max_integer_with_fraction", U64_MAX - 1, U64_MAX, 0, U128_MAX - 10, U128_MAX, 10),
    ("edge_beyond_max_integer", U64_MAX - 1, U64_MAX, 0, U128_MAX - 9, U128_MAX, 10),
    ("near_cycle_max_fit", U64_MAX - 1, U64_MAX, 0, 0, U128_MAX, U128_MAX),
)

HEADER = (
    "name",
    "numerator",
    "denominator",
    "initial_phase",
    "start",
    "target",
    "advance_status",
    "expected_cycles",
    "expected_phase",
    "edge_index",
    "edge_status",
    "edge_whole",
    "edge_numerator",
    "edge_denominator",
)


def render_vectors() -> str:
    """Render exact boundary expectations using the independent R2 Fraction model."""
    output = io.StringIO()
    writer = csv.writer(output, lineterminator="\\n")
    writer.writerow(HEADER)

    for name, numerator, denominator, phase, start, target, edge_index in SCENARIOS:
        local_to_common = Fraction(denominator, numerator)
        initial_progress = Fraction(phase, denominator)
        common_offset = Fraction(start) - initial_progress * local_to_common
        reference = ClockDomain(
            domain_id=name,
            local_to_common=local_to_common,
            common_offset=common_offset,
            progress_local=initial_progress,
            horizon_local=initial_progress
            + Fraction((target - start) * numerator, denominator),
        )

        progress = reference.local_at_common(Fraction(target))
        expected_cycles = progress.numerator // progress.denominator
        expected_phase = (progress - expected_cycles) * denominator
        if expected_phase.denominator != 1:
            raise AssertionError("reference phase is not representable by the candidate ratio")

        if expected_cycles <= U128_MAX:
            advance_status = "OK"
            cycles_field = str(expected_cycles)
            phase_field = str(expected_phase.numerator)
        else:
            advance_status = "OVERFLOW"
            cycles_field = "-"
            phase_field = "-"

        edge_local = initial_progress + edge_index
        edge_common = common_offset + edge_local * local_to_common
        edge_whole = edge_common.numerator // edge_common.denominator
        edge_fraction = edge_common - edge_whole
        if edge_whole <= U128_MAX:
            edge_status = "OK"
            edge_whole_field = str(edge_whole)
            edge_numerator_field = str(edge_fraction.numerator)
            edge_denominator_field = str(edge_fraction.denominator)
        else:
            edge_status = "OVERFLOW"
            edge_whole_field = "-"
            edge_numerator_field = "-"
            edge_denominator_field = "-"

        writer.writerow(
            (
                name,
                numerator,
                denominator,
                phase,
                start,
                target,
                advance_status,
                cycles_field,
                phase_field,
                edge_index,
                edge_status,
                edge_whole_field,
                edge_numerator_field,
                edge_denominator_field,
            )
        )
    return output.getvalue()
