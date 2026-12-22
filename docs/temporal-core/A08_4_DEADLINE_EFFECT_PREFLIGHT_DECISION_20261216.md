# BUS-A08 A08-4 — deadline/effect preflight implementation decision

**Date:** 2026-12-16
**Status:** APPROVED FOR IMPLEMENTATION — no production API or watermark authority is authorized by this document
**Gate:** G2 PARTIAL/OPEN
**Base:** `5979d1df311bbfea3e7e782a9a10ca3f352e8787`
**Predecessor:** A08-3 merged by PR #1764; exact PR CI #14571 and post-merge CI #14572 SUCCESS
**Scope:** read-only preflight of a structurally complete closure candidate against the existing deadline lifecycle. No ledger publication, digest, production participant registry, or SMS operation enablement.

## 1. Decision boundary

A08-4 must not turn a candidate into a verified watermark. Its output is a diagnostic/precondition report only.

A08-3 already guarantees structural composition: exactly one opaque closure attestation for every declared participant, exact profile/revision/contract, timeline and target binding, and stable participant ordering. It does not authenticate evidence locators or prove the truth of owner assertions. The preflight may consume that candidate but cannot strengthen its evidence class.

The global production participant registry remains empty and there is no production closure issuer. Therefore this increment remains synthetic/unit-test-only until each real participant owner can issue a truthful closure attestation under the accepted profile contract.

## 2. Deadline closure guard

**Approved decision:** use the existing read-only `DeadlineBook::closure_blockers_through(target)` as the deadline portion of A08-4. Do not duplicate its lifecycle rules in a second state machine.

For a candidate target T, the guard reports every deadline with D <= T in these states:

- `Scheduled`
- `CancelPending`
- `Claimed`
- `Dispatched`
- `Failed`

Any such record means the deadline preflight is blocked. `Failed` remains blocking because DeadlineBook does not own a complete per-subeffect commit ledger and cannot prove which effects were applied.

The following states are not deadline blockers, subject to the existing lifecycle transition contract:

- `Completed`
- `Cancelled`
- `Superseded`

A deadline with D > T does not block this target. Returned records remain ordered by stable deadline identity; that ordering is for deterministic diagnostics only and establishes no event precedence.

### 2.1 Cancellation obligations

The current DeadlineBook lifecycle already represents an admitted cancellation as `CancelPending` and retains its cancellation record until arbitration. Therefore a pending cancellation for a deadline D <= T blocks closure even when its causal timestamp C < D. It stops blocking only after the existing arbitration transition moves the deadline to `Cancelled`.

A same-instant C = D request without profile-owned causal relation remains `IndeterminateCausalOrder`; A08-4 must not infer an ordering from numeric microsteps or host execution order.

A cancellation with C > D does not suppress the deadline. Dispatcher delay does not change the logical claim boundary.

## 3. Effect-closure responsibility

**Approved decision:** do not scan `Z80BusAdapterSnapshot` or infer machine-wide effect closure from the bus transaction's terminal record.

Reasons:

1. The adapter is intentionally single-in-flight and retains only the most recent terminal transaction, not a complete machine-wide history.
2. Bus transaction markers identify SAMPLE/COMMIT effects but do not, by themselves, provide a complete owner-wide set of causal obligations through an arbitrary watermark target.
3. The bus transaction snapshot does not expose a complete due-time index for every effect marker.
4. `EffectReversibility` is operation/marker-specific. A committed effect ID is not proof that every commit is irreversible; do not collapse commit into universal irreversibility.
5. The open question tracked by issue #1445 must not be silently closed by A08-4 or inferred from a partial transaction snapshot.

Non-deadline events, transactions and partial effects must be covered by the relevant participant owner's `VerifiedParticipantClosure`. If an owner cannot prove that all effects due through T are applied/resolved and all remaining effects are strictly later than T, it must not issue the closure attestation. Missing or insufficient owner evidence therefore prevents A08-3 candidate construction; A08-4 cannot manufacture it.

A deadline in `Failed` remains blocked regardless of a participant attestation. The current DeadlineBook exposes no recovery transition from `Failed`; therefore it remains a blocker unless a future, separately reviewed lifecycle change introduces explicit recovery while preserving partial-effect identity. This is deliberately conservative in the absence of a deadline subeffect ledger.

## 4. Preflight API and result semantics

**Approved decision:** implement a pure read-only report in `chronos-coordinator` that accepts:

- an already-built `&WatermarkClosureCandidate`; and
- an immutable `&DeadlineBook`.

The report contains only the candidate's profile key, timeline, target, participant count, and the canonical ordered deadline blocker list. It exposes a predicate such as `has_deadline_blockers()`; it must not expose a method named `is_watermark_verified`, `can_publish`, or equivalent.

Results:

- report with an empty blocker list: **deadline guard clear only**; it is not proof of complete machine-wide closure and does not authorize W;
- report with one or more blockers: **BLOCKED**, with the exact blocker identities/statuses retained for diagnostics;
- DeadlineBook allocation/structural errors: propagate as a preflight error without mutating candidate or book.

The operation is read-only. It does not mutate DeadlineBook, closure candidate, participant state, registry, ledger, watermark or machine time. It emits no digest, receipt, token or attestation. No caller-supplied timestamp can bypass A08-3 candidate construction.

## 5. Preflight/commit consistency and serial execution

A08-4 does not return a reusable authorization token. A report may become stale after any new admission or lifecycle transition.

When A08-6 is designed, the coordinator must re-run the preflight immediately before ledger publication inside one serial, exclusive coordinator operation. It must not accept a previously obtained report as proof that no new obligation was admitted. The initial Model F execution is serial; no thread ordering, lock race, or optimistic concurrency assumption may be introduced.

If a later implementation cannot guarantee that candidate validation, deadline/effect preflight and ledger publication observe one consistent state, it must fail closed without changing W or any lifecycle state. A version/generation token is an alternative only if the coordinator proves it covers every admission and obligation source; a DeadlineBook-only counter would not cover external inputs or participant state.

## 6. Equality, idempotence and monotonicity are not A08-4

A08-4 does not own a current watermark and cannot decide whether a target is equal to, below or above W. It therefore does not implement equal-W idempotence, monotonic publication, invalidation after newly admitted obligations, or any W ledger behavior.

Those decisions belong to A08-6. In particular, equal numeric target does not permit skipping newly admitted input, cancellation, deadline, event or effect obligations. A08-6 must revalidate the complete causal state and preserve the prior ledger exactly on any rejection.

## 7. Error precedence

A08-4 is downstream of A08-3 structural validation:

1. Candidate construction defects remain A08-3 `InvalidInput` / `Blocked`.
2. A structurally complete candidate with deadline blockers is `Blocked`.
3. A required causal comparison or owner closure that is UNKNOWN remains blocked/indeterminate under R1; A08-4 must not coerce UNKNOWN to an empty blocker list.
4. Internal impossible state remains `InvariantViolation` at the owning layer.
5. No failure path mutates the candidate, DeadlineBook, or any future ledger.

The preflight must preserve R1 §16.12 precedence and must not relabel temporal inadmissibility as `InvalidInput`.

## 8. Required tests for A08-4

Synthetic-only tests, with explicit target and lifecycle fixtures:

1. `Scheduled`, `CancelPending`, `Claimed`, `Dispatched` and `Failed` deadlines at T are blockers.
2. Each of those states at D < T is a blocker.
3. Each of those states at D > T is not a blocker for T.
4. `Completed`, `Cancelled` and `Superseded` records at/before T are not deadline blockers under the existing transition contract.
5. An admitted C < D cancellation remains a blocker through D until arbitration; after the valid `Cancelled` transition it no longer blocks.
6. A C = D cancellation without profile-owned causal relation remains indeterminate and cannot be converted into a preflight-ready result.
7. Multiple blockers are returned in stable identity order, independent of insertion order.
8. Preflight leaves DeadlineBook snapshot and candidate byte-for-byte/equivalently unchanged on clear and blocked results.
9. DeadlineBook allocation/error paths return an error and leave state unchanged.
10. A clear deadline guard is explicitly asserted not to create `VerifiedWatermark`, a digest, a ledger entry, or publication authority.
11. A missing/unknown owner closure cannot be replaced by an empty deadline blocker list; A08-3 candidate construction must still block.
12. No test uses SMS clocks, guessed participants, physical phases, port timing or microtiming.

## 9. Explicit non-goals

- No production SMS profile registry or participant selection.
- No real participant closure issuer.
- No inference of clock domains, ratios, phases, epochs, dependency relations or physical edges.
- No generic effect-history scan from the Z80 adapter.
- No decision that every COMMIT is irreversible; issue #1445 remains independently tracked.
- No canonical encoding/hash algorithm (A08-5).
- No watermark ledger or publication (A08-6).
- No BUS-A06/G5 snapshot/restore integration.
- No SMS I/O decoder, VDP/PSG port integration, gameplay or compatibility claim.

## 10. Acceptance boundary

A08-4 may be accepted only when the report is demonstrably read-only, deadline blocker classification and ordering are covered by discriminating tests, candidate completeness remains a prerequisite, the implementation does not claim global closure, and exact-HEAD applicable checks pass.

Even after A08-4, production W remains absent/UNKNOWN until the remaining A08 steps and real owner evidence are completed. Operations dependent on W remain `BlockUnresolved`.


## 11. Implementation and validation record

The approved read-only preflight was implemented in PR [#1767](https://github.com/leonardo201800478/SUN/pull/1767). The reviewed implementation adds `WatermarkClosurePreflightReport::inspect(&WatermarkClosureCandidate, &DeadlineBook)` and reuses the canonical `DeadlineBook::closure_blockers_through(target)` classification. It remains diagnostic only and does not authenticate evidence locators, establish global causal closure, issue a production participant closure, or authorize watermark publication.

The final reviewed PR HEAD for this implementation increment is `3c8ef6d191a13ec8ddd9cbf99dc572d17fe37e50`. CI [#14580](https://github.com/leonardo201800478/SUN/actions/runs/49840079418) (run `49840079418`) completed SUCCESS on that exact SHA. The applicable V2 change-impact job, Windows Rust workspace regression (format, Clippy, workspace tests and Release build), and Windows x64 quality/unit aggregate all completed successfully. Conditional jobs reported SKIPPED are not counted as PASS.

The synthetic test matrix covers all five blocking lifecycle states at D<T, D=T and D>T; terminal states at/before T; cancellation arbitration and indeterminate same-instant cancellation; deterministic blocker ordering; and input immutability. The test fixture reuses the existing test-only `publish_for_test()` path without widening `publish()` visibility.

This validation does not close G2, create a production registry/issuer, or establish an executable SMS machine. G2 remains PARTIAL/OPEN; production W remains absent/UNKNOWN; dependent operations remain `BlockUnresolved`. A08-5 digest and A08-6 ledger/publication remain separate increments. Issue #1445 remains open.


## 12. Integration record

PR [#1767](https://github.com/leonardo201800478/SUN/pull/1767) was merged into `main` at `4cf940b6e6abb6ecdf78fb6c32ebb3aa8a0fbe6a`. The final reviewed PR HEAD was `11ec5c82041b79e3884c0e14163e3f995bc9a90c`; exact-HEAD CI [#14581](https://github.com/leonardo201800478/SUN/actions/runs/49841914860) completed SUCCESS. Post-merge CI [#14582](https://github.com/leonardo201800478/SUN/actions/runs/49842223414) completed SUCCESS on the merge SHA. Applicable change-impact, documentation hygiene (including literal `git diff --check`), R3 exact-source package, Windows Rust workspace format/Clippy/tests/Release build and Windows x64 quality/unit checks passed. Conditional jobs marked SKIPPED remain not applicable and are not counted as PASS.

This merge closes only the A08-4 implementation increment. G2 remains PARTIAL/OPEN; production W remains absent/UNKNOWN; A08-5 digest and A08-6 ledger/publication remain separate deferred increments; issue #1445 remains open. No SMS machine, I/O decoder, VDP/PSG port integration, gameplay or compatibility claim is established by this merge.
