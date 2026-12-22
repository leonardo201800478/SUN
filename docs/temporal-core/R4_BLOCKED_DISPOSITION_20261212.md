# SUN V2 — R4 blocked disposition (12/12/2026)

**Gate:** R4 BLOCKED / NOT APPROVED.
**Main SHA at decision:** `2dd0c140d6f8e824ddb20c0a07ec3e0c6308cb52`.
**R3:** APPROVED WITH ACCEPTED LIMITATIONS; no re-opening of R3 gate.
**R5:** BLOCKED; no production CHRONOS/V2 implementation authorized.

## 1. What was completed

- Although the disposable prototype source remains under `benchmarks/r3/`, this is an R4-N02 research extension. The R3 gate approval remains tied to the historical closeout baseline `96facb4635fd0b4a7f014df153633d1a9df88de1` / validated HEAD `1dce14e51407ff74855a020784a139cd29817b9b`; R3 is not reopened or reapproved by this work.

- R4-A..F reviewed against R1 v0.3.22, R2 v0.3.22, R3 approved baseline, current candidate code and evidence.
- PR [#1667](https://github.com/leonardo201800478/SUN/pull/1667) merged as `2dd0c140d6f8e824ddb20c0a07ec3e0c6308cb52`.
- Exact PR HEAD `d94ab573296292b7244928633685dec02aabe908`, CI [#48934644166](https://github.com/leonardo201800478/SUN/actions/runs/48934644166) SUCCESS: Windows Server 2025 x64 / Python 3.14.10; 550/550 R3/R4 tests PASS, zero failures/errors; R3 audit source package, documentation patch hygiene, change-impact, P-A/P-D/P-E synthetic matrices and quality/unit aggregation PASS.
- R1/R2 protected files unchanged. No production Rust/CHRONOS/V2 code changed.
- N02 candidate model now supports reversible COMMIT, coincident SAMPLE/COMMIT irreversibility as one immutable transition, later boundaries, exact-frontier cancellation blocking, idempotent retry, failure/recovery, and P-D/P-E snapshot before/after.

## 2. R4-A..F disposition

| Area | Findings | Current disposition |
|---|---|---|
| A — temporal representation / causal ordering | N01, N02 | N01 PASS WITH LIMITATION; N02 OPEN/HIGH. Coincident boundary representation is fixed candidate-locally; hardware mapping remains incomplete. |
| B — deadlines / admission / simultaneity | N03 and A(E) | PASS WITH ACCEPTED LIMITATION. A(E) is global; W06 UNKNOWN; W07 UNKNOWN/BLOCKED. |
| C — bus / transaction lifecycle / WAIT / IRQ | N08, N09, N02 | PASS WITH SCOPE for disposable models. Current Rust ledger hardcodes COMMIT irreversibility and does not represent operation-specific boundaries. |
| D — snapshot / restore / replay | N04, R4-011, R4-012 | ACCEPTED CANDIDATE-LOCAL ONLY; no full SMS machine snapshot. |
| E — performance | N05/C16 | SYNTHETIC OBSERVATION; no candidate winner and no Rust/gameplay extrapolation. |
| F — host/time isolation | N07 | PASS BY STRUCTURAL SEPARATION; runtime integration NOT RUN. |

## 3. Remaining blocker — R4-N02

R4 cannot be approved while the operation-specific irreversibility mapping remains incomplete. The current evidence does not establish the acceptance/irreversibility edge for:

- RAM, cartridge-window and mapper writes (WR deactivation is the bus COMMIT envelope; internal destination acceptance is not fully mapped).
- VDP status/data reads, including the destructive status-read effect and its exact sample/clear boundary.
- VDP data/control writes and PSG `$40-$7F` writes.
- SMS I/O control `$3E/$3F` on 315-5216.
- Controller/counter/peripheral reads where device side effects or profile-specific latches may exist.
- Z80 INT acknowledge device-side effect and its commit/boundary.

The candidate Rust bus ledger has no separate irreversibility-boundary ledger; `cancel()` rejects every recorded COMMIT, and `cancellable_after_sample` is transaction-wide. It must not be selected for R5 without a contract-aligned redesign or an explicit supported-operation scope.

Global cancellation admission `C > A(E)` is not a TransactionBook responsibility. It requires the full known participant set, exact valid conversions and a complete frontier; no partial maximum is permitted. R2 remains the independent oracle and is unchanged. Integration of A(E) with local operation boundaries is still not implemented.

## 4. Why R4 is not approved

Exit criteria 2, 3, 8 and 10 are not satisfied: a critical finding remains open, N02 has no complete operation/device/profile mapping, bus/transaction semantics are not yet coherent across R1 and the Rust candidate, and the evidence matrix is not complete for physical operation boundaries. The successful prototype CI proves only candidate-local software behavior.

## 5. External inspection decision

No external inspection is requested at this point. The remaining blocker is missing primary hardware/compatibility evidence and incomplete operation mapping, not an internal interpretation that an auditor can resolve without new data. Reconsider only at the end of R4 if a material independence question remains.

## 6. Next permitted work

Continue R4-N02 research and discriminating evidence collection for each supported SMS1 operation/device/profile. Keep UNKNOWN boundaries blocked; do not invent microtiming. Preserve R1/R2 and the R3 closeout. Do not start R5, select a candidate, or implement production CHRONOS/V2 until R4 is formally approved and R5 separately approved.

**Final gate state:** R4 BLOCKED / NOT APPROVED; R5 BLOCKED; NO CANDIDATE SELECTED.
