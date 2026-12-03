# CHRONOS R2-B — isolated candidate reference model

**Status:** experimental candidate; non-normative; not approved.  
**Baseline oracle copied from main:** `92b4359bf08056cfbc9e4a124e307f6cef628dc3`.  
**Candidate source:** PR #1421, with cumulative dispatch/replay/restore increments through #1446.  
**Normative authority:** R1 v0.3.18 and R2 remain approved and untouched. R3 remains CLOSED — NO CANDIDATE SELECTED. R1 v0.3.19/R2-B is NOT APPROVED.

This directory is a self-contained copy of the approved R2 reference suite, overlaid only with the R2-B candidate modules and tests. It does not modify `SUN-V2/verification/r2_reference/`. The copied snapshot files include the current mainline state (including the already merged #1474 work); the old #1444 snapshot branch is not treated as a source of authority.

## Run on Windows

From the repository root:

```powershell
Set-Location SUN-V2/verification/r2b_candidate
$env:PYTHONHASHSEED = "0"
python run_reference_tests.py
```

The runner performs unittest discovery and the candidate mutation suite, and checks the repository worktree. Record the exact HEAD, test counts, mutation results, artifact digest and environment. Historical CI results from #1421–#1446 do not validate this isolated copy.

## Candidate scope

- profile-owned phase relation and evidence binding;
- strict deadline admission and candidate `deadline_replace` semantics;
- dispatch lifecycle, parent/child provenance and replay validation;
- restore epoch fencing, terminal token consumption and snapshot/restore checks;
- targeted mutation tests.

## Explicit limits

This is a Python reference candidate, not production CHRONOS and not proof of SMS physical phase ordering. Synthetic profile relations do not establish hardware facts. No R3 candidate is selected; this model remains research-only unless a formal decision reopens that gate. No Rust production implementation is authorized by this directory.
