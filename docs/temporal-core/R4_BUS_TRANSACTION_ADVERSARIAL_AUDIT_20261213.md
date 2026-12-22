# R4 — adversarial source audit: bus transaction lifecycle, exactly-once and restore

**Date:** 2026-12-13
**Gate:** R4 IN PROGRESS — NOT APPROVED
**Finding:** R4-BUS-01 — PARTIAL / OPEN; R5 PRECONDITION
**Main baseline:** `d24acfd58a46ec0da2d0b437ce9660526dd29ec6`
**Scope:** source-level review of the existing SUN V2 bus-core and Z80 adapter. No production changes, runtime execution, mutation testing or hardware test is claimed.

## 1. Purpose and evidence boundary

The R4 restart plan calls for adversarial review of resumable bus transactions, sample/commit exactly-once behavior, and pending-transaction snapshot/restore after the SMS1 VDP operation pass. This document records a source-level checkpoint against the current R1 contract.

Evidence classes:
- **FACT:** directly visible in the pinned source or normative contract.
- **OBSERVATION:** behavior exercised by an existing test at the reviewed source revision.
- **INFERENCE:** bounded consequence of the implementation structure.
- **UNKNOWN / NOT PROVEN:** not established by source or existing tests.

The Rust crates are candidate primitives. Their existence or passing unit tests does not establish an integrated SMS machine, complete CHRONOS composition, device atomicity or hardware timing.

## 2. Pinned files

| File | Reviewed scope | Classification |
|---|---|---|
| `SUN-V2/crates/bus-core/src/lib.rs` | `TransactionDescriptor`, `PendingBusTransaction`, WAIT, sample, commit, cancel, complete, fail, snapshot and `snapshot_is_valid` | SOURCE REVIEW |
| `SUN-V2/crates/z80-bus-adapter/src/lib.rs` | action admission, read/write APIs, complete/cancel, snapshot/restore and terminal watermark | SOURCE REVIEW |
| `SUN-V2/crates/z80-bus-adapter/tests/z80_integration.rs` | M1, memory read/write, sample/commit and separate CPU/adapter restore | EXISTING TEST REVIEW |
| `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` | §§7.1–7.6, lifecycle, marker ordering, atomicity, failure/recovery, restore and exactly-once | NORMATIVE CONTRACT |
| `SUN-V2/docs/z80/Z80_BUS_ADAPTER_CONTRACT.md` | identity, cycle lifecycle, WAIT ownership, sample/commit, snapshot and integration boundaries | CONTRACT |
| `SUN-V2/docs/temporal-core/R4_MESEN2_COMPARATIVE_AUDIT.md` | §17, previously recorded static limits of the Rust ledger candidate | PRIOR R4 FINDINGS |

No code was changed and no Rust tests were executed by this audit.

## 3. What the candidate already demonstrates

### 3.1 Single-marker idempotency

**FACT:** `PendingBusTransaction::sample` returns the recorded sample for a repeated marker with the same boundary/value and rejects a conflicting supplied value. `sample_with` returns the already-recorded sample for a repeated marker without invoking its closure, so it does not compare a prospective value on that retry. `commit_with` returns the previous receipt for the same marker/boundary/effect ID and does not invoke the closure again.

**OBSERVATION:** existing unit tests cover a single read sample, side-effectful sample retry, a single memory-write commit, failed effect closure with no commit marker, and adapter restore before/after sample or commit. Adapter integration tests cover NOP/M1, LD A,n and LD (HL),A.

**Limit:** this is evidence for the tested single-marker lifecycle. It does not establish ordered multi-marker behavior, a complete device+ledger atomic cut, or full R1 transaction descriptors.

### 3.2 WAIT and automatic TW

**FACT:** external and fixture WAIT are represented separately from automatic TW. `record_wait_sample` rejects `WaitSource::AutomaticTw`; `record_automatic_tw` accounts the mandatory I/O TW separately. I/O read/write sampling or commit is blocked until the automatic TW and the subsequent WAIT observation are recorded.

**FACT:** the ledger retains the WAIT sample count, the last sample (including source/boundary/asserted), current asserted/pending flags, T2 state and automatic-TW count. Snapshot validation checks these fields for internal consistency.

**Limit:** the adapter snapshot does not preserve a timestamped history of each WAIT observation or a time-consumption ledger. Whether the reduced record is sufficient for every R1 profile/cut is **NOT PROVEN** by the current adapter tests.

## 4. Adversarial findings

### BUS-A01 — Marker sequence ordering is not enforced

**Severity:** HIGH for multi-effect operations; applicability depends on descriptor use.

**FACT:** descriptor plans are stored in fixed arrays and duplicate marker IDs are rejected. `sample`/`sample_with` and `commit_with` locate a plan by marker ID, then apply that marker. They do not check that earlier planned markers in the array have already been recorded. `all_markers_complete` checks counts, not prefix/order completeness. `snapshot_is_valid` checks plan/record identity at each array index but does not reject a later marker recorded while an earlier marker is absent.

**INFERENCE:** a descriptor with two ordered sample or commit markers can potentially record marker 1 before marker 0 and still reach READY after both are eventually present. This is not the ordered causal prefix required by R1 §7.3 when the operation declares a sequence.

**Existing test gap:** existing tests exercise one sample or one commit marker per transaction; no multi-marker out-of-order discriminator was found in the inspected test files.

**Required discriminator:** create a disposable test descriptor with marker 0 then marker 1; attempt marker 1 first for SAMPLE and COMMIT; verify rejection without invoking the device closure or mutating the ledger. Repeat with snapshot/restore between markers and a valid ordered control. Do not change the candidate implementation in this R4 source-only step.

### BUS-A02 — Device-effect atomicity is a caller obligation, not enforced by the ledger

**Severity:** HIGH at an integration boundary.

**FACT:** `sample_with` invokes the caller closure and then records the sample. `commit_with` invokes `apply()` and then records the commit marker. The API documentation requires the closure to be atomic/infallible for sample and atomic on error for commit. If the commit closure returns `Err`, the ledger leaves the marker uncommitted and returns `CommitError::Effect`.

**OBSERVATION:** the existing failed-effect test returns an error without applying any mutation, then retries successfully. It does not simulate a closure that partially mutates device state before returning an error.

**INFERENCE:** exactly-once across device state and marker ledger depends on a machine-owner atomic section or proven all-or-nothing device operation. The ledger alone cannot roll back or detect a partial external mutation.

**Required discriminator:** a disposable device model with a two-part effect and injected failure between parts; prove either atomic rollback before returning Err or a preserved explicit partial-effect/Fault state that prevents retry of already-applied subeffects. Snapshot the device and ledger at the same cut. Never use a deliberately non-atomic production device closure.

### BUS-A03 — Irreversibility is transaction-wide and commit-coupled in this candidate

**Severity:** HIGH; already identified by the prior R4 static audit.

**FACT:** `TransactionDescriptor` carries `cancellable_after_sample: bool`; `cancel()` rejects when any commit record exists, and otherwise rejects samples only when this transaction-wide flag is false. There is no separate per-marker irreversible-boundary ledger in this candidate.

**R1 requirement:** cancellation depends on the operation's first irreversible effect and global A(E), not merely the existence of any commit marker. SAMPLE may be reversible or irreversible according to its operation contract; a COMMIT can be reversible, coincident with irreversibility, or precede a later irreversible boundary.

**Disposition:** the candidate does not represent all R1 alternatives. Do not treat any COMMIT as a universal physical irreversibility boundary, and do not infer cancellation acceptance from this adapter without the global temporal owner's A(E) decision.

### BUS-A04 — Adapter terminal retry returns rejection, not the terminal result

**Severity:** HIGH against the R1 idempotency contract; adapter scope requires owner decision.

**FACT:** `PendingBusTransaction` can retain Completed/Cancelled state and its sample/commit records. However, `Z80BusAdapter::complete` and `cancel` set `terminal_through` and clear the pending descriptor/ledger. The snapshot preserves only the high-water transaction ID, not the terminal descriptor/result. Re-admitting an ID at or below that watermark returns `TransactionAlreadyTerminal`.

**R1 requirement:** repeating the same identity and identical descriptor returns the already-recorded state/result without advancing or reapplying effects, including terminal states. A different descriptor under the same identity is InvalidInput before mutation.

**INFERENCE:** the adapter's terminal watermark prevents duplicate execution but cannot return the original terminal receipt/state or distinguish an identical retry from a conflicting descriptor after clearing the pending record.

**Required discriminator:** after completion and cancellation, retry the same ID/descriptor and a conflicting descriptor with the same ID, before and after adapter snapshot/restore. Compare behavior to R1. Keep this as a contract gap until the owner decides whether the adapter must retain a bounded terminal-result ledger.

### BUS-A05 — Failure/recovery is not exposed through the adapter

**FACT:** `PendingBusTransaction::fail` records a failure code and moves to Failed. The inspected `Z80BusAdapter` exposes admission, WAIT, sample, commit, complete, cancel, snapshot and restore, but no adapter-level fail/recover operation.

**R1 requirement:** failure preserves the exact applied/pending set; recovery is an explicit owner command and resumes only pending markers. Repeating the original request is not the recovery command.

**Disposition:** this is an integration/API coverage gap, not proof that the core primitive cannot represent failure. The current integration tests do not demonstrate adapter-level recovery after partial device effects.

### BUS-A06 — Snapshot is ledger-local, not a composite machine cut

**FACT:** `Z80BusAdapterSnapshot` contains adapter identity, pending descriptor metadata, pending ledger snapshot and terminal watermark. It does not contain CPU microsequence, VDP/PSG/mapper/device state or CHRONOS participant/deadline state. The adapter contract explicitly states that CPU and adapter snapshots are currently separate and that the composite SMS machine snapshot remains pending.

**OBSERVATION:** existing tests restore the adapter separately and demonstrate that its recorded sample/commit closure is not invoked again. They do not restore a complete CPU+adapter+device+CHRONOS state and compare uninterrupted versus restored output.

**Disposition:** pending-transaction restore is candidate-local evidence only. Full exactly-once replay across a device effect requires one coherent composite cut or an independently proven atomic coupling. Until then, machine-level snapshot/replay remains NOT IMPLEMENTED / BLOCKED.

### BUS-A07 — Profile and device-boundary provenance remain incomplete

**FACT:** the descriptor carries owner/ID/generation, operation, address, payload and marker plans. It does not carry a profile identity or typed device destination. I/O writes accept `BusBoundary::DeviceSpecific(u16)` plus an `EvidenceClass`, but the inspected adapter does not resolve that token through a profile-owned registry or bind it to a source revision/provenance record.

**Disposition:** this is consistent with the previously documented §17 candidate limitation. The opaque token is not evidence that a device/profile boundary is physically established. VDP/PSG writes remain blocked while their acceptance edge is UNKNOWN.

### BUS-A08 — Global A(E) is not an adapter-local decision

**FACT:** `cancel(key)` accepts no timestamp or participant frontier. The bus adapter owns the local transaction ledger and does not calculate global A(E). R1 assigns A(E) to the temporal coordinator over all relevant participants.

**Disposition:** do not add a local timestamp heuristic to the adapter. The SMS machine/CHRONOS integration must obtain the global admission decision before invoking a local cancel mutation. The current standalone adapter tests do not prove this composition.

## 5. Discriminating test matrix

These are test requirements, not executed results.

| ID | Stimulus | Required observation | Status |
|---|---|---|---|
| BUS-M01 | Two sample markers; submit later marker first | Rejected without closure/ledger mutation; ordered control accepted | NOT RUN |
| BUS-M02 | Two commit markers; submit later marker first | Rejected without device mutation; ordered control accepted | NOT RUN |
| BUS-M03 | Snapshot between marker 0 and marker 1 | Restore preserves prefix and next marker; no duplicate effect | NOT RUN |
| BUS-E01 | Commit closure fails before any mutation | Marker remains pending; error is preserved | Existing single-effect case only |
| BUS-E02 | Inject failure between subeffects | No partial untracked effect; retry cannot duplicate | NOT RUN |
| BUS-T01 | Retry same ID/descriptor after adapter complete | Returns recorded terminal result under R1 semantics | NOT RUN |
| BUS-T02 | Retry same ID with conflicting descriptor after completion | InvalidInput without mutation; distinguish from identical retry | NOT RUN |
| BUS-T03 | Repeat terminal retry after adapter snapshot/restore | Same terminal result and no effect replay | NOT RUN |
| BUS-F01 | Fail after marker 0 applied and marker 1 pending | Failure preserves exact prefix/suffix; explicit recovery resumes marker 1 only | NOT RUN |
| BUS-S01 | Restore pending sample/commit with device state and CPU | Composite uninterrupted/restored trace is identical | NOT RUN |
| BUS-W01 | Multiple external WAIT/TW samples, snapshot and restore | Exact next sampling point, source, count and progress preserved | NOT RUN |
| BUS-AE01 | Cancel at/before/after global A(E) with multiple participants | Coordinator accepts/rejects before adapter mutation | NOT RUN |

## 6. R4 disposition

- **Single-marker sample retry:** OBSERVATION-backed by existing tests; PASS only for the exercised candidate-local cases.
- **Single-marker commit retry:** OBSERVATION-backed by existing tests; PASS only for the exercised candidate-local cases.
- **Ordered multi-marker lifecycle:** NOT PROVEN; BUS-A01 OPEN.
- **Device+ledger atomicity:** caller-owned obligation; BUS-A02 OPEN.
- **Irreversibility semantics:** incomplete candidate representation; BUS-A03 OPEN.
- **Terminal idempotency at adapter boundary:** mismatch with R1 requirement; BUS-A04 OPEN.
- **Failure/recovery through adapter:** NOT IMPLEMENTED; BUS-A05 OPEN.
- **Composite snapshot/replay:** NOT IMPLEMENTED; BUS-A06 OPEN.
- **Profile/device provenance:** incomplete; BUS-A07 OPEN.
- **Global A(E) composition:** external temporal-owner obligation; BUS-A08 OPEN.
- **R4-N02:** OPEN/HIGH.
- **R4:** IN PROGRESS — NOT APPROVED.
- **R5:** BLOCKED.
- **Production CHRONOS/V2:** NOT AUTHORIZED.

## 7. Required next work

1. Finish the VDP diagnostic generator CI and review; do not interpret generated ROMs as hardware evidence.
2. Run the BUS-M01/M02 disposable marker-order discriminants against a copy of the candidate source or a test-only model; do not edit production crates before R5.
3. Define a device-effect atomicity harness and a composite CPU+adapter+device snapshot harness as disposable test artifacts.
4. Reconcile adapter terminal retry behavior with R1's idempotency contract; record an explicit owner decision before changing the API.
5. Map all device/profile operations to local irreversibility and commit boundaries; keep global A(E) separate.
6. Only after these results, perform the final R4 adversarial synthesis and decide whether any candidate is suitable for R5 review.

No production Rust, CHRONOS, R1, R2, V1, GUI, audio or scheduler code was changed by this audit.


## 8. Disposable adversarial probe results — 14/12/2026

PR [#1690](https://github.com/leonardo201800478/SUN/pull/1690), HEAD `261aa8e0ab16d9b2e2031c44cad6bde8cec3ee61`, adds an isolated test-only crate at `SUN-V2/verification/r4-bus-probes/`. It imports the current `sun-bus-core`, `sun-z80-bus-adapter` and `sun-z80-core` crates by path. No production crate was modified.

Exact-SHA workflow [#49194820141](https://github.com/leonardo201800478/SUN/actions/runs/49194820141) completed SUCCESS:

- `cargo fmt --check`: PASS.
- Disposable probe tests: 3 passed, 0 failed.
- `cargo clippy --all-targets -- -D warnings`: PASS.
- `git diff --check`: PASS.
- Root SUN V2 CI run #49194820105: SUCCESS.

**Interpretation is deliberately inverted from a conformance suite:** each passing probe reproduces the candidate gap described by the finding; it is not a PASS of the candidate against R1.

| Finding | Reproduced behavior | Evidence status |
|---|---|---|
| BUS-A01 sample prefix | Marker 1 is accepted before marker 0; after snapshot/restore, marker 0 can be applied and transaction completed. | CONFIRMED against reviewed bus-core SHA in PR #1690 merge test tree. |
| BUS-A01 commit prefix | Commit marker 1 is accepted before marker 0; snapshot/restore preserves that out-of-order record and later completion succeeds. | CONFIRMED against reviewed bus-core SHA in PR #1690 merge test tree. |
| BUS-A04 terminal retry | After completion, an identical retry returns `TransactionAlreadyTerminal` rather than the recorded result. A conflicting descriptor with the same transaction identity receives the same watermark rejection. Snapshot/restore preserves this behavior. | CONFIRMED against reviewed adapter SHA in PR #1690 merge test tree. |

These probes do not establish device-effect atomicity, per-marker irreversibility, failure recovery, global A(E), device/profile provenance, or a composite CPU/device/CHRONOS snapshot. BUS-A02/A03/A05/A06/A07/A08 remain source-audit preconditions and require separate discriminants. No production correction is authorized before R5.

## 9. Adendo de implementação de produção — 15/12/2026

O estado reproduzido acima é histórico e foi supersedido pela implementação na PR [#1724](https://github.com/leonardo201800478/SUN/pull/1724), branch `production/sms-first-slice-20261215-r1`, código `631e908d96e963d5e5dadd16122c0877b53ee295`.

### BUS-A01 — corrigido no candidato de produção

- `sample`, `sample_with` e `commit_with` aceitam somente o primeiro marcador pendente de cada stream ordenado.
- Um marcador posterior é rejeitado antes da closure ou do efeito.
- Retry de marcador já registrado retorna o registro anterior sem repetir o efeito.
- Snapshot/restore preserva o prefixo aplicado e rejeita snapshots com lacunas em SAMPLE ou COMMIT.
- Probes de conformidade e testes unitários cobrem tentativa fora de ordem, retry e restore.

**Status:** implementação corrigida e testes aplicáveis PASS no SHA da PR. Não é evidência de timing físico nem libera boundaries UNKNOWN.

### BUS-A04 — corrigido no candidato de produção

- O adapter retém um registro terminal limitado à última transação concluída/cancelada, incluindo descritor, estado e registros de sample/commit.
- Retry com a mesma identidade e descritor retorna a mesma `TransactionKey`; o resultado é consultável por `terminal_snapshot(key)`.
- O mesmo ID com descritor diferente retorna `InvalidInput` antes de qualquer mutação.
- O registro terminal integra `Z80BusAdapterSnapshot` e é validado no restore.
- O ledger é de uma entrada: o adapter tem uma única transação em voo e os IDs emitidos pelo Z80 são monotônicos. Ao terminalizar uma transação mais nova, IDs anteriores ficam cobertos pelo watermark e continuam rejeitados, sem reexecução. Essa escolha limita memória e define explicitamente o horizonte de retry do adapter.

**Status:** implementação corrigida e testes aplicáveis PASS no SHA da PR. A semântica de uma entrada não deve ser descrita como histórico ilimitado de todos os resultados terminais.

### Evidência exata

- PR #1724 HEAD: `631e908d96e963d5e5dadd16122c0877b53ee295`.
- R4 bus adversarial probes run #49529607420: SUCCESS.
- SUN V2 CI run #49529607137: SUCCESS.
- Windows x64: `cargo fmt`, `cargo clippy`, testes do workspace e build release: PASS.
- Quality gate `Rust quality and unit regression`: SUCCESS.
- Jobs condicionais não aplicáveis foram SKIPPED, não PASS.
- Nenhuma ROM foi executada; nenhuma captura de gameplay/áudio ou benchmark foi feita.

BUS-A02/A03/A05/A06/A07/A08 continuam fora do escopo desta correção e permanecem abertos conforme suas próprias evidências e gates.
## 10. Adendo de implementação BUS-A02 / BUS-A03 / BUS-A05 — 15/12/2026

PR [#1725](https://github.com/leonardo201800478/SUN/pull/1725), branch `production/bus-effects-recovery-20261215-r1`.

### BUS-A02
- APIs staged de SAMPLE/COMMIT trabalham sobre clone do estado do dispositivo e publicam estado + marcador somente após sucesso.
- Erro/panic em staging deixa o estado original intacto e registra falha conhecida, recuperável somente por comando explícito do owner.
- APIs infallible explicitam efeito único sem caminho de erro. Panic é ambíguo.
- Closure caller-owned genérica que retorna Err ou panica registra Failed + identidade do efeito ambíguo; retry/recovery automáticos são bloqueados.
- O caminho SMS memory usa o commit infallible; outros dispositivos devem provar staging/atomicidade ou permanecer `BlockUnresolved`.

### BUS-A03
- Reversibilidade é declarada por marcador, não inferida como propriedade universal de COMMIT.
- Reversible permite cancelamento local; Irreversible bloqueia com `LateInput`; Unknown bloqueia com `Blocked`.
- Esta implementação não fornece A(E) nem autorização temporal global. BUS-A08 segue aberto.

### BUS-A05
- Falha/recovery são operações distintas, owner-authorized e persistidas em snapshot/restore.
- Recovery não executa efeito; retoma apenas o próximo marcador pendente.
- Efeito ambíguo permanece Failed e não pode ser recuperado por retry idêntico ou comando de recovery genérico.

A disposição final depende dos checks aplicáveis PASS no HEAD exato da PR. BUS-A06/A07/A08 permanecem pendentes; G2 não pode ser marcado integralmente PASS. Nenhum teste com ROM, gameplay, captura externa ou benchmark foi executado.
