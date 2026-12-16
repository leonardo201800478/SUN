# BUS-A08 — verified machine watermark lifecycle

**Date:** 2026-12-16  
**Status:** DESIGN PROPOSAL — NOT APPROVED FOR PRODUCTION AUTHORITY  
**Base:** `main` merge SHA `96a5cbc829ecc7b68ebfe59ca9c7e4b72d9924ea`  
**Work branch:** `production/bus-a08-watermark-lifecycle-20261216`  
**Gate:** G2 PARTIAL/OPEN. BUS-A08 remains OPEN; no production watermark may be advanced by this proposal.

## 1. Purpose

Define the missing coordinator-owned lifecycle for the machine watermark (W), so a `VerifiedWatermark` can represent actual, complete causal closure rather than merely a profile/timeline pair plus a non-zero digest.

This document is a bounded design proposal grounded in the approved R1 v0.3.22 contract, especially §§16.1, 16.5, 16.12 and 16.15, and the R2 properties R2-T06, R2-T11, R2-T12 and R2-T15. It does not select hardware timing, clock ratios, phases, epochs, or a machine-wide participant set.

## 2. Current implementation facts

- PR #1752 provides typed profile/evidence identities and a private production registry. The registry is empty.
- PR #1753 provides opaque `VerifiedParticipantProgress`, validated against exact profile-owned clock conversion terms and a restored clock snapshot.
- PR #1754 routes A(E) through the verified profile participant set and accepts a profile/timeline-bound `VerifiedWatermark`.
- PR #1755 adds operation-specific cancellation and replacement proof types and issuers. These issuers consume only `VerifiedAdmissionFrontier`; they have no production caller while the registry is empty.
- `DeadlineBook` records Scheduled, CancelPending, Cancelled, Superseded, Claimed, Dispatched, Completed and Failed states. It records pending cancellation requests and refuses a claim while an earlier/equal pending cancellation still requires arbitration.
- The current crate-private `VerifiedWatermark::new` accepts a non-zero digest supplied by its caller. It does not itself prove that the digest represents complete machine-wide closure evidence. There is no production watermark lifecycle or production watermark publisher.

These facts do not establish a working SMS watermark or authorize any SMS operation.

## 3. Normative constraints from R1 v0.3.22

1. (W) is a machine/profile-level causal cut, not a device-local progress value. Only the coordinator may confirm it.
2. (W) is monotonic. An internal regression of (W) is an invariant violation.
3. The coordinator may confirm (W) only after obtaining closure evidence from every participant relevant to the active profile through that instant.
4. The participant/dependency set belongs to the profile. It must not be inferred from iteration order, missing events, or an assumed list of all devices.
5. (W) is not necessarily the arithmetic minimum of all (P_d). A domain without causal dependency in the interval may not limit the cut, but that independence must be explicitly declared and validated. R1 does not select the algorithm that calculates (W).
6. Any dispatchable event or effect at or before the candidate cut that remains unresolved prevents closure. A pending transaction may cross the cut only when every effect due through the cut is complete and all remaining effects are strictly later.
7. An admitted cancellation with (C<D) must be arbitrated before (W) closes through (D). Delayed operational dispatch does not remove this obligation.
8. An unresolved non-commutative causal conflict prevents closing (W) through the conflicting instant. Host thread order or incidental software ordering is not a valid tie-break.
9. Rejection must be atomic: no partial watermark advance, no mutation of deadline state, and no publication of a partially validated closure.

## 4. Required trust boundary

### 4.1 Profile-owned watermark participant manifest

A(E)'s per-class participant bindings are not automatically the complete machine-wide watermark set. A08 needs a separate profile/revision-owned declaration of the domains whose state or causal decisions can affect closure of (W).

The declaration must support an explicit `Unresolved` disposition. A resolved declaration must identify the complete relevant participant set and the reviewed dependency/independence scope. Until such a declaration is reviewed and present, watermark closure returns `Blocked`.

No SMS participant or independence relation is selected by this design.

### 4.2 Participant closure evidence

Local progress (P_d) alone is insufficient to prove that all effects through a target have been processed. The participant owner must provide an opaque closure attestation for a specific profile revision, participant, common timeline and target.

The attestation must mean that the participant has:
- applied all local transitions/effects due through the target;
- resolved or explicitly represented all obligations that can affect the target;
- no unresolved local causal conflict that could change the result through the target; and
- retained a continuation whose remaining effects are strictly later than the target.

A raw timestamp, caller-supplied digest, or `VerifiedParticipantProgress` alone must not manufacture this attestation. Its constructor remains coordinator/owner-private until a subsystem can prove these conditions.

### 4.3 DeadlineBook closure guard

Before confirming (W), the coordinator must query a read-only deadline closure guard through the candidate target.

At minimum, the guard must report a blocker for every deadline at or before the target that remains:
- Scheduled;
- CancelPending (including any accepted (C<D) cancellation not yet arbitrated);
- Claimed;
- Dispatched; or
- Failed.

Treating Failed as a blocker is the conservative rule because the current `DeadlineBook` does not carry a complete per-subeffect commit ledger. Completed, Cancelled and Superseded records may be considered resolved only within the semantics already guaranteed by their lifecycle transitions.

This guard is necessary but not sufficient: participant closure evidence must also cover non-deadline effects and event sources.

## 5. Proposed coordinator model (proposal, not an approved API)

A bounded implementation may introduce the following opaque concepts:

- `WatermarkProfileDefinition`: profile-owned global participant/dependency declaration, separate from each admission class.
- `VerifiedParticipantClosure`: owner-issued proof that one declared participant is causally closed through a target on the profile's common timeline.
- `WatermarkClosureCandidate`: a coordinator-built candidate containing exactly one closure proof for every declared participant, with exact profile/revision/timeline binding.
- `WatermarkLedger`: coordinator-owned optional current (W), scoped to one exact profile/revision/timeline.
- `VerifiedWatermark`: emitted only from a fully validated closure candidate and deadline guard; never from a raw `MachineTime` plus an arbitrary non-zero digest.

The candidate must be validated in full before the ledger changes. The provenance digest must be bound to the canonical profile, target, complete ordered participant closure evidence and relevant deadline-closure state. The canonical encoding/digest contract must be specified before implementation; this document does not invent one.

The initial implementation should be conservative. It may refuse to advance (W) when evidence is missing or ambiguous; it must not claim that (W) is maximal or compute it as `min(P_d)` unless a later profile-specific decision and evidence justify that algorithm.

## 6. Required failure behavior

| Condition | Required outcome |
|---|---|
| No resolved machine-wide watermark participant manifest | `Blocked` |
| Missing closure attestation for any declared participant | `Blocked` |
| Extra, duplicate, stale or undeclared participant attestation | `InvalidInput` |
| Profile/revision/timeline/conversion provenance mismatch | `IndeterminateCausalOrder` or `InvalidInput` according to structural-vs-causal precedence |
| Unresolved deadline/cancellation/effect at or before candidate (W) | `Blocked` |
| Non-commutative conflict with unresolved causal relation | `IndeterminateCausalOrder` |
| Internal regression below current (W) | `InvariantViolation` |
| Any failure after preflight but before atomic publication | Preserve the exact prior ledger and deadline state |

The exact error mapping and idempotence identity for a repeated equal-(W) request must be finalized against the R1 rules before the implementation PR. Equal (W) is not permission to ignore a newly admitted obligation.

## 7. Acceptance tests

Synthetic fixtures only; no real SMS clock values or hardware timing are implied.

1. W advances only after the exact complete profile-owned participant closure set is present.
2. Missing, duplicate, undeclared, stale-profile or mixed-timeline closure evidence fails closed.
3. A raw timestamp or non-zero digest alone cannot construct `VerifiedWatermark`.
4. W is monotonic; a lower candidate produces an invariant failure without mutation.
5. A Scheduled deadline at/before candidate W blocks closure.
6. A CancelPending deadline at/before candidate W blocks closure until arbitration completes.
7. A Claimed, Dispatched or Failed deadline at/before candidate W blocks closure.
8. Completed, Cancelled and Superseded deadlines do not block when their existing lifecycle invariants hold.
9. An admitted (C<D) cancellation cannot be skipped when closing W through D, even if dispatcher work is delayed.
10. An unresolved same-instant/non-commutative relation blocks closure; no host ordering is used.
11. Any rejected candidate preserves the prior W, deadline snapshot and participant closure state byte-for-byte/equivalently.
12. Permuting input closure proofs does not change the canonical candidate or digest.
13. A repeated equal-W request is idempotent only when it introduces no new causal input or pending obligation.
14. Snapshot/restore of a composed machine remains BUS-A06 scope and is not claimed by these tests.

## 8. Explicit non-goals

- Populating the production SMS profile registry.
- Selecting SMS participants, clock ratios, phases, epochs, edges, or causal independence.
- Enabling publication, cancellation, replacement, agenda dispatch, or any operation still marked `BlockUnresolved`.
- Implementing a full agenda/dispatcher or composed machine snapshot.
- Claiming gameplay, compatibility, electrical accuracy, or 60 FPS.
- Treating a design proposal or synthetic fixture as FACT about physical hardware.

## 9. Open decisions before production implementation

1. The exact profile-level watermark participant/dependency schema and evidence-review process.
2. The owner-side API that can truthfully attest closure through a target for each participant class.
3. The canonical provenance encoding and digest derivation for a complete closure candidate.
4. The exact integration boundary between the deadline closure guard and the machine-wide coordinator.
5. Equal-W idempotence identity and how newly admitted obligations invalidate a previously prepared candidate.
6. The interaction with BUS-A06 snapshot/restore and replay identity, without claiming A06 closed here.

**Disposition:** A08 remains OPEN. Until the design questions are resolved and implementation/tests pass on an exact PR HEAD, the production watermark remains absent/UNKNOWN and all dependent operations remain `BlockUnresolved`.
