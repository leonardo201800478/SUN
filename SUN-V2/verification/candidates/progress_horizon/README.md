# P_d / H_d — candidate reference model

**Status:** experimental, non-normative, not approved.  
**Origin:** historical PR #1411, HEAD `022b6ffa564dbedb5d7012bc6e9946439bc8783f`.  
**Baseline:** main `42e334497dd2869df38d9acf9c37a610c0937736`.

This directory isolates the Python candidate from the approved R2 oracle. It is not imported by production CHRONOS and does not modify `verification/r2_reference/`.

## Run

From the repository root:

```powershell
python -m unittest discover -s SUN-V2/verification/candidates/progress_horizon -p "test_*.py" -v
```

## Limits

The model covers logical serialization only. It does not prove physical stop boundaries, real concurrent execution, grant quantum, global watermark closure, SMS device dependencies, runtime representation, or production performance. The test count from the historical PR is not a result for this refreshed branch; rerun the command and record its output against the new HEAD.

No gate is promoted. R3 remains CLOSED — NO CANDIDATE SELECTED; this model is retained as an isolated research candidate pending explicit review.
