# BUS-A08 A08-6 — atomic watermark ledger implementation record

**Status:** MERGED — PR #1907; post-merge CI PASS.
**Gate:** G2 PARTIAL/OPEN.
**Predecessors:** A08-1 through A08-5 are integrated; see ADR_BUS_A08_VERIFIED_WATERMARK_ARCHITECTURE.md and A08_5_CANONICAL_ENCODING_DIGEST_DECISION_20261218.md.
**Scope:** profile/timeline-scoped serial ledger; rerun A08-4 preflight; recompute A08-5 digest; atomic W state update.

**PR HEAD:** `1005c50f0b2b30c1557871e49ca6c54cad05fab4`.
**Merge SHA:** `87151b528b5c1d4e366e75a8755384535a832557`.
**CI:** PR #15330 / run `50640644532` SUCCESS; post-merge #15331 / run `50640814898` SUCCESS. Applicable Windows x64 fmt, Clippy `-D warnings`, workspace tests and Release; Linux A08-5 byte/digest; V2 change-impact, documentation patch hygiene, R3 exact-source and quality aggregate PASS. Conditional SKIPPED jobs are not PASS.

## 1. Implemented boundary

The new WatermarkLedger is permanently scoped to one exact AdmissionProfileKey and TimelineId. It starts with current=None; no initial zero watermark is invented.

WatermarkLedger::publish requires an existing VerifiedAdmissionProfile whose profile key, timeline and exact participant set match the WatermarkClosureCandidate, plus the current DeadlineBook. It does not accept a cached preflight report, a caller-supplied digest, or a raw MachineTime target. Every call:

1. rejects profile, timeline or participant-set mismatch as InvalidInput and validates the profile's exact timeline conversions;
2. reruns WatermarkClosurePreflightReport::inspect against the current DeadlineBook;
3. returns Blocked with the exact read-only preflight report if any deadline through the candidate target remains unresolved;
4. recomputes WatermarkClosureDigest from the exact candidate/report pair;
5. rejects a target below current W as InvariantViolation;
6. updates the ledger only after all preceding steps succeed.

The mutation is a single final assignment of the existing coordinator VerifiedWatermark value plus its A08-5 digest. The candidate, verified profile, DeadlineBook and participant closures are read-only. Any error leaves the prior ledger value unchanged.

## 2. Equality and idempotence

- No current W: a valid candidate may establish the first W.
- Target greater than current W: advances the ledger.
- Target equal to current W and identical digest: returns Idempotent without mutation.
- Target equal to current W but a different digest: returns EqualTargetRefreshed only after rerunning preflight and recomputing the digest. It is not treated as an idempotent retry.
- A newly pending deadline at or before an equal target returns Blocked and preserves the previous W.
- Target below current W returns InvariantViolation after the closure preflight precedence is applied.

The caller must serialize publication with all causal admissions and participant-owner closure issuance. This component does not provide a global dispatcher or authenticate owner evidence.

## 3. Tests

Fourteen synthetic unit tests cover:

- absent W remains None;
- successful first publication and exact digest binding;
- blocking deadline rejection without mutation;
- same-target/same-digest idempotence;
- same-target/different-digest refresh;
- revalidation of a new deadline obligation at equal W;
- target regression and precedence of closure blockers over regression;
- forward advancement;
- profile revision, contract, timeline and participant-set mismatch rejection;
- verified profile timeline-conversion mismatch classified as IndeterminateCausalOrder.

All fixtures use the cfg(test)-only synthetic closure issuer. They are not evidence about SMS hardware or production participants.

## 4. Explicit limits

- No production participant registry or owner closure issuer exists. The synthetic closure issuer and verified-profile fixture remain under cfg(test); production callers cannot construct a candidate/profile pair or publish a production W through this increment.
- ClosureEvidenceId remains an opaque locator, not a signature, digest or proof of source authenticity.
- CausalScopeReference names a versioned declaration but does not validate its dependency/independence contents.
- A08-4 covers the existing DeadlineBook only. Non-deadline effects remain the responsibility of truthful owner closures.
- The caller must own the single serial coordinator authority and serialize this operation with all causal admissions. This ledger does not establish that authority.
- No production SMS W is published or consumed; no operation is unblocked.
- BUS-A06/G5 snapshot/restore integration remains A08-7 and separate.
- G2 remains PARTIAL/OPEN; G3 runtime, G1 gameplay, G4–G7 remain unchanged. Dependent operations remain BlockUnresolved.

A08-6 is a ledger component, not proof of a complete machine-wide participant set, production closure, SMS compatibility, gameplay or hardware timing.
