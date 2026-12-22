# SUN V2 — R3 execution plan under R1 v0.3.22

**Gate:** R3 — disposable temporal prototypes and comparative evidence
**Status:** IN PROGRESS — NOT APPROVED
**Tracking:** [Issue #1631](https://github.com/leonardo201800478/SUN/issues/1631)
**Work branch:** `research/r3-r1-v0322-c16-20261209c`
**Base main:** `5bb5c1b8ef7411dcd25b240da2446cd1665db461`
**Current R3 work must remain disposable and isolated under `SUN-V2/benchmarks/r3/`.**

## 1. Gate authority

- **R0:** APPROVED.
- **R1:** v0.3.22 APPROVED. Exact closeout: [R1_V0_3_22_CLOSEOUT.md](R1_V0_3_22_CLOSEOUT.md), ancestral commit `e5ae4d45d55776309f82c4fb4c518dccff5a5c5a`, contractual blob `d77f30b96a6f34840e1f052a48022f8c43988560`.
- **R2:** APPROVED/PASS within the independent abstract-reference-model scope. Closeout: [R2_CLOSEOUT_V0_3_22_20261209.md](R2_CLOSEOUT_V0_3_22_20261209.md), audited base `ddfb19b7688f45e47aaed84d0968a998b202c231`, CI #48209502800, merge `fae7501cb2b56149211ad9f525e7b98f1ff09e41`; PR #1630 records merge provenance, resulting main commit `5bb5c1b8ef7411dcd25b240da2446cd1665db461`.
- **R3:** NOT APPROVED; this branch resumes focused evidence work.
- **R4/R5:** NOT APPROVED.
- **Production barrier:** no production CHRONOS/V2 implementation or expansion before explicit R5 approval.

R1 v0.3.22 preserves the normative rules and corrects C16 traceability. C16 does not create an artificial R2 property: it is evaluated by R3 benchmarks and by integrated F6 measurements. See R1 §§16.14 and 17.1.

### Source identity reconciliation

The uploaded local copy titled `SUN V2 — closeout formal R1 v0.3.22` identifies commit `5846937a26059f322519090b88d9c4ba93099466` and contract blob `524298dd1021027f33d32e90f1d8ec0efcdf8a1d`. That is an earlier closeout variant. The canonical `main` file `R1_V0_3_22_CLOSEOUT.md` (blob `5028262bd4d2e0497c56ab1571cd964909def12d`) identifies the approved ancestral commit `e5ae4d45d55776309f82c4fb4c518dccff5a5c5a` and contract blob `d77f30b96a6f34840e1f052a48022f8c43988560`; the approved R2 closeout independently records those same R1 identities. This execution therefore uses the current `main` closeout and the R2 closeout as authority. The attached R1 copy's statement that R2 is still BLOCKED is superseded by the later R2 closeout/PR #1629. No normative R1 content is changed by this R3 work.

## 2. Objective and scope

Reconcile the disposable P-A/P-D/P-E evidence against R1 v0.3.22 and the approved R2 oracle, then close only the decisions required by R5. Reuse existing fixtures, tests, corpora and benchmark matrices. Do not repeat broad campaigns without a contract delta, counterexample or measurable gap.

### Included

1. Revalidate that P-A, P-D and P-E use equivalent declared semantics, inputs, fixtures and observable outputs where comparison is valid.
2. Complete the C16 evidence package: advance, synchronization, deadline publication/cancellation/arbitration/dispatch, microsteps, transactions, snapshot/restore and replay.
3. Record p50/p95/p99 and maximum observed latency; event/synchronization volume; allocation and byte metrics; maximum traced memory; sparse and dense workloads.
4. Reassess exact-time representation and checked overflow as candidate-local research, keeping `MachineTime(u128)` a proposal rather than an unexamined mandate.
5. Reassess agenda and synchronization alternatives only on comparable scenarios. Preserve a no-selection outcome if evidence does not justify one.
6. Preserve W06 physical phase as UNKNOWN, W07 physical B/C relation as UNKNOWN/BLOCKED, and P-D/P-E W09 as candidate-local snapshots. P-A local snapshot round-trips are candidate-local; any R2 comparison is limited to explicitly projected shared fields with a valid synthetic R2 replay envelope.

### Excluded

- Any production Rust crate, runtime, coordinator, SMS machine or integration change.
- Z80, bus, VDP, PSG, YM2413, host, Slint, WGPU or CPAL implementation.
- Claims of Rust runtime performance, hardware timing, frame pacing, audio fidelity or gameplay compatibility from Python prototypes.
- P-F unless a concrete functional or cost gap between simpler candidates is demonstrated.

## 3. C16 measurement contract

R1 C16 is a **SHOULD**: avoid dynamic allocation per T-state/instruction on the common hot path; an exception is not automatically a contract failure, but must be justified and measured. R1 §§16.14/18 define the comparison categories (advance, synchronization, deadline publication/dispatch, snapshot, allocations and worst case). The R3 roadmap adds the reporting detail used here: p50/p95/p99 and maximum observed latency, workload counters, and sparse/dense cases where applicable.


| Dimension | Required observation | Existing R3 source |
|---|---|---|
| Advance/catch-up | p50/p95/p99/max, chunks, participants and obligations inspected/touched | P-A baseline matrix |
| Synchronization | latency quantiles, calls, participants and transitions applied | P-A causal; P-E paired matrix |
| Deadline lifecycle | publish, cancel, arbitration, close-watermark, dispatch and complete | P-A deadline matrix; P-D paired close path |
| Microsteps | latency quantiles, pending/resolved count, depth/limit | P-A W07 |
| Transactions | latency quantiles, operation count, SAMPLE/COMMIT and pending markers | P-A W08; P-D/P-E shared TransactionBook |
| Snapshot/restore/replay | separate operation latency, domains/deadlines/transactions/cursor and replay count | P-A W09; P-D/P-E candidate-local W09 |
| Memory/allocation | current and peak traced bytes plus net-positive retained allocation blocks/bytes | shared `allocation_probe.py`, outside timed samples |
| Workload density | explicit sparse/dense parameterization where the operation supports it | P-A/P-D deadline matrices |

R2 snapshot/replay fixtures must satisfy the current oracle's complete replay identity, replay-log and accepted-batch requirements. A fixture that omits those fields is INVALID/UNSUPPORTED, not a reason to weaken R2. The memory probe must not contaminate timed samples or alter deterministic output. It reports:
- `peak_tracemalloc_bytes_separate_probe`: maximum Python-traced bytes during the operation;
- `current_tracemalloc_bytes_separate_probe`: Python-traced bytes retained when the operation returns;
- `net_positive_traced_blocks_separate_probe` and `net_positive_traced_bytes_separate_probe`: positive snapshot deltas grouped by traceback.

The snapshot delta is a count/size of net retained allocations, **not total allocation churn**. `tracemalloc` does not include native allocations or process RSS. These limitations must be visible in the report; do not label the probe as total process memory.

## 4. Existing evidence to reuse

The historical R3 package includes P-A W00–W09, P-D W01/W02/W05 basic watermark close, P-E W03/W04 synchronization, W08 shared transaction lifecycle and ResourceLedger comparisons, and candidate-local W09 capture/restore/replay. Existing tests and corpora remain available; W06/W07 exceptions and non-comparable scopes are not promoted.

The historical benchmark run #46217265563 used R3 HEAD `e10fb58a8304bf449001ec74e1997a21077ed13d`. Its results are pre-revalidation evidence only. A separate artifact audit is in [R3_C16_RESOURCE_AUDIT.md](R3_C16_RESOURCE_AUDIT.md). New memory fields added by this execution branch require a fresh exact-HEAD CI run.

## 5. Representation and coordination questions

- Keep `MachineTime(u128)` as the current implementation-baseline proposal; do not treat the proposal as R5 approval.
- Verify checked conversion, rational remainder/phase preservation, range assumptions and explicit overflow behavior.
- Compare only the costs that can be isolated without changing temporal semantics. Do not benchmark invalid or rounded representations as equivalent.
- Keep P-A, P-D and P-E as distinct candidate mechanisms. A lower result in one synthetic workload is not a universal winner.
- P-F is conditional on a demonstrated gap; no hybrid prototype is justified merely because the architecture baseline uses the word “hybrid”.
- Do not introduce physical phase, internal WAIT, VDP microtiming or UNKNOWN event precedence to make a candidate benchmarkable.

## 6. Validation and gate exit

1. Run the complete disposable R3 unittest suite on the exact branch HEAD; the runner must verify approved R1 and R2 source immutability and a clean worktree.
2. Run the P-A matrices and paired P-D/P-E matrices on the configured Windows x64 runner; retain raw JSON artifacts and SHA-256 digests.
3. Verify that output equivalence and no-mutation properties hold before accepting timing samples.
4. Audit every metric against its workload and candidate. Report unavailable fields as BLOCKED/NOT MEASURED, not zero.
5. Record environment, Python version, exact SHA, runner, CPU timer resolution, seed, fixture, sample count, quantile estimator and probe limitations.
6. Reconcile findings and produce a R3 closeout recommendation. R3 is approved only after review and explicit owner approval on the exact SHA. R3 approval does not approve R4/R5.

**Current disposition:** the first PR CI run failed in the legacy R3 suite (493 tests: 38 failures, 4 errors) before benchmark matrices. The follow-up branch now updates P-A snapshot scope, R2 replay envelopes/restore identity, accepted batch boundaries, and synthetic profile-owned phase fixtures. Fresh CI is required; R3 remains NOT APPROVED.


## 7. Atualização da execução — HEAD validado em 09/12/2026

Esta atualização substitui a disposição provisória da §6 que solicitava uma nova CI após a primeira falha. A primeira execução falha permanece no histórico; a execução posterior no HEAD exato abaixo produziu evidência nova.

- **Branch:** `research/r3-r1-v0322-c16-20261209c`.
- **HEAD validado:** `1d647326faf487ee778484fdaa5b9a502fc61b6e`.
- **CI:** [#48225343237](https://github.com/leonardo201800478/SUN/actions/runs/48225343237) — SUCCESS.
- **R3:** 494/494 PASS Linux e 494/494 PASS Windows.
- **R2 independente:** 419/419 PASS por plataforma; mutation checks PASS; oracle SHA-256 `94eaaa482d37d86e8d23b4db7db182f29374f5b55f7e56ba2b18d7063400792f` idêntico.
- **R2-B candidato:** 411/411 PASS por plataforma; mutation checks PASS; hashes de oracle/runner idênticos entre plataformas.
- **Corpora:** P-A trace 177 fixtures/1.609 cuts; P-A replayable 30 fixtures/141 cuts com quatro divergências preservadas; W05 87 fixtures/116 cuts. Equivalência byte a byte Linux/Windows PASS.
- **Benchmarks Windows x64:** 75 baseline, 180 deadlines, 30 causal, 24 W06, 12 W07, 10 W08, 20 W09 e 40 pareados P-D/P-E; 30 amostras por ponto. No pareado, 38/38 pontos comparáveis tiveram saída equivalente; dois pontos W09 ficaram excluídos como não comparáveis.
- **Timer:** resolução de 15.625.000 ns; CPU-time `SKIPPED_COARSE_RESOLUTION`; somente wall-time é utilizável nesta execução.
- **Memória:** probe `tracemalloc` separado executado; ver tabela e limites em [R3_C16_RESOURCE_AUDIT.md](R3_C16_RESOURCE_AUDIT.md).
- **Gate:** FUP-01 continua PARTIAL; R3 permanece HOLD / NÃO APROVADO. W06 UNKNOWN, W07 UNKNOWN/BLOCKED e W09 candidate-local permanecem preservados. Nenhum candidato foi selecionado e nenhum código de produção foi autorizado.

Os resultados acima pertencem exclusivamente ao SHA `1d647326faf487ee778484fdaa5b9a502fc61b6e`. Uma atualização documental posterior não herda automaticamente os checks desse SHA como validação do novo HEAD; a CI e a rastreabilidade devem distinguir o commit de evidência do commit de documentação.


## 8. Atualização do FUP-01 e validação no HEAD ce6b837 (09/12/2026)

**PR:** #1634, aberta, Draft, sem merge.
**Branch:** `research/r3-r1-v0322-c16-20261209c`.
**HEAD validado:** `9b03993a1e70671fc0caba684dd974fc6ef95b38`.
**CI:** [#48303873664](https://github.com/leonardo201800478/SUN/actions/runs/48303873664) — SUCCESS.

### Resultados executáveis

- R3: **537/537 PASS** em Linux e Windows, zero falhas e zero erros.
- R2 independente: **419/419 PASS** em Linux e Windows; mutation checks PASS; oracle SHA-256 `94eaaa482d37d86e8d23b4db7db182f29374f5b55f7e56ba2b18d7063400792f`; runner SHA-256 `84af62a621f27b03dc6670acafb37b740f29282f379eaed0eb0b6296235f0445`.
- R2-B candidato: **411/411 PASS** em Linux e Windows; mutation checks PASS; oracle SHA-256 `ed63f2fc5c629d1e0f00750477fcb3c468cc7765bee666db58f8c1c2855aa463`; runner SHA-256 `3b9c93719e35659777badc7b1067d7cf2fe17f1879d984f7654775af6ab32e0e`.
- Worktree R2 antes/depois: CLEAN nas duas plataformas.
- Corpora P-A trace, P-A replayable e W05: byte-equivalence Linux/Windows PASS.

### Fechamento técnico dos itens W05

- O P-D agora possui uma operação explícita `schedule_microstep()`, com incremento `current_microstep + 1`, limite finito, rejeição de child fora de ordem e preservação do watermark. P-A compara diretamente com R2; P-D compara com P-A.
- P-A/P-D agora modelam conjuntos de participantes separados para `deadline_publish`, `deadline_cancel` e `deadline_replace`. Operações com conjunto ausente, vazio, incompleto ou sem owner bloqueiam sem mutação; declarações malformadas são inválidas.
- Identidade de efeito duplicada é rejeitada em estado preconstruído, publicação e substituição.
- Precedência de geração e fronteira de microstep do owner/non-owner receberam testes discriminantes.
- A igualdade C=D não recebe precedência apenas por números de microstep. Sem relação de fase validada, permanece `IndeterminateCausalOrder`.

### Evidência C16

Matrizes Windows x64 executadas: P-A baseline 75; deadlines 180; causal 30; W06 24; W07 12; W08 10; W09 20; P-D/P-E 40 pontos, 30 amostras por ponto. CPU-time `SKIPPED_COARSE_RESOLUTION` por resolução de timer de 15.625.000 ns. O probe separado `tracemalloc`, os máximos por experimento e as limitações estão documentados em `R3_C16_RESOURCE_AUDIT.md`.

### Estado formal

- R0: APROVADO.
- R1 v0.3.22: APROVADO.
- R2 v0.3.22: APROVADO.
- FUP-01: **PARTIAL**, com as 18 entradas atuais R2-T06 ausentes do inventário histórico agora mapeadas; resíduos NOT COMPARABLE/CANDIDATE-LOCAL preservados.
- R3: **HOLD / NÃO APROVADO**.
- R4: NÃO INICIADO.
- R5: NÃO APROVADO.

Os jobs PowerShell tooling, Windows Rust workspace regression e SMS1 PSG diagnostic ROM generator foram SKIPPED por aplicabilidade; SKIPPED não é PASS. Nenhum código de produção Rust/CHRONOS/V2, oracle R2 ou contrato R1 foi alterado. Não selecionar candidato, não promover R4/R5 e não realizar merge.


## 9. Revalidação documental e execução exata no HEAD 4b1dc24 (09/12/2026)

- **Branch:** `research/r3-r1-v0322-c16-20261209c`.
- **HEAD:** `4b1dc24e544451389ae5a0e4d9d77ed0567c257a`; commit documental, sem alteração executável.
- **SHA executável imediatamente anterior:** `9b03993a1e70671fc0caba684dd974fc6ef95b38`.
- **CI no HEAD atual:** [#48304610521](https://github.com/leonardo201800478/SUN/actions/runs/48304610521) — SUCCESS.

### Resultado exato

- R3: 537/537 PASS Linux e Windows.
- R2 independente: 419/419 PASS Linux e Windows; mutation checks PASS; worktree CLEAN.
- R2-B derivado: 411/411 PASS Linux e Windows; mutation checks PASS.
- P-A trace, P-A replayable e W05: JSONs byte-idênticos Linux/Windows.
- 10 verificações PASS; Rust workspace regression, PowerShell tooling e SMS1 PSG diagnostic generator SKIPPED por aplicabilidade.
- O runner legado `run_r4_validation.py` executa a suíte R3 de protótipos; não é início da revisão adversarial R4.

### Disposição da execução

FUP-01 permanece PARTIAL, com os casos não comparáveis/candidate-local e os UNKNOWNs W06/W07/W09 explicitamente preservados. Os dois casos T15 de admissão de replay e avanço geral foram reclassificados como OUT OF SCOPE para W05 após inspeção dos métodos R2.

Não adicionar novos testes apenas para elevar contagens. Não escolher candidato. R3 permanece HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. Nenhum código de produção CHRONOS/V2 foi introduzido.


## 10. Rerun C16 e proveniência atual (09/12/2026)

- HEAD documental e executável do rerun: `9abb33f44f46c6ac532bdb71a906ec9b50406730`.
- CI [#48312641430](https://github.com/leonardo201800478/SUN/actions/runs/48312641430): SUCCESS.
- P-D/P-A: razão P50 mediana 0,8275; P50 inferior em 14/18 pontos.
- P-E/P-A: razão P50 mediana 0,8767; P50 inferior em 13/18 pontos.
- W08 TransactionBook: P50 127.300 ns (P-A), 469.850 ns (P-D), 488.000 ns (P-E).
- Corpora P-A trace, replayable e W05 permanecem com os mesmos digests/contagens e igualdade byte a byte Linux/Windows; SHA-256 dos JSONs foi atualizado no §19 de FUP-01.
- CPU-time segue SKIPPED por resolução grosseira; nenhum benchmark é evidência de runtime Rust ou hardware SMS.

O rerun não altera a classificação FUP-01 nem a recomendação do closeout. Não adicionar testes para elevar contagem, não selecionar candidato e não iniciar R4/R5.

## 11. Campanha C16 e validação no HEAD e603087 (09/12/2026)

- HEAD: `e603087d37842b95fabfdbc87a12add6e36649df`; CI [#48332327912](https://github.com/leonardo201800478/SUN/actions/runs/48332327912) SUCCESS.
- R3 537/537 Linux/Windows; R2 independente 419/419 Linux/Windows; R2-B derivado 411/411 Linux/Windows; mutation checks PASS; worktree CLEAN; corpora byte-equivalence PASS.
- C16: P-D/P-A mediana da razão P50 0,8531 (12/18 inferiores); P-E/P-A 0,8576 (14/18 inferiores). W08 TransactionBook P50 P-A/P-D/P-E 184.900/766.550/790.250 ns.
- Corpora mantêm digests/contagens; SHA-256 da campanha e603087 registrados no §20 de FUP-01.
- CPU-time SKIPPED por resolução grosseira; benchmarks continuam sintéticos e não demonstram runtime Rust/hardware SMS.
- FUP-01 PARTIAL; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. Nenhum código de produção ou contrato R1/R2 alterado.

## 12. Campanha C16 de referência e2cdeeb (09/12/2026)

- HEAD: `e2cdeebfd23008a9b885b3fe59ddde20f496af63`; CI [#48333343949](https://github.com/leonardo201800478/SUN/actions/runs/48333343949) SUCCESS.
- R3 537/537 Linux/Windows; R2 419/419; R2-B 411/411; mutation checks, worktree CLEAN e corpus equivalence PASS.
- C16 P-D/P-A 0,8292 (13/18 inferiores); P-E/P-A 0,8824 (14/18 inferiores); TransactionBook P50 P-A/P-D/P-E 129.300/476.800/492.700 ns.
- Corpora com digests/contagens estáveis e igualdade byte a byte Linux/Windows; hashes atuais no §21 de FUP-01.
- As campanhas 9abb33f, e603087 e e2cdeeb variaram sem alteração de código dos protótipos/benchmarks entre SHAs; causa não isolada. Não usar como benchmark de produção.
- FUP-01 PARTIAL; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. Sem código de produção ou alteração de contratos R1/R2.


## 13. Consolidação documental após aceitação dos limites — 09/12/2026

O responsável aceitou explicitamente os limites residuais FUP-01/C16 e aprovou a alteração documental que os registra em `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md`. A aceitação é de limites e escopo, não aprovação formal de R3.

- HEAD de origem: `99bb07f7cfd577dc5fc53bd4903f9d931bb5c85d`.
- CI do HEAD de origem: [#48336647816](https://github.com/leonardo201800478/SUN/actions/runs/48336647816) — FAILURE por trailing whitespace nas linhas 3–8 do registro de aceitação; o quality/unit regression meta-gate também falhou.
- A atualização documental remove somente whitespace final no registro de aceitação e sincroniza WORK_STATE/closeout. Nenhum protótipo, teste executável, contrato R1/R2 ou código Rust de produção foi alterado.
- A nova branch de consolidação deriva exatamente do HEAD 99bb07f. A CI deverá validar o novo SHA; checks de SHA anterior não serão herdados.

### Estado e limites

FUP-01 permanece PARTIAL; NOT COMPARABLE/CANDIDATE-LOCAL permanecem sem equivalência fabricada; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local. C16 permanece evidência sintética Python e não demonstra runtime Rust, heap nativo/RSS/churn, hardware SMS, frame pacing ou gameplay. e2cdeeb permanece a campanha C16 de referência. Nenhum candidato selecionado.

R3 permanece HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. A aceitação dos limites não libera produção, não altera R1/R2 e não autoriza merge ou fechamento. A próxima decisão de gate exige revisão do dossiê consolidado e autorização explícita no SHA exato.


## 14. CI da consolidação documental (09/12/2026)

- HEAD de consolidação validado: `608a305d1e7d9c1d464829afad89c06fd0c357b9`.
- CI [#48374960574](https://github.com/leonardo201800478/SUN/actions/runs/48374960574): **SUCCESS**.
- PASS: change impact classification; documentation patch hygiene; quality/unit regression meta-gate.
- SKIPPED: R2 e R3 Linux/Windows, PSG diagnostic generator, workflow validation, PowerShell tooling, V1 isolation, Rust workspace regression e corpus byte-equivalence. SKIPPED não é PASS; esta execução não reexecutou as suítes funcionais.
- O arquivo `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md` está sem trailing whitespace no SHA validado; a falha #48336647816 pertence exclusivamente ao SHA anterior `99bb07f`.

Esta validação confirma somente o delta documental. R3 continua HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. Não há seleção de candidato, alteração de R1/R2 ou autorização de produção.


## 15. Recomendação de gate após aceitação dos limites e W05 follow-up (09/12/2026)

A aceitação do responsável em `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md` responde às decisões 1–3 da seção 12 do closeout: limites NOT COMPARABLE/CANDIDATE-LOCAL, W06/W07/W09 e limitações C16 são aceitos como restrições explícitas, sem equivalência física ou PASS artificial. A campanha C16 e2cdeeb permanece a referência.

Historicamente, o follow-up #1639 incluiu a cadeia `schedule_microstep()` `0 → 1 → 2` no emissor W05 e produziu um corpus de oito testes (88 fixtures, 117 cortes) na CI #48409063344, SHA `b917a2b634b116013ae335f4ac89e832706a37ae`. Essa composição é supersedida pela correção AUD-W05-01: `schedule_microstep` deve ficar fora do corpus lifecycle de sete testes, com cobertura funcional separada. A evidência anterior é histórica e não valida a nova composição nem um SHA reconciliado.

**Disposição:** pacote R3 tecnicamente consolidado com ressalvas aceitas; pronto para decisão formal do Gate R3. Isto não aprova R3. Permanecem pendentes apenas a decisão formal de aprovação/rejeição do gate e, separadamente, eventual autorização para iniciar R4. Até lá: R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Sem alteração em R1/R2 ou produção CHRONOS/V2.


## 16. Correção de rastreabilidade AUD-W05-01/02 — 10/12/2026

A leitura normativa do Roadmap vigente exige duas distinções:

1. `schedule_microstep` possui cobertura funcional separada em R2→P-A e P-A→P-D, mas não pertence às sete operações compartilhadas do corpus W05 lifecycle. O emissor deve declarar essa cobertura em metadado separado e excluí-la deliberadamente do corpus de sete testes.
2. A progressão encadeada `0 → 1 → 2` e a tentativa acima do limite precisam de testes independentes nas duas relações: P-A/R2 e P-D/P-A. O resultado deve ser exatamente `ResourceExhausted`, sem alteração do estado de entrada.

A candidata adiciona `test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2` em P-A/R2 e mantém `test_p_d_w05_schedule_microstep_chains_zero_one_two_then_rejects_over_limit_atomically` em P-D/P-A. Ambos rodam na suíte funcional R3, mas não no emissor W05 lifecycle nem no benchmark C16. O emissor mantém sete testes e sete operações compartilhadas, declarando `scope.separate_functional_coverage.schedule_microstep`.

**Plataforma:** validação somente em Windows x64; nenhum runtime Linux foi reexecutado. A campanha C16 e2cdeeb permanece referência; `schedule_microstep` não é benchmarkada. CI [#48562742052](https://github.com/leonardo201800478/SUN/actions/runs/48562742052) SUCCESS no SHA exato `982d322be9c0295d6c69130481ae7c0e0c4e10d4`: 234 testes R3; W05 sete testes, 87 fixtures e 116 cortes; change-impact, documentação e quality/unit PASS. R2 full-suite, Rust, PowerShell, PSG, V1 isolation e workflow validation SKIPPED. R3 permanece HOLD / NÃO APROVADO até revisão independente e decisão formal separada.


## 15. Pós-auditoria externa — rastreabilidade da Etapa A (11/12/2026)

A primeira inspeção documental pós-auditoria está registrada em [R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md](R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md), na PR #1646. O inventário cobre os 11 membros do workspace Rust/benchmark e os mantém como baseline histórico a revalidar; não os promove a arquitetura aprovada. A relação `schedule_microstep` P-D→R2 é transitiva, FUP-01 continua PARTIAL e C16 não mede essa operação. O teste `ResourceExhausted` verifica projeção canônica e identidade do objeto, e o mutante persistente de `watermark_common` foi morto em CI #48864924040; controle no código restaurado #48865472824 PASS (538/538 testes, 0 erros), limitado à classe de mutação executada. F-06 registra wall-time `time.perf_counter_ns()` e CPU-time `time.thread_time_ns()`; CPU-time permanece SKIPPED por resolução grosseira. F-07 é risco futuro de overflow/horizonte, não decisão de representação. R3 HOLD / NÃO APROVADO; R4 não iniciado; R5 não aprovado.


## 16. C16 paired lifecycle/microstep completion — 12/12/2026

PR #1657 added `bench_p_d_lifecycle.py`, its smoke tests and Windows x64 CI execution. Validated HEAD `1dce14e51407ff74855a020784a139cd29817b9b`; merged to main as `96facb4635fd0b4a7f014df153633d1a9df88de1` with identical Git tree. CI [#48930902013](https://github.com/leonardo201800478/SUN/actions/runs/48930902013) SUCCESS.

The campaign generated 96 points / 30 samples each, covering P-A/P-D contextual publication, cancellation admission, cancellation arbitration, dispatch, completion and microstep admission. It includes sparse/dense fixtures, 1/4/16 participants, 8/32/128 deadlines, microstep depths 1/4/8/16/31/32, p50/p95/p99/max and separate traced-memory probes. P-A/P-D normalized outputs were equivalent in all 96 points. The exact metrics and artifact hashes are in `R3_C16_RESOURCE_AUDIT.md` §14.

The new microstep matrix measures admission cost and the ResourceExhausted boundary only. It does not establish W07 physical ordering. P-D was slower than P-A by median per-fixture p50 ratio in all lifecycle categories except three cancellation-admission fixtures; this does not select a candidate or prove universal performance.

**Current C16 status:** all operation families named by R1 §16.14 now have synthetic observations in the available comparable scopes: advance/catch-up, synchronization, publication, cancellation, dispatch, microsteps, snapshot/restore and replay. CPU-time remains SKIPPED_COARSE_RESOLUTION; tracemalloc remains a Python-traced proxy, not native allocation churn/RSS. No Rust runtime, hardware SMS, frame pacing or gameplay evidence is claimed.

**R3 suite:** 540/540 PASS, zero failures/errors, Windows x64, Python 3.14.10, exact HEAD `1dce14e...`; R1/R2 protected-content hashes PASS; worktree clean before/after. R2 full suite was SKIPPED in this workflow because R2 was not modified; this is not a new R2 PASS. Rust workspace, PowerShell and PSG jobs were SKIPPED by path applicability. The workflow and V1 isolation jobs passed.

No candidate is selected. W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 candidate-local and FUP-01 PARTIAL remain. These are accepted scope limits, not silently promoted to PASS.
