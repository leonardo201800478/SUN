# CHRONOS — admission and watermark implementation review

**Project:** SUN V2
**Scope:** Design review before the next production slice
**Status:** Review artifact; no production API or temporal representation is approved by this document
**Reviewed against:** R1 normative contracts on `main`; R2-B deadline reference model on `main`; current lifecycle slice in PR #1407
**Date:** 2026-12-01

## 1. Executive result

The owner-managed deadline lifecycle in PR #1407 passed its Windows x64 workspace CI at HEAD `65899089b1775d60b3d9f00cf380cc31062f2a72`. The next production slice must not be implemented as a thin wrapper around `DeadlineBook`.

The R1/R2 review found unresolved contract alignment issues that affect the semantics of admission and watermark closure:

1. R1 leaves the interaction between general A(E) admission and the deadline-specific equality exception unresolved.
2. R2-B publication uses the owner's progress, while R2-B cancellation admission uses the maximum progress of all declared participants plus W.
3. R2-B `close_watermark` validates and claims only the deadline book; it does not collect participant closure evidence. It is a deadline-oracle operation, not a complete machine-wide W protocol.
4. R1 makes the participant set input-class-specific, while the current R2 state carries one global `expected_participants` set.
5. R1 requires newly admitted inputs to invalidate affected safe-horizon declarations; neither the current lifecycle slice nor the R2 deadline book models that invalidation lifecycle.
6. The production time API has exact rational edge support, but the admission layer still needs a common-time coordinate and checked conversion contract that does not round fractional instants into `MachineTime`.

These are design blockers, not evidence that the R1 contract should be silently changed. Resolve the normative ambiguity and define the API boundaries before implementing the coordinator.

## 2. Normative facts from R1

### 2.1 Admission frontier

R1 §16.1 defines:

- (P_d): actual local progress of domain d, converted to common time only through a valid profile conversion.
- (H_d): the local safe horizon, independently converted to common time.
- (W): a machine/profile-wide, monotonic, causally closed cut.
- (A(E)): the maximum of the current W (when present) and converted progress of every participant in the complete participant set for input E.

R1 §16.1 items 9–12 require the participant set to be declared for the input class, complete, non-empty when required, and to include at least the direct owner/consumer. A partial maximum is forbidden. Missing participants produce Blocked; invalid/incomparable conversion produces IndeterminateCausalOrder. Only an input strictly later than A(E) is generally admissible.

### 2.2 Deadline publication equality and participant-scope ambiguity

The approved R1 text contains a general admission rule and a deadline-specific equality exception whose precedence and participant scope are not fully stated:

- §3.4, “Publish deadline D”: permits D=P_d only with an explicit microstep and only while W is absent or W<D.
- §16.1 items 10–12: defines A(E) over all participants and says a new input at T<= any participant P_d is LateInput; item 12 says admission requires T>A(E).
- §16.5 item 14 repeats the deadline-specific exception: D must be greater than W, but D=P_d may be admitted with an explicit microstep when W is absent or W<D.

For a one-participant input, D=P_d is both D=A(E) and the special D=P_d case. The general A(E) rule rejects it; the deadline-specific exception admits it with a microstep. With multiple participants, the conflict also affects whether equality to the owner's progress is sufficient when another participant has progressed further.

This is a normative ambiguity. Neither the implementation nor the R2 oracle should choose one interpretation without an explicit contract decision. In particular, a microstep must not be treated as reopening a cut that R1 says is closed.

### 2.3 Cancellation linearization

R1 §16.5 items 1 and 9–13 establishes that:

- the logical claim at D, not dispatcher start, closes cancellation eligibility;
- cancellation C is a causal input and must pass A(E) admission before evaluating C/D ordering or microstep;
- C<=A(E) is LateInput before tie resolution;
- admitted C<D must be arbitrated before W closes through D;
- C=D needs explicit profile causal/microstep evidence, and unresolved ambiguity blocks W;
- C>D cannot suppress the deadline.

This ordering must remain explicit in the API. A caller must not be able to construct an admitted-cancellation token without the complete admission proof.

## 3. R2-B reference-model observations

### 3.1 Publication and cancellation are not aligned

In `verification/r2_reference/deadline_reference.py`:

- `publish_deadline()` validates that the declared participant set is complete, but compares `at_common` against `domain.progress_common()` for the deadline owner only. It admits equality with that owner's progress when `microstep=True`.
- `_cancellation_admission_frontier()` computes the maximum of every declared participant's converted progress and W, after validating the complete set and each conversion.
- `cancel_deadline()` rejects C<=that frontier before evaluating C/D ordering.

The cancellation path models A(E) using every declared participant, but the publication path compares D only with owner progress while still requiring the complete global participant set to be present. The R2 state has no per-input-class participant mapping, so it is not possible to tell whether this is intended owner-only publication admission or an implementation omission. The existing publication tests exercise owner progress equality and global participant-set completeness; the cancellation tests explicitly exercise the maximum across participants. There is no corresponding publication discriminant where a non-owner participant that is declared relevant to publication has progressed beyond the owner.

Required discriminating reference case (do not encode an expected result until R1 defines the publication participant set and equality exception):

- CPU is the deadline owner with converted P_cpu=2.
- VDP is a declared participant with converted P_vdp=5.
- W is absent.
- Deadline D=4.
- Compare the result under (a) owner-only publication admission and (b) class-specific all-participant A(E)=5.

This case distinguishes the participant-set rule independently of the equality ambiguity.

### 3.2 Watermark closure is deliberately narrower than machine W

R2-B `close_watermark(book, target_common)`:

- rejects regressing W;
- blocks if an admitted cancellation due by the target has not been arbitrated;
- finds due Scheduled deadlines;
- rejects simultaneous non-commutative groups without a proven causal order;
- marks due deadlines Claimed and updates the book's watermark.

It accepts only a `DeadlineBook`; it does not receive `ReferenceState`, participant progress, safe horizons, dependency closure, or transaction/effect ledgers. Therefore it cannot by itself prove the R1 machine-wide definition of W. Preserve it as a reference operation for deadline-claim semantics; do not copy it as the production global watermark algorithm.

### 3.3 Participant model is less expressive than R1's input classes

R2 `ReferenceState.expected_participants` is one global set. R1 §16.1 item 9 requires each external input class to declare the participants whose states/decisions it can affect. A production design needs an explicit, profile-owned mapping or an equivalent validated participant-set provider. The set must not be inferred from whichever participants happened to report progress.

### 3.4 Safe-horizon invalidation is not represented in the deadline book

R1 §16.1 item 12 requires an admitted input to invalidate any H_d declaration that assumed the input was absent. The affected participants must recalculate and publish safe horizons before further advancement. A single scalar H_d without a validity generation/epoch cannot distinguish a current horizon from one invalidated by a newly admitted input.

The admission layer must therefore record which participant horizon declarations were invalidated by an accepted input, and advancement must be blocked until the required declarations are refreshed. This is a validity protocol, not a numeric adjustment to H_d.

## 4. Production API constraints

The following are required design properties, not final Rust signatures.

### 4.1 Admission proof

A single coordinator-owned admission operation must:

1. validate profile, input class, owner, identity/generation and descriptor;
2. obtain the complete participant set for that input class from profile-owned rules;
3. require exactly the expected participant progress reports (reject duplicates/unexpected participants; block on missing participants);
4. convert every relevant P_d to the same exact common-time coordinate, failing closed on invalid/incomparable conversion;
5. reconcile the book's W and coordinator W; disagreement is an invariant/indeterminate result, never a value to choose opportunistically;
6. compute A(E) atomically as max(W, all converted P_d), with W omitted only when its absence is explicitly represented;
7. apply the resolved R1 timestamp/equality rule before any mutation;
8. invalidate affected H_d declarations on successful admission;
9. return an opaque, owner/identity/generation-bound admission capability consumed by the relevant lifecycle operation.

Publication, cancellation and replacement are all causal inputs. They must not have public bypass paths that mutate `DeadlineBook` without this admission step. In particular, `DeadlineBook::publish` should become coordinator-internal when the admission coordinator is introduced.

### 4.2 Progress and safe-horizon reports

Each participant report must distinguish:

- local P_d and its exact conversion context;
- local H_d and its exact conversion context;
- report/version identity;
- the admission epoch under which H_d was calculated;
- the participant/profile identity.

P_d must be monotonic. H_d must not regress behind P_d or the confirmed machine frontier. A newly admitted input invalidates the relevant H_d reports; stale reports cannot authorize a grant. Do not infer global W by taking min(P_d) or min(H_d): R1 §16.1 item 4 explicitly says W is not necessarily the arithmetic minimum of all P_d, and participant relevance/dependency must be declared.

### 4.3 Watermark close protocol

A production W-close operation must have evidence from every participant relevant to the requested cut, and must account for:

- participant progress and safe-horizon validity;
- all due deadlines and logical claims;
- all admitted cancellations and same-instant ordering;
- unresolved causal obligations and cross-device dependencies;
- pending bus transactions and their sample/commit/effect ledger;
- Failed effects, which cannot be silently treated as resolved;
- exact common-time conversion and monotonic W.

Only after those obligations are resolved, cancelled, or proven to have no effect may W advance. Dispatcher delay is operational and must not reopen logical claim/cancel ordering.

### 4.4 Exact time boundary

R2 uses `Fraction` for common-time coordinates. The Rust time crate currently exposes `MachineTime(u128)`, `RationalInstant`, `ClockRatio` and `ClockDomain`; `edge_time_after()` returns an exact `RationalInstant`. The coordinator must not coerce an arbitrary rational instant to integer `MachineTime`.

Before implementation, specify:

- the canonical common-time coordinate used by admission and W;
- checked exact conversion from each participant's local P_d/H_d;
- overflow/error behavior;
- how residual phase survives snapshots and restore;
- how profile identity and conversion revision are bound to reports/tokens.

No floating-point timestamp or silent rounding is acceptable.

### 4.5 Snapshot and replay

A composed snapshot must preserve enough state to resume the same admission frontier and causal cut:

- participant set/profile mapping and conversion revisions;
- P_d/H_d reports, validity generations and admission epoch;
- W and its evidence/closure state;
- admitted inputs and opaque identity/generation history;
- pending cancellation arbitration and deadline claim/dispatch states;
- unresolved dependencies, transactions and effect sub-ledgers.

Restoring only `DeadlineBook` is not a machine-wide CHRONOS snapshot.

## 5. Required discriminating tests before production integration

At minimum, the admission/reference tests must cover:

1. Missing, empty, duplicate and unexpected participant reports; no partial A(E).
2. Invalid exact conversion for any participant, even when W is present.
3. A(E) equals the maximum participant progress when W is absent.
4. A(E) is dominated by W when W is later than every participant.
5. Equality at W and equality at any participant P_d, with the R1 publication ambiguity resolved explicitly.
6. Publication/cancellation/replacement use the same class-specific participant-set and admission machinery.
7. An admitted input invalidates every affected H_d report; stale horizon reports cannot authorize advancement.
8. A fresh H_d report is accepted only for the current admission epoch.
9. C<=A(E) is rejected before C=D phase/microstep evaluation and before mutation.
10. Admitted C<D blocks W until arbitration; C=D unknown blocks W; C>D never suppresses.
11. W cannot advance across a due claim, unresolved dependency, pending transaction effect, or Failed effect without an explicit recovery/resolution policy.
12. W is monotonic and snapshot/restore preserves its causal evidence.
13. Participant independence is explicit and tested; no global min/max shortcut substitutes for the profile dependency declaration.
14. Permuting input publication order for independent/com-mutative events preserves observable traces; non-commutative UNKNOWN ties remain indeterminate.

## 6. Recommended implementation sequence

1. Resolve and record the R1 publication/equality rule through the project's formal contract-change process. Do not edit the approved R1 text incidentally in an implementation PR.
2. Extend the independent R2 oracle with the missing publication-vs-non-owner-progress discriminant and align the oracle with the resolved R1 rule. Run the full R2 reference suite and record the exact revision.
3. Define profile-owned participant sets per input class and exact common-time conversion/report contracts.
4. Prototype the admission and horizon-invalidation protocol independently; compare against the R2 oracle before production integration.
5. Implement a coordinator that owns admission and `DeadlineBook` mutation; remove public bypasses.
6. Implement W closure only after participant, dependency, deadline, cancellation and transaction evidence can be composed.
7. Add composed snapshot/restore and replay tests before connecting the coordinator to the Z80 bridge.

## 7. Current integration status

- PR #1406 (Z80 endpoint handshake) is still open and unmerged.
- PR #1407 (owner-managed deadline lifecycle) is open in draft. Its lifecycle CI passed, but it intentionally does not implement A(E), participant progress, H_d invalidation, global W, global dispatch or composed snapshots.
- Do not merge #1407 before its stated dependency #1406.
- This review adds documentation only. It does not change R1, the R2 oracle, production code, temporal representation, or the approved scope of the current lifecycle slice.
