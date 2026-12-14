# R5-03 — critical causal and snapshot contract model

**Status:** disposable semantic model for R5 review. It is not production code, a hardware oracle, or gate approval.

## Scope mapped to approved R1 v0.3.22

- BUS-A02: staged all-or-nothing effects or explicit per-effect partial ledger.
- BUS-A03: cancellation is governed by the first effect explicitly declared irreversible for that operation; COMMIT is not universally irreversible.
- BUS-A05: Failed preserves the committed prefix and pending suffix; retry is observational; only explicit owner recovery advances the suffix.
- BUS-A06: a composite snapshot requires every profile-declared participant payload at the same causal cut, plus WAIT, IRQ/acknowledge, replay identity/log/cursor.
- BUS-A07: operation boundaries are tied to typed device/profile/revision/operation/evidence/contract provenance.
- BUS-A08: input and cancellation admission both use A(E), calculated only after the complete participant set and every exact conversion are available; integer-ratio conversion preserves division remainder/phase across chunking and snapshot/restore; accepted inputs/cancellations invalidate participant horizons; late admission is rejected before mutation.
- R1 §§16.8–16.11: WAIT/TW source and progress, IRQ acknowledge invariants, replay cursor prefix, restore operation identity and caller-owned RestoreRegistry continuity.

## Run

No third-party dependencies:

```sh
python -m unittest discover -s SUN-V2/verification/r5-critical-contract-model -v
```

## Evidence boundary

The profile, component set, payloads and cut IDs in tests are abstract fixtures. They do not establish a physical SMS boundary or prove that the production CPU, bus, VDP, PSG and CHRONOS can currently contribute such payloads. Provenance fixtures do not authenticate a source, profile or hardware revision; they only model identity and scope for the contract. A fixture classified as HYPOTHESIS/INFERENCE cannot authorize an effect.

If an effect closure raises after it may have applied an external prefix, the model records that effect as indeterminate and blocks retry, recovery and cancellation at that frontier. This fail-closed state does not establish device atomicity or a safe hardware recovery procedure; it leaves the operation unresolved until an explicit contract can represent the actual subeffects.

R1 §16.1 is modeled using a common integer coordinate only as an abstract comparison domain. The converter test uses an arbitrary integer ratio to prove remainder/phase preservation, chunk invariance and residual snapshot/restore; it selects no tick frequency, physical phase, epoch, hardware ordering or production time representation.

The snapshot model rejects missing/unknown/incompatible state. This is a proof of fail-closed behavior in the disposable model, not evidence that a full-machine snapshot exists in production.

R2 remains approved as a gate; the open T11/T12 findings are coverage/composition gaps and must not be silently treated as closed by this model. The accepted #1625 trust boundary is preserved: the caller must supply the complete immutable RestoreRegistry continuity state.

## Explicitly not closed by this package

- W06/W07 physical simultaneity and unknown non-commutative ordering.
- SMS I/O decode and VDP write-acceptance edge (issue #1506).
- SMS1 PSG evidence and integrated digital/analog audio behavior (issue #1509).
- Production adapter defects BUS-A01/A04; this package complements, not replaces, the first model PR.
- Integrated full-machine runtime, ROM compatibility, host frame pacing, audio underruns or 60 FPS performance.

Any UNKNOWN boundary remains blocked; the model never substitutes insertion order, host timing or a partial participant maximum.