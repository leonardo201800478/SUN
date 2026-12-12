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

## 3. R4 work remaining

| ID | State | Next adversarial check |
|---|---|---|
| R4-N03 W06/W07 | ACCEPTED UNKNOWN/BLOCKED; verify architecture isolation | Inspect R1 simultaneity, P-A/P-D/P-E assumptions and baseline tie handling; ensure no insertion/thread order becomes physical precedence |
| R4-N04 W09 | ACCEPTED CANDIDATE-LOCAL | Verify no R5 proposal claims full-machine SMS snapshot/replay from candidate-local projections |
| R4-N05 C16/performance | OBSERVATION — SYNTHETIC | Reconcile exact artifacts, runner, quantiles and P-D/P-A relative costs; prohibit Rust/runtime/frame-pacing extrapolation |
| R4-N06 R2 independence | APPROVED WITH SCOPE | Inspect imports/dependencies, closeout and ensure R2-B remains derived |
| R4-N07 host/time isolation | OPEN — VERIFY | Inspect backend/host contracts; confirm GUI, WGPU, CPAL, SDL3, VSync and OS do not control virtual time or execute hardware |

## 4. External inspection decision

No external inspection is requested during R4. The two initial findings above were resolved/disposed using the approved normative contract, exact source, independent R2 evidence, R3 candidate tests and Windows x64 CI. Reconsider external review only after the full R4 phase is complete and if one of R4-N03…N07 leaves a material question that internal evidence cannot resolve.

## 5. Gate state

R4 remains **IN PROGRESS — NOT APPROVED**. R5 remains BLOCKED. No candidate is selected. No production CHRONOS/V2 code is authorized before R5 approval.
