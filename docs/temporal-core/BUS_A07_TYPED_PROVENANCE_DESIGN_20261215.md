# BUS-A07 — typed profile provenance and trusted admission participants

**Date:** 2026-12-15
**Status:** APPROVED DESIGN — PRS #1752–#1755 MERGED; VERIFIED A(E) AND OPERATION-SPECIFIC PROOF ISSUANCE IMPLEMENTED; PRODUCTION REGISTRY EMPTY; NOT AN ADMISSION AUTHORITY
**Base:** `main` `b48432bba7a2665b5d17be2b07b6cb3fffe5f86e`
**Gate:** G2 PARTIAL/OPEN. PRs #1752–#1755 complete the typed provenance, verified progress, A(E) routing and operation-specific proof-issuance slices. BUS-A07 is not an end-to-end production authority: the registry remains empty, no SMS class has a reviewed production participant/conversion manifest, and no `BlockUnresolved` operation is enabled.

## Implementation status — PRs #1752–#1755

The first bounded implementation slice (merged by PR #1752) adds the typed profile/evidence model, private immutable registry lookup, validation of exact provenance scope, and an opaque `VerifiedAdmissionProfile`. The production registry remains empty; all SMS admission classes remain unresolved and return `Blocked`. Test-only fixtures exercise the private registry resolver.

The follow-up increment in PR #1753 adds typed source-clock, target-timeline, and conversion identities plus an opaque `VerifiedParticipantProgress`. Its crate-private verifier requires an exact profile-owned ratio, initial phase, and registration epoch, then validates `ClockDomainSnapshot` history with `ClockDomain::restore`. Synthetic fixtures cover mismatched identities, missing conversion terms, stale ratio/phase/epoch, invalid history, overflow, and permitted chunk invariance. Production conversion definitions remain absent; no SMS ratio, phase, epoch, or participant is selected.

PR #1754 adds `calculate_verified_admission_frontier`, which derives the expected participant set from the verified profile, validates one `VerifiedParticipantProgress` for every declared participant, rejects duplicate/undeclared/stale progress, requires a single target timeline, and accepts only a profile/timeline-bound `VerifiedWatermark`. It delegates the final maximum calculation to the existing pure `calculate_admission_frontier` only after provenance checks succeed. The legacy raw-input cancellation/replacement token issuers are now `cfg(test)` only, so raw caller-supplied sets cannot issue production tokens. This PR does not add production operation-specific proof-token issuance or mutate `DeadlineBook`; BUS-A07 remains PARTIAL/OPEN and no operation currently marked `BlockUnresolved` is authorized.

PR #1755 adds operation-specific proof authority. `AdmittedCancellation` is accepted only by `DeadlineBook::request_cancel`; the new opaque `AdmittedReplacement` is accepted only by `DeadlineBook::replace`. The coordinator-private cancellation/replacement issuers consume only `VerifiedAdmissionFrontier`, require the exact admission class and direct owner, and require the requested causal instant to be strictly greater than A(E). Raw-input issuers remain `cfg(test)` only. The production registry is still empty and these verified issuers have no production caller; no SMS operation is enabled.

The remaining BUS-A08 work is not satisfied by the current `VerifiedWatermark` placeholder: its crate-private constructor currently accepts a non-zero digest but does not establish that the digest represents complete machine-wide closure evidence. A08 must provide profile-owned global watermark participants/closure attestations, validate pending deadline and cancellation obligations before advancing W, enforce monotonicity and atomic rejection, and preserve UNKNOWN/indeterminate causal conflicts. Do not treat a non-zero digest or a class-specific A(E) participant list as proof that the machine-wide watermark may close.

## 1. Purpose and non-goals

The current `chronos-coordinator::admission` primitive correctly refuses incomplete participant sets, duplicate/undeclared owners, and unconvertible progress. Its trust boundary is still incomplete: the caller supplies `expected_participants` and already-converted `ParticipantProgress`. The function can validate the supplied data structurally, but cannot establish that the list is the complete set declared for the active profile, nor that the supplied progress was converted under that profile's clock contract.

This proposal defines the minimum typed provenance boundary needed before A(E) may be connected to runtime mutation.

It does **not**:
- select SMS device participants, owner IDs, hardware revisions, clock frequencies, conversion ratios, phases, or event boundaries;
- infer a physical revision from a product-family name;
- authorize any operation currently marked `BlockUnresolved`;
- implement publication/cancellation/replacement mutation, watermark lifecycle, agenda dispatch, or a full-machine snapshot;
- claim that an arbitrary caller-provided manifest is trusted merely because it is well-typed.

## 2. Current FACTs from the candidate

1. `AdmissionInput` currently accepts caller-provided class, owner, expected owner slice, observed progress slice, and optional common-time watermark.
2. `calculate_admission_frontier` validates that the declared set is non-empty, includes the direct owner, has no duplicate owners, contains no undeclared observations, and has an observation for every declared owner.
3. Each progress value is currently represented as either `MachineTime` or a `ProgressConversionError`; the API does not carry a profile/revision/conversion provenance token.
4. The module documentation explicitly leaves profile registry/provenance and clock conversion as separate integration work.
5. Cancellation/replacement proof-token issuance is crate-private and intentionally not connected to runtime until profile provenance is wired.
6. `DeadlineBook` accepts only opaque coordinator-created proof tokens for production cancellation; publication's raw fixture path is test-only after API hardening.

These facts describe the current source. They do not establish an authoritative SMS participant set.

## 3. Trust boundary

A trusted admission set must be obtained from a coordinator-owned registry, not from a caller-supplied `&[u64]`.

The production flow shall be:

1. Resolve an immutable profile key in the coordinator-owned registry.
2. Resolve the requested admission class from that profile entry.
3. Require an explicit, complete declaration for that class. Missing or unresolved declarations return `Blocked`.
4. Validate each participant binding against the same profile revision and contract version.
5. Accept progress only when it carries a coordinator-verifiable conversion provenance matching that profile and participant binding.
6. Validate the global watermark against the same profile/timeline identity.
7. Calculate A(E) over the complete validated set.
8. Only then issue the operation-specific proof token; no mutation occurs during resolution or calculation.

The registry must be populated from reviewed, version-controlled project evidence. A caller may select a profile key, but must not be able to define or override the registry entry at runtime.

## 4. Proposed typed model

The following are semantic types, not a commitment to a concrete clock representation or to real SMS values:

- `ProfileId`: stable identifier for a named compatibility profile.
- `ProfileRevision`: monotonically versioned revision of the profile definition.
- `ContractVersion`: exact R1/R2 contract version used by the profile entry.
- `ParticipantId`: stable CHRONOS owner identity; distinct from a CPU/device enum or a display name.
- `DeviceIdentity`: device family plus an explicitly scoped device revision. Unknown revision remains a first-class value and cannot silently match an exact-revision binding.
- `OperationId`: software-visible operation being admitted; no broad device-wide authorization.
- `EvidenceRef`: immutable evidence digest and evidence class, with source locator recorded in the registry manifest.
- `AdmissionClass`: existing `DeadlinePublish`, `DeadlineCancel`, or `DeadlineReplace`, each with an independent participant set.
- `ParticipantBinding`: tuple binding participant owner, device identity, operation scope, profile key, contract version, and supporting evidence.
- `ProfileAdmissionDefinition`: one explicit participant binding set per admission class, or an explicit `Unresolved` disposition.
- `VerifiedAdmissionProfile`: opaque value returned only by registry lookup after complete structural and provenance validation.
- `VerifiedParticipantProgress`: opaque value bound to the verified profile, participant, and conversion record; it cannot be constructed by external callers.

Do not use an untyped `String` as a substitute for any identity above. Human-readable labels may be retained for diagnostics but are not identity keys.

## 5. Evidence policy

Evidence classes remain explicit: FACT, OBSERVATION, HYPOTHESIS, UNKNOWN.

- FACT may support a binding only when the cited contract/documentation actually establishes the claimed scope.
- OBSERVATION may support only the exact tested software/profile/revision/scenario scope recorded by its manifest.
- HYPOTHESIS and UNKNOWN never authorize a participant, conversion, or effect boundary.
- A missing revision is not a wildcard. A broader revision scope requires its own explicit evidence and review.
- Conflicting sources do not get resolved by majority vote. Preserve the conflict and return `Blocked` or `IndeterminateCausalOrder` for the affected operation/profile.
- A digest without retrievable source provenance is not sufficient evidence.

The registry entry must preserve source URI/path, document or artifact revision, SHA-256, evidence class, profile scope, operation scope, and review disposition. No ROM/BIOS bytes are included in the registry or repository.

## 6. Unknown profile data — intentionally unresolved

The repository currently documents an SMS1 NTSC-U/Export diagnostic reference profile and a Kenseiden Japan gameplay target, but it does not provide a complete, reviewed participant set for each A(E) admission class or a complete set of exact production clock-domain conversion definitions.

Therefore this proposal deliberately does **not** populate production participant lists for:
- `DeadlinePublish`;
- `DeadlineCancel`;
- `DeadlineReplace`.

It also does not infer that Z80, bus, memory, VDP, PSG, host, mapper, or every CHRONOS participant belongs to every class. Membership must be justified per class, operation, and profile.

Until a reviewed entry exists, lookup returns `Blocked`; no proof token is issued. This is the required fail-closed result, not an implementation failure to work around.

## 7. Clock conversion boundary

The existing `ParticipantProgress::converted` constructor is a convenience for the pure arithmetic primitive; it is not proof of a real profile conversion.

A later integration must provide:
- source clock-domain identity;
- target common-timeline identity;
- profile ID and revision;
- exact rational conversion definition and contract version;
- preserved residual/remainder/phase state where required by the selected profile;
- checked overflow and explicit indeterminate errors;
- a stable conversion provenance identity.

No frequency, ratio, epoch, phase, or conversion algorithm is selected here. R5 intentionally leaves these profile/implementation choices open. Until the exact mapping is supported by reviewed evidence and implemented with chunk-invariance tests, conversion remains unresolved and the affected admission is blocked.

## 8. API boundary and visibility

The eventual production API should accept a profile key and observations, then resolve all trusted declarations internally. It must not accept an external expected-owner slice.

The following remain private to the coordinator crate:
- construction of profile definitions and verified profile tokens;
- construction of verified participant progress;
- proof-token issuance for cancellation/replacement/publication;
- registry mutation or replacement.

Public APIs may expose read-only identifiers and diagnostic views. Test fixtures may use `cfg(test)` constructors but must be structurally unable to leak fixture profiles into production builds.

No public method may accept a raw participant list and then label it trusted. If a generic pure calculation API remains available for unit tests, it must not issue production proof tokens.

## 9. Required acceptance tests

### Registry and provenance
1. Known profile + known revision + matching contract resolves the exact entry.
2. Unknown profile, unknown profile revision, or absent class returns `Blocked`.
3. An unresolved participant set returns `Blocked`; it never becomes an empty-set success.
4. Duplicate participant IDs, duplicate bindings, undeclared owners, and conflicting device/operation bindings return `InvalidInput`.
5. Evidence class HYPOTHESIS or UNKNOWN cannot authorize a binding.
6. OBSERVATION cannot be reused outside its declared profile/revision/operation scope.
7. Exact-revision binding rejects unknown or mismatched device revision.
8. A stale contract version or profile revision cannot be mixed with a current entry.

### Progress and A(E)
9. Progress from another profile/revision/participant is rejected before maximum calculation.
10. Missing or duplicate progress blocks/rejects without returning a partial maximum.
11. Unconvertible progress returns `IndeterminateCausalOrder`; it is never omitted.
12. Watermark with a different profile/timeline identity is rejected before mutation.
13. Participant input permutation does not change A(E).
14. Conversion chunking preserves exact result and residual state when the selected conversion contract requires it.
15. Overflow, invalid ratio, unavailable phase, and stale conversion provenance fail closed.

### Mutation isolation
16. Every rejection preserves registry, ledger, DeadlineBook, device state, and watermark digests.
17. No rejected admission invokes a device closure or publishes/cancels/replaces a deadline.
18. Proof tokens cannot be constructed by external crates or test-only fixture APIs in production builds.
19. Only a successful complete-set admission can produce the exact operation-specific proof token.
20. Snapshot/restore of the future registry and conversion state is not claimed by this work; BUS-A06 remains separate.

Tests must run on Linux and Windows where applicable, with fmt, Clippy, workspace tests, and diff checks on the exact PR HEAD. SKIPPED is not PASS.

## 10. Implementation sequence

1. Add typed identity/evidence/profile structures and validation errors in a dedicated coordinator module.
2. Add a private immutable registry interface and test-only fixture constructor.
3. Keep production registry entries unresolved until reviewed evidence supplies exact participant sets and profile scope.
4. Add profile-bound progress/conversion provenance as a separate type; do not silently upgrade the current raw `ParticipantProgress`.
5. Route A(E) through registry resolution; retain the pure arithmetic helper as a non-authorizing primitive.
6. Add no-mutation and no-token-on-failure tests.
7. Document each real registry entry with its evidence manifest and owner review.
8. Only after A07 is validated, integrate A(E) with publication/cancel/replace mutation and watermark lifecycle (remaining BUS-A08 work).

## 11. Explicit exclusions

This proposal does not close BUS-A06 (composed snapshot), BUS-A08 (complete A(E)/watermark lifecycle), G2, or G3. It does not create an SMS runtime, enable gameplay, select VDP/PSG internal timing, or change SG-1000 scope.

**Disposition:** A07 design only. Production authorization remains operation/profile-specific and fail-closed.