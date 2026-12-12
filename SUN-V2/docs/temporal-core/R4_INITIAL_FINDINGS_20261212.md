# SUN V2 — R4 initial adversarial findings (12/12/2026)

**Gate:** R4 IN PROGRESS — NOT APPROVED
**Code/evidence baseline:** main SHA `82f6aaf1fe8e8264232eb982cf20f259c6f0ae14`
**Prior gate:** R3 APPROVED WITH ACCEPTED LIMITATIONS at `96facb4635fd0b4a7f014df153633d1a9df88de1`.
**Scope:** static review of R1 v0.3.22, R2 v0.3.22, R3 prototypes and candidate `chronos-time`; no production changes.

## 1. R4-N01 — representation, rational ordering and overflow

**Disposition:** PASS WITH LIMITATION — R5 profile contract precondition.
**Severity:** MEDIUM / architectural decision.

### FACT

- `SUN-V2/crates/chronos-time/src/lib.rs` defines `MachineTime(u128)`; `checked_add` and `checked_duration_since` reject overflow/underflow rather than wrapping (lines 10–30).
- `ClockRatio` stores positive reduced `u64` numerator/denominator (lines 89–106).
- `RationalInstant::Ord` compares whole ticks first and then uses `u128` cross-products of `u64` fractional components (lines 65–78). The largest product of two `u64` values is below `u128::MAX`.
- `convert_elapsed` decomposes elapsed ticks into quotient/remainder and uses checked multiplication/addition (lines 337–357). `edge_time_after` uses checked operations for whole-time construction and offset (lines 293–334).
- `preview_advance_to` is non-mutating; `commit_advance` rejects stale previews and updates only after validation (lines 251–285).
- `ClockDomain::restore` recomputes elapsed cycles and phase from registration start and initial phase, then validates the snapshot (lines 217–231).
- The R2 reference corpus has 96 regular vectors and 9 explicit boundary vectors, including `u128::MAX`, overflow, maximum ratio components and edges near the maximum.
- PR #1659 added two test-only discriminants in `crates/chronos-time/tests/r4_representation_boundaries.rs`: rational ordering with components near `u64::MAX`, and `MachineTime(u128::MAX)` checked-add/subtract behavior.
- CI #48932031753 on validated HEAD `f1db838f24119386458c5f1b0b175b98ad3972d6` (tree identical to merge `82f6aaf1fe8e8264232eb982cf20f259c6f0ae14`) passed Rust fmt, Clippy, full SUN-V2 workspace tests and release build. The two new tests passed 2/2.

### HYPOTHESIS / INFERENCE

If the common tick is selected as the NTSC SMS VDP master-clock tick documented in `CLOCK_DOMAIN_RESEARCH.md` (10.738635 MHz), `u128::MAX` ticks span approximately `1.004 × 10^24` years. This demonstrates enormous practical headroom under that conditional unit; it is not an approved profile time base or a physical PAL-M claim.

### UNKNOWN / LIMITATION

- R1 does not freeze the common time unit/epoch for each profile; `MachineTime(u128)` remains a candidate, not an approved production representation.
- PAL-M physical clock details remain UNKNOWN.
- The crate accepts any raw `u128` tick value; profile-specific session limits/epoch policy are not yet defined.
- Boundary tests establish arithmetic behavior, not the maximum lifetime of every future profile or every possible clock ratio.

### R4 decision

No arithmetic overflow defect was found in the reviewed candidate implementation. Preserve `u128` as a strong candidate; do not freeze it in R4. R5 must select the profile common tick/epoch, state supported ratio bounds and maximum session horizon, and preserve checked overflow errors. Do not modify production code before R5.

## 2. R4-N02 — COMMIT versus irreversibility boundary

**Disposition:** ACCEPTED WITH LIMITATION — R5 operation-contract precondition.
**Severity:** HIGH semantic boundary; candidate policy retained, not production-approved.

### FACT

- R1 v0.3.22 §7.3 says cancellation is permitted only before the first effect marked irreversible by the operation contract; SAMPLE closes the window only when the contract marks it irreversible. R1 §16.7 requires identity/exactly-once application and preservation of applied effects.
- R2 `transaction_reference.py` defines `Marker.irreversible` defaulting to false (lines 33–37), but `cancel()` rejects whenever `tx.committed` is non-empty, regardless of that flag (lines 321–336). `test_atomicity.py::test_cancel_after_irreversible_commit_is_late_without_rollback` uses a COMMIT marker with the default flag and expects `LateInput` (lines 146–160).
- P-A `p_a_transactions.py::cancel()` uses the same `tx.committed` rule (lines 415–438).
- The R3 shared transaction core separates effect application from irreversibility: `commit_effect()` records the COMMIT ledger (lines 540–563); `apply_irreversibility_boundary()` records a separate boundary ledger (lines 566–609); `cancel()` rejects after an applied boundary, otherwise preserves the committed prefix and cancels only the pending suffix (lines 687–718).
- R3 `_validate_spec()` currently requires the declared irreversibility boundary to be **strictly later** than its target effect (`boundary.at_common <= target.at_common` is rejected, lines 151–168). Tests cover cancellation after a reversible COMMIT but before the later boundary, and LateInput after boundary application (`test_r4_010_explicit_boundaries.py`, lines 59–87).
- Historical decision `R4_010_DISPOSITION_2026-11-29.md` records owner-authorized alternative C: separate effect application and irreversibility, preserve R2 unchanged, and use a strict-after candidate-local boundary. The reset of R4 gate status does not erase this technical decision; it is revalidated here against R1 v0.3.22.

### OBSERVATION

R2/P-A and R3 P-D/P-E intentionally differ for a COMMIT applied before an explicit irreversibility boundary. The old R2 behavior is preserved as an oracle limitation for this discriminating case; R2 is not modified and R2-B is not promoted to a second independent oracle.

### R4 decision

Retain alternative C for the disposable candidate model: COMMIT records an applied effect; irreversibility is separately declared by the operation contract; cancellation before an applied boundary preserves the prefix and cancels only the suffix. This interpretation is consistent with the R1 distinction and the previously authorized candidate decision.

**Required R5 precondition:** every supported SMS bus/device operation must identify which applied effects are irreversible and map them to explicit boundaries. The strict-after rule must be checked against each operation's actual contract. If any supported operation is irreversible at the same instant as its COMMIT effect, the candidate representation must be revisited before R5 approval; do not approximate it with a later boundary. Preserve R2 unchanged and keep the differential exclusion explicit.

No production transaction semantics are approved by this R4 disposition.

## 3. R4-N03 — W06/W07 simultaneity and physical ordering

**Disposition:** PASS WITH ACCEPTED LIMITATION.
**Evidence baseline:** R3 source snapshot `1dce14e...` (tree unchanged by the test-only R4-N01 PR); R3 suite CI #48930902013, 540/540 PASS.

### FACT

- P-D `_ordered_same_instant()` constructs pair relations from explicit constraints and validated phase bases. Missing/unknown non-commutative relations return unresolved; the claim/close paths return `IndeterminateCausalOrder` without mutating state.
- P-D only treats a pair as commutative when both events declare commutativity and no explicit relation descriptor overrides the missing relation. If multiple topological choices remain, all ready pairs must be explicitly commutative; identity sorting is then a deterministic serialization order, not a physical precedence claim.
- P-E `_choose()` uses dependency ancestry, explicit pair constraints and validated phase evidence. Unknown/cyclic simultaneous groups return `IndeterminateCausalOrder`. Cached commutative groups require an explicit commutative relation for every pair and exclude dependency/phase-ordered pairs.
- W06 tests preserve UNKNOWN across distinct phase bases (`test_w06_distinct_phase_bases_remain_unknown_against_r2_baseline`) and only compare phase evidence within one validated basis.
- W07 tests cover unknown B/C in both requested orders, explicit B→C and C→B relations, inconsistent microstep assignments, cycles, commutative pairs and atomic exhaustion.

### LIMITATION

The prototypes establish conservative software behavior, not physical electrical precedence. W06 remains UNKNOWN; W07 physical B/C relation remains UNKNOWN/BLOCKED. Microstep levels are logical ordering metadata and cannot be treated as measured Z80/VDP phases.

**Decision:** current P-D/P-E algorithms do not promote insertion order or thread order to physical precedence. Keep W06/W07 limits accepted; R5 must preserve UNKNOWN/Indeterminate semantics unless new primary evidence is introduced.

## 4. R4-N04 — W09 snapshot/restore/replay scope

**Disposition:** ACCEPTED — CANDIDATE-LOCAL ONLY.

### FACT

- `r3_candidate_snapshots.py` explicitly captures candidate P-D/P-E state, agenda/synchronization records, cancellation records, shared W08 TransactionBook and input cursor using canonical typed serialization and SHA-256.
- Its module contract explicitly states that it is not a full machine snapshot and does not include CPU/VDP/PSG/IRQ state absent from the candidates.
- W09 tests cover replay after restore, generations and partial effect ledgers, and explicitly assert that aggregate acknowledge state remains candidate-local without an R2 device ledger.
- `pd_r2_snapshot_projection.py` and `pe_r2_snapshot_envelope_audit.py` are scoped projections/envelope audits; they do not establish full machine snapshot equivalence.

### Decision

W09 remains CANDIDATE-LOCAL and is not a blocker to R4 so long as no architecture claim upgrades it to a complete SMS machine snapshot. R5 must specify the full machine snapshot boundary: CPU architectural/microstate, bus transactions, memory/mappers, VDP, PSG/FM where applicable, IRQ/NMI state, event queue, pending transactions and replay cursor.

## 5. R4-N05 — C16 performance and resource evidence

**Disposition:** OBSERVATION — SYNTHETIC; NO CANDIDATE WINNER.

- The exact 96-point P-A/P-D lifecycle/microstep matrix is documented in `R3_C16_RESOURCE_AUDIT.md` §14.
- P-D has a higher median per-fixture p50 in contextual publication, cancellation arbitration, dispatch, completion and microstep admission; cancellation admission is mixed. This is a Windows CPython 3.14.10 synthetic observation.
- CPU-time was SKIPPED_COARSE_RESOLUTION; `tracemalloc` does not measure total allocation churn, native heap or process RSS.
- No Rust runtime, hardware SMS, integrated audio/video, frame pacing, input-to-photon or 60 FPS result exists.

**Decision:** retain the evidence, select no candidate and do not extrapolate Python measurements to Rust/runtime performance.

## 6. R4-N06 — R2 independence and R2-B derivation

**Disposition:** PASS WITH SCOPE.

### FACT

- `verification/r2_reference/` contains a self-contained Python reference model and tests using the standard library and modules within that package. The source tree contains no import from `benchmarks/r3` or `verification/r2b_candidate`.
- `verification/r2b_candidate/` is a separately materialized/derived candidate package; it is not a second independently authored oracle. Its existence does not create an independent differential authority.
- The R2 v0.3.22 closeout remains approved. The R3 C16 CI did not rerun the R2 full suite because R2 was not changed; R2 job SKIPPED is not a new PASS. Protected R1/R2 content hashes remained unchanged in the R3 validation report.

**Decision:** preserve R2 as the only independent oracle, keep R2-B DERIVED, and do not count R2-B as an independent vote. Reopen R2 only for a material defect or normative contradiction with reproducible evidence.

## 7. R4-N07 — host/time authority isolation

**Disposition:** PASS BY CURRENT STRUCTURAL SEPARATION; RUNTIME INTEGRATION NOT YET VALIDATED.

### FACT

- `SUN-V2/Cargo.toml` workspace members are backend temporal, CPU, bus, memory, VDP, PSG and benchmark crates. No desktop/GUI host crate is a member.
- The inspected `SUN-V2/crates/` source contains no dependency or reference to Slint, WGPU, CPAL, SDL3, VSync or OS presentation callbacks.
- V2 host integration has not yet been implemented. The absence of host integration prevents a current runtime test of the boundary.

**Decision:** the current workspace boundary is consistent with the architecture contract. R5 and later integration must preserve coarse-grained calls only; GUI, renderer, audio, input and OS must never advance virtual time, execute instructions or own hardware state. This is a design-level PASS, not runtime evidence.

## 8. R4 remaining work

- Revalidate historical R4-011 target-local mutation/invariant findings against the current R3 shared transaction core and snapshot validators.
- Revalidate historical R4-012 canonical snapshot encoding/semantic restore findings against W09 current tests; keep W09 candidate-local.
- Reconcile historical R4-001 external review requirement with the new phase-end/necessity policy (external inspection is optional, not a mid-phase gate).
- Inspect R1/R2/R3 consistency for WAIT/TW, IRQ/NMI/acknowledge, bus sampling/commit and restore/replay invariants.
- Complete the final R4 findings matrix and risk acceptance before any R5 work.

## 9. External inspection decision

No external inspection is requested during R4. The two initial findings above were resolved/disposed using the approved normative contract, exact source, independent R2 evidence, R3 candidate tests and Windows x64 CI. Reconsider external review only after the full R4 phase is complete and if one of R4-N03…N07 leaves a material question that internal evidence cannot resolve.

## 10. Gate state

R4 remains **IN PROGRESS — NOT APPROVED**. R5 remains BLOCKED. No candidate is selected. No production CHRONOS/V2 code is authorized before R5 approval.
