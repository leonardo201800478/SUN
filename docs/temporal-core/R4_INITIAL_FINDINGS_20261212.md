# SUN V2 — R4 initial adversarial findings (12/12/2026)

**Gate:** R4 IN PROGRESS — NOT APPROVED
**Code/evidence baseline:** main SHA `82f6aaf1fe8e8264232eb982cf20f259c6f0ae14`
**Prior gate:** R3 APPROVED WITH ACCEPTED LIMITATIONS at `96facb4635fd0b4a7f014df153633d1a9df88de1`.
**Scope:** static review of R1 v0.3.22, R2 v0.3.22, R3 prototypes and candidate `chronos-time`; no production changes.

## 1. R4-N01 — representation, rational ordering and overflow

**Disposition:** PASS WITH LIMITATION — R5 profile contract precondition.
**Severity:** MEDIUM / architectural decision.

### FACT

- `SUN-V2/crates/chronos-time/src/lib.rs` defines `MachineTime(u128)`; `checked_add` and `checked_duration_since` reject overflow/underflow rather than wrapping (lines 10–30).
- `ClockRatio` stores positive reduced `u64` numerator/denominator (lines 89–106).
- `RationalInstant::Ord` compares whole ticks first and then uses `u128` cross-products of `u64` fractional components (lines 65–78). The largest product of two `u64` values is below `u128::MAX`.
- `convert_elapsed` decomposes elapsed ticks into quotient/remainder and uses checked multiplication/addition (lines 337–357). `edge_time_after` uses checked operations for whole-time construction and offset (lines 293–334).
- `preview_advance_to` is non-mutating; `commit_advance` rejects stale previews and updates only after validation (lines 251–285).
- `ClockDomain::restore` recomputes elapsed cycles and phase from registration start and initial phase, then validates the snapshot (lines 217–231).
- The R2 reference corpus has 96 regular vectors and 9 explicit boundary vectors, including `u128::MAX`, overflow, maximum ratio components and edges near the maximum.
- PR #1659 added two test-only discriminants in `crates/chronos-time/tests/r4_representation_boundaries.rs`: rational ordering with components near `u64::MAX`, and `MachineTime(u128::MAX)` checked-add/subtract behavior.
- CI #48932031753 on validated HEAD `f1db838f24119386458c5f1b0b175b98ad3972d6` (tree identical to merge `82f6aaf1fe8e8264232eb982cf20f259c6f0ae14`) passed Rust fmt, Clippy, full SUN-V2 workspace tests and release build. The two new tests passed 2/2.

### HYPOTHESIS / INFERENCE

If the common tick is selected as the NTSC SMS VDP master-clock tick documented in `CLOCK_DOMAIN_RESEARCH.md` (10.738635 MHz), `u128::MAX` ticks span approximately `1.004 × 10^24` years. This demonstrates enormous practical headroom under that conditional unit; it is not an approved profile time base or a physical PAL-M claim.

### UNKNOWN / LIMITATION

- R1 does not freeze the common time unit/epoch for each profile; `MachineTime(u128)` remains a candidate, not an approved production representation.
- PAL-M physical clock details remain UNKNOWN.
- The crate accepts any raw `u128` tick value; profile-specific session limits/epoch policy are not yet defined.
- Boundary tests establish arithmetic behavior, not the maximum lifetime of every future profile or every possible clock ratio.

### R4 decision

No arithmetic overflow defect was found in the reviewed candidate implementation. Preserve `u128` as a strong candidate; do not freeze it in R4. R5 must select the profile common tick/epoch, state supported ratio bounds and maximum session horizon, and preserve checked overflow errors. Do not modify production code before R5.

## 2. R4-N02 — COMMIT versus irreversibility boundary

**Disposition:** OPEN — HIGH / R5 PRECONDITION.
**Severity:** HIGH semantic boundary; affects cancellation and exactly-once bus/device effects.

### FACT

- R1 v0.3.22 §7.3 separates sampling and commit markers. Cancellation is allowed only before the first effect marked irreversible by the operation contract; sampling closes the window only when the contract classifies it as irreversible.
- R1 §16.7 states that a commit applies each write/acknowledge effect exactly once and records it, while cancellation after the first irreversible effect cannot pretend rollback.
- R1 §7.5 maps memory-write commit to the WR deactivation boundary (with the destination's internal acceptance edge profile/device-specific). It does not state that every COMMIT is automatically irreversible, nor does it explicitly require the irreversibility boundary to be strictly later than the commit.
- R2 `transaction_reference.py` defines `Marker.irreversible` defaulting to false (lines 33–37), but `cancel()` rejects whenever `tx.committed` is non-empty, regardless of that flag (lines 321–336). `test_atomicity.py::test_cancel_after_irreversible_commit_is_late_without_rollback` uses a COMMIT marker with the default flag and expects `LateInput` (lines 146–160).
- P-A `p_a_transactions.py::cancel()` uses the same `tx.committed` rule (lines 415–438).
- The R3 shared transaction core separates effect application from irreversibility: `commit_effect()` records the COMMIT ledger (lines 540–563); `apply_irreversibility_boundary()` records a separate boundary ledger (lines 566–609); `cancel()` rejects after an applied boundary, otherwise preserves the committed prefix and cancels only the pending suffix (lines 687–718).
- R3 `_validate_spec()` requires the declared irreversibility boundary to be **strictly later** than its target effect (`boundary.at_common <= target.at_common` is rejected, lines 151–168). The existing test `test_boundary_descriptor_must_be_strictly_after_target_effect` confirms that a coincident boundary is rejected.
- Historical decision `R4_010_DISPOSITION_2026-11-29.md` records owner-authorized alternative C: separate effect application and irreversibility, preserve R2 unchanged, and use a strict-after candidate-local boundary. That decision is preserved as history, but the current R4 reset requires revalidation against the full R1 v0.3.22 boundary mapping.

### OBSERVATION

R2/P-A and R3 P-D/P-E intentionally differ for a COMMIT applied before an explicit irreversibility boundary. The R3 model cannot represent a contract in which an effect becomes irreversible at the same instant as its COMMIT. The strict-after rule may be correct for some operations, but the reviewed R1 contract does not establish it as universal. The R3 local `cancel(book, identity)` API does not receive an explicit cancellation timestamp; when a declared boundary is at the current progress frontier but not yet applied, it returns `BLOCKED`, and after boundary application it returns `LATE_INPUT`. This is a pending local-boundary resolution state, not a direct implementation of global A(E). A(E) is the maximum over the complete participant set and must remain a separate admission check. The complete case matrix is in [R4_N02_BOUNDARY_SEMANTICS_20261212.md](R4_N02_BOUNDARY_SEMANTICS_20261212.md).

### R4 decision

The earlier alternative C remains a valid candidate for operations whose contract defines a later irreversibility boundary. It is **not accepted as a universal rule** until each supported SMS bus/device effect is mapped.

**Required discriminating cases before R5:**
1. Reversible COMMIT with no irreversible boundary: cancellation after COMMIT preserves the applied prefix and cancels only the pending suffix.
2. Irreversible effect whose boundary coincides with COMMIT: commit and irreversibility must be atomic; cancellation at/after that frontier is LateInput.
3. Later irreversibility boundary: cancellation before the boundary is admitted; after it is LateInput.
4. Irreversible SAMPLE versus reversible SAMPLE.
5. Snapshot/restore at the cut before, at and after each boundary, with no duplicate or lost effect.

R5 must choose the operation-contract mapping and candidate representation. If any supported operation needs a coincident boundary, the R3 strict-after candidate must be extended or replaced before R5 approval. The candidate-local BLOCKED-at-frontier behavior must also be reconciled with global A(E) and the required no-insertion-precedence semantics. Preserve R2 unchanged and keep the differential exclusion explicit. No production transaction semantics are approved.

## 3. R4-N03 — W06/W07 simultaneity and physical ordering

**Disposition:** PASS WITH ACCEPTED LIMITATION.
**Evidence baseline:** R3 source snapshot `1dce14e...` (tree unchanged by the test-only R4-N01 PR); R3 suite CI #48930902013, 540/540 PASS.

### FACT

- P-D `_ordered_same_instant()` constructs pair relations from explicit constraints and validated phase bases. Missing/unknown non-commutative relations return unresolved; the claim/close paths return `IndeterminateCausalOrder` without mutating state.
- P-D only treats a pair as commutative when both events declare commutativity and no explicit relation descriptor overrides the missing relation. If multiple topological choices remain, all ready pairs must be explicitly commutative; identity sorting is then a deterministic serialization order, not a physical precedence claim.
- P-E `_choose()` uses dependency ancestry, explicit pair constraints and validated phase evidence. Unknown/cyclic simultaneous groups return `IndeterminateCausalOrder`. Cached commutative groups require an explicit commutative relation for every pair and exclude dependency/phase-ordered pairs.
- W06 tests preserve UNKNOWN across distinct phase bases (`test_w06_distinct_phase_bases_remain_unknown_against_r2_baseline`) and only compare phase evidence within one validated basis.
- W07 tests cover unknown B/C in both requested orders, explicit B→C and C→B relations, inconsistent microstep assignments, cycles, commutative pairs and atomic exhaustion.

### LIMITATION

The prototypes establish conservative software behavior, not physical electrical precedence. W06 remains UNKNOWN; W07 physical B/C relation remains UNKNOWN/BLOCKED. Microstep levels are logical ordering metadata and cannot be treated as measured Z80/VDP phases.

**Decision:** current P-D/P-E algorithms do not promote insertion order or thread order to physical precedence. Keep W06/W07 limits accepted; R5 must preserve UNKNOWN/Indeterminate semantics unless new primary evidence is introduced.

## 4. R4-N04 — W09 snapshot/restore/replay scope

**Disposition:** ACCEPTED — CANDIDATE-LOCAL ONLY.

### FACT

- `r3_candidate_snapshots.py` explicitly captures candidate P-D/P-E state, agenda/synchronization records, cancellation records, shared W08 TransactionBook and input cursor using canonical typed serialization and SHA-256.
- Its module contract explicitly states that it is not a full machine snapshot and does not include CPU/VDP/PSG/IRQ state absent from the candidates.
- W09 tests cover replay after restore, generations and partial effect ledgers, and explicitly assert that aggregate acknowledge state remains candidate-local without an R2 device ledger.
- `pd_r2_snapshot_projection.py` and `pe_r2_snapshot_envelope_audit.py` are scoped projections/envelope audits; they do not establish full machine snapshot equivalence.

### Decision

W09 remains CANDIDATE-LOCAL and is not a blocker to R4 so long as no architecture claim upgrades it to a complete SMS machine snapshot. R5 must specify the full machine snapshot boundary: CPU architectural/microstate, bus transactions, memory/mappers, VDP, PSG/FM where applicable, IRQ/NMI state, event queue, pending transactions and replay cursor.

## 5. R4-N05 — C16 performance and resource evidence

**Disposition:** OBSERVATION — SYNTHETIC; NO CANDIDATE WINNER.

- The exact 96-point P-A/P-D lifecycle/microstep matrix is documented in `R3_C16_RESOURCE_AUDIT.md` §14.
- P-D has a higher median per-fixture p50 in contextual publication, cancellation arbitration, dispatch, completion and microstep admission; cancellation admission is mixed. This is a Windows CPython 3.14.10 synthetic observation.
- CPU-time was SKIPPED_COARSE_RESOLUTION; `tracemalloc` does not measure total allocation churn, native heap or process RSS.
- No Rust runtime, hardware SMS, integrated audio/video, frame pacing, input-to-photon or 60 FPS result exists.

**Decision:** retain the evidence, select no candidate and do not extrapolate Python measurements to Rust/runtime performance.

## 6. R4-N06 — R2 independence and R2-B derivation

**Disposition:** PASS WITH SCOPE.

### FACT

- `verification/r2_reference/` contains a self-contained Python reference model and tests using the standard library and modules within that package. The source tree contains no import from `benchmarks/r3` or `verification/r2b_candidate`.
- `verification/r2b_candidate/` is a separately materialized/derived candidate package; it is not a second independently authored oracle. Its existence does not create an independent differential authority.
- The R2 v0.3.22 closeout remains approved. The R3 C16 CI did not rerun the R2 full suite because R2 was not changed; R2 job SKIPPED is not a new PASS. Protected R1/R2 content hashes remained unchanged in the R3 validation report.

**Decision:** preserve R2 as the only independent oracle, keep R2-B DERIVED, and do not count R2-B as an independent vote. Reopen R2 only for a material defect or normative contradiction with reproducible evidence.

## 7. R4-N07 — host/time authority isolation

**Disposition:** PASS BY CURRENT STRUCTURAL SEPARATION; RUNTIME INTEGRATION NOT YET VALIDATED.

### FACT

- `SUN-V2/Cargo.toml` workspace members are backend temporal, CPU, bus, memory, VDP, PSG and benchmark crates. No desktop/GUI host crate is a member.
- The inspected `SUN-V2/crates/` source contains no dependency or reference to Slint, WGPU, CPAL, SDL3, VSync or OS presentation callbacks.
- V2 host integration has not yet been implemented. The absence of host integration prevents a current runtime test of the boundary.

**Decision:** the current workspace boundary is consistent with the architecture contract. R5 and later integration must preserve coarse-grained calls only; GUI, renderer, audio, input and OS must never advance virtual time, execute instructions or own hardware state. This is a design-level PASS, not runtime evidence.

## 8. R4-011 / R4-012 — revalidação histórica de TransactionBook e W09

**Disposição:** CLOSED WITH ACCEPTED LIMITATIONS para o protótipo descartável; não representa snapshot integral SMS.

### R4-011 — invariantes e política de preflight

**FACT:** `test_r4_011_disposition_policy.py` verifica:
- estado CANCELLED não pode reter `ready_marker` ou `wait_source` (S8);
- `failure` após recovery permanece diagnóstico histórico, enquanto `state` governa o lifecycle (S9);
- `capture` e `restore` executam preflight do TransactionBook inteiro para P-D/P-E e rejeitam irmão estruturalmente inválido sem alterar o estado ativo.

A disposição histórica aceita restringe preflight global a `submit`, `reach_next_marker`, `recover`, `capture` e `restore`; os demais mutadores são target-local e preservam irmãos inválidos. `apply_irreversibility_boundary()` integra o grupo target-local. A política está documentada em `R4_ADVERSARIAL_REVIEW.md` e nos addenda R4-011.

**Decisão:** manter a política aceita para o modelo candidato. Reabrir somente se surgir contraexemplo de invariantes ou se a integração R5 exigir semântica global diferente. O resultado é candidate-local e não demonstra hardware.

### R4-012 — canonicalização e restore semântico

**FACT:** `test_r4_012_canonical_snapshot_encoding.py` verifica que P-D/P-E restore e replay rejeitam frações equivalentes mas não reduzidas; o cursor e o estado ativo permanecem inalterados. `test_r4_012_snapshot_semantic_restore.py` altera o ledger de duração de TransactionBook mantendo um digest válido e confirma rejeição semântica atômica. `r3_candidate_snapshots.py` usa schema versionado, tipos registrados, racionais exatos, hash de payload e validação semântica antes de produzir estado restaurado.

**Decisão:** manter canonicalização e rejeição atômica como evidência válida de W09 candidate-local. O digest SHA-256 é integridade do payload, não autenticação. P-D/P-E continuam sem CPU/Z80, barramento, IRQ/NMI, VDP, PSG/YM2413 e estado integral da máquina SMS. R1 C11 permanece requisito futuro de integração pós-R5.

### Execução e limite

Os testes acima estão na suíte R3 validada em CI #48930902013 (540/540 PASS, Windows x64, Python 3.14.10). O R3 closeout aceitou explicitamente o escopo candidate-local. Não repetir campanha externa para os mesmos findings; reavaliar somente se R4 encontrar risco novo/material.

## 9. R4-N08 — WAIT/TW, IRQ/NMI and acknowledge model

**Disposition:** PASS WITH SCOPE — R5 profile/integration precondition.

### FACT

- R1 §8 and §16.8 distinguish automatic Z80 TW, external WAIT and fixture WAIT. External WAIT is sampled only at documented Z80 points; each active WAIT consumes a TW and is resampled. UNKNOWN source/level cannot be treated as inactive.
- R1 §9 and §16.9 separate device line level/transitions, CPU observation/acceptance, NMI edge state and INT acknowledge transaction. EI delay, IFF, NMI priority and acknowledge are CPU/bus semantics, not arbitrary scheduler priority.
- R1 §7.5 and §16.9 require INT acknowledge vector sampling to be separate from any device-side effect/commit. If device effect or commit boundary is UNKNOWN, snapshot during the ambiguous acknowledge window is UnsupportedSnapshot.
- R2 `wait_reference.py` and `test_wait.py` cover automatic TW budgets (including two TWs for INT acknowledge), external WAIT resampling, UNKNOWN blocking without progress, fixture provenance, rejection of pin sampling for NONE profile and prohibition on completing a cycle while WAIT remains active.
- R2 `irq_reference.py` and `test_irq.py` separate line transitions, CPU sample points, EI delay, IFF, NMI falling edge, NMI priority, vector sample exactly-once, profile-specific device commit and UnsupportedSnapshot for UNKNOWN acknowledge effect/boundary.

### OBSERVATION / LIMITATION

These are abstract R2 reference-model tests, not Z80 production integration or physical cartridge WAIT/VDP acknowledge measurements. R2 remains approved in v0.3.22; the R3/R4 workflows did not rerun the R2 full suite, so this is not a new CI PASS. The exact physical WAIT source and SMS device-side INT acknowledge effect/commit remain profile-specific UNKNOWN until supported by evidence.

### Decision

The contract/reference model separation is consistent with R1. R5 must bind each supported SMS device/profile to explicit WAIT source policy and INT acknowledge effect (`NONE`, `COMMIT` with boundary, or UNKNOWN). The actual Z80 core must own instruction-end INT/NMI acceptance and EI/IFF semantics; CHRONOS only coordinates causal line transitions and transactions. Do not infer WAIT presence, vector capture edge or device commit from the generic model.

## 10. R4-N09 — transaction lifecycle, WAIT/TW accounting and exactly-once

**Disposition:** PASS WITH SCOPE — R5 bus/Z80 integration precondition.

### FACT

- R1 §7.3/§16.7 defines stable transaction identity/generation, origin/destination/operation/profile, admission/start/duration, WAIT/TW accounting, ordered SAMPLE/COMMIT markers, exactly-once effects, cancellation, failure and explicit recovery.
- R3 `r3_transaction_core.py` represents those fields in `TxSpec`/`Transaction`; `submit()` is idempotent for the same identity+descriptor and rejects a divergent descriptor; `reach_next_marker()` advances only to the next declared marker; `sample_marker()` and `commit_effect()` preserve their ledgers and make identical retries idempotent; `complete()` requires all markers/duration; `fail()` preserves the applied prefix; `recover()` is explicit and resumes only pending work.
- The R3 core separates automatic TW count from external/fixture WAIT source. `enter_waiting()`/`release_waiting()` preserve source provenance; `consume_tw()` accounts automatic and external/fixture TWs separately.
- `test_r3_shared_transactions.py` covers full SAMPLE/COMMIT/WAIT/TW/completion lifecycle, generation in stable identity, distinct WAIT sources, and failure recovery with exactly-once COMMIT. These tests passed in R3 CI #48930902013 (540/540 overall).
- R4-011 preflight/target-local mutation and R4-012 canonical snapshot/semantic restore were revalidated in section 8.

### LIMITATION

This is a candidate-local transaction model. It does not implement Z80 instruction-level WAIT sampling, physical bus pins, memory/VDP/PSG side effects, global A(E) participant collection or full machine snapshot. R2 remains the independent abstract reference; no new R2 full-suite run occurred in the R3 CI. R4-N02 COMMIT/irreversibility boundary remains OPEN/HIGH and limits any production interpretation.

### Decision

The lifecycle/ledger/recovery invariants are internally consistent in the tested abstract scope. Keep this disposition PASS WITH SCOPE. R5 must integrate the contract with actual Z80 M-cycles/TW, external WAIT sampling, bus transaction ownership, device-specific commit/irreversibility and IRQ acknowledge effects. Do not infer that this prototype proves physical timing or production exactly-once behavior.

## 11. R4 remaining work

- Resolver R4-N02 com casos discriminantes: COMMIT reversível, fronteira irreversível coincidente, fronteira posterior, cancelamento no limite e snapshot/restore antes/depois.
- Revisar transações de barramento suspensíveis/retomáveis, exactly-once, commit/irreversibilidade e snapshot de transações pendentes.
- Verificar como os contratos WAIT/TW/IRQ/NMI/acknowledge triados serão ligados ao Z80 real e aos perfis SMS na fase pós-R5; não implementar essa integração em R4.
- Revisar consistência final entre R1, R2, R3 e a baseline CHRONOS, mantendo todos os UNKNOWN e limites aceitos.
- Fazer revisão adversarial interna final, dispor findings e registrar decisão R4 no SHA exato.

## 12. External inspection decision

No external inspection is requested during R4. N01 is disposed with a profile-bound limitation; N02 remains open because the internal R1/R2/R3 comparison exposed a semantic boundary that must be resolved before R5. This issue is addressable through internal contract/test work; external review is not currently necessary. Reconsider only after the full R4 phase is complete if a material question remains.

## 13. Gate state

R4 remains **IN PROGRESS — NOT APPROVED**. R5 remains BLOCKED. No candidate is selected. No production CHRONOS/V2 code is authorized before R5 approval.

## 14. Addendum R4-N02 — incremento de fronteira coincidente (12/12/2026)

PR #1667 foi integrada à `main` por squash merge SHA `2dd0c140d6f8e824ddb20c0a07ec3e0c6308cb52`; HEAD validado da PR `d94ab573296292b7244928633685dec02aabe908`. CI #48934644166 SUCCESS no HEAD exato.

### Evidência executável

- Suíte completa `unittest discover -s . -p test_*.py -v`: 550/550 PASS, 0 falhas, 0 erros, Windows Server 2025 x64 / Python 3.14.10.
- Foram adicionados casos para COMMIT reversível sem boundary, SAMPLE reversível/irreversível, COMMIT/SAMPLE com boundary coincidente, retry idempotente, falha/recovery, cancelamento no instante coincidente, snapshot P-D/P-E antes/depois e rejeição de estado intermediário forjado.
- O primeiro SHA `056309f6fe9547623ad435d5d4ef3aac45324542` falhou em dois testes de cancelamento no frontier coincidente. A causa foi reproduzida: cancelamento era aceito antes do marker-alvo, embora a boundary coincidisse com o frontier. A guarda foi corrigida para bloquear qualquer boundary não resolvida com `at_common <= progress_common`; a suíte completa no SHA final passou.
- CI #48934644166: change-impact, R3 tests, source package, docs hygiene, matrices P-A baseline/deadlines/W03-W04/W06/W07/W08/W09, P-D/P-E e P-A/P-D, e quality/unit aggregation SUCCESS. R2 independent, Rust workspace, PSG e demais jobs não aplicáveis SKIPPED.
- R1/R2 protegidos sem alteração. Nenhum código de produção CHRONOS/V2 alterado; nenhuma seleção de candidato.

### Revisão cruzada R4-A a R4-F

| Faixa | Findings | Disposição atual |
|---|---|---|
| R4-A — representação e causalidade temporal | N01, N02 | N01 PASS WITH LIMITATION; N02 OPEN/HIGH. A representação coincidente agora existe no protótipo, mas falta mapping físico por operação/dispositivo/perfil. |
| R4-B — deadlines, admission e simultaneidade | N03 e contratos A(E) | PASS WITH ACCEPTED LIMITATION. A(E) permanece global e usa todos os participantes/conversões; W06 UNKNOWN e W07 UNKNOWN/BLOCKED. |
| R4-C — bus, transações e interrupções | N08, N09 e N02 | PASS WITH SCOPE para protótipos WAIT/TW/IRQ/NMI/lifecycle. O ledger Rust atual ainda assume COMMIT irreversível e usa flag booleana global para SAMPLE; não é selecionável sem revisão N02. |
| R4-D — snapshot/restore/replay | N04, R4-011, R4-012 | ACCEPTED CANDIDATE-LOCAL ONLY. P-D/P-E preservam ledgers nos testes; não há snapshot integral SMS. |
| R4-E — desempenho e recursos | N05/C16 | OBSERVATION — SYNTHETIC; NO CANDIDATE WINNER. Nenhuma extrapolação para Rust ou gameplay. |
| R4-F — isolamento host/tempo | N07 | PASS BY STRUCTURAL SEPARATION; runtime integrado ainda NOT RUN. |

### Decisão do gate

R4 permanece IN PROGRESS / BLOCKED — NOT APPROVED. O critério essencial de N02 não foi satisfeito: as fronteiras de aceitação de RAM/mapper, VDP, PSG, 315-5216, status/data reads e INT acknowledge ainda não estão mapeadas por operação/dispositivo/perfil com evidência primária ou medição discriminante. A(E) continua separado e não é implementado pelo TransactionBook isolado. A divergência com o ledger Rust candidato também permanece.

Não foi solicitada inspeção externa nesta etapa: o bloqueio decorre de evidência técnica ausente e mapping incompleto, não de uma interpretação interna que um auditor externo possa resolver sem novos dados. Reavaliar somente ao final da R4 se surgir questão material de independência.

R5 continua BLOCKED; nenhuma produção CHRONOS/V2, integração real Z80/barramento, seleção de candidato ou alteração de R1/R2 é autorizada por este incremento.

## R4-N02 VDP source differential checkpoint — 13/12/2026

The pinned Mesen2/MAME source comparison is documented in [R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md](R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md).

- **OBSERVATION:** Mesen2 defers SMS VRAM/CRAM data writes to modeled available VDP slots; MAME applies them synchronously in its data-write handler. Mesen2 explicitly leaves back-to-back writes while a previous write is pending as a TODO.
- **OBSERVATION:** both references expose destructive status-read effects and buffered read/address advancement, but their exact state-clearing and scheduling models are not identical.
- **UNKNOWN:** neither source establishes the physical 315-5124 acceptance/irreversibility edge. Neither callback order nor VDP slot dispatch is promoted to hardware fact.
- **NOT RUN:** Mesen2/MAME runtime differential, SMS VDP Test v1.31 re-execution and physical capture.
- **Disposition:** no VDP write plan selected; VDP write integration remains BLOCKED. N02 remains OPEN/HIGH because operation/device/profile irreversibility mapping is incomplete. A(E) remains global and separate from the local device boundary.

Next R4 action: implement only disposable diagnostic fixtures for VDP-W01..W05, VDP-R01, VDP-C01, VDP-S01 and VDP-SNAP01 as listed in the audit. Preserve the current device-state core and do not change production Rust, R1 or R2.
