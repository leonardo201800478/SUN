# Independent reviewer — CHRONOS R2 final adversarial audit brief

## 1. Purpose and review authority

Perform a fresh, read-only, independent adversarial audit of the R2 primary reference model and its verification harness at the exact candidate HEAD of PR #1617.

**Exact target to review:**
- Repository: `leonardo201800478/SUN`.
- PR: #1617, base `main`.
- Branch: `fix/r2-retarget-approved-r1-v0322-mainline-20261208`.
- Candidate HEAD: **the live `head.sha` returned by GitHub for PR #1617 at review time**. Do not use a cached SHA from this brief; record the exact live SHA and verify that the CI run being reviewed belongs to that same SHA.
- The candidate is not merged. Verify the live HEAD before review and stop if it differs.

The preferred independent reviewer is Codex. If Codex is unavailable, record the actual reviewer/tool and do not describe a substitute as a Codex review. The reviewer must be independent of the author who prepared the candidate.

This is a **review-only task**. Do not modify repository files, generate commits, repair findings, approve a gate, or begin R3/R4/R5 work. Return findings and reproducible evidence only. Any correction must be handled in a separate, explicitly authorized PR.

**Current governance is not negotiable by this brief:**
- R0: APPROVED.
- R1: v0.3.22 is **APPROVED / CLOSED** on normative blob `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`, commit `75259a747b1b23f9535c5680cd625a6f464c973b`; independent review PASS on R1-EXIT-01/02/03 and explicit owner approval on 08/12/2026.
- R2: **BLOCKED / NOT APPROVED** pending independent adversarial review of the exact candidate, formal closeout and explicit R2 gate approval. AUD-005 is OWNER-RATIFIED: R2 is the sole independent oracle; R2-B is derived and excluded from full snapshot/replay differential equivalence.
- R3, R4 and R5: NOT APPROVED.
- No production CHRONOS/V2 code before current R5 approval.

## 2. Resolve the exact audit target

Immediately before review:
1. Fetch PR #1617 and record its live `head.sha`. This is the only authoritative target SHA; the branch may advance as documentation is reconciled.
2. Confirm base branch `main`, base SHA and merge-base; do not audit a stale local checkout.
3. Check out that exact commit in read-only mode.
4. Record branch, `git status --short`, parent/base SHA and tree SHA.
5. Record blob SHAs and SHA-256 digests for the replay oracle, snapshot oracle, bridge, tests, runner and mutation definitions.
6. Confirm the PR has not been merged or advanced. If the SHA changed, stop and request an updated brief.

**Current candidate evidence:**
- CI #48166354653 SUCCESS on predecessor SHA `8e07cb21ca33ff6a0a61d310e02e017f309e8b9f`, before the addition of `profile_revision` to `ReplayIdentity`: R2 421/421 tests, 72/72 mutants KILLED; R2-B 411/411 tests, 26/26 mutants KILLED; failures/errors 0; change-impact and quality/unit PASS.
- Code candidate SHA `9cde969727a0944640eb8025d4eed46b89271f5e` includes the six-field ReplayIdentity binding (including profile_revision); exact CI #48169053753 is SUCCESS on this SHA: R2 423/423, 81/81 mutants KILLED, P_d/H_d PASS; derived R2-B 411/411 and 26/26. Rust workspace, PowerShell, V1 isolation, R3, PSG and workflow validation were SKIPPED. Do not transfer these results to later SHAs. Independent review remains mandatory.
- **Additional mandatory challenge R2-RA-008:** ReplayState has no causal_line_id, while MachineState does and restore creates sibling child lines. Challenge whether restore_replay_state_from_snapshot can associate admission state with the wrong causal line. Execute the sibling-restore counterexample; either prove the association is legitimate and normatively bounded or require a line-origin check and explicit rebind. See Issue #1624.
- Prior retarget candidate `aadb69d53c45b8f1bd2f126722bb64302bb2f33e`, CI #48125613048 SUCCESS: R2 419/419, 72/72 mutants; R2-B 411/411, 26/26. This is historical evidence for that exact SHA only.
- R2-B remains derived, not an independent oracle, and is not claimed equivalent for full snapshot/replay under AUD-005.

Historical PRs #1600–#1603 are superseded/closed. PR #1622 is closed as superseded by the changes advanced into PR #1617. Do not reopen or duplicate them.

## 3. Read the current authority sources first

1. `SUN-V2/PROJECT_INSTRUCTIONS.md`
2. `SUN-V2/README.md`
3. `SUN-V2/ROADMAP.md`
4. `SUN-V2/WORK_STATE.md`
5. `SUN-V2/docs/temporal-core/R0_CLOSEOUT.md`
6. `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` — normative v0.3.22, Gate R1 APPROVED / CLOSED.
7. `SUN-V2/docs/temporal-core/R1_V0_3_22_CLOSEOUT.md`
8. `SUN-V2/docs/temporal-core/R2_REFERENCE_MODEL.md`
9. `SUN-V2/docs/temporal-core/R2_TRACEABILITY.md`
10. `SUN-V2/docs/temporal-core/R2_RA_001_006_RESOLUTION_2026-12-08.md`
11. `SUN-V2/docs/temporal-core/R2_RA_007_REPLAY_IDENTITY_BINDING_2026-12-08.md`
12. `SUN-V2/verification/r2_reference/README.md`
13. `SUN-V2/verification/r2b_candidate/README.md`

Where documents conflict, follow the current authority in PROJECT_INSTRUCTIONS and current WORK_STATE; flag any conflict rather than silently resolving normative semantics.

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

The owner explicitly ratified on 2026-12-08 that R2 is the sole independent oracle and R2-B remains a derived candidate excluded from full T11/T12 snapshot/replay differential equivalence. No snapshot/replay parity claim is permitted. A bounded common projection is allowed only for semantics represented in both models and paired fixtures with matching profile, model-version identifiers and causal cut.

The current primary R2 candidate is retargeted to R1 v0.3.22. R2-B preserves its historical copied baseline R1 v0.3.18. These fixtures are **not** a paired full-equivalence comparison. Verify and report this boundary without rewriting versions or claiming parity.

For the primary model, independently inspect whether identity binding is complete across the admission state, replay log, snapshot artifact, restored machine and resumed replay. At minimum challenge:
- replay_id;
- ROM SHA-256 and initial-state SHA-256;
- profile and profile revision;
- contract version and model version;
- replay-log identity/digest and accepted-input prefix;
- input cursor, consumed IDs and effect ledger;
- causal line identity, parent/child lineage, restore operation identity, registry, forks and token fencing;
- versioned component payloads and required-component composition;
- pending WAIT/TW, IRQ/NMI, deadlines and transactions.

For every dimension distinguish represented/comparable, reduced/subset, candidate-local, absent/not comparable, or UNKNOWN. AUD-005 settles scope only; it does not approve R2 or close the independent audit.

## 6. Additional adversarial question — primary T11/T12 replay identity

The original T11/T12 composition from PR #1610 now has a concrete bridge from replay admission through snapshot capture/restore and suffix resume. PR #1617 adds an identity-binding correction candidate after an internal adversarial observation.

**Challenge the correction; do not assume it is sufficient:**
- `ReplayState` now carries `ReplayIdentity` with six fields: replay_id, ROM SHA-256, initial-state SHA-256, contract version, model version and profile revision.
- `restore_replay_state_from_snapshot` requires the identity and compares all six fields against the restored `MachineState`.
- `snapshot_reference.restore()` now rejects a different replay_id between active machine and snapshot; its existing profile revision check must remain effective.
- `test_restore_rejects_active_machine_with_different_replay_id` tests the restore boundary.
- `test_restore_bridge_rejects_foreign_admission_identity` tests each of the six identity fields.

Required independent challenges:
1. Reproduce the original counterexample against the parent/pre-correction SHA and verify that the exact new tests discriminate it.
2. Verify missing, malformed, non-hex, empty and mismatched identity values fail atomically without changing active state.
3. Verify identity values are tied to the same ReplayLog and its digest, accepted prefix, cursor and consumed effect ledger; no fixture constants may silently substitute for admission identity.
4. Challenge whether `causal_line_id` or another lineage dimension must also be carried or compared by the bridge, versus being fully enforced by snapshot restore/registry contracts.
5. Verify profile revision, profile-owned input contracts and model/contract versions remain aligned across admission, snapshot and restore.
6. Check replay resume after a successful restore and ensure no duplicate or missing inputs/effects.
7. Check R2-B only against its permitted candidate-local invariants; do not assert full T11/T12 parity.

Do not accept separate unit coverage as proof of full composition. If a gap remains, provide a minimal counterexample, exact contract clause, before/after state and the smallest discriminating test.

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
- exact live audit HEAD from PR #1617, base SHA, tree SHA and clean/dirty worktree;
- exact source blob SHAs and SHA-256 digests;
- CI #48167125396 status/conclusion for the exact target, plus any jobs marked SKIPPED;
- predecessor CI #48166354653 only as historical evidence for SHA `8e07cb21ca33ff6a0a61d310e02e017f309e8b9f`;
- tools/environment/reviewer identity and whether the review was genuinely independent.

Finish with:
- finding register and residual risk register;
- R2-RA-007 disposition: CONFIRMED, REFUTED, or PARTIALLY RESOLVED, with evidence;
- AUD-005 disposition: OWNER-RATIFIED scope exclusion; verify all remaining technical comparison boundaries;
- R2 T11/T12 composition disposition;
- gate recommendation: PASS FOR OWNER CLOSEOUT, BLOCKED, or NOT RUN.

A recommendation of PASS FOR OWNER CLOSEOUT is not approval. Do not change any gate status or implement corrections.

## 10. Output

Return the full report to the project owner first. Do not write files, commit, open PRs, or alter repository state as part of the independent review. Proposed fixes must be separate work items.
