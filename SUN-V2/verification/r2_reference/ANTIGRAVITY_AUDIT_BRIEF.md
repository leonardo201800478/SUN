> **NOTICE — 07/12/2026:** This brief predates the final integration of AUD-001, AUD-003, AUD-004, AUD-005/006 and AUD-007, and the completed AUD-002 correction in PR #1583 (397/397 tests and 58/58 mutants PASS). Do not treat it as the final re-audit package. A replacement brief must be generated from the exact final merged SHA after all AUD-001–007 corrections are integrated; documentary reconciliation PR #1588 is merged at `516d5c8737d3d03a1ff2aebd08647698d3785183`. R2 remains BLOCKED / NOT APPROVED.

# Antigravity — R2 independent code audit brief

## Purpose and authority

Perform an independent, adversarial audit of the CHRONOS R2 reference model and its verification harness after this candidate is published on `main`.

This is a **review-only task**. Do not modify files, generate commits, refactor, repair findings, approve a gate, or begin R3/R4/R5 work. Produce findings and evidence only. Any proposed correction requires a separate, explicitly authorized PR.

R2 remains **BLOCKED / NOT APPROVED** until the independent review is complete, the closeout is recorded, and the project owner explicitly approves the gate. Passing tests or mutation scores do not themselves approve R2.

No production CHRONOS/V2 code is authorized before R5. The files in this directory are an independent reference model and tests, not runtime implementation.

## Read these sources first

1. `SUN-V2/PROJECT_INSTRUCTIONS.md`
2. `SUN-V2/README.md`
3. `SUN-V2/ROADMAP.md`
4. `SUN-V2/WORK_STATE.md`
5. `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` — approved R1 v0.3.21 contract; distinguish approved text from drafts/addenda.
6. `SUN-V2/docs/temporal-core/R2_REFERENCE_MODEL.md`
7. `SUN-V2/docs/temporal-core/R2_TRACEABILITY.md`
8. `SUN-V2/docs/temporal-core/S1_R2_V0_3_21_REVALIDATION_AUDIT.md`

If a source is missing or its approval status is ambiguous, report that as a blocker. Do not silently infer normative behavior from older snapshots or from another emulator.

## Audit scope

Review every changed file in the R2 publication PR and the relevant surrounding implementation. At minimum inspect:

- `SUN-V2/verification/r2_reference/`
- `SUN-V2/verification/r2b_candidate/`
- the R2 model, traceability, audit report, roadmap and work-state changes.

Check the following contracts against approved R1 v0.3.21:

1. Deadline admission, owner progress, participant completeness, watermark/horizon closure, and strict boundary behavior.
2. Exact rational clock conversion, preserved remainder/phase, invalid conversions and non-mutating rejection.
3. Causal dependencies, simultaneous events, commutativity, explicit ordering, and the prohibition on insertion-order physical precedence.
4. Atomic `accept_batch()`, retry/idempotence, partial acceptance, and exactly-once effect accounting.
5. Replay log immutability, digest, identity binding (ROM, initial state, profile, contract), cursor/prefix consistency, and committed/pending effects.
6. Restore operation identity, deterministic causal child-line derivation, retry, forks, registry integrity, and token fencing.
7. WAIT/TW typing, budgets, sample progression, pending state, and preservation of UNKNOWN.
8. IRQ/NMI observation boundaries, IFF1/IFF2, EI delay, transitions, acknowledge state/vector, and per-device effects.
9. Deadline ownership/effect/commutativity/phase evidence/microstep, generations, cancellation, and stale-event rejection.
10. Opaque/versioned snapshot payloads, profile revision, SHA-256 integrity, active-machine identity, and cross-subsystem restore rejection without mutation.
11. ResourceLedger exact correspondence with pending and committed effects; reject missing, orphaned, duplicated, or mismatched reservations atomically.
12. Input/replay ordering: unique increasing logical order for non-commutative groups and canonical order for commutative groups.
13. Mutation harness correctness: declared fully-qualified target IDs, target-only execution, strict AssertionError + exact discriminating marker, and correct handling of skips, errors, unrelated failures, missing targets and runner errors.

## Adversarial review method

- Trace each invariant from approved R1 clause → R2 traceability row → implementation → discriminating test → mutation.
- Challenge both positive and negative paths, including malformed, duplicated, stale, forged, partial, reordered, retried and cross-profile inputs.
- Look for shared assumptions or duplicated logic between oracle and tests that could make the tests confirm the same defect.
- Check whether each mutation actually removes the intended contract behavior and whether its target test fails for the intended reason—not merely because of an unrelated exception.
- Inspect atomicity by comparing all externally observable state before and after rejected operations.
- Verify determinism across repeated runs and ensure the harness does not depend on test discovery order, hash randomization, filesystem state or wall-clock timing.
- Do not assume an emulator implementation is proof of physical hardware behavior. Preserve FACT / OBSERVATION / HYPOTHESIS-INFERENCE / UNKNOWN distinctions.

## Required report

Start by recording:

- `git rev-parse HEAD`, branch name, `git status --short`, and the exact diff base.
- CI run IDs and exact head SHA for every report inspected.
- SHA-256 of the oracle, runner, and relevant test modules.
- Whether the checked-out files match the latest published PR/CI artifacts.

For each finding provide:

- ID and severity: BLOCKER / CRITICAL / HIGH / MEDIUM / LOW.
- Classification: FACT / OBSERVATION / HYPOTHESIS-INFERENCE / UNKNOWN.
- Exact file path and line range.
- R1 clause and R2 traceability row.
- Concrete counterexample or reproducible input sequence.
- Actual versus expected result and whether state mutates on rejection.
- Why existing tests/mutations fail to detect it.
- Minimal additional discriminating test.
- Recommended correction (description only; do not implement).
- Confidence and any unresolved assumptions.

Finish with a gate recommendation: PASS FOR CLOSEOUT, BLOCKED, or NOT RUN. Explain every unresolved blocker. Do not change R2's governance status or claim approval.

## Output location

Return the complete review as a Markdown report in the Antigravity response first. Do not save or edit repository files unless the owner separately authorizes a PR for the review report or for specific corrections.

## Publication check

Before reviewing, confirm that this file is present on `main`, record the exact checked-out HEAD, and compare the reviewed tree with the CI artifact SHA. If they differ, do not reuse CI results without verifying the changed files.


> **FINAL STATUS — 07/12/2026:** AUD-001–008 corrections are merged in main; final documentation status synchronization PR #1589 is merged at `3b5b639ea2dc71f3529f789df9da5bb4e10f5eb1`. This brief remains a superseded pre-correction package. Generate a fresh independent audit brief from the current `main` branch tip, resolving its SHA immediately before the audit; do not treat green CI as independent approval. R2 remains BLOCKED / NOT APPROVED until the independent review, formal closeout and explicit owner approval.
