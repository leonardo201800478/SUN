# CHRONOS R2-B — isolated candidate reference model

**Status:** experimental candidate; non-normative; not approved.
**Baseline oracle copied from main:** `92b4359bf08056cfbc9e4a124e307f6cef628dc3`.
**Candidate source:** PR #1421, with cumulative dispatch/replay/restore increments through #1446.
**Governance authority:** R1 v0.3.22 is the approved current contractual baseline in `SUN-V2/docs/temporal-core/R1_V0_3_22_CLOSEOUT.md`. R2 is BLOCKED / NOT APPROVED pending formal closeout and explicit R2 gate approval. AUD-005 scope was owner-ratified on 2026-12-08: R2 is the sole independent oracle; R2-B remains derived and is excluded from full snapshot/replay differential equivalence. R2-B remains an experimental, non-normative derived candidate; passing tests do not establish equivalence with R2. R3–R5 are NOT APPROVED. The R2-B snapshot lineage remains historical/derived and does not alter the current R1 authority.

This directory is a self-contained snapshot of the R2 reference test suite, overlaid only with the R2-B candidate modules and tests. It is not an approved oracle and does not modify `SUN-V2/verification/r2_reference/`. The copied snapshot files include the mainline state at the recorded baseline; the old #1444 snapshot branch is not treated as a source of authority. Passing R2-B tests does not establish full semantic equivalence or promote the R2-B gate.

## Run on Windows

From the repository root:

```powershell
Set-Location SUN-V2/verification/r2b_candidate
$env:PYTHONHASHSEED = "0"
python run_reference_tests.py
```

The runner performs unittest discovery and the candidate mutation suite, and checks the repository worktree. Record the exact HEAD, test counts, mutation results, artifact digest and environment. Historical CI results from #1421–#1446 do not validate this isolated copy.

## Independent audit scope boundary — 2026-12-07

The Manus audit confirmed that this directory is **not an independent second oracle equivalent to `r2_reference`**. It is a derived candidate snapshot. The audit reported byte-identical shared modules `causal_reference.py`, `host_reference.py`, `irq_reference.py`, `microstep_reference.py`, `transaction_reference.py`, `wait_reference.py`, `z80_bridge_boundary_model.py` and vectors. Use it only for explicitly delimited differential experiments; do not transfer PASS/CI results between the two trees.

**Snapshot/replay limitation:** R2-B's reduced cursor state is not a complete R1 snapshot/replay representation. It does not carry the complete `ReplayLog` and replay entries needed to claim equivalence for R1 §§11 and 16.10–16.11. Its snapshot tests establish only candidate-local round-trip behavior. AUD-005 is therefore OWNER-RATIFIED as NOT COMPARABLE for full T11/T12 differential equivalence, not a failure of the primary R2 oracle.

The old `docs/R1_TEMPORAL_CONTRACTS_v0.3.19_CANDIDATE.md` is retained only as historical provenance. The copied R2-B lineage is derived from older R1 v0.3.18 material and is not the current authority. The current approved contractual baseline is R1 v0.3.22 in `SUN-V2/docs/temporal-core/R1_V0_3_22_CLOSEOUT.md`; R2-B does not claim equivalence to that baseline or to the primary R2 oracle.

## Candidate scope

- profile-owned phase relation and evidence binding;
- strict deadline admission and candidate `deadline_replace` semantics;
- dispatch lifecycle, parent/child provenance and replay validation;
- restore epoch fencing, terminal token consumption and snapshot/restore checks;
- targeted mutation tests.

## Explicit limits

This is a Python reference candidate, not production CHRONOS and not proof of SMS physical phase ordering. Synthetic profile relations do not establish hardware facts. No R3 candidate is selected; this model remains research-only unless a formal decision reopens that gate. No Rust production implementation is authorized by this directory.
