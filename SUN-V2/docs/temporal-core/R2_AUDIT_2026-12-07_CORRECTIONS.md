# SUN V2 — R2 audit corrections and documentary reconciliation
**Date:** 07/12/2026
**Repository:** `leonardo201800478/SUN`
**Main baseline for this reconciliation:** `27137db560cb8c933a6db2034f7b464d195daf0a`
**R1 authority:** v0.3.21, approved and unchanged
**Gate:** R2 remains `BLOCKED / NOT APPROVED`
## 1. Evidence boundary
PR #1580 published the R2 reference candidate at merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`. CI #47833816043 is SUCCESS on that executable predecessor: R2 378/378 tests and 57/57 mutants KILLED; R2-B 401/401 tests and 23/23 mutants KILLED; P_d/H_d PASS. The later documentation commit and the correction PRs do not inherit that result.
The correction cycle below records each exact PR, merged SHA or current head SHA, and the CI run that applies to it. A result is never transferred between different SHAs. No skipped subsystem is described as PASS.
## 2. R1 blob/commit reconciliation
| Item | Identifier | Meaning |
|---|---|---|
| R1 approval commit | `8315d78acb2105be9b02a005d5a2eebb12e2b81a` | Merge commit for PR #1572 |
| R1 approved normative content | `052187cb417d51fd9c3a3b91541a66621f19156e` | Git blob SHA at the R1 v0.3.21 approval point |
| Administrative update | PR #1573, merge SHA `876558c061eeec387a75facb153035f265619b98` | Governance/status synchronization after approval |
| Current R1 file blob at the correction baseline | `090f9b271f36e59933e645f7c16d1c30862bf64a` | Administrative revision of the approved document |
The content comparison between approved blob `052187...` and current blob `090f9...` shows governance/administrative changes only. No normative R1 clause changed. These are Git blob SHAs, not commit SHAs or SHA-256 file checksums. R1 v0.3.21 remains immutable throughout this correction cycle.
## 3. R2-AUD correction PRs
| Finding | PR | Final merge SHA / current head SHA | CI evidence | Disposition |
|---|---:|---|---|---|
| AUD-001 | [#1582](https://github.com/leonardo201800478/SUN/pull/1582) | Merge `ddf9406033b5531ecd6d38a4cb593d0b17b4ed3f` | #47863668099 SUCCESS; 384/384 tests; 57/57 mutants KILLED | **MERGED** |
| AUD-002 | [#1583](https://github.com/leonardo201800478/SUN/pull/1583) | Merge `27137db560cb8c933a6db2034f7b464d195daf0a` | #47868687909 SUCCESS; 397/397 tests; 58/58 mutants KILLED | **MERGED** |
| AUD-003 | [#1584](https://github.com/leonardo201800478/SUN/pull/1584) | Merge `6346e7b526db32d104ed200c9137edd968974829` | #47863807830 SUCCESS; 386/386 tests; 57/57 mutants KILLED | **MERGED** |
| AUD-004 | [#1585](https://github.com/leonardo201800478/SUN/pull/1585) | Merge `0bda97409892564a73a5f18f5f1bb35a4d51847b` | #47865518505 SUCCESS; 387/387 tests; 57/57 mutants KILLED | **MERGED** |
| AUD-005/006 | [#1586](https://github.com/leonardo201800478/SUN/pull/1586) | Merge `aa45c205759f95bd82cbde64b37bd673e8fe8ecb` | #47866216417 SUCCESS; 395/395 tests; 57/57 mutants KILLED | **MERGED** |
| AUD-007 | [#1587](https://github.com/leonardo201800478/SUN/pull/1587) | Merge `e6d1c6b548b929bfc9a158206c4f99548d9ebc5f` | #47844329252 SUCCESS; R2/R2-B mutation-runner checks PASS | **MERGED** |
| AUD-008 | [#1588](https://github.com/leonardo201800478/SUN/pull/1588) | Merge `516d5c8737d3d03a1ff2aebd08647698d3785183` | #47870554968 SUCCESS; docs patch hygiene and full required CI PASS | **MERGED** |
### AUD-001 — deadline generation precedence
Generation monotonicity and prior-generation terminality are checked before participant completeness and temporal/resource admission classification. Directed regressions and a discriminating mutation pass on the merged candidate.
### AUD-002 — replay batch/resource preflight
The correction makes whole-batch structural validation the single authority for participant contracts, duplicate identities and retry boundaries. Resource ledger/capacity preflight precedes temporal LateInput classification. Resource reservations and replay state remain unchanged when a later event fails temporal admission. The temporal rollback regression covers a batch whose later event has a higher participant frontier. The final candidate consolidates the R2 mutation inventory with the snapshot mutants introduced by AUD-005/006 and adds the batch-preflight discriminator. CI #47868687909 passed 397/397 tests and 58/58 mutants on candidate head `7981c780e87a224631f641387eb1196cb30b87bc`; PR #1583 is MERGED at `27137db560cb8c933a6db2034f7b464d195daf0a`.
### AUD-003 — replay horizons and closed watermark
Reject horizons behind participant progress or W, and accepted inputs at/before W that remain unapplied. Validate state before the idempotent target-equals-frontier path. Preserve state on rejection. Merged after 386/386 tests and 57/57 mutants passed.
### AUD-004 — participant taxonomy
Empty required participant sets and undeclared owners are InvalidInput; a declared but incomplete participant set remains Blocked. Publication and cancellation classification use parity fixtures. Merged after 387/387 tests and 57/57 mutants passed.
### AUD-005/006 — snapshot cross-ledger invariants
Validate deadlines, pending cancellation records, transactions, WAIT cycle state, replay effects, component payloads and restore descriptors consistently. A pending cancellation is a separate `CancellationRecord` referencing a `Scheduled` deadline; the snapshot model has no `DeadlineState.CANCEL_PENDING` enum value. The tests avoid inventing one. Preserve `phase_order` as an exact integer without imposing an unsupported physical range. Merged after 395/395 tests and 57/57 mutants passed.
### AUD-007 — mutation-runner isolation
Execute only each mutant's declared fully qualified target tests. Bound subprocess execution to 60 seconds; timeout is ERROR, never KILLED. A nonzero process exit cannot be overridden by a success report. Merged after full CI success.
### AUD-008 — documentary reconciliation
Update the project status, R1 blob identity, R2 publication history, correction PRs and evidence boundaries. The documentary reconciliation is integrated by PR #1588. All AUD-001–008 correction PRs are merged; R2 remains BLOCKED only for the independent audit, formal closeout and explicit owner approval.
## 4. Required acceptance evidence
- Reproduce the counterexample or document why the base already contains a partial mitigation.
- Run directed regressions and the complete owning R2/R2-B suite.
- Run mutation tests; every mutator must be KILLED by its declared target and discriminating assertion.
- Confirm that no unrelated test kills a mutant, no false PASS/KILLED is possible, and exit-code/timeout handling is correct.
- Verify atomicity across replay state, resource ledgers, cursor, watermark, horizons, registry and effects.
- Record exact SHA, Python/OS versions, test/mutation totals, report hashes and CI run.
- Keep R1 and production CHRONOS/V2 unchanged.
## 5. Architectural and governance boundaries
- `r2_reference/` remains the primary R1 reference oracle, subject to the independent audit and formal R2 approval.
- `r2b_candidate/` remains experimental/differential; passing tests do not make it an independent equivalent oracle.
- Shared modules are shared evidence, not proof of oracle independence.
- Synthetic phase metadata is not physical timing evidence.
- R2-B lifecycle-only behavior and non-comparable paths remain explicitly bounded.
- R3 remains blocked. R4 and R5 remain not approved.
- No production CHRONOS/V2 code is authorized before R5.
## 6. Next sequence (status atualizado após auditoria Manus)
1. Reauditar independentemente o HEAD pós-PR #1598; a correção integral AUD-001 foi integrada, mas o parecer Manus original não pode ser promovido a PASS sem nova execução independente.
2. Registrar decisão explícita do responsável para AUD-004 (classificação de conjunto vazio/owner ausente) e AUD-006 (proveniência/binding de phase_order), sem modificar R1 v0.3.21.
3. Delimitar formalmente os caminhos comparáveis e não comparáveis de R2-B para AUD-005; R2-B não é segundo oracle equivalente.
4. Reauditar o oracle R2 no SHA pós-correções, executar as suítes/mutações aplicáveis e documentar SHA/artefatos/CI.
5. Manter R2 BLOCKED até revisão independente, closeout e aprovação explícita do responsável.
**Current recommendation:** `BLOCKED`. PR #1593 integrou a correção inicial AUD-001 (CI #47893017695 SUCCESS); PR #1596 integrou AUD-002 candidate-local (CI #47893990469 SUCCESS). PR #1598 integrou o follow-up de AUD-001 (merge `a87403b79ee0a2e81b6086d787c42f539a99b175`; CI #47894698682 SUCCESS). PRs #1594/#1597 foram fechadas como substituídas.

## 7. Final functional correction integration — 07/12/2026

AUD-002 was merged by PR #1583 at `27137db560cb8c933a6db2034f7b464d195daf0a`. CI #47868687909 completed SUCCESS on candidate head `7981c780e87a224631f641387eb1196cb30b87bc`: 397/397 tests PASS and 58/58 mutation checks KILLED; Rust workspace regression, PowerShell tooling, V1 isolation, change-impact and quality/unit regression PASS. The 58-mutant campaign retains the existing replay/deadline/snapshot checks and adds the batch preflight discriminator. No mutation was dropped to obtain a green result.

All audit correction PRs AUD-001–008 are merged: #1582–#1588. PR #1589 synchronized the final status summaries at main SHA `3b5b639ea2dc71f3529f789df9da5bb4e10f5eb1`, CI #47871410288 SUCCESS. R2 remains BLOCKED / NOT APPROVED pending the independent Antigravity audit, formal closeout and explicit owner approval.


## 8. AUD-008 final integration — 07/12/2026

PR #1588 was merged to main at `516d5c8737d3d03a1ff2aebd08647698d3785183`. CI #47870554968 completed SUCCESS on head `09f939bfe39fb139bebdea22260a2b99f88ec59d`: Windows Rust workspace regression, PowerShell tooling, V1 isolation, change-impact, CHRONOS R2 Python reference suite, documentation patch hygiene and Windows x64 quality/unit regression all PASS. All eight correction PRs #1582–#1588 are integrated. This does not approve R2: the independent Antigravity review, formal R2 closeout and explicit owner approval remain pending. Generate a replacement audit brief from the current `main` branch tip, resolving its SHA immediately before the audit.


## 9. Final status synchronization PR #1589 — 07/12/2026

PR #1589 was merged at `3b5b639ea2dc71f3529f789df9da5bb4e10f5eb1`; CI #47871410288 SUCCESS on candidate `f85c97accd420e5edea36c4be890c29762b0c0b8`. It corrects the final documentation state after AUD-008 itself was merged by #1588. All eight audit correction PRs #1582–#1588 are integrated, and the post-merge status synchronization #1589 is integrated. R2 remains BLOCKED / NOT APPROVED pending the independent Antigravity audit, formal closeout and explicit owner approval. Generate the new audit brief against the current main branch tip, resolved immediately before the audit.


## 10. Dynamic audit target synchronization — 07/12/2026

PR #1591 was merged at `6e052615619c2348c4bf720a7bdf0827d3cc6240`; CI #47872825748 SUCCESS. It removes the stale hardcoded future-audit SHA and requires the next independent Antigravity brief to resolve the live `main` branch tip immediately before execution. The correction PRs AUD-001–008 remain fully integrated. R2 remains BLOCKED / NOT APPROVED until independent audit, formal closeout and explicit owner approval.


## 11. Auditoria independente Manus — 07/12/2026

**Alvo:** `main` SHA `1518fea3c79a88bea6762c90ce60cb87bdf36b3e`.
**Método declarado:** checkout somente leitura, inspeção estática e testes focalizados; nenhum arquivo rastreado alterado; worktree limpo ao final.
**Parecer:** **B — BLOCKED**. A auditoria não executou CI integral, suíte completa nem campanha integral de mutação no SHA auditado.

| Finding | Resultado Manus | Tratamento |
|---|---|---|
| AUD-001 | FAIL no oracle R2 principal e em R2-B: precedência de geração/terminalidade incorreta | PR #1593 integrada (CI PASS); follow-up #1598 moveu a guarda também antes da validação de conversões (CI #47894698682 PASS) |
| AUD-002 | FAIL somente em R2-B: prefixo de lote publicado após falha tardia e ledger de efeitos inconsistente | PR #1596 integrada (CI #47893990469 PASS); PR #1594 foi fechada como substituída |
| AUD-003 | PASS focalizado, 60 testes | Não promove cobertura integral |
| AUD-004 | NEEDS CONTRACT INTERPRETATION | Conjunto vazio/owner omitido; decisão do responsável necessária |
| AUD-005 | BLOCKED para comparação diferencial snapshot/replay R2-B | Cursor reduzido não equivale a ReplayLog completo; testes são candidate-local |
| AUD-006 | NEEDS CONTRACT INTERPRETATION | Prova/proveniência de phase_order não está totalmente formalizada no R1 |
| AUD-007 | PASS focalizado, 19 testes por árvore | Campanha completa de mutação NOT RUN |
| AUD-008 | FAIL | Matriz R2-B e WORK_STATE continham autoridade/status conflitantes; correção documental nesta branch |

**Limite arquitetural:** R2 continua sendo o único oracle de referência. R2-B é candidato derivado e diferencial restrito; resultados, testes e CI não são transferidos entre árvores/SHAs. R1 v0.3.21 permanece imutável. R3–R5 e código de produção CHRONOS/V2 continuam bloqueados.


## 12. Interpretações propostas para ratificação do responsável (AUD-004/AUD-006)

Estas propostas **não alteram R1 v0.3.21** e ainda não são decisão aprovada. Devem ser ratificadas antes de modificar a semântica do oracle.

### AUD-004 — conjunto de participantes esperado

**Proposta:** tratar o conjunto declarado como parte do descritor da classe de entrada:
- classe sem declaração, conjunto vazio ou owner fora do conjunto declarado → `InvalidInput` (descritor estruturalmente inválido);
- conjunto declarado não vazio, owner incluído, mas um ou mais participantes esperados ainda ausentes do estado → `Blocked` (contrato declarado, estado causal ainda incompleto).

**Justificativa:** distingue descritor impossível/inválido de dependência transitória ainda não disponível. A proposta é compatível com a taxonomia estrutural/participantes de §16.12, mas R1 não explicita os dois subcasos; requer ratificação.

### AUD-006 — prova de `phase_order`

**Proposta:** igualdade de strings `phase_evidence` não é prova suficiente por si só. Uma ordem de fase só pode ser usada quando a evidência estiver vinculada a um registro de relação profile-owned contendo, no mínimo, perfil, revisão do perfil, escopo, identificador da evidência e relação/direção entre as fases. Sem binding válido ou com escopo/revisão incompatível, retornar `IndeterminateCausalOrder`; não fechar watermark nem ordenar conflito não comutativo.

**Justificativa:** conserva a proibição de inferir fase física e exige proveniência verificável no modelo R2. A estrutura de dados e o mecanismo de validação são decisões de modelagem R2, não emenda ao texto normativo R1; requer ratificação antes de alterar o oracle principal.


## 13. R2 follow-up — AUD-004/AUD-006 and admission precedence (08/12/2026)

The follow-up PRs are open and must be evaluated on their exact heads:

| PR | Scope | HEAD | CI | Current disposition |
|---|---|---|---|---|
| [#1600](https://github.com/leonardo201800478/SUN/pull/1600) | AUD-004 — per-input participant classes | `487b7f6e5e1c8af75ba48bc9ec6b44ba050f9184` | No `pull_request` workflow run found for this SHA | OPEN; CI evidence missing |
| [#1601](https://github.com/leonardo201800478/SUN/pull/1601) | AUD-006 — profile-owned phase relations | `a7f32aedc5ae3b5766cd53088306486b63c507d1` | #47955746385 SUCCESS | OPEN; independent review pending |
| [#1602](https://github.com/leonardo201800478/SUN/pull/1602) | Admission precedence before phase validation | `6cdffd79fc00bd970a79d886708bb74abf62d3b4` | #47989647395 SUCCESS | OPEN; independent review pending |

CI #47989647395 is tied to the exact HEAD `6cdffd79fc00bd970a79d886708bb74abf62d3b4` and produced:

- Primary R2 reference oracle: 409 tests, 0 failures, 0 errors; 58/58 mutation targets KILLED; no first divergence; worktree CLEAN before and after.
- R2-B candidate: 408 tests, 0 failures, 0 errors; 23/23 mutation targets KILLED; no first divergence; worktree CLEAN before and after.
- Environment: Windows Server 2025, Python 3.14.4, abstract `SMS-NTSC` profile. The JSON reports identify the same HEAD. Artifacts: `chronos-r2-windows-47989647395` and `chronos-r2b-candidate-windows-47989647395`.
- PSG diagnostics, workflow validation, documentation patch hygiene and R3 disposable prototypes were SKIPPED. They are not PASS and are not covered by this result.

The R2-B report remains candidate-local/derived evidence; it is not a second independent oracle. The reduced snapshot/replay cursor does not establish full `ReplayLog` equivalence for T11/T12; classify the complete differential claim as `NOT COMPARABLE`, not PASS. AUD-005 still requires explicit scope ratification. No formal reviews or review threads were present on PRs #1600–#1602 at this update. R2 remains BLOCKED / NOT APPROVED pending CI for #1600, independent review/re-audit, AUD-005 ratification, formal closeout and explicit owner approval. No PR in this sequence has been merged; no R3 or production CHRONOS/V2 work is authorized.
