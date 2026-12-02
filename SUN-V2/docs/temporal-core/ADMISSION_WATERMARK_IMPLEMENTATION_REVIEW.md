# CHRONOS — admission and watermark implementation review

**Project:** SUN V2
**Scope:** Design review before the next production slice
**Status:** Review artifact; no production API or temporal representation is approved by this document
**Reviewed against:** R1 v0.3.18 reference text on `main` (R1 remains in elaboration under active governance); R2-B deadline reference model; current lifecycle slice in PR #1407
**Date:** 2026-12-01

## 1. Executive result

The owner-managed deadline lifecycle in PR #1407 passed its Windows x64 workspace CI at HEAD `65899089b1775d60b3d9f00cf380cc31062f2a72`. The next production slice must not be implemented as a thin wrapper around `DeadlineBook`.

This branch records a proposed R1 v0.3.19 amendment and aligns the independent R2-B oracle with its narrow publication exception and input-class-specific participant declarations:

1. The general T>A(E) rule and the deadline-specific D=P_d exception are reconciled by a strict owner-only equality exception; every other publication participant must remain behind D.
2. R2-B now resolves separate participant sets for `deadline_publish` and `deadline_cancel`.
3. R2-B `close_watermark` still validates and claims only the deadline book; it does not collect participant closure evidence. It remains a deadline-oracle operation, not a complete machine-wide W protocol.
4. Newly admitted inputs must invalidate affected safe-horizon declarations; neither the current lifecycle slice nor the R2 deadline book models that invalidation lifecycle.
5. Production admission still needs an exact common-time coordinate and checked conversion contract that does not round fractional instants into `MachineTime`.

The R1 change remains proposed, not approved. No production coordinator or global watermark is authorized by this review.


## 2. Requirements described in the R1 reference text

### 2.1 Admission frontier

R1 §16.1 defines:

- (P_d): actual local progress of domain d, converted to common time only through a valid profile conversion.
- (H_d): the local safe horizon, independently converted to common time.
- (W): a machine/profile-wide, monotonic, causally closed cut.
- (A(E)): the maximum of the current W (when present) and converted progress of every participant in the complete participant set for input E.

R1 §16.1 items 9–12 require the participant set to be declared for the input class, complete, non-empty when required, and to include at least the direct owner/consumer. A partial maximum is forbidden. Missing participants produce Blocked; invalid/incomparable conversion produces IndeterminateCausalOrder. Only an input strictly later than A(E) is generally admissible.

### 2.2 Deadline publication equality — proposed R1 v0.3.19 resolution

The proposed amendment makes the exception narrow and testable:

- The profile declares a complete participant set specifically for `deadline_publish`, including the direct owner.
- D must be strictly later than every non-owner participant's converted P_d.
- D may equal the owner's converted P_owner only with an explicit microstep.
- D<P_owner is LateInput. D=P_owner without microstep is IndeterminateCausalOrder while W is absent or W<D.
- D<=W is always LateInput; microstep never reopens W.
- This is the sole exception to the general T>A(E) equality rejection. It does not apply to cancellation, replacement or other input classes.

For CPU P_cpu=2, VDP P_vdp=5 and D=4, publication is LateInput if VDP is declared in the `deadline_publish` set. If VDP is not in that class because the profile establishes that the publication cannot affect it, VDP progress does not constrain this input. Participant relevance must be declared by the profile, not inferred from whichever reports happen to be present.

The amendment remains proposed pending formal review; the oracle change is a verification implementation of that proposal, not independent authority to change the normative contract.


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

### 3.1 Publication and cancellation now use class-specific sets

The R2-B model now carries `ReferenceState.input_participants`, keyed by input class:

- `publish_deadline()` resolves the complete `deadline_publish` set, requires the owner, and checks every member's exact common-time progress. It accepts D=P_owner only with explicit microstep and only if all non-owner participants have P_d<D.
- `_cancellation_admission_frontier()` resolves the separate `deadline_cancel` set and computes A(E)=max(W, P_d for every member of that set).
- `cancel_deadline()` rejects C<=that class-specific frontier before evaluating C/D ordering.

The machine-wide `expected_participants` remains separate. The fixture helper defaults both deadline classes to the machine participant set for existing cases; discriminating tests explicitly provide different sets.

New discriminants cover owner equality with a microstep, non-owner progress at/beyond D, and different publication/cancellation participant sets. The result remains conditional on the proposed R1 amendment and must be reviewed with it.


### 3.2 Watermark closure is deliberately narrower than machine W

R2-B `close_watermark(book, target_common)`:

- rejects regressing W;
- blocks if an admitted cancellation due by the target has not been arbitrated;
- finds due Scheduled deadlines;
- rejects simultaneous non-commutative groups without a proven causal order;
- marks due deadlines Claimed and updates the book's watermark.

It accepts only a `DeadlineBook`; it does not receive `ReferenceState`, participant progress, safe horizons, dependency closure, or transaction/effect ledgers. Therefore it cannot by itself prove the R1 machine-wide definition of W. Preserve it as a reference operation for deadline-claim semantics; do not copy it as the production global watermark algorithm.

### 3.3 Input-class participant mapping — candidate alignment

The R2-B candidate now represents `deadline_publish` and `deadline_cancel` as separate declarations in `ReferenceState.input_participants`. The deadline oracle validates the selected class set for completeness, owner membership and exact common-time conversion before computing or comparing its frontier.

The machine-wide `expected_participants` remains distinct and continues to serve the advance reference model. A participant present in the machine state but absent from a particular input-class set does not constrain that input; the profile must justify that exclusion because the class is defined by the state/decisions the input can affect.

This candidate mapping does not yet define the production profile registry, participant report epochs, H_d invalidation, or machine-wide W evidence. Those remain later design obligations.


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
7. for `deadline_publish`, apply the proposed owner-only equality exception: D=P_owner requires explicit microstep, every other class participant must have P_d<D, and D>W; all other input classes retain strict T>A(E);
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

1. Submit the R1 v0.3.19 candidate for formal review; preserve the v0.3.18 text artifact as a historical reference while R1 remains in elaboration.
2. Validate the R2-B class-specific participant mapping and publication-equality discriminants against the proposed rule. Run the full R2 reference suite and record the exact revision.
3. Define the production profile-owned participant sets and exact common-time conversion/report contracts.
4. Prototype the admission and horizon-invalidation protocol independently; compare against the R2 oracle before production integration.
5. Implement a coordinator that owns admission and `DeadlineBook` mutation; remove public bypasses.
6. Implement W closure only after participant, dependency, deadline, cancellation and transaction evidence can be composed.
7. Add composed snapshot/restore and replay tests before connecting the coordinator to the Z80 bridge.


## 7. Current integration status

- PR #1406 (Z80 endpoint handshake) is still open and unmerged.
- PR #1407 (owner-managed deadline lifecycle) is open in draft. Its lifecycle CI passed, but it intentionally does not implement A(E), participant progress, H_d invalidation, global W, global dispatch or composed snapshots.
- Do not merge #1407 before its stated dependency #1406.
- This branch proposes an R1 v0.3.19 amendment and updates only the independent R2 verification oracle/tests; neither artifact is approved by this PR. It does not change production code, temporal representation, or the approved scope of the current lifecycle slice.
