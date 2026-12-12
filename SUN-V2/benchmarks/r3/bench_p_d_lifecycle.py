"""Focused P-A/P-D lifecycle benchmarks for R1 C16.

Measures publication, cancellation admission, cancellation arbitration,
dispatch and completion separately on equivalent immutable fixtures.
These are disposable synthetic Python observations, not production timing.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import statistics
import subprocess
import sys
import time
from fractions import Fraction
from pathlib import Path

from allocation_probe import measure_traced_allocations
from benchmark_statistics import (
    MAX_CPU_CLOCK_RESOLUTION_NS,
    QUANTILE_ESTIMATOR,
    TIME_UNIT,
    cpu_clock_is_usable,
    percentile_type7,
)
from p_a_deadline_lifecycle import (
    ADeadlineBook,
    ADeadlineCode,
    ADeadlineContext,
    AParticipant,
    arbitrate_cancellations as pa_arbitrate_cancellations,
    cancel_deadline as pa_cancel_deadline,
    close_watermark as pa_close_watermark,
    complete_deadline as pa_complete_deadline,
    dispatch_deadline as pa_dispatch_deadline,
    publish_deadline as pa_publish_deadline,
    schedule_microstep as pa_schedule_microstep,
)
from p_d_discrete_agenda import (
    AgendaCode,
    AgendaContext,
    AgendaParticipant,
    AgendaState,
    arbitrate_cancellations as pd_arbitrate_cancellations,
    close_watermark as pd_close_watermark,
    complete as pd_complete,
    dispatch_event as pd_dispatch,
    publish_with_context as pd_publish_with_context,
    request_cancel as pd_request_cancel,
    schedule_microstep as pd_schedule_microstep,
)


def git_head() -> str:
    """Return the exact repository HEAD used by this benchmark process."""
    try:
        root = Path(__file__).resolve().parents[3]
        return subprocess.check_output(
            ["git", "-C", str(root), "rev-parse", "HEAD"],
            text=True,
        ).strip()
    except (OSError, subprocess.CalledProcessError):
        return "UNAVAILABLE"


def cpu_clock_resolution_ns() -> int | None:
    """Estimate thread CPU-clock resolution outside timed benchmark samples."""
    wall_start = time.perf_counter_ns()
    cpu_start = time.thread_time_ns()
    while time.perf_counter_ns() - wall_start < 100_000_000:
        current = time.thread_time_ns()
        if current > cpu_start:
            return current - cpu_start
    return None


def summarize(values: list[int]) -> dict[str, int | float]:
    """Return Type-7 p50/p95/p99, extrema and mean in nanoseconds."""
    return {
        "min": min(values),
        "p50": percentile_type7(values, 0.50),
        "p95": percentile_type7(values, 0.95),
        "p99": percentile_type7(values, 0.99),
        "max": max(values),
        "mean": statistics.fmean(values),
    }


def _measure(operation, cpu_enabled: bool) -> tuple[int, int | None, object]:
    """Measure one immutable-fixture operation and return its observable output."""
    wall_start = time.perf_counter_ns()
    cpu_start = time.thread_time_ns() if cpu_enabled else 0
    output = operation()
    cpu_elapsed = time.thread_time_ns() - cpu_start if cpu_enabled else None
    return time.perf_counter_ns() - wall_start, cpu_elapsed, output


def _projection_pa(book: ADeadlineBook) -> tuple:
    """Normalize only fields shared by P-A/P-D for this lifecycle experiment."""
    events = tuple(sorted(
        (
            item.identity, item.generation, item.owner, item.at_common,
            item.effect_id, item.status.value, item.microstep, item.commutative,
        )
        for item in book.deadlines
    ))
    pending = tuple(sorted(
        (
            item.identity, item.generation, item.owner, item.at_common,
            item.microstep_level, item.phase_order, item.phase_evidence,
        )
        for item in book.pending_cancellations
    ))
    return events, pending, book.watermark_common


def _projection_pd(state: AgendaState) -> tuple:
    """Normalize only fields shared by P-A/P-D for this lifecycle experiment."""
    events = tuple(sorted(
        (
            item.identity, item.generation, item.owner, item.at_common,
            item.effect_id, item.status.value, item.microstep, item.commutative,
        )
        for item in state.events
    ))
    pending = tuple(sorted(
        (
            item.identity, item.generation, item.owner, item.at_common,
            item.microstep_level, item.phase_order, item.phase_evidence,
        )
        for item in state.pending_cancellations
    ))
    return events, pending, state.watermark_common


def _build_pair(domains: int, deadlines: int, density: str):
    """Build equivalent P-A/P-D deadline books outside the timed region."""
    names = tuple(f"d{index}" for index in range(domains))
    pa_participants = tuple(
        AParticipant(name, Fraction(0), Fraction(10_000_000), Fraction(1))
        for name in names
    )
    pd_participants = tuple(
        AgendaParticipant(name, Fraction(0), Fraction(10_000_000))
        for name in names
    )
    pa_context = ADeadlineContext(pa_participants, frozenset(names))
    pd_context = AgendaContext(pd_participants, frozenset(names))

    pa_book = ADeadlineBook()
    pd_state = AgendaState()
    first_at: Fraction | None = None
    max_at = Fraction(0)

    for index in range(deadlines):
        at = (
            Fraction(1_000 + index * 1_000)
            if density == "sparse"
            else Fraction(1_000 + index % 4)
        )
        identity = f"deadline-{index:05d}"
        owner = names[index % len(names)]
        pa_result = pa_publish_deadline(
            pa_book, pa_context,
            owner=owner, identity=identity, generation=0,
            at_common=at, effect_id=f"effect-{index:05d}",
            commutative=True,
        )
        if pa_result.code is not ADeadlineCode.ACCEPTED:
            raise RuntimeError(
                f"P-A fixture publication failed: {pa_result.code.value} {pa_result.detail}"
            )
        pa_book = pa_result.book

        pd_result = pd_publish_with_context(
            pd_state, pd_context,
            owner=owner, identity=identity, generation=0,
            at_common=at, effect_id=f"effect-{index:05d}",
            commutative=True,
        )
        if pd_result.code is not AgendaCode.ACCEPTED:
            raise RuntimeError(
                f"P-D fixture publication failed: {pd_result.code.value} {pd_result.detail}"
            )
        pd_state = pd_result.state
        if first_at is None or at < first_at:
            first_at = at
        max_at = max(max_at, at)

    if first_at is None:
        raise ValueError("deadline fixture must contain at least one event")
    return {
        "pa_book": pa_book,
        "pd_state": pd_state,
        "pa_context": pa_context,
        "pd_context": pd_context,
        "owner": names[0],
        "target_identity": "deadline-00000",
        "target_generation": 0,
        "target_at": first_at,
        "publish_at": max_at + 1_000,
        "density": density,
        "domains": domains,
        "deadlines": deadlines,
    }


def _require_equal(pa_output, pd_output, operation: str) -> tuple:
    """Reject non-equivalent fixture outputs before accepting timing samples."""
    pa_projection = _projection_pa(pa_output)
    pd_projection = _projection_pd(pd_output)
    if pa_projection != pd_projection:
        raise RuntimeError(f"P-A/P-D {operation} output mismatch")
    return pa_projection


def _build_cancelled_pair(fixture: dict):
    """Prepare identical states with one admitted cancellation pending."""
    pa_result = pa_cancel_deadline(
        fixture["pa_book"], fixture["pa_context"],
        owner=fixture["owner"],
        identity=fixture["target_identity"],
        generation=fixture["target_generation"],
        at_common=fixture["target_at"] / 2,
    )
    pd_result = pd_request_cancel(
        fixture["pd_state"], fixture["pd_context"],
        owner=fixture["owner"],
        identity=fixture["target_identity"],
        generation=fixture["target_generation"],
        at_common=fixture["target_at"] / 2,
    )
    if pa_result.code is not ADeadlineCode.ACCEPTED:
        raise RuntimeError(f"P-A cancellation setup failed: {pa_result.code.value} {pa_result.detail}")
    if pd_result.code is not AgendaCode.ACCEPTED:
        raise RuntimeError(f"P-D cancellation setup failed: {pd_result.code.value} {pd_result.detail}")
    _require_equal(pa_result.book, pd_result.state, "cancellation admission setup")
    return pa_result.book, pd_result.state


def _build_claimed_pair(fixture: dict):
    """Prepare identical states after closing the watermark over the first event."""
    pa_result = pa_close_watermark(fixture["pa_book"], fixture["target_at"])
    pd_result = pd_close_watermark(fixture["pd_state"], fixture["target_at"])
    if pa_result.code is not ADeadlineCode.ACCEPTED:
        raise RuntimeError(f"P-A watermark setup failed: {pa_result.code.value} {pa_result.detail}")
    if pd_result.code is not AgendaCode.ACCEPTED:
        raise RuntimeError(f"P-D watermark setup failed: {pd_result.code.value} {pd_result.detail}")
    if pa_result.claimed != pd_result.claimed:
        raise RuntimeError("P-A/P-D claimed identity sequence mismatch")
    _require_equal(pa_result.book, pd_result.state, "watermark/claim setup")
    return pa_result.book, pd_result.state


def _build_dispatched_pair(fixture: dict):
    """Prepare identical states with the target event already dispatched."""
    pa_book, pd_state = _build_claimed_pair(fixture)
    pa_result = pa_dispatch_deadline(
        pa_book,
        identity=fixture["target_identity"],
        generation=fixture["target_generation"],
    )
    pd_result = pd_dispatch(
        pd_state,
        fixture["target_identity"],
        fixture["target_generation"],
    )
    if pa_result.code is not ADeadlineCode.ACCEPTED:
        raise RuntimeError(f"P-A dispatch setup failed: {pa_result.code.value} {pa_result.detail}")
    if pd_result.code is not AgendaCode.ACCEPTED:
        raise RuntimeError(f"P-D dispatch setup failed: {pd_result.code.value} {pd_result.detail}")
    _require_equal(pa_result.book, pd_result.state, "dispatch setup")
    return pa_result.book, pd_result.state


def _measure_pair(
    *,
    operation: str,
    family: str,
    parameters: dict,
    pa_operation,
    pd_operation,
    warmup: int,
    repeats: int,
    cpu_enabled: bool,
) -> dict:
    """Verify equivalent outputs, alternate execution order and measure both candidates."""
    expected_pa = pa_operation()
    expected_pd = pd_operation()
    expected = _require_equal(expected_pa, expected_pd, operation)

    for _ in range(warmup):
        if _projection_pa(pa_operation()) != expected:
            raise RuntimeError(f"P-A {operation} output changed during warm-up")
        if _projection_pd(pd_operation()) != expected:
            raise RuntimeError(f"P-D {operation} output changed during warm-up")

    samples = {"p_a_wall_ns": [], "p_d_wall_ns": []}
    cpu_samples = {"p_a_cpu_ns": [], "p_d_cpu_ns": []}
    for index in range(repeats):
        operations = (
            (("p_a", pa_operation), ("p_d", pd_operation))
            if index % 2 == 0
            else (("p_d", pd_operation), ("p_a", pa_operation))
        )
        for name, fn in operations:
            wall, cpu, output = _measure(fn, cpu_enabled)
            projection = _projection_pa(output) if name == "p_a" else _projection_pd(output)
            if projection != expected:
                raise RuntimeError(f"{name} {operation} output changed during timed sample")
            samples[f"{name}_wall_ns"].append(wall)
            if cpu_enabled:
                samples_cpu = cpu_samples[f"{name}_cpu_ns"]
                if cpu is None:
                    raise RuntimeError("CPU timer enabled but sample is absent")
                samples_cpu.append(cpu)

    pa_allocation_output, pa_allocations = measure_traced_allocations(pa_operation)
    pd_allocation_output, pd_allocations = measure_traced_allocations(pd_operation)
    if _projection_pa(pa_allocation_output) != expected:
        raise RuntimeError(f"P-A {operation} allocation probe changed deterministic output")
    if _projection_pd(pd_allocation_output) != expected:
        raise RuntimeError(f"P-D {operation} allocation probe changed deterministic output")

    return {
        "family": family,
        "operation": operation,
        "parameters": parameters,
        "sample_count": repeats,
        "warmup_count": warmup,
        "p_a": {
            "samples_wall_ns": samples["p_a_wall_ns"],
            "summary_wall_ns": summarize(samples["p_a_wall_ns"]),
            "samples_cpu_ns": cpu_samples["p_a_cpu_ns"] if cpu_enabled else None,
            "summary_cpu_ns": summarize(cpu_samples["p_a_cpu_ns"]) if cpu_enabled else None,
            **pa_allocations,
        },
        "p_d": {
            "samples_wall_ns": samples["p_d_wall_ns"],
            "summary_wall_ns": summarize(samples["p_d_wall_ns"]),
            "samples_cpu_ns": cpu_samples["p_d_cpu_ns"] if cpu_enabled else None,
            "summary_cpu_ns": summarize(cpu_samples["p_d_cpu_ns"]) if cpu_enabled else None,
            **pd_allocations,
        },
        "equivalent_output": True,
        "output_sha256": hashlib.sha256(repr(expected).encode("utf-8")).hexdigest(),
    }


def run_lifecycle_point(
    domains: int,
    deadlines: int,
    density: str,
    warmup: int,
    repeats: int,
    cpu_enabled: bool,
) -> list[dict]:
    """Measure each supported P-A/P-D lifecycle operation independently."""
    if domains <= 0 or deadlines <= 0 or density not in {"sparse", "dense"}:
        raise ValueError("domains/deadlines must be positive and density sparse or dense")

    fixture = _build_pair(domains, deadlines, density)
    parameters = {"domains": domains, "deadlines": deadlines, "density": density}
    points = []

    def pa_publish():
        result = pa_publish_deadline(
            fixture["pa_book"], fixture["pa_context"],
            owner=fixture["owner"], identity="new-publish",
            generation=0, at_common=fixture["publish_at"],
            effect_id="new-publish-effect", commutative=True,
        )
        if result.code is not ADeadlineCode.ACCEPTED:
            raise RuntimeError(f"P-A publish failed: {result.code.value} {result.detail}")
        return result.book

    def pd_publish():
        result = pd_publish_with_context(
            fixture["pd_state"], fixture["pd_context"],
            owner=fixture["owner"], identity="new-publish",
            generation=0, at_common=fixture["publish_at"],
            effect_id="new-publish-effect", commutative=True,
        )
        if result.code is not AgendaCode.ACCEPTED:
            raise RuntimeError(f"P-D publish failed: {result.code.value} {result.detail}")
        return result.state

    points.append(_measure_pair(
        operation="publish_with_context",
        family="P-A/P-D W05 contextual publication",
        parameters=parameters,
        pa_operation=pa_publish,
        pd_operation=pd_publish,
        warmup=warmup, repeats=repeats, cpu_enabled=cpu_enabled,
    ))

    def pa_cancel_admission():
        result = pa_cancel_deadline(
            fixture["pa_book"], fixture["pa_context"],
            owner=fixture["owner"], identity=fixture["target_identity"],
            generation=fixture["target_generation"],
            at_common=fixture["target_at"] / 2,
        )
        if result.code is not ADeadlineCode.ACCEPTED:
            raise RuntimeError(f"P-A cancel admission failed: {result.code.value} {result.detail}")
        return result.book

    def pd_cancel_admission():
        result = pd_request_cancel(
            fixture["pd_state"], fixture["pd_context"],
            owner=fixture["owner"], identity=fixture["target_identity"],
            generation=fixture["target_generation"],
            at_common=fixture["target_at"] / 2,
        )
        if result.code is not AgendaCode.ACCEPTED:
            raise RuntimeError(f"P-D cancel admission failed: {result.code.value} {result.detail}")
        return result.state

    points.append(_measure_pair(
        operation="cancel_admission",
        family="P-A/P-D W05 contextual cancellation",
        parameters=parameters,
        pa_operation=pa_cancel_admission,
        pd_operation=pd_cancel_admission,
        warmup=warmup, repeats=repeats, cpu_enabled=cpu_enabled,
    ))

    pa_cancelled, pd_cancelled = _build_cancelled_pair(fixture)
    points.append(_measure_pair(
        operation="cancel_arbitration",
        family="P-A/P-D W05 cancellation arbitration",
        parameters=parameters,
        pa_operation=lambda: (
            lambda result: result.book
            if result.code is ADeadlineCode.ACCEPTED
            else (_ for _ in ()).throw(RuntimeError(
                f"P-A arbitration failed: {result.code.value} {result.detail}"
            ))
        )(pa_arbitrate_cancellations(pa_cancelled)),
        pd_operation=lambda: (
            lambda result: result.state
            if result.code is AgendaCode.ACCEPTED
            else (_ for _ in ()).throw(RuntimeError(
                f"P-D arbitration failed: {result.code.value} {result.detail}"
            ))
        )(pd_arbitrate_cancellations(pd_cancelled)),
        warmup=warmup, repeats=repeats, cpu_enabled=cpu_enabled,
    ))

    pa_claimed, pd_claimed = _build_claimed_pair(fixture)
    points.append(_measure_pair(
        operation="dispatch_event",
        family="P-A/P-D W05 exactly-once dispatch",
        parameters=parameters,
        pa_operation=lambda: (
            lambda result: result.book
            if result.code is ADeadlineCode.ACCEPTED
            else (_ for _ in ()).throw(RuntimeError(
                f"P-A dispatch failed: {result.code.value} {result.detail}"
            ))
        )(pa_dispatch_deadline(
            pa_claimed, identity=fixture["target_identity"],
            generation=fixture["target_generation"],
        )),
        pd_operation=lambda: (
            lambda result: result.state
            if result.code is AgendaCode.ACCEPTED
            else (_ for _ in ()).throw(RuntimeError(
                f"P-D dispatch failed: {result.code.value} {result.detail}"
            ))
        )(pd_dispatch(
            pd_claimed, fixture["target_identity"],
            fixture["target_generation"],
        )),
        warmup=warmup, repeats=repeats, cpu_enabled=cpu_enabled,
    ))

    pa_dispatched, pd_dispatched = _build_dispatched_pair(fixture)
    points.append(_measure_pair(
        operation="complete_event",
        family="P-A/P-D W05 completion",
        parameters=parameters,
        pa_operation=lambda: (
            lambda result: result.book
            if result.code is ADeadlineCode.ACCEPTED
            else (_ for _ in ()).throw(RuntimeError(
                f"P-A completion failed: {result.code.value} {result.detail}"
            ))
        )(pa_complete_deadline(
            pa_dispatched, identity=fixture["target_identity"],
            generation=fixture["target_generation"],
        )),
        pd_operation=lambda: (
            lambda result: result.state
            if result.code is AgendaCode.ACCEPTED
            else (_ for _ in ()).throw(RuntimeError(
                f"P-D completion failed: {result.code.value} {result.detail}"
            ))
        )(pd_complete(
            pd_dispatched, fixture["target_identity"],
            fixture["target_generation"],
        )),
        warmup=warmup, repeats=repeats, cpu_enabled=cpu_enabled,
    ))
    return points



def run_microstep_point(
    depth: int,
    warmup: int,
    repeats: int,
    cpu_enabled: bool,
) -> dict:
    """Measure one P-A/P-D microstep admission at a prebuilt chain depth."""
    limit = 32
    if depth < 1 or depth > limit:
        raise ValueError("microstep depth must be within [1, 32]")

    pa_book = ADeadlineBook()
    pd_state = AgendaState()
    at_common = Fraction(1)
    owner = "microstep-owner"

    for level in range(depth):
        pa_result = pa_schedule_microstep(
            pa_book, owner=owner, identity=f"microstep-{level:03d}",
            generation=0, at_common=at_common,
            effect_id=f"microstep-effect-{level:03d}",
            current_microstep=level, commutative=True,
        )
        pd_result = pd_schedule_microstep(
            pd_state, owner=owner, identity=f"microstep-{level:03d}",
            generation=0, at_common=at_common,
            effect_id=f"microstep-effect-{level:03d}",
            current_microstep=level, commutative=True,
        )
        if pa_result.code is not ADeadlineCode.ACCEPTED:
            raise RuntimeError(
                f"P-A microstep fixture failed at level {level}: "
                f"{pa_result.code.value} {pa_result.detail}"
            )
        if pd_result.code is not AgendaCode.ACCEPTED:
            raise RuntimeError(
                f"P-D microstep fixture failed at level {level}: "
                f"{pd_result.code.value} {pd_result.detail}"
            )
        _require_equal(pa_result.book, pd_result.state, "microstep fixture")
        pa_book = pa_result.book
        pd_state = pd_result.state

    expected_code = (
        "ResourceExhausted" if depth >= limit else "Accepted"
    )

    def pa_operation():
        result = pa_schedule_microstep(
            pa_book, owner=owner, identity=f"microstep-{depth:03d}",
            generation=0, at_common=at_common,
            effect_id=f"microstep-effect-{depth:03d}",
            current_microstep=depth, commutative=True,
        )
        if result.code.value != expected_code:
            raise RuntimeError(
                f"P-A microstep returned {result.code.value}; expected {expected_code}"
            )
        return result.book

    def pd_operation():
        result = pd_schedule_microstep(
            pd_state, owner=owner, identity=f"microstep-{depth:03d}",
            generation=0, at_common=at_common,
            effect_id=f"microstep-effect-{depth:03d}",
            current_microstep=depth, commutative=True,
        )
        if result.code.value != expected_code:
            raise RuntimeError(
                f"P-D microstep returned {result.code.value}; expected {expected_code}"
            )
        return result.state

    return _measure_pair(
        operation="schedule_microstep",
        family="P-A/P-D W07 microstep admission",
        parameters={
            "depth_before_operation": depth,
            "max_microsteps": limit,
            "expected_result": expected_code,
        },
        pa_operation=pa_operation,
        pd_operation=pd_operation,
        warmup=warmup,
        repeats=repeats,
        cpu_enabled=cpu_enabled,
    )




def main() -> int:
    """Run the focused P-A/P-D lifecycle matrix and emit a provenance manifest."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--domains", default="1,4,16")
    parser.add_argument("--deadlines", default="8,32,128")
    parser.add_argument("--densities", default="sparse,dense")
    parser.add_argument("--microstep-depths", default="1,4,8,16,31,32")
    parser.add_argument("--warmup", type=int, default=5)
    parser.add_argument("--repeats", type=int, default=30)
    parser.add_argument("--output", type=Path, default=Path("r3-pd-lifecycle-results.json"))
    args = parser.parse_args()
    if args.warmup < 0 or args.repeats <= 0:
        parser.error("warmup must be >= 0 and repeats must be > 0")

    resolution = cpu_clock_resolution_ns()
    cpu_enabled = cpu_clock_is_usable(resolution)
    points = []
    for domains in map(int, args.domains.split(",")):
        for count in map(int, args.deadlines.split(",")):
            for density in args.densities.split(","):
                try:
                    points.extend(run_lifecycle_point(
                        domains, count, density, args.warmup, args.repeats, cpu_enabled
                    ))
                except ValueError as error:
                    parser.error(str(error))

    for depth in map(int, args.microstep_depths.split(",")):
        points.append(run_microstep_point(
            depth, args.warmup, args.repeats, cpu_enabled
        ))

    report = {
        "schema": "sun.chronos.r3.pd-lifecycle-benchmark.v1",
        "status": "SYNTHETIC_EXPERIMENT",
        "git_head": git_head(),
        "python": sys.version,
        "platform": platform.platform(),
        "processor": platform.processor(),
        "cpu_clock": "time.thread_time_ns",
        "cpu_clock_resolution_ns": resolution,
        "cpu_time_status": "MEASURED" if cpu_enabled else "SKIPPED_COARSE_RESOLUTION",
        "pythonhashseed": os.environ.get("PYTHONHASHSEED", "unset"),
        "warmup": args.warmup,
        "repeats": args.repeats,
        "timing_unit": TIME_UNIT,
        "quantile_estimator": QUANTILE_ESTIMATOR,
        "cpu_clock_max_resolution_ns": MAX_CPU_CLOCK_RESOLUTION_NS,
        "fixture_building_and_json_serialization_in_timed_region": False,
        "points": points,
        "limitations": [
            "synthetic Python measurements only; not native Rust runtime or SMS hardware",
            "P-A/P-D comparison is restricted to the shared contextual lifecycle scenario and normalized shared state fields",
            "publication, cancellation admission, cancellation arbitration, dispatch, completion and microstep admission are measured separately",
            "watermark claim/close remains in the existing paired P-D/P-A close-watermark benchmark",
            "microstep timings are synthetic P-A/P-D admission observations; W06/W07 physical ordering remains UNKNOWN/BLOCKED",
            "no conclusion is drawn about P-E lifecycle because P-E is the causal synchronization candidate, not the deadline agenda candidate",
            "tracemalloc records Python-traced peak/current and net retained snapshot deltas, not total allocation churn, native allocations or process RSS",
            "coarse thread CPU-clock measurements are skipped; wall-time comparisons are valid only within the same runner execution",
            "all fixtures and observations are synthetic; no physical W06/W07 relation or hardware timing is inferred",
        ],
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "status": report["status"],
        "git_head": report["git_head"],
        "points": len(points),
        "operations": sorted({point["operation"] for point in points}),
        "cpu_time_status": report["cpu_time_status"],
        "output": str(args.output),
    }, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
