# SUN V2 — R2 audit corrections and documentary reconciliation
**Date:** 08/12/2026
**Repository:** `leonardo201800478/SUN`
**Main baseline for this reconciliation:** `c995684afcbfce9baa021398cff3941f5b98eab0` (PR #1605 squash merge)
**R1 baseline:** v0.3.21, unchanged as working contract; Gate R1 not approved under current project instructions
**Gate:** R2 remains `BLOCKED / NOT APPROVED`
## 1. Evidence boundary
PR #1580 published the R2 reference candidate at merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`. CI #47833816043 is SUCCESS on that executable predecessor: R2 378/378 tests and 57/57 mutants KILLED; R2-B 401/401 tests and 23/23 mutants KILLED; P_d/H_d PASS. The later documentation commit and the correction PRs do not inherit that result.
The correction cycle below records each exact PR, merged SHA or current head SHA, and the CI run that applies to it. A result is never transferred between different SHAs. No skipped subsystem is described as PASS.
## 2. R1 blob/commit reconciliation
| Item | Identifier | Meaning |
|---|---|---|
| Historical R1 approval record | `8315d78acb2105be9b02a005d5a2eebb12e2b81a` | PR #1572; historical record, superseded by current project gate instructions |
| R1 v0.3.21 working baseline content | `052187cb417d51fd9c3a3b91541a66621f19156e` | Git blob SHA of the recorded v0.3.21 baseline; this correction cycle does not approve Gate R1 |
| Administrative update | PR #1573, merge SHA `876558c061eeec387a75facb153035f265619b98` | Governance/status synchronization after approval |
| Current R1 file blob at the correction baseline | `090f9b271f36e59933e645f7c16d1c30862bf64a` | Administrative revision of the approved document |
The content comparison between recorded baseline blob `052187...` and current blob `090f9...` shows governance/administrative changes only. No normative R1 clause changed in this correction cycle. These are Git blob SHAs, not commit SHAs or SHA-256 file checksums. R1 v0.3.21 remains unchanged as a working contract baseline; this document does not approve Gate R1.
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
## 6. Historical next sequence (snapshot after the 07/12 Manus audit; superseded by later addenda)
1. Reauditar independentemente o HEAD pós-PR #1598; a correção integral AUD-001 foi integrada, mas o parecer Manus original não pode ser promovido a PASS sem nova execução independente.
2. Implementar e validar as decisões ratificadas para AUD-004 (PR #1600) e AUD-006 (PR #1601), sem modificar R1 v0.3.21.
3. Delimitar formalmente os caminhos comparáveis e não comparáveis de R2-B para AUD-005; R2-B não é segundo oracle equivalente.
4. Reauditar o oracle R2 no SHA pós-correções, executar as suítes/mutações aplicáveis e documentar SHA/artefatos/CI.
5. Manter R2 BLOCKED até revisão independente, closeout e aprovação explícita do responsável.
**Recommendation at that snapshot:** `BLOCKED`. PR #1593 integrou a correção inicial AUD-001 (CI #47893017695 SUCCESS); PR #1596 integrou AUD-002 candidate-local (CI #47893990469 SUCCESS). PR #1598 integrou o follow-up de AUD-001 (merge `a87403b79ee0a2e81b6086d787c42f539a99b175`; CI #47894698682 SUCCESS). PRs #1594/#1597 foram fechadas como substituídas. Os próximos passos foram substituídos pelas disposições registradas nas seções posteriores.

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
| AUD-004 | RATIFIED; implementation PR #1600 | Conjunto ausente/vazio/incompleto/owner omitido → Blocked, conforme R1 §16.1.9–10; CI/revisão pendentes |
| AUD-005 | BLOCKED para comparação diferencial snapshot/replay R2-B | Cursor reduzido não equivale a ReplayLog completo; testes são candidate-local |
| AUD-006 | RATIFIED; implementation PR #1601 | Relação/evidência profile-owned obrigatória; ausência/incompatibilidade → IndeterminateCausalOrder; CI/revisão pendentes |
| AUD-007 | PASS focalizado, 19 testes por árvore | Campanha completa de mutação NOT RUN |
| AUD-008 | FAIL | Matriz R2-B e WORK_STATE continham autoridade/status conflitantes; correção documental nesta branch |

**Limite arquitetural:** R2 continua sendo o único oracle de referência. R2-B é candidato derivado e diferencial restrito; resultados, testes e CI não são transferidos entre árvores/SHAs. R1 v0.3.21 permanece baseline de trabalho em elaboração, Gate R1 NÃO APROVADO; esta atividade não alterou o contrato R1. R3–R5 e código de produção CHRONOS/V2 continuam bloqueados.


## 12. Decisões ratificadas pelo responsável — 07/12/2026

O responsável ratificou as interpretações AUD-004 e AUD-006 nesta conversa. A ratificação não altera R1 v0.3.21; define o comportamento do modelo de referência R2.

### AUD-004 — participantes esperados por classe

- Classe não declarada, conjunto vazio, incompleto ou sem o owner direto → `Blocked`; não calcular `A(E)` parcial.
- Descritor/identidade malformados → `InvalidInput`.
- Conversão de clock não comparável → `IndeterminateCausalOrder`.
- `deadline_publish`, `deadline_cancel` e `deadline_replace` têm conjuntos profile-owned distintos. Substituição usa exclusivamente `deadline_replace` e efetua cancelamento/publicação como uma única transição atômica.
- A precedência `D<=W` permanece anterior à resolução dos participantes, evidência de fase e microstep.
- Implementação: PR #1600.

### AUD-006 — prova de precedência de fase

- `phase_order`, igualdade de strings `phase_evidence` e microstep numérico não são prova causal isolada.
- Exigir registro profile-owned contendo relation ID, perfil, revisão, escopo, domínios-fonte, fases e arestas direcionais; cada observação deve ter evidence ID vinculado ao registro.
- Ausência de binding, relation desconhecida, incompatibilidade de perfil/revisão/escopo ou ausência de aresta que ordene o par → `IndeterminateCausalOrder`.
- Descritor malformado → `InvalidInput`.
- Não fechar watermark nem arbitrar conflitos não comutativos sem ordem estrita validada.
- Cancelamento em `C=D` exige relation/evidence no escopo `deadline_cancel_claim`.
- Snapshot/restore preserva relation ID, perfil/revisão e evidence ID.
- Implementação: PR #1601.

### AUD-005 — limite formal da comparação diferencial R2-B

A inspeção dos modelos confirma que R2-B não representa o mesmo contrato de snapshot/replay do oracle R2. A comparação deve ser limitada por projeção explícita; não se pode inferir equivalência a partir de um cursor escalar.

| Campo/semântica | R2 referência | R2-B candidato | Tratamento |
|---|---|---|---|
| Perfil e versão do modelo | Presentes no estado e artefato | Presentes no estado e artefato | Comparável quando os identificadores coincidem |
| Domínios, progresso e resto exato | Preservados | Preservados | Comparável por igualdade exata |
| Watermark | Preservado | Preservado | Comparável quando ambos definem o mesmo corte |
| Deadlines e transações | Identidade, geração, estado, progresso e ledgers | Subconjunto de identidade, geração, estado, progresso e ledgers | Comparar somente campos comuns e estados representáveis nos dois modelos |
| Interrupções/acknowledge | Estado ampliado, efeitos por dispositivo e fronteiras de commit | Subconjunto de flags, vetor e estado agregado de efeito | Comparação restrita aos campos comuns; sem inferir equivalência do ledger por dispositivo |
| Cursor de entrada | Associado a consumed IDs/effects e ReplayLog validado | Inteiro `input_cursor` | Não comparável como semântica de replay; igualdade numérica isolada não prova identidade de log |
| ReplayLog | Identidade, versão, digest, entradas aceitas/consumidas, prefixo, efeitos e contratos | Não representado no SnapshotArtifact R2-B | Fora do escopo diferencial atual |
| Linha causal, restore registry e payloads versionados de componentes | Representados no R2 | Ausentes no SnapshotArtifact R2-B | Fora do escopo diferencial atual |

**Regra de uso:** R2 permanece o único oracle normativo. R2-B pode fornecer evidência candidate-local e comparação diferencial apenas para a projeção comum acima, com fixtures que demonstrem correspondência de campos e corte. Nenhum resultado candidate-local pode ser promovido a PASS do R2, e nenhuma igualdade de `input_cursor` pode ser apresentada como equivalência de ReplayLog, snapshot ou replay.

**Classificação histórica em 07/12/2026:** AUD-005 estava `BLOCKED — SCOPE DEFINED, OWNER RATIFICATION PENDING`. A decisão foi ratificada pelo responsável em 08/12/2026; ver §14. A ratificação define apenas a exclusão da equivalência integral, não fecha a auditoria independente nem aprova R2. Não ampliar o modelo R2-B nem inventar campos apenas para produzir uma equivalência artificial.

**Status de validação:** as PRs aguardam CI/revisão verificáveis e reauditoria independente pós-correção. R2 permanece BLOCKED / NÃO APROVADO até closeout formal e aprovação explícita.

## 13. Follow-up R2 corrections integrated — PR #1605 (08/12/2026)

- **Implementation PR:** [#1605](https://github.com/leonardo201800478/SUN/pull/1605), base `main`, exact candidate HEAD `75909450313bc01afca4f7b9077e37d3b42a9415`, squash merge SHA `c995684afcbfce9baa021398cff3941f5b98eab0`.
- **Exact-head CI:** [#47995225770](https://github.com/leonardo201800478/SUN/actions/runs/47995225770) — **SUCCESS**.
- **R2 primary reference:** 416/416 tests PASS; 70/70 mutation cases KILLED; no recorded divergence, 0 failures and 0 errors.
- **R2-B derived candidate:** 411/411 tests PASS; 26/26 mutation cases KILLED. This is candidate-local evidence only, not a second independent oracle.
- **Other required checks:** Windows Rust workspace regression PASS; Windows x64 quality/unit regression PASS; V1 isolation guard PASS; PowerShell tooling PASS; change-impact classification PASS; documentation patch hygiene PASS.
- **Explicitly skipped:** CHRONOS R3 disposable prototype, PSG diagnostic ROM generator, GitHub Actions workflow validation. SKIPPED is not PASS.
- **Corrections integrated:** (a) profile-owned participant classes for publish/cancel/replace, structural validation before participant resolution, and no exception on malformed containers; (b) preserved temporal precedence for (D\leq W) and (C\leq A(E)); (c) profile-owned phase relation/evidence registry with non-empty scopes/source domains and source-domain binding validation in the R2 reference and snapshot model; (d) unique deadline effect identity across preconstructed books, publication and replacement in the R2 reference and R2-B candidate.
- **Governance boundary at PR #1605 merge:** no R1 contract or production CHRONOS/V2 code changed. R1 v0.3.21 remains a working baseline; Gate R1 is NOT APPROVED. AUD-005 was still awaiting owner ratification at that historical point. The decision was subsequently ratified on 08/12/2026 as recorded in §14: R2 is the sole independent oracle and R2-B is excluded from full snapshot/replay differential equivalence. R2 remains **BLOCKED / NOT APPROVED** pending independent re-audit, formal closeout and explicit R2 gate approval. No R3/R4/R5 promotion.


## 14. AUD-005 owner ratification — 08/12/2026

The responsible owner explicitly ratified the following decision in the project conversation on 2026-12-08:

- **R2 primary is the sole independent oracle.**
- **R2-B remains a derived candidate**, not a second independent oracle.
- AUD-005 is excluded from full R2-B differential equivalence for snapshot/replay (T11/T12).
- No snapshot/replay parity claim may be made from reduced cursor equality, candidate-local round trips, or fields absent from R2-B.
- A bounded common projection is permitted only field-by-field where both models represent the same semantics and paired fixtures demonstrate identical profile, model-version identifiers and causal cut. The currently inspected default fixtures use R1-0.3.21 in R2 and R1-0.3.18 in R2-B; this does not satisfy the version-alignment precondition.

At the time of this ratification, it settled the **scope decision only**. It did not establish full parity, validate every common-projection row, resolve R2-RA-001 (T11/T12 composition in the primary oracle), constitute an independent audit, close R2, or approve any gate. The later technical dispositions are recorded in section 15 below.

**Disposition at ratification snapshot (before the later RA-001/RA-006 addendum):** `AUD-005 = OWNER-RATIFIED — FULL R2-B SNAPSHOT/REPLAY EQUIVALENCE EXCLUDED; NO PARITY CLAIM`. See the later addendum below for the current technical dispositions and exact-head evidence.

## 15. Later technical dispositions — PR #1610 (08/12/2026)

PR #1610 was merged at `31e2a4fab4685bd345fc5b41add8d72b4476f1aa`. Its exact candidate `d374a89ab3519ef98f5a68a7ac13aff5765bc999` passed CI #48079712447: R2 419/419 tests PASS and 72/72 mutants KILLED. The results are bound to that candidate SHA.

R2-RA-001 is technically RESOLVED by the composed snapshot/restore and same-replay resume test. R2-RA-006 is RESOLVED as NOT COMPARABLE / OUT OF DIFFERENTIAL SCOPE under owner-ratified AUD-005. R2-B remains a derived candidate; no full snapshot/replay parity claim is permitted.

R1 v0.3.22 is the current working baseline and Gate R1 is NOT APPROVED. The R2 candidate above is associated with R1 v0.3.21; compatibility with v0.3.22 has not been assessed. R2 remains BLOCKED / NOT APPROVED pending sequential R1 approval, independent adversarial review, formal closeout and explicit owner approval. No R3–R5 promotion or production CHRONOS/V2 code is authorized.
