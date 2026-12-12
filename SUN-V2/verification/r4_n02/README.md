# R4-N02 — independent A(E) / local-boundary composition model

**Status:** disposable verification model; not a production implementation and not an architecture selection.

## Purpose

Exercise the composition of two distinct temporal rules without conflating them:

1. **Global admission:** compute the complete (A(E)=\max(W, progress_1, \ldots, progress_n)) from the declared participant set using exact rational clock conversions.
2. **Local operation cancellation:** only after global admission succeeds, compare cancellation time (C) with operation-specific irreversibility boundary (B).

The model uses exact integers and `fractions.Fraction`; it never uses floating point as time truth. A missing participant blocks the frontier rather than returning a partial maximum. Invalid/non-positive clock conversions are classified separately. The R2 differential adapter supplies a synthetic horizon only to satisfy the R2 state validator; that horizon is not included in A(E).

## Local boundary semantics represented

Each SAMPLE or COMMIT marker declares one of:

- `KNOWN_NONE`: evidence establishes that this effect has no irreversible boundary.
- `DECLARED`: exactly one operation-specific boundary is supplied.
- `UNKNOWN`: boundary evidence is insufficient; an already-applied effect with UNKNOWN boundary blocks cancellation.

For a declared boundary:

- (C < B): cancellation may be accepted if all markers at/before (C) are resolved; applied SAMPLE/COMMIT prefix is preserved.
- (C = B): BLOCKED while the boundary is unresolved; no insertion-order precedence is invented.
- (C > B): LateInput even if a delayed dispatcher has not yet applied the boundary.
- Boundary coincident with its SAMPLE/COMMIT is applied atomically in one state transition; the intermediate state is rejected by snapshot validation.

Global admission has precedence: (C \le A(E)) is LateInput before local boundary/lifecycle classification. An incomplete or indeterminate A(E) leaves the local operation unchanged.

## Differential and deterministic tests

`test_model.py` implements the A(E) calculation independently and compares its results with the approved R2 reference function `_cancellation_admission_frontier`. R2 is imported only by the tests as a differential oracle; `model.py` has no R2 or R3 runtime dependency.

The suite also covers participant-order permutations, exact rational conversion, missing participants, invalid conversion, watermark disagreement, cancellation before/at/after a local boundary, reversible COMMIT prefix preservation, UNKNOWN boundary blocking, coincident SAMPLE/COMMIT boundaries, unordered same-instant peers, same-marker idempotent retry and candidate-local snapshot/restore invariants. Cancellation request identity/deduplication is deliberately outside this model.

## Run

From the repository root:

```powershell
python -m unittest discover -s SUN-V2/verification/r4_n02 -p "test_*.py" -v
```

## Evidence limits

All times and devices in this package are synthetic fixtures. Passing tests establish only abstract contract consistency and differential agreement for the named A(E) cases. They do not establish SMS1 NTSC/PAL hardware boundaries, VDP/PSG/mapper timing, INT acknowledge behavior, physical reversibility, or production performance. UNKNOWN is never promoted to KNOWN_NONE. The package is isolated from production CHRONOS/V2 and does not alter R1/R2.
