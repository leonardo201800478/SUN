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

- No production agenda or next-event selection; heap, vector, timing wheel, or other representation remains open pending a Rust workload benchmark.
- No global dispatcher or device callbacks. The owner-managed lifecycle book below records transitions but does not execute device effects.
- No physical phase ordering for simultaneous events. Commutative ties may be claimed as a set; non-commutative ties without evidence remain indeterminate.
- No device advancement, device callbacks, CPU instruction execution, or bus transaction effects.
- No WAIT, IRQ/NMI, snapshot/replay orchestration, VDP, PSG, or SMS address map.

These exclusions are intentional. This crate does not claim to complete CHRONOS integration or Gate F2.

## Owner-managed deadline lifecycle — first implementation slice

The crate now contains an agenda-independent `DeadlineBook` lifecycle ledger:

- Owner/ID/generation identity and monotonic generation admission.
- Explicit `Scheduled`, `CancelPending`, `Cancelled`, `Superseded`, `Claimed`, `Dispatched`, `Completed` and `Failed` states.
- Atomic predecessor supersession + successor publication.
- Admitted-cancellation and exact-instant `ClaimPermit` tokens are opaque and can only be minted inside the coordinator crate. A claim permit authorizes the logical claim before W closes; the future admission layer owns A(E), participant validation and watermark closure.
- `claim_at` receives an exact timestamp and opaque `ClaimPermit` from its caller; it does not choose the next event or scan/select an agenda timestamp. It refuses to skip earlier scheduled deadlines or unresolved claimed/dispatched/failed effects.
- Commutative simultaneous deadlines at the same microstep are claimed as one identity set. Different microsteps are claimed in increasing order, and the next level is blocked until the prior level completes. A non-commutative tie without a causal basis remains indeterminate; canonical identity ordering is serialization only.
- Dispatch and completion retries are idempotent; cancelled/obsolete generations cannot dispatch.
- Snapshot/restore preserves pending cancellations and lifecycle state, validating the complete snapshot before replacing live state.
- Capacity is explicit and reservation failures are surfaced; no deadline is silently dropped.

This is a lifecycle primitive, not the complete R1/R2 deadline subsystem. It does not implement A(E), participant registration/progress, global watermark closure, phase-evidence comparison, microstep dispatch, production agenda selection, or composed machine snapshot/replay. The bounded ledger currently retains terminal records; reclamation/compaction policy remains open and must be validated before long-running machine integration.

## Validation required for the next slices

1. Validate this lifecycle implementation on Windows x64 and add discriminating tests against the R1/R2 lifecycle contract; do not claim full R2-T06 equivalence.
2. Implement participant registration/progress, A(E), watermark closure and cancellation admission around the opaque proof tokens.
3. Benchmark candidate agenda representations on Rust workloads before selecting one.
4. Integrate the coordinator with the Z80/bus adapter without allowing CPU or host code to advance common machine time.
5. Extend snapshots atomically across coordinator, CPU, and adapter before claiming composite restore/replay support.

## R2 shared-vector conformance slice

The shared fixture `SUN-V2/verification/r2_reference/advance_vectors.csv` is consumed independently by:

- the R2 Python oracle test `test_coordinator_conformance.py`;
- the Rust integration test `crates/chronos-coordinator/tests/r2_conformance.rs`.

The fixture covers the overlapping R2-A/R2-T04 semantics only: target versus inclusive safe horizon, pending causal obligation before/at/after the target, and endpoint cases where the requested target equals the horizon or current time. The Python oracle computes the normative result; the Rust test checks the coordinator's selected limit and validates the corresponding outcome. The Rust cross-check also verifies the negative case: a pending deadline, external boundary, or causal obligation tied at the requested endpoint must reject `Reached(T)`, while an inclusive safe horizon alone does not.

This is a bounded cross-check, not a proof of complete CHRONOS conformance. It does not validate deadline lifecycle, participant-set completeness, clock conversion, partial-order resolution, transactions, WAIT, IRQ/NMI, snapshots, replay, microsteps, or performance. Those remain outside this slice.
