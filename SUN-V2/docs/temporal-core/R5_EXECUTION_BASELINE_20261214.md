# SUN V2 — R5 execution baseline and BUS-A01/A04 work package

**Date:** 2026-12-14
**Status:** EXECUTION BASELINE — NOT A GATE APPROVAL
**Repository:** `leonardo201800478/SUN`
**Audited base:** `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48` (`main`)
**Branch:** `r5/r5-01-baseline-bus-a01-a04-20261214`

> This record is an operational audit and work-package definition. It does not approve R5, select a CHRONOS candidate, change R1/R2, or authorize production implementation.


> **Supersession — 2026-12-14:** this baseline records the earlier audit snapshot at 5a763cc. The current closeout branch audited main at c50ae9638b24d0c86ca7c850b4fe081dc7b894af and consolidated the decision in R5_CLOSEOUT_20261214.md. Use that closeout as the current architectural decision record; this file remains the historical execution baseline and BUS finding record.

## 1. Frozen repository baseline

- The live `refs/heads/main` was read directly and resolved to `5a763cccd021435a2e4dbe02f1dbfb8ef0505d48`.
- This is the merge commit of PR #1700. The supplied continuation SHA is exact; no later main commit was present at audit time.
- Repository default branch is `main`.
- PR #1700 is merged. Its post-merge push workflow #49306007198 completed SUCCESS.
- On that exact SHA, the applicable jobs reported SUCCESS for change-impact classification, documentation patch hygiene, R3 audit source package, and Windows x64 quality/unit regression. Windows PowerShell, R2 Python, R4-N02 composition, diagnostic ROM generators, workflow validation, V1 isolation, R3 disposable tests, and Rust workspace regression were SKIPPED. SKIPPED is not PASS; the run validates the applicable documentation/quality scope only.

## 2. Gate authority and limits

| Gate | Current state |
|---|---|
| R0 | APPROVED |
| R1 v0.3.22 | APPROVED |
| R2 v0.3.22 | APPROVED |
| R3 | APPROVED WITH ACCEPTED LIMITATIONS |
| R4 | APPROVED WITH ACCEPTED LIMITATIONS |
| R5 | IN PROGRESS — NOT APPROVED |

R5 is the only active gate. No candidate is selected. No production CHRONOS/V2 code, integrated SMS runtime, or expansion of production temporal crates is authorized before explicit R5 approval.

Accepted inherited limits remain:

- FUP-01: PARTIAL.
- W06: UNKNOWN.
- W07: UNKNOWN/BLOCKED.
- W09: CANDIDATE-LOCAL; not a full-machine snapshot.
- C16: SYNTHETIC_EXPERIMENT; not Rust runtime or integrated gameplay performance evidence.
- N02: accepted only for the exact PSG 12T volume-latch diagnostic and five VDP readback fixtures. Other operations/profiles remain UNKNOWN or NOT RUN.
- BUS-A01 and BUS-A04: confirmed candidate violations, not fixed, not waived, and not PASS. Dependent operations remain locally blocked by `BlockUnresolved`.

The matrix `R4_R5_PRECONDITIONS_MATRIX_20261214.md` is the operative source for transferred R5 criteria. Issues #1311 and #1318 are historical tracking records now closed; do not reopen them automatically or treat their closure as correction of BUS-A01/A04.

## 3. FACT — BUS-A01 current candidate source

Current `main` source was inspected at:

- `SUN-V2/crates/bus-core/src/lib.rs`, blob `1349ce5ae931ba6b79ced0c41af2cc0136cb08c8`.
- `SUN-V2/crates/z80-bus-adapter/src/lib.rs`, blob `d70ed1a0811d980735f7778e37a2c7845a47affe`.

In `PendingBusTransaction::sample`, `sample_with`, and `commit_with`, the candidate resolves a marker by ID to its plan index and writes the record at that index. The inspected paths validate marker existence, boundary, transaction state, WAIT/TW prerequisites and per-marker retry identity, but do not require all earlier markers in the same declared stream to be recorded first. The current snapshot stores the plan and marker records; the R4 audit/probe established that snapshot/restore preserves the out-of-order record.

The existing disposable probe suite is at `SUN-V2/verification/r4-bus-probes/tests/adversarial.rs`. Its BUS-A01 probes intentionally assert that the later marker is accepted; a passing probe means reproduction of the defect, not conformance.

**R1/matrix requirement:** each SAMPLE stream and each COMMIT stream accepts only the first still-pending marker in its declared plan order. An out-of-order later marker is rejected before invoking a device closure or mutating the ledger. A repeated identical already-applied marker returns its existing record. The invariant survives snapshot/restore.

## 4. FACT — BUS-A04 current candidate source

In `Z80BusAdapter::complete` and `cancel`, the adapter:

1. completes/cancels the pending ledger;
2. updates `terminal_through`;
3. calls `clear_pending()`, which removes the pending key, descriptor fields and ledger.

The adapter snapshot retains the high-water mark but no terminal descriptor/result. When no transaction is pending, `admit_action_with_io_write_commit_plan` rejects any ID at or below `terminal_through` with `TransactionAlreadyTerminal`, before it can distinguish an identical descriptor from a conflicting descriptor.

**R1/matrix requirement:** retry of the same identity and identical descriptor returns the previously recorded terminal state/result without reapplying effects. The same identity with a different descriptor returns `InvalidInput` before mutation. The distinction and result survive snapshot/restore. Complete, cancel, pending and failure/recovery cases must be tested separately.

## 5. OBSERVATION — reproduction evidence

PR #1690 is merged and added isolated probes under `SUN-V2/verification/r4-bus-probes/`; it did not modify production crates.

- Workflow #49194820141: SUCCESS for the disposable probe job.
- BUS-A01: later SAMPLE and COMMIT markers were accepted before the prefix; the COMMIT closure ran and the effect count reached two after restore.
- BUS-A04: identical terminal retry and conflicting same-ID descriptor both returned `TransactionAlreadyTerminal`, including after adapter snapshot/restore.

These results reproduce the defects. They are not candidate conformance evidence and do not prove device-effect atomicity, global A(E), full-machine snapshot, or hardware timing.

## 6. Other R5 preconditions and open dependencies

| Area | Current disposition | Required R5 treatment |
|---|---|---|
| BUS-A02 | Candidate-local limitation | Prove all-or-nothing device effect or explicit partial-effect/Fault ledger. |
| BUS-A03 | Candidate-local limitation | Define reversibility and first irreversible boundary per operation/marker; do not assume every COMMIT is irreversible. |
| BUS-A05 | Adapter fail/recover absent | Explicit failure record and owner-directed recovery of only the pending suffix. |
| BUS-A06 | Full-machine snapshot NOT IMPLEMENTED/BLOCKED | One causal cut across CPU, bus, WAIT/TW, devices, deadlines, IRQ/NMI, replay and effects; otherwise UnsupportedSnapshot without mutation. |
| BUS-A07 | Candidate-local identity/provenance limitation | Bind boundary to typed device, profile/revision, operation, evidence and contract version. |
| BUS-A08 | Adapter does not own global A(E) | Coordinator must authorize using the complete participant set and exact conversions before local mutation. |
| W06/W07 | UNKNOWN / UNKNOWN-BLOCKED | Preserve indeterminacy; never use insertion order as physical precedence. |
| W09 | Candidate-local only | Do not equate P-D/P-E snapshots with a complete SMS machine snapshot. |

Open issue references inspected:

- Snapshot/replay: #1460, #1439, #1435, #1624, #1625.
- WAIT/TW and interrupts: #1456, #1461, #1463, #1445.
- SMS device boundaries: #1506, #1509.
- Audio follow-up, later and dependent on the approved architecture: #1523, #1525.

These issues remain separate ownership records. Their existence does not reopen R1/R2. The accepted owner boundary for #1625 (caller-owned immutable RestoreRegistry continuity) must be preserved when designing any composite restore contract.

## 7. PR/branch inventory relevant to the active work

At audit time six research PRs remained open and Draft:

| PR | Current branch / head | Base | Audit disposition |
|---|---|---|---|
| #1676 | `research/r4-n02-psg-sms1-differential` / `363f74bf70f5ff525f4dfb5e72e72f8fe988c217` | stale main SHA `e5642d9...` | No workflow run found for the current exact head; older runtime evidence is bounded and does not establish full PSG behavior. |
| #1677 | `research/r4-n02-psg-pcm-capture-20261213` / `567f5d8877fe728f067d5f82423e6745af8284c9` | stacked on #1676 | Root CI and ares/Gearsystem capture workflows succeeded for the queried head; still stacked and research-only. |
| #1678 | `research/r4-n02-psg-mesen2-20261213` / `bd9b4ce762230b95ccef2f0f067a105009228ce9` | stacked on #1677 | Root CI and Mesen2 capture workflow succeeded for the queried head; still stacked and research-only. |
| #1679 | `research/r4-n02-psg-genesis-plus-gx-20261213` / `decdf0b2e33de6669c82e17af02cd01efd1d5443` | stacked on #1677 | Root CI and GPGX capture workflow succeeded for the queried head; still stacked and research-only. |
| #1680 | `research/r4-n02-psg-runtime-benchmark-20261213` / `26c8780fd84b0256f3995f9845e34d1340650fa3` | stacked on #1679 | Root CI succeeded; paired benchmark workflow failed. Output is not accepted evidence. |
| #1682 | `fix/gear003-instrumented-volume-probe-identity` / `ef5a0d9165c725ceabf3f0e30e0e57071f566650` | stale main SHA `36ed7d4...` | Root CI and GEAR-004/runtime smoke workflows succeeded for the queried head; re-evaluate scope and rebase before any merge. |

None of these PRs is an R5 approval vehicle. Do not merge automatically. Any retained work must be justified against the active R5 scope, rebased onto current main, and validated on its resulting exact SHA.

The repository contains many historical/archival branches. They are not treated as active work solely because they still exist. The six open PR head branches above are the actionable branch inventory for this audit.

## 8. Architecture/documentation consistency findings

1. `R5_ARCHITECTURE_DECISION_DOSSIER.md` contains a historical R5 approval dated 30/11/2026, but its 04/12/2026 supersession note explicitly states that the current R5 is NOT APPROVED. Preserve the historical record; do not use the old approval as authority.
2. `CHRONOS_IMPLEMENTATION_BASELINE.md` is labeled a proposal, but its body uses decision-like wording for `MachineTime(u128)`, `RationalInstant`, `BinaryHeap` and single-thread execution. The R5 dossier leaves concrete representation and agenda structure open. Treat those as proposals only until a current ADR decides them.
3. The same implementation baseline's final paragraph says R1 v0.3.20 is not approved. This is stale: the current authority is R1 v0.3.22 APPROVED. Correct this documentary mismatch in a separate reviewable change; do not alter R1.
4. `ADR-0003` accepts the vertical-slice development strategy, but explicitly leaves implementation details subject to R0–R5. It does not select the temporal representation or agenda.

## 9. R1/R2 constraints that govern the first package

- R1 §7.1 requires a stable identity, generation, operation/profile descriptor, declared ordered markers, WAIT/TW progress, next frontier and exact applied/pending effect sets.
- R1 §7.2 requires identical ID+descriptor retries in every state, including terminal states, to return the recorded state/result without advancement or reapplication; a conflicting descriptor under the same ID is InvalidInput before mutation. Failure recovery is a distinct explicit owner command.
- R1 §7.3 requires independent monotonic SAMPLE/COMMIT markers at their own declared boundaries; later markers cannot be applied early.
- R1 §7.4/§11 require supported snapshots to preserve a single causal cut; unsupported/ambiguous cuts return UnsupportedSnapshot without artifact or mutation.
- R1 §16.7 and R2-T08/T11/T15 provide the transaction, retry, restore, failure and atomicity acceptance basis.
- R2-B is derived from R2, not a second independent oracle.

## 10. First executable work package — R5-01

**Scope:** independent disposable reference model and adversarial acceptance tests for BUS-A01 and BUS-A04. No production crate changes.

### R5-01A — ordered marker prefix

1. Model SAMPLE and COMMIT as separate ordered streams. The accepted prefix is defined by declared plan order, not by numeric sorting of marker IDs.
2. For each stream, reject marker 1 before marker 0 (and a non-contiguous-ID control) with no state mutation.
3. For closure-based SAMPLE/COMMIT, assert the closure invocation count remains zero on rejection.
4. Accept 0 then 1; repeat marker 0 identically and return the original record/receipt without a second effect.
5. Snapshot/restore between markers and repeat both negative and positive paths.
6. Verify that invalid snapshots and rejected operations preserve a canonical state digest.

### R5-01B — terminal retry identity

1. Complete and cancel distinct transactions; retain the full identity, descriptor and terminal result needed for idempotent retry.
2. Retry the same identity+descriptor and assert the exact prior terminal state/result, with zero new closure calls.
3. Retry the same identity with a changed operation/address/data/plan and assert InvalidInput before mutation.
4. Repeat both cases after snapshot/restore.
5. Keep pending retry, Failed state, and explicit recovery as separate tests; an identical retry must not act as recovery.
6. Define retention/capacity behavior explicitly. No silent eviction may turn a previously terminal retry into an ambiguous rejection or permit effect replay.

### R5-01 exit criteria

- Independent model and tests are isolated outside production crates/workspace.
- BUS-A01 tests cover both streams, out-of-order rejection, ordered control, idempotent duplicate, closure count and snapshot/restore.
- BUS-A04 tests cover complete/cancel, identical/conflicting descriptors, exact result, closure count and snapshot/restore.
- Every rejection asserts state/digest unchanged.
- Tests run on Linux and Windows in the exact candidate SHA; artifacts identify commit, profile, case, state digest and effect count.
- The existing reproduction probes remain labeled as reproductions; they are not rewritten to pass by weakening their assertions.
- No production behavior is declared fixed until a later production change is authorized after R5 and validated against these tests.
- Until then, all affected multi-marker and ambiguous terminal-retry operations remain locally `BlockUnresolved`.

## 11. Critical sequence after R5-01

1. Complete the independent BUS-A01/A04 model and acceptance suite.
2. Decide whether the candidate adapter can satisfy the model without violating BUS-A02/A03/A05/A06; do not code production during R5.
3. Resolve dependencies in order: atomic effects/failure recovery, identity/provenance and global A(E), then composite snapshot/replay.
4. Define WAIT/TW and IRQ/NMI/acknowledge composition with explicit UNKNOWN handling.
5. Reconcile the temporal representation/agenda proposal documents and produce decision-ready ADRs.
6. Complete adversarial review and the final R5 dossier/closeout.
7. Obtain explicit owner approval. Only then plan the production SMS vertical slice.

**Disposition:** R5 remains IN PROGRESS — NOT APPROVED. This baseline does not select a candidate and does not authorize production code.
