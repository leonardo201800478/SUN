# Controlled mutation experiment — ResourceExhausted atomicity

**Date:** 11/12/2026  
**Purpose:** verify that the existing P-A/R2 regression detects persistent mutation of the caller-owned book before `ResourceExhausted` is returned.  
**Scope:** disposable Python R3 prototype only; no R1, R2, Rust or production code.

## Mutant

On branch `experiment/r3-resource-exhausted-mutant-20261211`, commit `77b8e4a044424ca1f03cbf7fcdab4cc4259115c1`, the `schedule_microstep` exhaustion branch was deliberately changed to execute:

```python
object.__setattr__(book, "watermark_common", Fraction(at_common))
```

immediately before returning `ADeadlineCode.RESOURCE_EXHAUSTED`. This is an intentionally invalid mutation of the input object's canonical state.

## Result

- CI run [#48864924040](https://github.com/leonardo201800478/SUN/actions/runs/48864924040), workflow job `CHRONOS R3 disposable prototype tests (Windows)`, ran the complete R3 unittest suite on Windows Server 2025 x64 / Python 3.14.10.
- Validation artifact: [chronos-r4-validation-windows.zip](https://github.com/leonardo201800478/SUN/actions/runs/48864924040/artifacts/16564299790), SHA-256 `b4ff7a022ef4de434dbb8b6ba69248b77643650fc141e7a57aab38a3bd1862b8`.
- `complete_r3_unittest_suite = FAIL`, with **2 failures and 0 errors**. The primary discriminating failure was `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2` at `self.compare(actual, expected)`, where `canonical_book` detected `watermark_common = Fraction(10, 1)` in the mutated P-A result versus `None` in the independent R2 result.
- The downstream P-D/P-A comparison also detected the changed P-A canonical projection. It is not counted as a separate independent R2 mutation check.
- This is positive evidence that the P-A/R2 test kills this specific persistent-state mutation. It does not prove all possible mutation classes or establish hardware/production semantics.

## Restoration and control

The original `schedule_microstep` source block was restored in commit `a68525924df2e6cdb89c3b126e61b6de36c500ee`. A clean-control run on the restored source is required before closing the experiment. The experiment branch/PR must not be merged; its purpose is test evidence only.

## Disposition

The specific mutation is **KILLED** by the named P-A/R2 test. F-03 may be closed for this mutation class only after the restored-source control run passes on its exact SHA. R3 remains HOLD / NOT APPROVED; no gate transition follows from this experiment.
