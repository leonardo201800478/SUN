# CHRONOS coordinator — foundation slice

**Status:** implementation foundation; not a complete machine coordinator.

## Purpose

The `sun-chronos-coordinator` crate is the policy boundary between exact profile-time primitives and future participant orchestration. It selects a conservative common-time limit from:

1. requested target;
2. inclusive safe horizon;
3. next autonomous deadline;
4. next external observable boundary;
5. causal limit imposed by a pending dependency or transaction.

All supplied timestamps must already be converted to the active profile's common timeline. Domain conversion and remainder/phase preservation remain owned by `sun-chronos-time` and the machine profile.

## Implemented

- Stable owner/ID/generation identity for a deadline or boundary.
- Minimum-limit selection with checked monotonicity against the participant's current time.
- A set of all constraints tied at the selected timestamp; no insertion-order or owner precedence is introduced.
- Explicit participant outcomes: `Reached`, `StoppedAt`, `Blocked`, and `Failed`.
- Validation that progress is monotonic, does not exceed the grant, and cannot report `Reached` while a stricter limit is active.
- Endpoint distinction: `StoppedAt(T)` remains different from `Reached(T)`, even when the coordinate T was reached.

## Explicitly not implemented

- No deadline storage/agenda implementation; heap, vector, timing wheel, or other representation remains open pending a Rust workload benchmark.
- No event dispatch, cancellation, replacement, or microstep execution.
- No phase ordering for simultaneous physical events. A tie is reported as a set, not resolved.
- No device advancement, device callbacks, CPU instruction execution, or bus transaction effects.
- No WAIT, IRQ/NMI, snapshot/replay orchestration, VDP, PSG, or SMS address map.

These exclusions are intentional. This crate does not claim to complete CHRONOS integration or Gate F2.

## Validation required for the next slices

1. Differentially compare limit selection and progress validation against the independent R2 model where the semantics overlap.
2. Add owner-managed deadline lifecycle only behind an agenda-independent semantic interface.
3. Benchmark candidate agenda representations on Rust workloads before selecting one.
4. Integrate the coordinator with the Z80/bus adapter without allowing CPU or host code to advance common machine time.
5. Extend snapshots atomically across coordinator, CPU, and adapter before claiming composite restore/replay support.

## R2 shared-vector conformance slice

The shared fixture `SUN-V2/verification/r2_reference/advance_vectors.csv` is consumed independently by:

- the R2 Python oracle test `test_coordinator_conformance.py`;
- the Rust integration test `crates/chronos-coordinator/tests/r2_conformance.rs`.

The fixture covers the overlapping R2-A/R2-T04 semantics only: target versus inclusive safe horizon, pending causal obligation before/at/after the target, and endpoint cases where the requested target equals the horizon or current time. The Python oracle computes the normative result; the Rust test checks the coordinator's selected limit and validates the corresponding outcome. The Rust cross-check also verifies the negative case: a pending deadline, external boundary, or causal obligation tied at the requested endpoint must reject `Reached(T)`, while an inclusive safe horizon alone does not.

This is a bounded cross-check, not a proof of complete CHRONOS conformance. It does not validate deadline lifecycle, participant-set completeness, clock conversion, partial-order resolution, transactions, WAIT, IRQ/NMI, snapshots, replay, microsteps, or performance. Those remain outside this slice.
