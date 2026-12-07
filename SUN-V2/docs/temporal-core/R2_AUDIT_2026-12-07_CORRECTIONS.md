# SUN V2 — R2 audit corrections and documentary reconciliation

**Date:** 07/12/2026
**Scope:** R2-AUD-001 through R2-AUD-008
**Baseline main:** `f93bc169df561835a94e9eeb1a2e1cab1909aa0f`
**R1 authority:** v0.3.21, approved; unchanged by this activity
**Gate:** R2 remains `BLOCKED / NOT APPROVED`

## 1. Baseline and evidence boundary

The current `main` HEAD at the start of this activity is `f93bc169df561835a94e9eeb1a2e1cab1909aa0f`. PR #1580 published the R2 reference candidate at merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`. CI #47833816043 is SUCCESS on that executable predecessor: R2 378/378 tests and 57/57 mutants KILLED; R2-B 401/401 tests and 23/23 mutants KILLED; P_d/H_d PASS. PR #1581/documentation synchronization followed the executable publication. The CI result is not reattributed to code changes in the later documentation commit.

The new correction PRs below are separate candidate branches based on `f93bc...`. Their CI results must be evaluated against each exact head SHA. No result is transferred between branches or commits. No PR has been merged as part of this activity.

## 2. R1 blob/commit reconciliation

| Item | Identifier | Meaning |
|---|---|---|
| R1 approval commit | `8315d78acb2105be9b02a005d5a2eebb12e2b81a` | Commit/Squash merge SHA for PR #1572 |
| R1 approved content | `052187cb417d51fd9c3a3b91541a66621f19156e` | Git blob SHA for the normative R1 v0.3.21 content at approval |
| Administrative update | PR #1573, merge SHA `876558c061eeec387a75facb153035f265619b98` | Governance/status synchronization after approval |
| Current R1 file on baseline main | `090f9b271f36e59933e645f7c16d1c30862bf64a` | Current Git blob SHA, not a commit SHA |

A content comparison between the approved blob `052187...` at commit `8315d78...` and the current blob `090f9...` shows changes limited to governance/administrative statements: current approval status, version description, historical status and the approval record. No normative contract clause changed in that comparison. Therefore:

- `052187...` identifies the approved normative content at the R1 approval point.
- `090f9...` identifies the current administrative revision of the same approved R1 v0.3.21 document.
- The values are Git blob SHAs, not commit SHAs and not SHA-256 content checksums.
- R1 v0.3.21 remains immutable for this correction activity. No R1 clause is changed to accommodate the R2 implementation.

## 3. R2-AUD correction PRs

All correction PRs are Draft and must remain unmerged until their exact CI, review and evidence are checked. PR #1587 has CI SUCCESS (#47844329252). PRs #1582 and #1585 have functional test suites PASS but their mutation campaigns are BLOCKED by the pre-existing global-discovery runner; this is the exact issue addressed by #1587. The latest #1583/#1586 runs are in progress; #1584 has a corrected head and is awaiting its new run. These supersede earlier failures only when they complete.

| Finding | PR | Candidate head at recording | Scope | Current disposition |
|---|---:|---|---|---|
| R2-AUD-001 | [#1582](https://github.com/leonardo201800478/SUN/pull/1582) | `66d5be4162b934e946a50c6ea7f24e0e16847d94` | Deadline generation and descriptor precedence before temporal/resource classification | FIX IMPLEMENTED — tests 381/381 PASS; mutation BLOCKED by non-isolated runner, awaiting #1587 |
| R2-AUD-002 | [#1583](https://github.com/leonardo201800478/SUN/pull/1583) | `aaad4408eabc4816061598716abc6ada4d8bad6e` | Replay batch structure, resource ledger/capacity preflight, atomic reservation publication | FIX IMPLEMENTED — CI re-run pending on the corrected head |
| R2-AUD-003 | [#1584](https://github.com/leonardo201800478/SUN/pull/1584) | `45f93a8b320099e1c76549d8481edf38636781ee` | Horizon/progress/watermark invariants and pending accepted inputs | FIX IMPLEMENTED — CI queued for the corrected head |
| R2-AUD-004 | [#1585](https://github.com/leonardo201800478/SUN/pull/1585) | `cae101c3515a40a407fb2668b298eacf77226c7d` | Publication/cancellation participant taxonomy and parity | FIX IMPLEMENTED — tests 379/379 PASS; mutation BLOCKED by non-isolated runner, awaiting #1587 |
| R2-AUD-005/006 | [#1586](https://github.com/leonardo201800478/SUN/pull/1586) | `65ea82781ad5cd5db7123dd2715e50301b881711` | Snapshot cross-ledger invariants, capture/restore precedence and phase-order domain | FIX IMPLEMENTED — CI #47846945224 IN PROGRESS |
| R2-AUD-007 | [#1587](https://github.com/leonardo201800478/SUN/pull/1587) | `2811da5392fefbd4487e851ab6b2ba50b51dcddb` | R2/R2-B mutation target isolation, exit-code authority and bounded timeout | FIX IMPLEMENTED — CI #47844329252 SUCCESS |
| R2-AUD-008 | This documentation PR | pending | Reconcile status, history, R1 hashes, scope and evidence links | IN PROGRESS |

The recorded heads above are snapshots taken while the branches were being updated. If a branch advances, its latest GitHub head and CI run supersede the value in this table; update this record rather than transferring results.

### Required acceptance evidence per PR

- Reproduce the original counterexample on the branch base or retain a clear explanation where the base already contains a partial mitigation.
- Run the directed regression and the full owning R2/R2-B test runner.
- Run mutation tests; every new mutator must be KILLED by its declared target and exact discriminating assertion.
- Confirm no unrelated test can kill a mutant, no false PASS/KILLED, and process exit code/timeout are respected.
- Verify atomicity by comparing state, ledgers, cursor, watermark, horizons, registry and effects before/after rejection.
- Record exact SHA, Python/OS versions, test totals, mutation totals, report hashes and CI run.
- Keep R1 and production CHRONOS/V2 unchanged.

## 4. Architectural and governance boundaries

- `r2_reference/` remains the primary R1 reference oracle, subject to audit and formal R2 approval.
- `r2b_candidate/` remains experimental/differential; green tests do not make it an equivalent independent oracle.
- Shared modules are shared evidence, not proof of oracle independence. Divergent modules require explicit semantic comparison.
- Synthetic phase metadata is not physical timing evidence. No negative/positive `phase_order` range is invented where R1 does not define one.
- R2-B lifecycle-only behavior, candidate-local claim behavior, unrepresented Failed state and any non-comparable paths remain explicitly bounded; do not claim full equivalence from selected fixtures.
- R3 remains blocked. R4 and R5 remain not approved.
- No production CHRONOS/V2 code is authorized before R5.

## 5. Next sequence

1. Wait for and inspect CI on the latest head of PRs #1582–#1587.
2. Correct failures in their owning branches; rerun the complete applicable suites and mutation campaigns.
3. Review the diffs adversarially, especially cross-ledger snapshot invariants and the mutation runner's target/exit-code/timeout handling.
4. Merge only after explicit authorization and normal review/check requirements.
5. Reconcile the final merged SHA and all reports in `WORK_STATE.md`, `ROADMAP.md`, `README.md`, `PROJECT_INSTRUCTIONS.md`, R2 model, traceability and audit records.
6. Generate a new Antigravity brief from the final merged SHA and submit the independent audit.
7. Keep R2 BLOCKED until the independent report, formal closeout and explicit owner approval.

**Current recommendation:** `BLOCKED`. The correction candidates are not yet CI-verified and R2 is not approved.


## 6. CI dependency and current disposition (07/12/2026)

- PR #1587 is CI SUCCESS on head `2811da5392fefbd4487e851ab6b2ba50b51dcddb`, run #47844329252: R2 381 tests PASS + mutation PASS; R2-B 403 tests PASS + mutation PASS. It covers target isolation, nonzero exit-code authority and timeout classification.
- PR #1582 head `66d5be4162b934e946a50c6ea7f24e0e16847d94`: R2 functional suite 381/381 PASS; mutation campaign BLOCKED because the branch still uses the global-discovery runner from main. Its new target mutant must be rerun after #1587 is integrated/rebased.
- PR #1585 head `cae101c3515a40a407fb2668b298eacf77226c7d`: R2 functional suite 379/379 PASS; mutation campaign BLOCKED for the same runner-isolation dependency.
- PR #1583 head `b274395a696fd682fce10085738a03c48519f209`: CI #47846131782 IN PROGRESS.
- PR #1584 head `45f93a8b320099e1c76549d8481edf38636781ee`: R2 functional suite 383/383 PASS. The corrected fixtures match the maximum participant progress and actual target frontier, and isolate the non-prefix applied-ledger invariant from the new watermark invariant. Mutation campaign BLOCKED by the global-discovery runner; rerun after #1587 integration.
- PR #1586 head `abe1342520ff8954b7b23db8961f14282a6dbb8e`: CI #47847724480 IN PROGRESS. The snapshot model has no `DeadlineState.CANCEL_PENDING`; the correction validates a pending cancellation record against a `Scheduled` deadline and rejects terminal/orphan references without inventing an enum state. Missing required component payload remains `UNSUPPORTED` only after other structural invariants pass.

Snapshot-model boundary: `DeadlineState` has no `CANCEL_PENDING` member. A pending cancellation is represented by a separate `CancellationRecord` referencing a `Scheduled` deadline. The correction validates uniqueness, owner/generation, temporal watermark and target lifecycle without inventing a new snapshot enum state.

These results do not approve R2. A blocked mutation campaign is not a PASS; the runner prerequisite must be integrated and all affected campaigns rerun on exact candidate SHAs. No PR has been merged.
