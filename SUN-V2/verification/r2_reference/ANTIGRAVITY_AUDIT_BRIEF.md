# Independent reviewer — CHRONOS R2 final adversarial audit brief

## 1. Purpose and review authority

Perform a fresh, read-only, adversarial audit of the published SUN V2 R2 reference model and its verification harness. The preferred independent reviewer is Codex. If Codex is unavailable, record the actual reviewer/tool and do not describe a substitute as a Codex review.

This is a **review-only task**. Do not modify repository files, generate commits, repair findings, approve a gate, or begin R3/R4/R5 work. Return findings and reproducible evidence only. Any correction must be handled in a separate, explicitly authorized PR.

**Current governance is not negotiable by this brief:**
- R0: APPROVED.
- R1: v0.3.21 is the working contractual baseline; Gate R1 is **NOT APPROVED**. The PR #1572 approval record dated 05/12/2026 is historical and was superseded by the 07/12/2026 governance reset.
- R2: **BLOCKED / NOT APPROVED** pending independent re-audit, formal closeout and explicit R2 gate approval. AUD-005 scope is owner-ratified: R2 is the sole independent oracle; R2-B is derived and excluded from full snapshot/replay differential equivalence.
- R3, R4 and R5: NOT APPROVED.
- No production CHRONOS/V2 code before current R5 approval.

Do not infer approval from historical closeouts, old README sections, green CI, mutation scores, or this audit brief.

## 2. Resolve the exact audit target

Immediately before review:
1. Fetch the live `main` tip and record `git rev-parse HEAD`.
2. Check out that exact commit in read-only mode.
3. Record branch, `git status --short`, parent/base SHA and tree SHA.
4. Record all relevant file blob SHAs and SHA-256 digests for the oracle, candidate, runners and tests.
5. Compare the checked-out tree with the exact CI heads listed below. Do not transfer a result to a different SHA.

Historical publication baseline at initial precheck (superseded):
- `main`: `56f16df03eb7a197e313a3d860bf1116137840b2`.
- PR #1605 merge: `c995684afcbfce9baa021398cff3941f5b98eab0`.
- PR #1605 candidate HEAD validated by CI #47995225770: `75909450313bc01afca4f7b9077e37d3b42a9415`.
- PR #1606 documentation merge: `56f16df03eb7a197e313a3d860bf1116137840b2`.
- PR #1606 documentation candidate HEAD: `e0ea4c7eca16186b28be44168cf845792aa56260`, CI #47995948769. R2 test job was SKIPPED in this documentation run.

Latest publication after the owner ratification:
- PR #1607 merge SHA on `main`: `ffd6af37454b978cfc16376dc48e37985699ee14`.
- Exact validated PR HEAD: `a6ea15bded08d5a7732a655bce405402c6cf1ff7`.
- Exact-head CI #48058902866: SUCCESS. R2 reference and R2-B candidate-local suites PASS; Windows Rust workspace, V1 isolation, PowerShell, quality/unit, change-impact and doc hygiene PASS. Workflow validation, R3 prototype and PSG diagnostic SKIPPED.
- AUD-005 is OWNER-RATIFIED; R2 is the sole independent oracle and R2-B remains derived with no full snapshot/replay parity claim.
- Current preliminary open findings: R2-RA-001 (primary replay/snapshot composition, HIGH pending independent confirmation) and R2-RA-006 (fixture model-version alignment, MEDIUM).

PRs #1600, #1601 and #1602 are superseded/closed; #1603 was closed for documentary inconsistency. Do not reopen or duplicate them.

## 3. Read the current authority sources first

1. `SUN-V2/PROJECT_INSTRUCTIONS.md`
2. `SUN-V2/README.md`
3. `SUN-V2/ROADMAP.md`
4. `SUN-V2/WORK_STATE.md`
5. `SUN-V2/docs/temporal-core/R0_CLOSEOUT.md`
6. `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` — v0.3.21 working baseline, NOT an approved gate.
7. `SUN-V2/docs/temporal-core/R2_REFERENCE_MODEL.md`
8. `SUN-V2/docs/temporal-core/R2_AUDIT_2026-12-07_CORRECTIONS.md`
9. `SUN-V2/docs/temporal-core/R2_TRACEABILITY.md`
10. `SUN-V2/verification/r2_reference/README.md`
11. `SUN-V2/verification/r2b_candidate/README.md`

Where documents conflict, follow the current governance authority in PROJECT_INSTRUCTIONS and the current README/WORK_STATE status; flag the conflict rather than silently resolving normative semantics.

## 4. Mandatory scope

Audit the R2 primary oracle as the sole independent reference:
- `SUN-V2/verification/r2_reference/`
- R2 tests, mutation inventory, runners, fixtures and vectors.
- Contract-to-test-to-mutation traceability T01–T15.
- All post-publication corrections in PR #1605 and the documentary synchronization in PR #1606.

Audit R2-B only as a derived candidate:
- `SUN-V2/verification/r2b_candidate/`
- Identify shared/byte-identical modules and copied assumptions.
- Never call it an independent oracle.
- Never transfer PASS, mutation, or CI results between R2 and R2-B.

## 5. AUD-005 — owner decision ratified; verify technical boundary

The owner explicitly ratified on 2026-12-08 that R2 is the sole independent oracle and R2-B remains a derived candidate excluded from full T11/T12 snapshot/replay differential equivalence. No snapshot/replay parity claim is permitted. A bounded common projection is allowed only for semantics represented in both models and paired fixtures with matching profile, model-version identifiers and causal cut. This ratification settles scope only; it does not approve R2 or resolve the primary T11/T12 composition finding.

Verify the candidate's actual represented fields and report all absent or reduced dimensions, including at least:
- ReplayLog, accepted entries, replay identity, digest, ROM/initial-state/contract identity;
- exact model-version alignment in paired fixtures (primary R2 snapshot fixtures use R1-0.3.21; R2-B snapshot fixtures use R1-0.3.18);
- consumed-input prefix, consumed effects and cursor-to-log binding;
- causal line identity, restore operation identity, RestoreRegistry, forks and token fencing;
- versioned component payloads and required-component composition;
- complete WAIT/TW cycle/sample/budget/next-sample state;
- IRQ IFF1/IFF2, EI delay, transition history, sample boundary and per-device acknowledge effects;
- phase relation/evidence provenance and pending microsteps;
- pending cancellation records and profile/revision-owned input contracts.

For every dimension distinguish:
- represented and comparable;
- represented only as a reduced/subset field;
- candidate-local only;
- absent / not comparable;
- unknown because evidence is insufficient.

Assess whether the proposed common projection is technically coherent. Verify that any field marked comparable is actually paired with identical profile and model-version identifiers; mere field presence is insufficient. Record the owner ratification as a scope decision. Do not claim snapshot/replay parity, close the independent finding, or change R2 gate governance.

## 6. Additional adversarial question — primary T11/T12 composition

Explicitly investigate whether the primary R2 model proves a single causal composition between replay execution and snapshot/restore.

Initial inspection concern to challenge, not assume:
- `replay_reference.py` models `ReplayState` with accepted inputs, applied IDs and virtual effects.
- `snapshot_reference.py` models `MachineState`, `ReplayLog`, `input_cursor`, consumed IDs/effects and restore lineage.
- `test_snapshot.py` constructs a `ReplayLog` directly for snapshot fixtures.
- `test_replay.py::test_replay_preserves_accepted_order_after_snapshot_restore` appears to replay an accepted `ReplayState` and compare its accepted/applied order; verify whether it actually calls snapshot capture/restore.
- Determine whether a tested, deterministic mapping binds the replay engine's accepted/applied state to the snapshot's ReplayLog/cursor/effect ledger and then resumes the same replay after restore.

Do not accept separate unit coverage as proof of cross-model composition. If no executable bridge/test exists, report the exact gap, contract clauses, a minimal counterexample and the smallest discriminating integration test.

## 7. Contract and invariant checklist

Review adversarially:
1. Deadline publication/cancellation/replacement, participant classes, owner progress, watermark/horizon precedence and atomic replacement.
2. Exact rational conversion, phase/remainder preservation, overflow boundaries and non-mutating errors.
3. Causal dependencies, simultaneous events, commutativity, profile-owned phase evidence and no insertion-order physical precedence.
4. Batch admission, retry identity, partial acceptance, ResourceLedger reservation/effect bijection and exactly-once effects.
5. Replay log immutability/digest/identity, cursor/prefix, pending versus committed effects and continuation after restore.
6. Restore idempotence, deterministic child-line derivation, forks, registry integrity, snapshot immutability and token fencing.
7. WAIT/TW source taxonomy, budget, samples, next sample, progress and UNKNOWN preservation.
8. IRQ/NMI/INT boundaries, IFF1/IFF2, EI delay, transitions, vector sample, acknowledge and per-device effects.
9. Deadline generations, stale event rejection, cancellation records, effect identity uniqueness and phase evidence.
10. Snapshot payload typing/versioning, profile revision, required component set, digest integrity and cross-component atomicity.
11. Determinism under permutations, repeated runs, hash seeds, filesystem state and test discovery order.
12. Mutation harness: exact target IDs, isolated target execution, expected assertion marker, survivor/error/skip classification, and runner failure handling.
13. Independence: copied/shared modules, shared helpers, fixture provenance and test-oracle coupling.
14. Governance and documentation consistency, including historical approvals that were superseded.

## 8. Evidence method and classifications

For each invariant trace:
`R1 working-baseline clause → R2 traceability row → implementation → discriminating test → mutation → exact CI artifact`.

Use these classifications:
- FACT
- OBSERVATION
- HYPOTHESIS / INFERENCE
- UNKNOWN

For each finding provide:
- unique ID and severity (BLOCKER / CRITICAL / HIGH / MEDIUM / LOW);
- classification and confidence;
- exact SHA, file path, line range and blob SHA;
- relevant contract clause and traceability row;
- concrete counterexample or reproducible command/input;
- actual versus expected behavior and state before/after rejection;
- why current tests/mutations do not detect it;
- minimal additional discriminating test;
- recommended correction (description only);
- residual uncertainty.

Do not treat Python unit tests as proof of physical SMS silicon behavior. Preserve hardware FACT/OBSERVATION/HYPOTHESIS/UNKNOWN distinctions.

## 9. Required report and disposition

Record:
- exact audit HEAD, base SHA, tree SHA, clean/dirty worktree;
- exact source blob SHAs and SHA-256 digests;
- CI run IDs, head SHAs, conclusions and SKIPPED jobs;
- tools/environment/reviewer identity and whether the review was genuinely independent.

Finish with:
- finding register and residual risk register;
- AUD-005 disposition: OWNER-RATIFIED scope exclusion; verify all remaining technical comparison boundaries;
- R2 T11/T12 composition disposition;
- gate recommendation: PASS FOR OWNER CLOSEOUT, BLOCKED, or NOT RUN.

A recommendation of PASS FOR OWNER CLOSEOUT is not approval. Do not change any gate status or implement corrections.

## 10. Output

Return the full report to the project owner first. Do not write files, commit, open PRs, or alter repository state as part of the independent review. Proposed fixes must be separate work items.
