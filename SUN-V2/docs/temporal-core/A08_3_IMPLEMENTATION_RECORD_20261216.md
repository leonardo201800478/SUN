# BUS-A08 A08-3 — candidate builder implementation record

**Status:** implementation candidate on branch `production/bus-a08-3-watermark-candidate-20261216`; not merged and not a production watermark authority.  
**Base:** `fd872a18b124d71a627054af68ebd2e75a773fd3`.  
**Scope:** deterministic composition of a structurally validated manifest and participant closure attestations only.

## Implemented boundary

`WatermarkClosureCandidate::build` accepts:

- a `StructurallyValidatedWatermarkManifest`;
- one explicit common-timeline `MachineTime` target; and
- a slice of opaque `VerifiedParticipantClosure` values.

It checks exact profile key (profile ID, revision and contract), timeline and target equality; rejects empty evidence locators, undeclared participants and duplicate participant attestations as `InvalidInput`; and returns `Blocked` when any declared participant has no attestation. A successful candidate stores exactly one closure per declared participant, ordered by the stable numeric `ParticipantId`.

All validation occurs before a candidate is returned. Inputs are borrowed read-only; no ledger, deadline book, participant state or watermark is mutated. The candidate's order is a deterministic logical ordering only, not a canonical byte encoding.

## Evidence and UNKNOWN boundaries

- The existing manifest validator rejects an unresolved manifest, empty required participant set, or unresolved causal-scope disposition as `Blocked`. A08-3 does not reinterpret these results.
- The current manifest contract has no separate per-participant resolution flag. A declared participant without a closure attestation is therefore represented by the existing missing-attestation path and returns `Blocked`; no new participant state is invented.
- `ClosureEvidenceId` currently guarantees only a non-empty opaque locator. It is not a digest, signature, owner identity, or proof of source authenticity. A08-3 can validate the existing non-empty invariant but cannot authenticate the referenced evidence.
- `CausalScopeDisposition::Declared` proves only that a versioned scope reference is named; it does not validate the referenced dependency/independence content. The candidate builder does not calculate causal order or infer independence. If a later operation requires those semantics, the unresolved content remains UNKNOWN and that operation must remain blocked/indeterminate under R1.
- No conversion between clock domains is performed. All compared targets are already typed values on the exact same declared `TimelineId`; a timeline mismatch is structural `InvalidInput`. No `IndeterminateCausalOrder` case is manufactured when no causal comparison is performed.

## Tests added

Synthetic-only unit tests cover successful composition and stable participant ordering; missing closure; duplicate closure; extra/undeclared participant; profile, revision, contract, timeline and target mismatches; permutation invariance; unresolved manifest blocking; and rejection of an empty evidence locator by the existing constructor.

The synthetic issuer remains test-only. No production issuer, registry entry, SMS participant, watermark, digest, ledger, deadline/effect preflight, or `VerifiedWatermark` publication is introduced.

## Explicitly deferred

A08-4 deadline/effect preflight; A08-5 canonical encoding and digest algorithm; A08-6 atomic ledger; A08-7 BUS-A06/G5 integration. Production W remains UNKNOWN and dependent operations remain `BlockUnresolved`.
