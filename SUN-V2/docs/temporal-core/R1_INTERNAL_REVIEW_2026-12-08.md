# SUN V2 — R1 internal adversarial review and external handoff

**Date:** 2026-12-08  
**Disposition:** INTERNAL REVIEW COMPLETED — NO GATE APPROVAL  
**Current gate:** R1 v0.3.21 = working contractual baseline; Gate R1 = NOT APPROVED.

## 1. Immutable review target

- Repository: `leonardo201800478/SUN`
- Reviewed main commit: `29b1667801a9c7130c354c2cfa11e7295f35ceea`
- Contract: `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
- Contract blob SHA at the reviewed commit: `98a010371a13edd8d66f2650044d2d52f3b09b5a`
- Contract version: v0.3.21
- Relevant governance: `SUN-V2/PROJECT_INSTRUCTIONS.md`, current 2026-12-08 status.
- Tracking issue: [#1270](https://github.com/leonardo201800478/SUN/issues/1270), reopened on 2026-12-08 to reflect the current gate state.

The historical approval recorded on 2026-12-05 is preserved as a historical event. It is superseded for the current gate sequence by the governance reset. No normative clause in the R1 contract was changed by this review.

## 2. Review method and scope

This is an adversarial consistency review of the exact R1 contract blob above, not a review of an implementation and not a hardware-accuracy certification.

Reviewed cross-contract paths and matrices:

- §§3.1–3.4: monotonicity, exact conversion, bounded advance, chunk invariance and operation pre/postconditions.
- §§4–6: on-demand synchronization, deadline ownership, simultaneous events and causal ordering.
- §§7.1–7.6: transaction lifecycle, sample/commit markers, cancel/failure/restore, bus and CPU observation boundaries, exactly-once.
- §§8–12.1: WAIT/TW, IRQ/NMI/acknowledge, host independence, snapshot/replay, determinism and error precedence.
- §§13–14: R2 property obligations and R1-EXIT-01/02/03.
- §§16.1–16.12: admission frontier A(E), progress/horizon/watermark, deadline publication/cancellation, microsteps, transactions, WAIT, IRQ/NMI, snapshot/replay, batch atomicity, errors and precedence.
- §§16.15–16.17 and §§17–17.1: evidence provenance, traceability and C01–C16 classification.

The review checked internal agreement between detailed clauses, summary matrices, error classes, R2 property references and the current project governance. It did not execute R2 tests as a substitute for contract review.

## 3. Internal findings

### R1-INT-001 — EXIT-01 temporal error taxonomy

**Disposition:** NO BLOCKER CONFIRMED IN THE REVIEWED PATHS.

The reviewed clauses consistently distinguish:
- external retroactive advance/input/deadline/cancellation as `LateInput` before mutation;
- internal regression of progress/watermark and internal invariant failures as `InvariantViolation`;
- malformed parameters, profile, identity, ID, generation or descriptor as `InvalidInput`.

§16.12 gives deterministic diagnostic precedence: structural validation first, complete participant/conversion resolution second, temporal admissibility last. Missing participant set maps to `Blocked`; invalid comparability maps to `IndeterminateCausalOrder`; only then is `LateInput` evaluated. This agrees with §§3.4, 12.1, 16.1 and C01/C06/C13/C15.

### R1-INT-002 — EXIT-02 classification and traceability

**Disposition:** NO BLOCKER CONFIRMED IN THE REVIEWED PATHS.

C01–C15 are classified MUST and C16 is SHOULD. Matrix 17.1 supplies a semantic owner, preconditions, postconditions/invariant, blocking/failure behavior, provenance and validation mapping. C16 is routed to R3/F6 rather than being assigned an artificial R2 property. The matrix explicitly bounds UNKNOWN-dependent claims and keeps host presentation metrics outside R1.

### R1-INT-003 — EXIT-03 transaction lifecycle and observation boundaries

**Disposition:** NO BLOCKER CONFIRMED IN THE REVIEWED PATHS.

§§7.1–7.6 define control states, allowed transitions, independent sample/commit markers, cancellation window, failure recovery, partial-effect ledger and supported-snapshot boundary. §7.5 maps bus transactions to bus boundaries and non-bus CPU inputs such as NMI to CPU observation/acceptance semantics. UNKNOWN physical edges remain explicit and constrain compatibility claims rather than being replaced with assumed phases.

### R1-INT-004 — Admission, deadline and watermark precedence

**Disposition:** NO BLOCKER CONFIRMED IN THE REVIEWED PATHS.

§16.1 defines A(E) only after the complete participant set and valid conversions are available; partial maxima are prohibited. The strict `deadline_publish` exception is limited to D=P_owner with explicit microstep, all non-owner participants below D, and W absent or W<D. D<=W remains LateInput. Cancellation is a separate `deadline_cancel` class, must satisfy C>A(E), and an admitted C<D cancellation prevents W from closing through D until arbitration. The reviewed rules agree with §3.4, §12.1, §16.5, C06 and R2-T06/T12/T15.

### R1-INT-005 — Snapshot/replay and atomic batch semantics

**Disposition:** NO BLOCKER CONFIRMED IN THE REVIEWED PATHS.

The reviewed clauses distinguish supported cuts from ambiguous cuts, require `UnsupportedSnapshot` without artifact or mutation for non-serializable ambiguity, define replay identity and causal-line fork semantics, and define `input_cursor` as the zero-based count of the consumed prefix of a one-based contiguous log. §16.11.10 makes `accept_batch()` all-or-nothing, including prevalidation, identity/retry rules and capacity failure before publication. R2 execution remains a separate gate and is not inferred from these normative definitions.

## 4. Review questions retained for independent scrutiny

These are not confirmed blockers. An independent reviewer should explicitly accept or reject them with a concrete counterexample or a reasoned no-issue disposition.

1. **NMI marker granularity:** §7.5 names “observation and acceptance” in one row while describing sampling at the INT observation point and recognition at the end of the current instruction. Confirm that the combined row sufficiently identifies both semantic boundaries for EXIT-03, or recommend separate named markers without inventing an electrical phase.
2. **Idempotent advance at T=F_d:** §16.1.6 permits a no-op only for the same already-satisfied request with no new causal input or pending obligation. Confirm whether semantic equality of request parameters is sufficiently defined without prescribing an API/request-ID representation, or whether a stable request identity is normatively required.
3. **Historical approval wording:** §20 retains the 2026-12-05 v0.3.21 approval statement while the document header and PROJECT_INSTRUCTIONS say that approval is superseded for the current gate. The current governance is unambiguous when read together, but the local section could be labelled more explicitly as historical. No contract edit was made here.

## 5. Exact CI evidence for the reviewed main commit

Workflow [#48080962063](https://github.com/leonardo201800478/SUN/actions/runs/48080962063), push event, exact main commit `29b1667801a9c7130c354c2cfa11e7295f35ceea`: **SUCCESS**.

Applicable jobs PASS:
- Windows Rust workspace: fmt, Clippy, tests and Release build.
- V1 legacy isolation guard.
- PowerShell tooling.
- Change-impact classification.
- Documentation patch hygiene.
- Quality/unit regression.

Jobs marked SKIPPED:
- CHRONOS R2 Python reference tests.
- CHRONOS R3 disposable prototype tests.
- PSG diagnostic ROM generator tests.
- Workflow validation.

SKIPPED is not PASS. This CI establishes repository/build hygiene for the exact commit; it does not establish R1 approval or substitute for the independent review required by §14.

## 6. Gate disposition

| Requirement | Internal result | Formal state |
|---|---|---|
| R1-EXIT-01 | No blocker confirmed in reviewed clauses | Pending independent review |
| R1-EXIT-02 | No blocker confirmed in reviewed matrix | Pending independent review |
| R1-EXIT-03 | No blocker confirmed in reviewed clauses | Pending independent review |
| Independent review of exact candidate | Not performed by this reviewer | **NOT RUN / BLOCKING** |
| Explicit owner approval after review | Not granted in this record | **PENDING** |

**Final internal disposition:** the review did not confirm a normative blocker in the checked paths. This is not an independent review, does not close issue #1270, and does not approve Gate R1. R1 remains **NOT APPROVED**. R2–R5 remain governed by the strict gate sequence. No production CHRONOS/V2 code is authorized before R5.

## 7. External review brief

The following task is intended for a genuinely independent reviewer (for example, Gemini). The reviewer must inspect the complete repository snapshot at the exact target commit and the exact R1 blob identified in §1.

> Independently audit SUN V2 R1 v0.3.21 at repository commit `29b1667801a9c7130c354c2cfa11e7295f35ceea`, contract blob `98a010371a13edd8d66f2650044d2d52f3b09b5a`. Do not rely on earlier approval statements, this internal review, CI success, or another emulator as proof.
>
> Review R1-EXIT-01, R1-EXIT-02 and R1-EXIT-03; check consistency across §§3–14, §§16.1–16.17 and matrices 17/17.1. Prioritize the boundary semantics for H_d and StoppedAt(T), complete participant/conversion admission A(E), deadline publication versus cancellation and W closure, same-instant causal ordering/microsteps, transaction sample/commit and exactly-once recovery, WAIT/TW distinctions, INT/NMI/acknowledge boundaries, supported versus UnsupportedSnapshot cuts, replay identity/cursor/causal-line fork, atomic `accept_batch()`, error precedence and C01–C16 traceability.
>
> For every finding, provide: unique ID; severity (BLOCKER/MAJOR/MINOR/OBSERVATION); exact file/section/line; violated requirement; a concrete counterexample or execution trace; impact on R1-EXIT criteria; and a minimal recommended disposition. Distinguish normative ambiguity from implementation/test gaps and from UNKNOWN physical hardware behavior. Do not invent phases, clocks, WAIT sources or hardware behavior. Do not modify files.
>
> Return one explicit verdict: PASS (no blockers), BLOCKED (one or more blockers), or INSUFFICIENT EVIDENCE. Explain whether each of R1-EXIT-01/02/03 passes independently. A successful CI or the previous internal review is not an independent audit.

## 8. Change boundary

This record is documentation-only. It does not alter the normative R1 contract, the R2 oracle, production CHRONOS/V2 code, CPU, bus, VDP, PSG, audio, GUI or host. It does not authorize R2/R3 work or production implementation.
