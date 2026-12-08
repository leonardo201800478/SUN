# R2 final re-audit precheck — 2026-12-08

**Disposition:** PRECHECK ONLY — NOT AN INDEPENDENT AUDIT — R2 BLOCKED / NOT APPROVED
**AUD-005:** OWNER-RATIFIED on 2026-12-08 — R2 is the sole independent oracle; R2-B remains derived and is excluded from full snapshot/replay differential equivalence. No snapshot/replay parity claim is permitted.
**No production code changed.**

> **Historical snapshot:** this precheck records the state inspected before PR #1610. Its preliminary R2-RA-001/RA-006 findings and R1 v0.3.21 baseline statement are superseded by `R2_RA_001_006_RESOLUTION_2026-12-08.md` and the current authority documents. R1 v0.3.22 is the working baseline; Gate R1 remains NOT APPROVED. Compatibility of the R2 candidate evidence with v0.3.22 is not assessed here. This report is not an independent audit or gate approval.

## 1. Exact publication baseline

- Repository: `leonardo201800478/SUN`
- Branch: `main`
- Main SHA inspected: `56f16df03eb7a197e313a3d860bf1116137840b2`
- PR #1605 merge: `c995684afcbfce9baa021398cff3941f5b98eab0`
- PR #1605 candidate HEAD: `75909450313bc01afca4f7b9077e37d3b42a9415`
- PR #1605 CI: #47995225770 SUCCESS on that candidate HEAD.
- PR #1606 merge: `56f16df03eb7a197e313a3d860bf1116137840b2`
- PR #1606 documentation candidate HEAD: `e0ea4c7eca16186b28be44168cf845792aa56260`
- PR #1606 CI: #47995948769 SUCCESS on that documentation candidate HEAD; R2 test job SKIPPED.

Exact CI evidence from #47995225770:
- R2 primary: 416/416 PASS; 70/70 mutants KILLED.
- Derived R2-B: 411/411 PASS; 26/26 mutants KILLED.
- Windows Rust workspace regression, quality/unit regression, V1 isolation, PowerShell, change-impact and documentation hygiene PASS.
- R3 prototype, PSG diagnostic and workflow validation SKIPPED.

The results above establish automation outcomes only. They do not establish architecture-level independence, cross-model composition, an independent review or gate approval.

## 2. Source identities inspected

| Source | Blob SHA |
|---|---|
| `R1_TEMPORAL_CONTRACTS.md` | `090f9b271f36e59933e645f7c16d1c30862bf64a` |
| `R2_REFERENCE_MODEL.md` | `14ab1643ff067826641d1b5de2e55e1651663501` |
| `R2_TRACEABILITY.md` | `2dd90b790ea6ff6fd3a608dc3ce0091560d4c3dc` |
| `R2_AUDIT_2026-12-07_CORRECTIONS.md` | `0097c8182e714444e96ae0edd81c27e01145c77f` |
| `r2_reference/snapshot_reference.py` | `ed7b4589dfe5b59725c46988393bfc967d93a5f3` |
| `r2_reference/replay_reference.py` | `da4cc9d8508f2117ddd6fb7158c7fd3ddc6f728a` |
| `r2_reference/test_snapshot.py` | `debe343834d768a660823124c51fcbf6cabbe314` |
| `r2_reference/test_replay.py` | `30572422843bd312f48006d5fa947b05b1145fd1` |
| `r2b_candidate/snapshot_reference.py` | `be74e940644e1669d3c97660ddc6cd60cc1b486f` |
| `r2b_candidate/replay_reference.py` | `58dc8ca3b1364c33e3f4be609421ccb50e3c49f7` |
| `r2b_candidate/README.md` | `024f1dd79a0a712a4e4e1081c2af6112d70d8fdc` |

Blob SHAs are Git object identities, not SHA-256 file digests. The independent reviewer must calculate and record SHA-256 digests from the checked-out bytes.

## 3. Finding register

### R2-RA-001 — T11/T12 executable composition not demonstrated

- **Severity:** HIGH; potential R2 gate blocker.
- **Classification:** FACT for the inspected structures/tests; OBSERVATION for the missing bridge; HYPOTHESIS/INFERENCE for its effect on gate completeness.
- **Evidence:**
  - `r2_reference/replay_reference.py` defines `ReplayState` with `accepted`, `applied_ids`, `pending_obligations`, `recalculate_required`, `virtual_effects` and `accepted_batches`.
  - `r2_reference/snapshot_reference.py` defines a separate `MachineState` with `input_cursor`, `replay_id`, `causal_line_id`, `consumed_input_ids`, `consumed_input_effects`, `replay_log`, component payloads, phase registries and restore state.
  - `test_snapshot.py` imports `MachineState`, `ReplayLogEntry`, `build_replay_log`, `capture` and `restore_operation`; its fixture constructs a ReplayLog directly.
  - `test_replay.py::test_replay_preserves_accepted_order_after_snapshot_restore` accepts a batch, calls `replay(accepted, (), target=...)`, then checks `applied_ids` and `accepted`. It does not invoke snapshot capture or restore.
- **R1 relationship:** §16.10.13 requires cursor, consumed prefix, log digest and machine state to describe the same causal cut; §16.11 requires snapshot/restore composition. The current T12 row in `R2_TRACEABILITY.md` (line 44 at inspected base) claimed “Replay contínuo e após restore”; the named test does not demonstrate that claim.
- **Gap:** the inspected T11 tests validate a separately constructed snapshot log, while T12 tests validate a separate replay state. No executable integration test was found that maps the actual replay engine state into the snapshot representation, captures/restores it, and resumes the same replay with exact effect/cursor correspondence.
- **Minimal discriminator:** accept a batch in `ReplayState`; advance only a strict prefix; derive the canonical snapshot/log from that exact state; capture and restore; resume remaining entries; compare accepted sequence, cursor, consumed IDs, effects, pending transactions and final state against uninterrupted replay. Mutate the bridge mapping (cursor off by one, omitted accepted suffix, changed payload/effect, wrong replay identity) and require target-specific kills.
- **Disposition:** BLOCKED pending independent verification and an executable bridge test or proof that an existing equivalent integration path was missed. `R2_TRACEABILITY.md` was updated in this PR to mark the end-to-end continuation property NOT DEMONSTRATED rather than implying coverage.

### R2-RA-002 — R2-B snapshot representation is materially reduced

- **Severity:** HIGH for any claim of full T11/T12 differential parity.
- **Classification:** FACT.
- **Evidence:** `r2b_candidate/snapshot_reference.py` defines `MachineState` with only profile, model version, domains, watermark, deadlines, transactions, interrupts and integer `input_cursor`; `SnapshotArtifact` contains only profile, model version and state.
- **Absent from this candidate snapshot:** complete ReplayLog and entries; replay ID, ROM/initial-state/contract identity and digest; consumed input IDs/effects; causal line; restore operation ID, registry, forks and token fencing; required component list and typed/versioned payloads; profile revision; pending microsteps; phase relation/evidence registry; separate pending cancellation records; full WAIT/TW cycle/sample/budget/next-sample representation; full IRQ IFF1/IFF2, EI delay, transition history, sample boundary and per-device effect ledger.
- **Reduced fields:** `TransactionRecord.wait_source` is not a full WAIT/TW cycle record; aggregate acknowledge fields are not per-device acknowledge effects; `input_cursor` alone is not replay-log identity or prefix semantics.
- **AUD-005 boundary:** the existing correction document already excludes full T11/T12 parity and forbids inferring replay equivalence from cursor equality. The owner explicitly ratified on 2026-12-08 that R2 is the sole independent oracle and that AUD-005 remains excluded from full R2-B snapshot/replay differential equivalence. This ratification does not establish parity or close the separate T11/T12 composition finding.
- **Disposition:** no parity claim. Do not close AUD-005 without owner ratification.

### R2-RA-003 — R1 gate status contradicts the current governance authority

- **Severity:** HIGH governance/documentation risk.
- **Classification:** FACT.
- **Evidence:** current `PROJECT_INSTRUCTIONS.md` and `SUN-V2/README.md` state R1 v0.3.21 is a working baseline and Gate R1 is NOT APPROVED. The current header of `R1_TEMPORAL_CONTRACTS.md` still says R1 APPROVED (lines 3, 11 and 13).
- **Impact:** reviewers may incorrectly treat the baseline as an approved normative gate and derive invalid downstream authorization.
- **Disposition:** metadata-only correction; do not alter R1 clauses.

### R2-RA-004 — stale subordinate audit documentation

- **Severity:** MEDIUM.
- **Classification:** FACT.
- **Evidence at inspected main base SHA:** `verification/r2_reference/README.md` listed R1 APPROVED and AUD-008/#1588 as pending; `verification/r2b_candidate/README.md` said R1 v0.3.21 was approved; the old Antigravity brief described R1 as approved and marked itself superseded; `SUN-V2/README.md` had a resource index entry saying v0.3.21 APROVADA. This documentation PR corrects those current-status statements; historical entries remain explicitly historical.
- **Disposition:** synchronize status metadata with current project authority; preserve historical records as historical.

### R2-RA-005 — Codex independent review not executed in this session

- **Severity:** BLOCKER for the requested independent-review gate.
- **Classification:** FACT about available tools in this session.
- **Evidence:** no Codex code-review action is exposed in the connected tool inventory. The previous attempt was reported as blocked by the review usage limit.
- **Disposition:** NOT RUN. Do not label this precheck or a self-review as Codex review.


### R2-RA-006 — model-version alignment for the proposed common snapshot projection

- **Severity:** MEDIUM; blocks any comparison that requires matching model-version identifiers.
- **Classification:** FACT for the checked-in default fixtures; OBSERVATION for the lack of paired fixtures in the reviewed tests.
- **Evidence:** the primary R2 `test_snapshot.py` fixture uses `model_version="R1-0.3.21"` and restores with `expected_version="R1-0.3.21"`. The R2-B `test_snapshot.py` fixture uses `model_version="R1-0.3.18"` and restores with `expected_version="R1-0.3.18"`. The R2-B README records its copied baseline as `92b4359bf08056cfbc9e4a124e307f6cef628dc3`.
- **Impact:** the AUD-005 common-projection table says profile/model-version fields are comparable only when identifiers coincide. The default snapshot fixtures do not demonstrate that precondition; field presence alone is not paired differential evidence.
- **Minimal discriminator:** create explicitly paired R2/R2-B fixtures with identical declared profile and model-version identifiers for the common projection, or classify the model-version row as not comparable for the current evidence. Do not rewrite historical model versions silently.
- **Disposition:** BLOCKED for any claim that this row is currently differentially validated; owner ratification is complete; independent review remains pending.

## 4. AUD-005 decision boundary

The owner explicitly ratified on 2026-12-08: **R2 is the sole independent oracle**. R2-B remains a derived candidate and is excluded from full T11/T12 snapshot/replay differential equivalence. No snapshot/replay parity claim is permitted.

A bounded common projection remains usable only where each compared field is actually represented in both models and the fixtures demonstrate identical profile and model-version identifiers plus the same causal cut. The current default fixtures do not satisfy the model-version alignment condition (R2 uses R1-0.3.21; R2-B uses R1-0.3.18), so that row remains not differentially validated. Owner ratification defines the scope boundary; it does not prove the projection's individual comparisons or resolve R2-RA-001.

**Disposition:** `AUD-005 = OWNER-RATIFIED — FULL R2-B SNAPSHOT/REPLAY EQUIVALENCE EXCLUDED; NO PARITY CLAIM`.

## 5. Gate disposition

| Gate / item | Precheck disposition |
|---|---|
| R0 | APPROVED (existing authority) |
| R1 | NOT APPROVED; v0.3.21 working baseline |
| AUD-005 | OWNER-RATIFIED — full R2-B snapshot/replay differential equivalence excluded; no parity claim |
| R2 T11/T12 composition | BLOCKED pending independent verification |
| Independent Codex review | NOT RUN |
| R2 | BLOCKED / NOT APPROVED — independent audit, T11/T12 composition disposition, formal closeout and explicit gate approval remain outstanding |
| R3–R5 | NOT APPROVED |

This report is a source-based precheck, not an independent review, not a complete execution of tests, and not a gate closeout. No production CHRONOS/V2 code is authorized.


## 6. Publication after owner ratification — 2026-12-08

- **PR #1607:** merged to `main` by squash; merge SHA `ffd6af37454b978cfc16376dc48e37985699ee14`.
- **Exact PR HEAD:** `a6ea15bded08d5a7732a655bce405402c6cf1ff7`.
- **Exact-head CI:** [#48058902866](https://github.com/leonardo201800478/SUN/actions/runs/48058902866) — SUCCESS.
- **PASS:** Windows Rust workspace regression (format, clippy, tests and release build), CHRONOS R2 Python reference suite, isolated R2-B candidate suites (candidate-local only), V1 isolation, PowerShell tooling, change-impact classification, Windows x64 quality/unit regression and documentation patch hygiene.
- **SKIPPED, not PASS:** GitHub Actions workflow validation, R3 disposable prototype and SMS1 PSG diagnostic.
- **AUD-005:** owner ratification is complete. R2 is the sole independent oracle; R2-B remains derived and is excluded from full snapshot/replay differential equivalence. No parity claim is permitted.
- **Open technical work:** R2-RA-001 remains a HIGH preliminary composition finding pending independent confirmation; R2-RA-006 remains a MEDIUM comparability limitation because default fixture versions differ (R1-0.3.21 vs R1-0.3.18).
- **Governance:** this publication is documentation/precheck only. It is not an independent audit, does not close findings, does not approve R2, and does not authorize R3 or production CHRONOS/V2 code.
