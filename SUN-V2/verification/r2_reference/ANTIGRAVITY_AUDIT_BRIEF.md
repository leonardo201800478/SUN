# Independent reviewer — CHRONOS R2 cumulative candidate audit

## 1. Authority and review mode

Perform a fresh, read-only adversarial review. The reviewer must be independent of the candidate author/implementer. This is not a request to implement fixes.

- Do not modify files, create commits, approve a gate, merge PRs, or begin R3.
- If the selected reviewer/tool is unavailable, report NOT RUN. Do not present an internal self-review as independent.
- Return findings to the project owner first. Corrections require separate PRs.

## 2. Resolve the live audit target

The candidate is cumulative and stacked:

- PR #1617: base `main`, branch `fix/r2-retarget-approved-r1-v0322-mainline-20261208`.
- PR #1626: base is PR #1617's branch, head branch `fix/r2-restore-registry-provenance-20261208`.
- At the time this brief was prepared, #1617 HEAD was `c4c4c39405cdcbe1f8ade153013774d405bdacbf` and #1626 code HEAD was `6b143368ade5d9cbd94b73497b5ca0d51693fe04`.
- This brief is part of a documentation-only synchronization commit. **Immediately before review, fetch both PRs and record the live #1617 head SHA, #1626 head SHA, base SHA, merge-base and tree SHA. Audit the current #1626 head and the complete diff from `main`; stop if the live refs or exact-head CI cannot be established.**

The final review target is the live HEAD of PR #1626, not a cached SHA from this brief.

## 3. Current gate authority

- R0: APPROVED.
- R1 v0.3.22: **APPROVED / CLOSED**. Immutable normative object: commit `75259a747b1b23f9535c5680cd625a6f464c973b`, blob `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`. Independent PASS for R1-EXIT-01/02/03 and explicit owner approval on 08/12/2026 are recorded in Issue #1270 and `R1_V0_3_22_CLOSEOUT.md`.
- The R1 wrapper in PR #1617 has blob `581b36ea09945ea64d652d91f6aa8d1c40d0d64c`; compare it to the approved immutable blob and verify the only differences are status metadata and the inserted closeout record before §1. The normative body must remain identical.
- R2: **BLOCKED / NOT APPROVED** pending independent adversarial review, disposition of findings, formal closeout and explicit owner approval.
- AUD-005: OWNER-RATIFIED. R2 is the sole independent oracle; R2-B is derived and excluded from full T11/T12 snapshot/replay equivalence.
- R3–R5: NOT APPROVED. No production CHRONOS/V2 code before current R5 approval.

## 4. Exact-head CI evidence available before the documentation-only synchronization

- PR #1617 code/documentation HEAD `c4c4c39405cdcbe1f8ade153013774d405bdacbf`: CI #48177150417 SUCCESS — R2 425/425 in two deterministic runs, 0 failures/errors, 83/83 mutants KILLED, `first_divergence=null`, worktree CLEAN; P_d/H_d 62 tests; R2-B derived 411/411 and 26/26 mutants KILLED. Change-impact, documentation hygiene and quality/unit PASS. Rust, PowerShell, V1 isolation, R3, PSG and workflow validation SKIPPED.
- PR #1626 code HEAD `6b143368ade5d9cbd94b73497b5ca0d51693fe04`: CI #48182157412 SUCCESS — R2 427/427, 0 failures/errors, 85/85 mutants KILLED; P_d/H_d 62/62; R2-B derived 411/411 and 26/26 mutants KILLED. Change-impact, documentation hygiene and quality/unit PASS. Rust, PowerShell, V1 isolation, R3, PSG and workflow validation SKIPPED.
- These results apply only to their exact SHAs. Resolve the current PR #1626 head and require a successful run associated with that exact SHA. SKIPPED is never PASS.

## 5. Mandatory adversarial scope

Audit the cumulative primary R2 reference oracle, tests, fixtures, vectors, mutation definitions and runner across T01–T15. At minimum:

1. Exact rational conversion, monotonicity, phase/remainder, overflow and atomic errors.
2. Safe horizons, watermark, participant ownership, deadlines, publication/cancellation/replacement and lifecycle generations.
3. Causal dependencies, simultaneous events, commutativity, profile-owned phase evidence and no insertion-order physical precedence.
4. Atomic batch admission, retry identity, ResourceLedger reservation/effect partition and exactly-once effects.
5. Replay log immutability/digest/identity, accepted prefix, cursor, consumed IDs, effect ledger and continuation after restore.
6. Snapshot capture/restore atomicity, payload/version/profile revision, required components and cross-subsystem consistency.
7. WAIT/TW taxonomy, budgets, samples, progress and preservation of UNKNOWN.
8. IRQ/NMI/INT boundaries, IFF1/IFF2, EI delay, vector sampling, acknowledge and per-device effects.
9. Determinism across permutations, partitioning, seeds, test order, hash seeds and worktree state.
10. Mutation harness isolation, exact target IDs, assertion markers, failure/error/skip classification and process failure.

### R2-RA-007 / replay identity

Challenge the six-field `ReplayIdentity` binding (replay_id, ROM SHA-256, initial-state SHA-256, contract version, model version, profile revision) across admission, replay log, snapshot, restored machine and resumed replay. Try cross-replay snapshots with identical profile/events/progress/cursor but different identity fields. Verify atomic rejection and no fixture constants substituting for admission identity.

### R2-RA-008 / causal-line composition

Challenge source parent line, derived child line, sibling forks, admission-state rebinding, token fencing and replay continuation. Confirm the bridge rejects admission already rebound to sibling A when restoring sibling B.

### R2-RA-009 / RestoreRegistry continuity

Review `snapshot_reference.restore()` and `restore_replay_state_from_snapshot()` against R1 v0.3.22 §16.11.9. Verify explicit registry requirement, full registry validation, operation membership, unique operation IDs, derived child-line integrity, retry idempotence and atomic rejection. Challenge missing, stale, truncated, duplicated, fabricated or fork-inconsistent registries. Distinguish a caller-owned structural registry boundary from cryptographic authentication; the candidate does not claim the latter.

### AUD-005 / R2-B boundary

R2-B is derived, not independent. Verify no full snapshot/replay parity is claimed. Its historical R1-0.3.18 fixtures are not paired with the primary R1-0.3.22 fixtures; compare only semantically common fields with matched profile, model version and causal cut.

## 6. Evidence and finding format

Trace each invariant:
`R1 v0.3.22 clause → R2 traceability row → implementation → discriminating test → mutation → exact-head CI`.

Classify every statement as FACT, OBSERVATION, HYPOTHESIS/INFERENCE or UNKNOWN. Each finding must include:
- ID, severity (BLOCKER/CRITICAL/HIGH/MEDIUM/LOW), confidence and classification;
- exact audited SHA, file path, line range and blob SHA;
- relevant R1 clause and traceability row;
- reproducible counterexample, expected/actual behavior and state before/after;
- why current tests/mutations miss it;
- smallest discriminating regression and recommended disposition;
- residual uncertainty.

Record reviewer identity, tools, environment, base/merge-base/tree SHAs, worktree status, source blob SHAs and SHA-256 digests. Do not infer physical SMS silicon behavior from Python tests.

## 7. Required conclusion

Return the full report to the owner. Disposition must be one of:
- **PASS FOR OWNER CLOSEOUT**
- **BLOCKED**
- **NOT RUN**

A PASS FOR OWNER CLOSEOUT is only a recommendation. It does not approve R2. The owner must still dispose all findings, publish formal closeout and explicitly approve Gate R2.