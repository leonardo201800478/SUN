> **SUPERSESSÃO — auditoria SUN V2 de 22/12/2026:** o estado "IN PROGRESS — NÃO APROVADO" da retomada de 09/12/2026 e do pacote histórico abaixo foi supersedido. O gate R3 está **APROVADO COM LIMITAÇÕES ACEITAS** (closeout de 12/12/2026; snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`), conforme o cabeçalho normativo em `PROJECT_INSTRUCTIONS.md` e o baseline do [R5_CLOSEOUT_20261214.md](R5_CLOSEOUT_20261214.md): FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT; NO CANDIDATE SELECTED. Este arquivo permanece como registro histórico imutável; não o cite como estado vigente do gate.

# CHRONOS R3 — Closeout técnico

> **Retomada de governança — 09/12/2026:** R1 v0.3.22 e R2 v0.3.22 estão APROVADOS. R3 foi retomado como **IN PROGRESS — NÃO APROVADO** pela [Issue #1631](https://github.com/leonardo201800478/SUN/issues/1631), com plano [R3_V0_3_22_EXECUTION_PLAN.md](R3_V0_3_22_EXECUTION_PLAN.md) e auditoria de artefatos [R3_C16_RESOURCE_AUDIT.md](R3_C16_RESOURCE_AUDIT.md). O closeout abaixo permanece registro histórico; não aprova R3 nem autoriza R4/R5 ou produção. Revalidar evidências sob R1 v0.3.22.

**Status histórico do pacote:** READY FOR R4 ADVERSARIAL REVIEW (29/11/2026); **status vigente do gate R3: NÃO APROVADO**
**Decisão de seleção:** NO CANDIDATE SELECTED
**Main de referência:** `c159ac1a22171b6e67aa03d170809b1f75171b8c`
**Data de corte:** 29/11/2026
**Escopo:** protótipos descartáveis Python P-A/P-D/P-E e oráculo independente R2. Este documento não aprova R4/R5 nem autoriza código de produção.

## 1. Decisão executiva

**Precedência dos gates satisfeita:** R0 aprovado em 24/11/2026; R1 v0.3.18 aprovado pela PR #1281; R2 aprovado e merged pela PR #1283. Assim, a sequência obrigatória R1 → R2 → R3 foi respeitada antes da recomendação de transição para R4.

O pacote R3 pode avançar para a revisão adversarial R4 porque:

1. Os casos comparáveis atualmente implementados têm testes diferenciais contra P-A e/ou R2, com fixtures determinísticos e verificações de estado/erro.
2. Diferenças, ausência de contraparte e limites de projeção estão classificados explicitamente; não foi criada paridade por inferência ou transitividade.
3. As fatias W05, W03/W04, W08 e W09 foram integradas por PR e passaram pela CI no HEAD correspondente.
4. A matriz de benchmark foi ampliada para os subconjuntos comparáveis W05/W08 e para diagnósticos W09 candidate-local, com resultados e limitações registrados abaixo.

**Não selecionar P-A, P-D ou P-E.** Os benchmarks são Python sintético, não representam o runtime Rust nem hardware SMS, e W09 não é comparável entre candidatos. As medições não suportam uma decisão global de performance.

READY FOR R4 significa que o conjunto de evidências R3 está organizado para contestação adversarial. Não significa R3 aprovado por R4, aprovação arquitetural R5 ou equivalência de hardware.

## 2. Evidência integrada

| Frente | PR integrada | Merge SHA | CI no HEAD validado |
|---|---:|---|---|
| W05 crosswalk | [#1296](https://github.com/leonardo201800478/SUN/pull/1296) | `98ce0a446c9410fdbb5b7a52304d9cbac550e0d8` | #46213397812 SUCCESS |
| W03/W04 diferencial | [#1291](https://github.com/leonardo201800478/SUN/pull/1291) | `5092f8251be46a94d0399314e30d95c9e19614d9` | #46216226765 SUCCESS |
| W08 generation | [#1292](https://github.com/leonardo201800478/SUN/pull/1292) | `7d119f227f7139d7f72ed80288c9c5a480f77060` | #46216682288 SUCCESS |
| W08 ResourceLedger/bridge | [#1293](https://github.com/leonardo201800478/SUN/pull/1293) | `3a81a33509f36b43047affa049e78250a292d2f2` | #46216858194 SUCCESS |
| W09 projections/audits | [#1294](https://github.com/leonardo201800478/SUN/pull/1294) | `5ab992bb1427d3c1e2e7d3aed6e6f0a8cd9b1fec` | #46216498666 SUCCESS |
| W05/W08/W09 benchmarks | [#1297](https://github.com/leonardo201800478/SUN/pull/1297) | `c159ac1a22171b6e67aa03d170809b1f75171b8c` | #46217265563 SUCCESS |

Para as PRs acima, os resultados são vinculados aos SHAs de HEAD registrados nos respectivos relatórios de CI. Testes de hardware/produção que aparecem como SKIPPED não são contados como PASS.

## 3. Matriz de equivalência e lacunas

### W05 — watermark e deadline lifecycle

- O crosswalk de sete operações identifica os casos comparáveis entre R2/P-A e P-D, incluindo as relações D=W e D<W.
- `Failed` não é representado em P-D; não declarar equivalência.
- `claim_next()` candidate-local sem watermark não tem contraparte direta no contrato R2.
- `schedule_microstep` não tem contraparte direta no P-D/R2 crosswalk.
- O benchmark mede somente o caminho básico comparável de `close_watermark`; não mede toda a arbitragem de cancelamento nem as verificações completas de contexto dos participantes.

### W03/W04 — sincronização causal

- A cobertura diferencial P-E/P-A/R2 foi ampliada para os casos comparáveis, inclusive closure transitiva de dependências em grupos simultâneos.
- Preservar a diferença entre R2 `Blocked` e P-E `InvalidInput` quando o contrato não é equivalente.
- Não inferir equivalência tripla por transitividade.

### W06/W07 — limites físicos e microsteps

- W06 permanece **UNKNOWN**.
- W07 permanece **UNKNOWN/BLOCKED**.
- Não foram inferidas fases físicas, precedência por ordem de inserção, microtiming ou equivalência de `schedule_microstep` sem evidência.
- Nenhum benchmark é usado para converter UNKNOWN em PASS.

### W08 — transações e recursos

- `generation` integra o descritor estável da transação; retry com a mesma identidade e geração divergente é rejeitado como `InvalidInput`, sem mutação, nos modelos cobertos.
- A trilha compartilhada TransactionBook cobre submit/start, WAIT/release, base-time, TW automático/externo, SAMPLE, COMMIT e complete.
- ResourceLedger compara operações abstratas de reserve/commit/fail/recover com R2.
- A capacidade é orçamento abstrato fornecido pelo cenário, não bytes, ciclos, slots físicos ou limite de transações do hardware.
- A diferença de recuperação entre TransactionBook e ResourceLedger é `IncomparableRecovery`; não escolher silenciosamente uma semântica e não medir esse caminho como se fosse equivalente.

### W09 — snapshots e replay

- Projeções tipadas limitam-se a campos de watermark/deadline com correspondência demonstrada.
- CancelPending, múltiplas gerações e campos/estados ausentes permanecem não projetáveis ou não comparáveis.
- Auditoria de envelope P-E e validação da fronteira de replay não equivalem a snapshot completo de máquina.
- Não há prova de snapshot/restore integral de CPU, VDP, PSG, IRQs, barramentos ou estado de máquina SMS.

## 4. Benchmark R3 — resultados sintéticos

**Proveniência:** CI #46217265563, HEAD `e10fb58a8304bf449001ec74e1997a21077ed13d`, schema `sun.chronos.r3.pd-pe-paired-benchmark.v1`, status `SYNTHETIC_EXPERIMENT`. Artefatos: `chronos-r3-pd-pe-linux-46217265563` e `chronos-r3-pd-pe-windows-46217265563`. Foram gerados 40 pontos por plataforma, com 30 amostras por ponto.

### 4.1 W05 básico e W03/W04

| Plataforma | P-D/P-A mediana das razões p50 | P-D/P-A pior razão p50 | P-E/P-A mediana das razões p50 | P-E/P-A pior razão p50 |
|---|---:|---:|---:|---:|
| Linux | 0,820x | 1,396x | 0,847x | 1,153x |
| Windows | 0,820x | 1,295x | 0,871x | 1,166x |

As razões agregam 18 pontos P-D e 18 pontos P-E. A matriz mostra variabilidade por fixture: alguns pontos são mais lentos que P-A. O resultado não demonstra superioridade global nem cobre as operações W05 não comparáveis.

### 4.2 W08 — TransactionBook lifecycle

Valores em microssegundos (µs), p50/p95/p99.

| Plataforma | Modelo | p50 | p95 | p99 |
|---|---|---:|---:|---:|
| Linux | P-A | 183,989 | 199,892 | 202,629 |
| Linux | P-D | 404,490 | 422,084 | 428,782 |
| Linux | P-E | 436,204 | 463,655 | 509,650 |
| Windows | P-A | 127,700 | 160,835 | 169,861 |
| Windows | P-D | 269,100 | 312,455 | 318,065 |
| Windows | P-E | 289,100 | 341,600 | 438,686 |

Neste fixture único, o caminho compartilhado P-D/P-E custa aproximadamente 2,1–2,4x o P-A. É um sinal para R4 investigar validação/cópias/overhead do wrapper, não uma decisão de arquitetura: o workload é sintético e cobre uma trilha específica.

### 4.3 W08 — ResourceLedger standalone vs R2

Valores em microssegundos (µs), p50/p95/p99.

| Plataforma | Modelo | p50 | p95 | p99 |
|---|---|---:|---:|---:|
| Linux | R2 | 48,505 | 52,040 | 54,041 |
| Linux | R3 | 46,737 | 60,923 | 75,143 |
| Windows | R2 | 30,550 | 34,045 | 59,182 |
| Windows | R3 | 29,300 | 31,175 | 31,613 |

A comparação é somente do ledger standalone e das operações equivalentes. Não inclui a composição transaction/resource nem `IncomparableRecovery`. A dispersão p95/p99 impede conclusão de superioridade com esta amostra.

### 4.4 W09 — capture/restore/replay candidate-local

Valores em milissegundos (ms), p50/p95/p99. Cada candidato tem fixture e replay próprios; `cross_candidate_comparable=false`.

| Plataforma | Candidato | Operação | p50 | p95 | p99 |
|---|---|---|---:|---:|---:|
| Linux | P-D | capture | 0,895 | 0,909 | 0,913 |
| Linux | P-D | restore | 1,472 | 1,486 | 1,499 |
| Linux | P-D | replay | 1,649 | 1,679 | 1,685 |
| Linux | P-E | capture | 0,723 | 0,736 | 0,816 |
| Linux | P-E | restore | 1,455 | 1,470 | 1,475 |
| Linux | P-E | replay | 1,690 | 1,757 | 1,790 |
| Windows | P-D | capture | 0,695 | 0,703 | 0,708 |
| Windows | P-D | restore | 1,175 | 1,195 | 1,235 |
| Windows | P-D | replay | 1,332 | 1,350 | 1,386 |
| Windows | P-E | capture | 0,565 | 0,880 | 0,892 |
| Windows | P-E | restore | 1,157 | 1,757 | 1,778 |
| Windows | P-E | replay | 1,346 | 2,037 | 2,044 |

Estes números medem integridade/round-trip/replay de um evento dentro de cada candidato. Não comparar P-D com P-E nem com R2: as projeções e modelos de snapshot não são semanticamente equivalentes.

### 4.5 Limites da medição

- CPU-time Linux: MEASURED.
- CPU-time Windows: `SKIPPED_COARSE_RESOLUTION`; apenas wall-time é utilizável.
- Os benchmarks são Python 3.14 sintéticos, não Rust nativo.
- Não medem clocks físicos SMS, Z80/VDP/PSG reais, input-to-photon, VSync, frame pacing, underruns ou 60 FPS.
- Não extrapolar os resultados para hardware ou para cargas de jogo.

## 5. Disposição final do gate R3

**Recomendação:** aceitar o pacote R3 como **READY FOR R4 ADVERSARIAL REVIEW**, com decisão **NO CANDIDATE SELECTED**.

O R4 deve tentar refutar:
1. a classificação de cada caso comparável/parcial/ausente/não comparável;
2. a independência e imutabilidade do oráculo R2;
3. a ausência de mutação em erros e retries divergentes;
4. os limites da composição W08 e a classificação `IncomparableRecovery`;
5. os limites de projeção W09 e a ausência de equivalência de máquina;
6. a interpretação estatística dos benchmarks e a ausência de conclusão de performance global.

**Não fazer:** promover W06/W07 a PASS, inferir timing físico, selecionar candidato por benchmark Python, tratar SKIPPED como PASS, ou implementar código de produção CHRONOS/V2 antes de R5.

## 6. Próximo gate

- **R4:** revisão adversarial de contratos, oráculo, protótipos, matriz de evidências, benchmarks, riscos e performance.
- **R5:** aprovação arquitetural final, ADRs e plano de integração.

Este closeout não aprova R4 nem R5 e não inicia integração de produção.


---

## Addendum de status — 29/11/2026 (após PR #1322)

O closeout R3 original permanece como registro histórico da prontidão para R4. Este addendum sincroniza o estado posterior na baseline main SHA 90a631fe244e104adeeab3811b6bb36c3d2990ed.

A correção S10 foi integrada ao protótipo descartável R3 pela PR #1322. CI #11560 / run 46291210349 passou no SHA 54075ed0973bcee3bac6e894947903412d2e18e9, com R2/R3 Linux/Windows e corpora aplicáveis PASS. A regressão histórica progress_common 2→1 não deve ser tratada como ainda reproduzível no R3 atual.

Isso não promove R3 a R4 nem fecha R4-011 integralmente:
- S8/S9 ainda exigem disposição normativa dos campos residuais/diagnóstico.
- Preflight global permanece caracterização, não requisito R1 demonstrado.
- R4-010 continua P1/OPEN.
- R4-001 continua BLOCKER até revisão independente formal no SHA final.
- R4-012/P2 está rastreado na issue #1336 como limite de snapshot candidate-local.

R3 continua READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED. R4 continua IN PROGRESS — NOT APPROVED. R5 continua BLOCKED. Nenhum código de produção CHRONOS/V2 é autorizado.


---

## Addendum de governança — candidato consolidado R4 (2026-11-30)

Baseline documental da branch candidata `r4/consolidated-candidate-20261130`; PR de consolidação #1353. Este registro preserva os snapshots históricos acima e sincroniza o estado atual sem promover o gate.

- **R0:** APROVADO.
- **R1:** APROVADO, v0.3.18; contrato imutável nesta fase.
- **R2:** APROVADO; referência independente imutável.
- **R3:** candidato consolidado selecionado para revisão adversarial R4; protótipos continuam descartáveis.
- **R4:** IN PROGRESS — NOT APPROVED.
- **R5:** BLOCKED.

### Findings/disposições atuais

- **R4-001 — BLOCKER:** falta parecer independente formal vinculado ao SHA final do candidato consolidado #1353.
- **R4-010 / issue #1318:** alternativa C autorizada em 2026-11-29; efeito SAMPLE/COMMIT e fronteira de irreversibilidade são descritores/ledgers distintos. Implementação candidate-local consolidada em #1353; revisão independente pendente.
- **R4-011 / issue #1311:** disposição S8/S9/preflight autorizada em 2026-11-30. S8 limpa fronteiras WAIT/READY em CANCELLED; S9 preserva failure como diagnóstico histórico, com lifecycle governado por state; preflight global restrito a submit/reach_next_marker/recover/capture/restore, demais mutadores target-local. S10 histórico permanece corrigido pela PR #1322 e coberto por regressões.
- **R4-012 / issue #1336:** P-D/P-E são snapshots candidate-local, não snapshot integral SMS. Canonicalização W09 e restore semântico têm testes no candidato #1353. Isso não satisfaz R1 C11 nem a validação end-to-end de snapshot de máquina, que permanece para integração posterior a R5.
- **R4-GOV-001:** sincronização documental registrada por este addendum; confirmar novamente no SHA final e no closeout.
- **R4-ENV-000:** limitação do ambiente do relatório externo Gemini, não blocker do projeto.

### Incertezas e limites preservados

- W06: UNKNOWN.
- W07: UNKNOWN / BLOCKED.
- Simultaneidade sem relação causal explícita: UNKNOWN; não inferir precedência física pela ordem do descritor.
- P-A/P-D/P-E e benchmarks Python: evidência sintética/candidate-local; não demonstram hardware SMS, 60 FPS Rust, frame pacing ou input-to-photon.
- Jobs CI SKIPPED/NOT RUN não são PASS.
- Nenhuma alteração em R1/R2 ou código de produção CHRONOS/V2.

A CI do candidato consolidado e o parecer independente devem ser vinculados ao SHA exato após a última alteração. Nenhum resultado de branch/PR anterior é transferido para esse SHA. Não marcar R4 aprovado, não liberar R5 e não iniciar produção antes do closeout formal.


---

## Registro de validação do candidato R3 consolidado — CI #46341490676

**SHA validado:** `d9bb30520904c6fec32a428e2d2acd0fd0dabeaf`
**Resultado:** SUCCESS — [GitHub Actions #46341490676](https://github.com/leonardo201800478/SUN/actions/runs/46341490676).

- R3: 482 testes PASS em Linux e 482 em Windows.
- P-A canonical/replayable corpus generation: 211 testes PASS em cada plataforma.
- W05 crosswalk: 7 testes PASS em cada plataforma.
- R2 independente Linux: 256 testes, 0 falhas, 0 erros, mutation_status PASS.
- R2 Python Windows: 256 testes, 0 falhas, 0 erros, mutation_status PASS.
- Canonical: 177 fixtures / 1.610 cuts; trace digest `fa81d7ad7a533fe88c2d17bdd8ccda77e960811297abaef5307381c880f2e32c`.
- Replayable: 30 fixtures / 143 operações/cuts; corpus digest `ed039c1985d1a0d1dee518a33bfcbbefd3713368e040e113f4b8d856c255e215`.
- W05: 87 fixtures / 116 cuts; trace digest `6ab6e5118e8aeaf74186d361b1bd4b75bc8c156cf014c5e9fc494acdbc66c3fb`.
- Job de equivalência confirmou byte-identidade Linux/Windows: canonical file SHA-256 `1aa9f5c40eccb0ca09fe77f071fd9dd40b53e489df0f07b6996668b3800d74df`; replayable `43ea38fe2478721cb068197699de40a8cb0195f759569c8ea8a06bd890a80a34`; W05 `314f04672c8f741cd24f8b659c66275d42d30b1c337a05b94a732aef9c50fcc4`.
- Change impact, documentation patch hygiene e Rust quality/unit-regression meta-gate: PASS.
- W06–W09 funcionais PASS. CPU-time Windows `SKIPPED_COARSE_RESOLUTION`; não há comparação de performance cross-platform.
- P-A/P-D/P-E são experimentos sintéticos candidate-local. Não validam hardware SMS, 60 FPS Rust, frame pacing ou input-to-photon.
- Rust workspace regression, Z80, SMS/VDP, PSG, YM2413, SDL3, CPAL, Slint/WGPU e scheduler/frame-pacing de hardware foram SKIPPED por path applicability. SKIPPED não é PASS.

Esta validação está vinculada exclusivamente ao SHA acima. Qualquer delta posterior, inclusive documental, requer CI própria no novo SHA. R4-001 continua BLOCKER; R4 NOT APPROVED; R5 BLOCKED.


## Addendum — retomada R3 v0.3.22 e FUP-01 (09/12/2026)

**Estado de autoridade:** R1 v0.3.22 e R2 v0.3.22 APROVADOS; R3 **HOLD — NÃO APROVADO**; R4 NÃO INICIADO nesta retomada; R5 NÃO APROVADO. Este addendum atualiza o estado de execução sem substituir os closeouts históricos.

- **PR:** #1634, aberta, Draft, sem merge, base `main`.
- **Branch:** `research/r3-r1-v0322-c16-20261209c`.
- **HEAD validado:** `1d647326faf487ee778484fdaa5b9a502fc61b6e`.
- **CI exata:** [#48225343237](https://github.com/leonardo201800478/SUN/actions/runs/48225343237) — SUCCESS.
- **R3:** 494/494 testes PASS em Linux e Windows.
- **R2 independente:** 419/419 em Linux e Windows, mutation checks PASS.
- **R2-B candidato:** 411/411 em Linux e Windows, mutation checks PASS.
- **Corpora:** P-A trace 177 fixtures/1.609 cuts; replayable 30 fixtures/141 cuts com quatro divergências mantidas; W05 87 fixtures/116 cuts; equivalência byte a byte Linux/Windows PASS.
- **C16:** matrizes Windows x64 executadas; CPU-time SKIPPED por resolução de timer grosseira; probe Python `tracemalloc` separado executado. Os dados e limites estão em [R3_C16_RESOURCE_AUDIT.md](R3_C16_RESOURCE_AUDIT.md).
- **FUP-01:** as quatro lacunas direcionadas receberam disposições explícitas na §13 de [R3_FUP01_W05_TRACEABILITY.md](R3_FUP01_W05_TRACEABILITY.md). O FUP-01 global permanece PARTIAL porque outras linhas R2-T06/T15 ainda estão parciais e não foram silenciosamente promovidas.

### Limites preservados

- W06 fase física: UNKNOWN.
- W07 relação física B/C: UNKNOWN/BLOCKED; nenhuma precedência por ordem de inserção.
- W09 snapshots/ledgers sem owner/effect identity ou ledger individual: candidate-local; nenhuma identidade/ledger foi fabricada.
- Resultados C16 são experimentos Python sintéticos, não memória nativa Rust, RSS, hardware SMS ou performance de gameplay.
- Jobs SKIPPED permanecem SKIPPED, não PASS.
- Nenhum candidato P-A/P-D/P-E foi selecionado.
- Nenhuma alteração em R1, oracle R2 ou código de produção Rust/CHRONOS/V2.

**Decisão:** manter HOLD. Não promover R4/R5, não aprovar R3 e não realizar merge. Uma nova decisão de R3 exige revisão do dossiê atualizado e autorização explícita do responsável no SHA exato.


## Addendum — R3 v0.3.22, FUP-01 e C16 no HEAD ce6b837 (09/12/2026)

**PR #1634:** aberta, Draft, sem merge; base `main`.
**Branch:** `research/r3-r1-v0322-c16-20261209c`.
**HEAD validado:** `9b03993a1e70671fc0caba684dd974fc6ef95b38`.
**CI:** [#48303873664](https://github.com/leonardo201800478/SUN/actions/runs/48303873664) — SUCCESS.

### Validação por SHA

- R3 disposable prototypes: **537/537 PASS Linux e Windows**.
- R2 independente: **419/419 PASS Linux e Windows**, mutation checks PASS, oracle/runner hashes idênticos entre plataformas.
- R2-B candidato: **411/411 PASS Linux e Windows**, mutation checks PASS, oracle/runner hashes idênticos entre plataformas.
- Worktree R2 antes/depois: CLEAN.
- Corpora P-A trace, P-A replayable e W05: equivalência byte a byte Linux/Windows PASS.

### FUP-01

O inventário atual de R2 `test_deadlines.py` contém 93 métodos; a matriz histórica de 80 entradas foi reconciliada com cinco identificadores retirados e dezoito métodos atuais ausentes. Os dezoito casos têm P-A/R2 direto ou classificação explícita; P-D possui correspondência diferencial para os casos representáveis. O P-D agora implementa a operação explícita `schedule_microstep()` e os conjuntos de participantes por classe de entrada.

Permanecem deliberadamente não equivalentes:
- R2/P-A `Failed` como estado terminal preconstruído não tem transição W05 correspondente em P-D; partial-effect/failure recovery continua em contratos de transação/ResourceLedger.
- `claim_next()` sem W permanece candidate-local e não pode avançar para dispatch/completion.
- Wrappers de tipos R2 que não existem em P-D permanecem NOT COMPARABLE.
- Conversão local-para-comum de participantes não existe no modelo P-D common-time.
- W06 fase física UNKNOWN; W07 relação física B/C UNKNOWN/BLOCKED; W09 candidate-local sem ledger/owner/effect fabricado.

**FUP-01 global permanece PARTIAL**: as lacunas aplicáveis foram cobertas ou justificadas, mas os resíduos acima não são promovidos a equivalência. O dossiê atualizado permite nova revisão formal; não constitui aprovação automática da R3.

### C16 e limites

As matrizes Windows x64 e o probe Python `tracemalloc` estão atualizados em `R3_C16_RESOURCE_AUDIT.md`. CPU-time ficou `SKIPPED_COARSE_RESOLUTION` por resolução de 15.625.000 ns; apenas wall-time foi considerado. Todos os resultados permanecem `SYNTHETIC_EXPERIMENT`; não representam heap nativo Rust, RSS, performance de hardware SMS, frame pacing ou 60 FPS. O benchmark P-D/P-E exclui o novo `schedule_microstep` e duas comparações W09 candidate-local.

### Decisão

- R0: APROVADO.
- R1 v0.3.22: APROVADO.
- R2 v0.3.22: APROVADO.
- R3: **HOLD — NÃO APROVADO**.
- R4: NÃO INICIADO.
- R5: NÃO APROVADO.

Nenhum candidato foi selecionado. Nenhum código de produção Rust/CHRONOS/V2 foi criado. Não promover R4/R5, não aprovar R3 automaticamente e não realizar merge. Uma nova decisão depende de revisão e autorização explícita do responsável no SHA exato.


## Dossiê de decisão formal — R3 sob R1 v0.3.22 (09/12/2026)

**Estado deste documento:** recomendação técnica para decisão do responsável; não é aprovação do gate.

### 1. Objetivo e escopo

Avaliar os protótipos descartáveis P-A, P-D e P-E contra os contratos R1 v0.3.22 e o oracle independente R2, consolidar FUP-01/W05 e a observabilidade C16. Nenhuma implementação CHRONOS/V2 de produção faz parte da R3.

### 2. Estado dos gates anteriores e atual

- R0: APROVADO.
- R1 v0.3.22: APROVADO.
- R2 v0.3.22: APROVADO no escopo abstrato do oracle independente.
- R3: HOLD / NÃO APROVADO.
- R4: NÃO INICIADO.
- R5: NÃO APROVADO.

R1 e R2 não são reabertos por esta decisão.

### 3. Modelos avaliados

- **P-A:** deadline lifecycle, causal synchronization e catch-up; referência experimental comparada diretamente com R2 nos casos explicitamente identificados.
- **P-D:** discrete agenda e watermark; comparação diferencial com P-A, com limites de representação e operações candidate-local.
- **P-E:** modelo experimental complementar para sincronização causal e transações.

Os três são modelos Python descartáveis. Nenhum foi selecionado como arquitetura definitiva.

### 4. Testes e evidências executáveis

No HEAD documental `4b1dc24e544451389ae5a0e4d9d77ed0567c257a`, CI #48304610521 SUCCESS:
- R3 537/537 Linux e Windows.
- R2 independente 419/419 Linux e Windows; mutation checks PASS; worktree CLEAN.
- R2-B derivado 411/411 Linux e Windows; mutation checks PASS.
- Corpora P-A trace, P-A replayable e W05 byte-idênticos entre plataformas.
- 10 verificações PASS e três SKIPPED por aplicabilidade: Rust workspace regression, PowerShell tooling e gerador de ROM diagnóstica SMS1 PSG.

P-A trace: 199 fixtures / 1.660 cuts; P-A replayable: 30 fixtures / 141 cuts; W05: 87 fixtures / 116 cuts. Digests e hashes completos estão no addendum §18 de FUP-01 e §8 do relatório C16.

### 5. Comparação de comportamento e desempenho

O crosswalk atual de R2-T06 contém 93 métodos atuais, com 18 métodos recém-reconciliados: P-A/R2 direto nos 18; P-D/P-A nos 17 representáveis e um NOT COMPARABLE por ausência de conversão local-para-comum.

P-D e P-E apresentaram saídas equivalentes nos 38 pontos pareados comparáveis; dois pontos W09 foram excluídos por serem candidate-local. Nos 18 pontos W05 de watermark close, a mediana da razão P-D/P-A para P50 foi 0,823; nos 18 pontos de causal synchronization, a mediana P-E/P-A foi 0,879. A dispersão inclui casos em que o candidato é mais lento; o único ponto TransactionBook compartilhado também foi mais lento em P-D/P-E que em P-A.

Esses números são observações de workloads sintéticos e não constituem classificação universal de desempenho.

### 6. Limitações dos benchmarks

As matrizes Windows x64 usam Python 3.14.10, 30 amostras por ponto e wall-time. A resolução de `thread_time_ns` foi 15.625.000 ns, portanto CPU-time é SKIPPED_COARSE_RESOLUTION. O probe `tracemalloc` é separado e não mede heap nativo Rust, RSS ou churn total. O benchmark pareado exclui participant-context checks, cancelamento/arbitragem completos, claim sem W e `schedule_microstep()`. Nenhum resultado mede hardware SMS, gameplay, frame pacing ou input-to-photon.

### 7. Divergências W06, W07 e W09

- **W06:** fase física UNKNOWN; bases de fase sintéticas não constituem medição.
- **W07:** relação física B/C UNKNOWN/BLOCKED; preservar `W07_PENDING_COMMUTATIVE_SIBLING_OVERTAKE`, sem precedência por ordem de inserção.
- **W09:** snapshots, gerações e ledgers parciais permanecem candidate-local quando não há identidade owner/effect ou ledger individual de acknowledge. Não fabricar equivalência por dispositivo.

### 8. Pendências FUP-01

- `Failed` sem transição W05 em P-D: NOT COMPARABLE.
- `Claimed` sem watermark em P-D: CANDIDATE-LOCAL / NOT COMPARABLE.
- Wrappers R2 sem representação P-D: NOT COMPARABLE.
- Conversão local-para-comum em P-D: NOT COMPARABLE.
- W06: UNKNOWN.
- W07: UNKNOWN/BLOCKED.
- W09: CANDIDATE-LOCAL.
- `schedule_microstep()`: DIRECT nos casos funcionais testados; sem benchmark pareado.
- T15 `missing_participant_blocks_before_partial_late_frontier` e `retrograde_advance_and_internal_regression_have_distinct_results`: OUT OF SCOPE para W05, pois exercitam admissão de replay e avanço geral, não operações de deadline.
- Os três casos T15 diretamente aplicáveis a W05 são DIRECT; os oito restantes pertencem a replay, avanço geral, transações ou W09.

FUP-01 permanece PARTIAL porque os resíduos explicitamente não comparáveis, candidate-local e desconhecidos não foram promovidos a equivalência.

### 9. Classificações consolidadas

| Classificação | Disposição |
|---|---|
| DIRECT | Somente para as operações, precondições e estados explicitamente comparados |
| PARTIAL | Cobertura relacionada sem equivalência integral; não contar como DIRECT |
| NOT COMPARABLE | Sem operação/representação semântica correspondente |
| CANDIDATE-LOCAL | Primitiva exclusiva do protótipo, sem equivalência lógica R2/P-A |
| UNKNOWN | Evidência física ou causal insuficiente |
| BLOCKED | Depende de informação/medição externa ou decisão do responsável |

### 10. Riscos técnicos remanescentes

1. Não há evidência física para as relações de fase W06 e B/C W07.
2. W09 não oferece equivalência integral de snapshot/acknowledge/ledger por dispositivo.
3. C16 não mede CPU-time confiável nem memória nativa/churn.
4. A comparação de desempenho é parcial, sintética e sensível a outliers.
5. `schedule_microstep()` possui evidência funcional, mas não medição pareada.
6. O FUP-01 continua PARTIAL até a aceitação explícita dos limites ou surgimento de evidência contratual/externa apropriada.

### 11. Recomendação fundamentada

**RECOMENDAÇÃO: R3 AINDA NÃO PRONTA PARA APROVAÇÃO FORMAL.**

A evidência executável e documental está consolidada no SHA atual, e não identifiquei justificativa para acrescentar novos testes W05 apenas para aumentar cobertura. Entretanto, FUP-01 permanece PARTIAL e C16 contém limites de medição que impedem selecionar um candidato ou alegar desempenho de produção.

A R3 pode ser submetida novamente à decisão quando o responsável avaliar e aceitar explicitamente esses limites como restrições da etapa, sem convertê-los em equivalência física ou em PASS.

### 12. Decisões reservadas ao responsável pelo projeto

1. Aceitar ou rejeitar os limites NOT COMPARABLE/CANDIDATE-LOCAL de FUP-01 como limitações explícitas da R3.
2. Aceitar ou exigir complementação da evidência C16, especialmente CPU-time, memória nativa e medição de `schedule_microstep()`.
3. Determinar se a ausência de evidência física W06/W07 e os limites W09 são aceitáveis para encerrar a R3 sem alegação de equivalência.
4. Aprovar ou rejeitar formalmente o encerramento da R3 no SHA exato.
5. Autorizar separadamente o início de R4 somente após a decisão formal da R3.

**Este dossiê não aprova R3, não inicia R4/R5, não seleciona candidato e não autoriza merge ou implementação de produção.**


## 13. Atualização de evidência C16 — rerun 9abb33f (09/12/2026)

A recomendação da seção 11 permanece **R3 AINDA NÃO PRONTA PARA APROVAÇÃO FORMAL**. Esta seção atualiza somente a proveniência e os resultados experimentais de C16; não altera o estado dos gates nem as decisões reservadas ao responsável.

CI [#48312641430](https://github.com/leonardo201800478/SUN/actions/runs/48312641430) — SUCCESS no HEAD `9abb33f44f46c6ac532bdb71a906ec9b50406730`.

Resultados pareados recalculados do artefato do Actions:
- P-D/P-A, 18 pontos: mediana das razões P50 = 0,8275; 14/18 pontos com P50 P-D inferior.
- P-E/P-A, 18 pontos: mediana das razões P50 = 0,8767; 13/18 pontos com P50 P-E inferior.
- Intervalos por ponto: P-D 0,4653–1,3474; P-E 0,2454–1,1474.
- W08 shared TransactionBook (14 operações): P50 P-A 127.300 ns, P-D 469.850 ns, P-E 488.000 ns.
- W08 standalone ResourceLedger: P50 R2 34.150 ns e R3 30.100 ns, limitado a operações abstratas isoladas.
- 38 pontos comparáveis tiveram saídas equivalentes; dois pontos W09 continuam candidate-local e não cross-comparáveis.

Os valores anteriores de §5 e §8, derivados da execução 4b1dc24, permanecem como histórico daquela campanha. Os valores acima são a referência da campanha mais recente 9abb33f.

Limitações inalteradas: wall-time sintético Windows/Python, CPU-time SKIPPED por resolução de 15.625.000 ns, probe tracemalloc sem medição de heap nativo/RSS/churn, ausência de benchmark pareado de `schedule_microstep()`, sem medição física SMS ou desempenho Rust. Nenhum candidato foi selecionado. W06 UNKNOWN, W07 UNKNOWN/BLOCKED e W09 candidate-local permanecem inalterados.

## 14. Evidência C16 mais recente — campanha e603087 (09/12/2026)

A recomendação da seção 11 permanece **R3 AINDA NÃO PRONTA PARA APROVAÇÃO FORMAL**. Esta atualização vincula o dossiê à campanha mais recente, sem alterar o estado dos gates.

CI [#48332327912](https://github.com/leonardo201800478/SUN/actions/runs/48332327912) — SUCCESS no HEAD `e603087d37842b95fabfdbc87a12add6e36649df`.

- P-D/P-A: razão P50 mediana 0,8531; P50 P-D inferior em 12/18 pontos.
- P-E/P-A: razão P50 mediana 0,8576; P50 P-E inferior em 14/18 pontos.
- W08 TransactionBook P50: P-A 184.900 ns, P-D 766.550 ns, P-E 790.250 ns.
- W08 standalone ResourceLedger P50: R2 55.400 ns e R3 47.650 ns, apenas operações abstratas isoladas.
- 38 pontos comparáveis com saída equivalente; dois pontos W09 candidate-local e não cross-comparáveis.
- Corpora P-A trace/replayable e W05: 199/1.660, 30/141 e 87/116; pares Linux/Windows byte-idênticos. SHA-256 atuais no §20 de FUP-01.

A campanha 9abb33f apresentou razões 0,8275/0,8767 e TransactionBook P50 127.300/469.850/488.000 ns. A variação entre execuções ocorreu sem mudança nos protótipos/benchmarks entre esses SHAs; a causa não foi isolada. Isso reforça a limitação de inferência de desempenho, não constitui regressão funcional demonstrada.

CPU-time permanece SKIPPED por resolução 15.625.000 ns; `tracemalloc` não mede heap nativo/RSS/churn; não há benchmark pareado de `schedule_microstep()`, medição física SMS ou evidência de runtime Rust. Nenhum candidato é selecionado. W06 UNKNOWN, W07 UNKNOWN/BLOCKED e W09 candidate-local permanecem.

## 15. Campanha C16 de referência e2cdeeb (09/12/2026)

A recomendação da seção 11 permanece **R3 AINDA NÃO PRONTA PARA APROVAÇÃO FORMAL**. A campanha e2cdeeb é a referência consolidada deste dossiê.

CI [#48333343949](https://github.com/leonardo201800478/SUN/actions/runs/48333343949) — SUCCESS no HEAD `e2cdeebfd23008a9b885b3fe59ddde20f496af63`.

- R3 537/537 Linux/Windows.
- R2 independente 419/419 Linux/Windows; mutation checks PASS; worktree CLEAN.
- R2-B derivado 411/411 Linux/Windows; mutation checks PASS; worktree CLEAN.
- Corpora P-A trace/replayable e W05 byte-idênticos Linux/Windows.
- C16 P-D/P-A: mediana 0,8292; P50 inferior em 13/18 pontos.
- C16 P-E/P-A: mediana 0,8824; P50 inferior em 14/18 pontos.
- W08 TransactionBook P50: P-A 129.300 ns, P-D 476.800 ns, P-E 492.700 ns.
- 38 pontos comparáveis com saída equivalente; dois W09 candidate-local.

A variabilidade observada entre campanhas 9abb33f, e603087 e e2cdeeb não permite inferir superioridade universal. CPU-time permanece SKIPPED por resolução 15.625.000 ns; `tracemalloc` não mede heap nativo/RSS/churn; nenhuma medição física SMS ou de runtime Rust foi feita.

FUP-01 continua PARTIAL; Failed/Claimed/wrappers/conversão local-para-comum permanecem NOT COMPARABLE/CANDIDATE-LOCAL conforme a matriz; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local. Nenhum candidato é selecionado.


## Addendum — aceitação dos limites e revalidação documental pendente (09/12/2026)

O responsável aprovou a alteração documental do commit `99bb07f7cfd577dc5fc53bd4903f9d931bb5c85d` e aceitou os limites residuais FUP-01/C16 conforme `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md`. Essa decisão autoriza consolidar documentalmente o dossiê com ressalvas; não aprova o Gate R3.

### CI do HEAD 99bb07f

A execução [#48336647816](https://github.com/leonardo201800478/SUN/actions/runs/48336647816) terminou FAILURE. Documentation patch hygiene detectou trailing whitespace nas linhas 3–8 do registro de aceitação. O quality/unit regression meta-gate também falhou. As verificações funcionais R2 Linux/Windows e R3 Linux/Windows, corpus byte-equivalence, V1 isolation, change-impact e workflow validation passaram. Os jobs não aplicáveis permaneceram SKIPPED.

A correção deste incremento limita-se à remoção do whitespace final. A nova CI deve ser vinculada ao SHA de consolidação, sem transferir a validação anterior.

### Disposição

- FUP-01: PARTIAL.
- NOT COMPARABLE e CANDIDATE-LOCAL: preservados, sem equivalência inventada.
- W06: UNKNOWN.
- W07: UNKNOWN / BLOCKED.
- W09: candidate-local; não representa snapshot integral SMS.
- C16: evidência Python sintética; sem inferência de heap nativo Rust, RSS/churn, CPU-time Windows, hardware SMS, frame pacing ou gameplay.
- C16 e2cdeeb permanece a campanha de referência; não selecionar candidato.
- R3: HOLD / NÃO APROVADO até decisão formal específica no SHA exato.
- R4: NÃO INICIADO. R5: NÃO APROVADO.
- Nenhuma alteração em R1/R2, protótipos/testes executáveis ou código de produção CHRONOS/V2.
- PR #1634 permanece OPEN / DRAFT; Issue #1631 permanece OPEN. Sem autorização de merge/fechamento.

Este addendum registra a aceitação dos limites e a correção de higiene documental. Não substitui a aprovação formal de R3 nem autoriza R4/R5 ou produção.


## Addendum — CI da consolidação documental (09/12/2026)

A correção documental foi validada no SHA `608a305d1e7d9c1d464829afad89c06fd0c357b9`, HEAD da PR complementar #1636: [CI #48374960574](https://github.com/leonardo201800478/SUN/actions/runs/48374960574) — **SUCCESS**.

- **PASS:** V2 change impact classification; Documentation patch hygiene; SUN V2 quality and unit regression meta-gate.
- **SKIPPED:** R2 Python reference tests Linux/Windows; R3 disposable prototype tests Linux/Windows; PSG diagnostic generator; workflow validation; PowerShell tooling; V1 isolation; Rust workspace regression; R3 corpus byte-equivalence.
- A execução comprova higiene e validação do delta documental nesse SHA. Os jobs funcionais SKIPPED não foram executados e não podem ser tratados como PASS. Os resultados funcionais anteriores continuam vinculados aos SHAs/runs próprios.
- O registro de aceitação não contém trailing whitespace no SHA validado. A falha anterior #48336647816 permanece registrada como histórico do SHA `99bb07f`.

O HEAD `608a305d` permanece documental. A CI não aprova R3: FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local; NO CANDIDATE SELECTED; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO. Nenhuma alteração em R1/R2, protótipos executáveis ou produção CHRONOS/V2.


## Addendum — decisão técnica após aceitação dos limites e FUP-01 W05 atualizado (09/12/2026)

A aceitação explícita dos limites pelo responsável, registrada em `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md`, resolve as decisões reservadas 1–3 da seção 12: os resíduos NOT COMPARABLE/CANDIDATE-LOCAL e as incertezas W06/W07/W09 são aceitos como limites da etapa, sem serem convertidos em equivalência ou PASS. A ausência de CPU-time confiável, memória nativa/RSS/churn e medição pareada de `schedule_microstep()` também é aceita como limitação de C16; a campanha e2cdeeb permanece referência.

Historicamente, a PR #1639 acrescentou a cadeia `schedule_microstep()` `0 → 1 → 2` ao emissor W05, produzindo um corpus de oito testes (88 fixtures, 117 cortes) na CI [#48409063344](https://github.com/leonardo201800478/SUN/actions/runs/48409063344), SHA `b917a2b634b116013ae335f4ac89e832706a37ae`. Essa composição foi identificada como incompatível com AUD-W05-01 e é substituída pela correção atual: `schedule_microstep` fica fora do corpus lifecycle de sete testes, com cobertura funcional separada P-A/R2 e P-D/P-A. O run anterior permanece histórico, não é evidência da composição W05 vigente e não transfere checks ao SHA reconciliado.

**Recomendação atualizada:** o pacote técnico R3 está consolidado com ressalvas aceitas e pode ser submetido à decisão formal do Gate R3. Esta recomendação substitui apenas a condição anterior de “aguardar aceitação dos limites”; não constitui aprovação automática do gate.

**Decisões ainda reservadas:** (4) aprovar/rejeitar formalmente R3 no SHA exato; (5) autorizar separadamente o início de R4 após eventual aprovação. Até decisão explícita, R3 permanece HOLD / NÃO APROVADO, R4 NÃO INICIADO e R5 NÃO APROVADO. NO CANDIDATE SELECTED. Nenhum código de produção CHRONOS/V2, contrato R1 ou oracle R2 foi alterado.


## Addendum — AUD-W05-01/02 corrigidos sem alterar o corpus lifecycle (10/12/2026)

A revisão da sequência operacional da main identificou que o follow-up #1639 havia incluído o teste encadeado `schedule_microstep` no emissor W05, embora AUD-W05-01 determine que essa operação seja documentada como cobertura funcional separada e excluída do corpus de sete testes de lifecycle. A composição anterior de oito testes (CI #48409063344) permanece preservada como evidência histórica, mas não é usada como corpus W05 vigente.

A correção candidata mantém o W05 lifecycle corpus em sete testes e registra `schedule_microstep` em metadado separado, com as relações R2→P-A e P-A→P-D. AUD-W05-02 recebe dois testes encadeados independentes: P-A/R2 e P-D/P-A, ambos com progressão 0→1→2, limite 2, terceira solicitação `ResourceExhausted` e rejeição sem mutação. Os testes ficam na suíte funcional R3, fora do corpus W05 e fora do benchmark C16.

A CI [#48562742052](https://github.com/leonardo201800478/SUN/actions/runs/48562742052) terminou SUCCESS no SHA exato `982d322be9c0295d6c69130481ae7c0e0c4e10d4`, com 234 testes R3, W05 sete testes/87 fixtures/116 cortes, change-impact, higiene documental e quality/unit meta-gate PASS. A execução foi Windows x64 somente; jobs R2 full-suite, Rust, PowerShell, PSG, V1 isolation e workflow validation foram SKIPPED. A revisão adversarial independente e a decisão formal continuam pendentes: FUP-01 PARTIAL; R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhum código de produção CHRONOS/V2, contrato R1 ou oracle R2 é alterado.

---

## Addendum — triagem do parecer externo e plano pós-auditoria (11/12/2026)

Foi recebido parecer externo independente sobre R3 com recomendação **KEEP R3 ON HOLD**. O revisor declarou acesso insuficiente a artefatos centrais (código/testes P-A/P-D/P-E, fixtures/corpora/runners, matriz FUP-01, closeout, execution plan e proveniência CI). Portanto, a conclusão é **INCONCLUSIVE — INSUFFICIENT ACCESS/EVIDENCE**, não FAIL técnico; nenhum defeito técnico foi confirmado pelo parecer.

Triagem inicial:
- **V1 — PASS por paths:** o compare entre SHA executável `982d322be9c0295d6c69130481ae7c0e0c4e10d4` e HEAD documental `78ed831ec106ae82044d3827d6912755362a845a` contém somente cinco arquivos Markdown.
- **V2 — PASS por paths:** da primeira-parent da PR #1642 até main SHA `c84ef531c662de903978ff80e6bd83248cc7e8be`, não há alteração nos paths protegidos de crates, oracle R2, contrato R1, native ou rust.
- **V3 — PARTIAL global:** preservar a relação transitiva P-D→P-A→R2; não alegar comparação independente P-D→R2.
- **V4 — PASS para a classe de mutação executada:** teste P-A/R2 matou a mutação persistente de watermark_common em CI #48864924040; controle no código restaurado passou 538/538 testes em #48865472824. Não é cobertura universal de mutações.
- **V5/F-04/F-05/F-08:** naquele snapshot, permaneciam pendentes de ratificação/proveniência/sincronização no SHA final. **V6/F-01:** inventário e disposição documental dos 11 membros concluídos na matriz Stage A. **F-03:** disposto para a classe de mutação executada; **F-06:** APIs C16 identificadas, CPU-time continua SKIPPED; **F-07:** risco futuro registrado.

O plano de execução, validação, publicação e nova auditoria está em [R3_POST_AUDIT_ACTION_PLAN_20261211.md](R3_POST_AUDIT_ACTION_PLAN_20261211.md).

**Estado preservado:** R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT; NO CANDIDATE SELECTED. Nenhum R1/R2, código de produção ou seleção de candidato é alterado. Nova auditoria somente após pacote integral publicado na main, SHA congelado e preflight READY FOR EXTERNAL AUDIT.


## Addendum — primeira inspeção da Etapa A pós-auditoria (11/12/2026; snapshot histórico)

A PR #1646 adiciona a matriz [R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md](R3_POST_AUDIT_STAGE_A_EVIDENCE_20261211.md). O inventário F-01 cobre os 11 membros do workspace e os preserva como artefatos históricos para revalidação futura; não escolhe nem autoriza adoção. FUP-01 §§15–17 agora explicita as arestas diretas R2→P-A e P-A→P-D e a relação P-D→R2 apenas transitiva. O mutante deliberado que alterava `watermark_common` antes de `ResourceExhausted` foi morto pelo teste P-A/R2 em CI #48864924040; o código foi restaurado e coincide com main. O controle #48865472824 passou 538/538 testes, 0 erros, com fonte restaurada idêntica à main; F-03 está disposto para esta classe específica de mutação, sem generalização a outras mutações. F-06 identifica `perf_counter_ns()` e `thread_time_ns()`; CPU-time permanece SKIPPED por resolução observada acima do limiar. F-07 registra obrigações de overflow/horizonte para R4/R5, sem escolha de representação.

Esta atualização é documental e ainda não está integrada à main. F-04 passou no HEAD documental da PR #1646 (`4d286187646d5e9f7d1d789eac844c696c7157d1`, CI #48865925928 SUCCESS); F-05 passou no branch com sincronização documental concluída. Publicação main e F-08 (ratificação explícita dos limites no SHA congelado) permanecem pendentes. **R3 permanece HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED.**


## Addendum — publicação pós-auditoria e disposição F-08 (11/12/2026; snapshot pré-ratificação)

A PR [#1646](https://github.com/leonardo201800478/SUN/pull/1646) foi integrada por squash merge, SHA `01e9f70ae45d4c5e2eb820830a616cfbf65df2b9`. A CI #48866098223 passou no HEAD documental `c065e66f48e01fa049162fdd3ff346d3b40f1c6e`: change-impact, documentation hygiene e supervisor quality/unit PASS; R2, R3, Rust workspace, PowerShell, workflow validation, V1 isolation e PSG SKIPPED. A PR [#1648](https://github.com/leonardo201800478/SUN/pull/1648) sincronizou `WORK_STATE.md`, merge SHA `e2ffc9c12f1266a4710172c54a8ab0eb7abcbaaf`; CI #48866646447 SUCCESS no HEAD `5b03708d8903017beab839462878336afa07d407`, com os mesmos limites de aplicabilidade.

### F-08 — proposta de ratificação (registro histórico anterior à ratificação no SHA congelado)

O registro histórico [R3_OWNER_ACCEPTANCE_LIMITS_20261209.md](R3_OWNER_ACCEPTANCE_LIMITS_20261209.md) preserva a aceitação explícita do responsável em 09/12/2026. A proposta abaixo transporta somente o escopo dessa aceitação; não converte limites em equivalência, não aprova R3 e não substitui a confirmação no SHA congelado.

| ID/limite | Disposição proposta a ratificar | Gatilho objetivo para reabertura |
|---|---|---|
| FUP-01 / V3 | PARTIAL global; arestas diretas somente R2→P-A e P-A→P-D nos casos nomeados; P-D→R2 permanece transitiva. | Nova alegação de equivalência global, alteração de contratos/testes ou contraexemplo que invalide uma aresta direta. |
| NOT COMPARABLE | Manter sem equivalência inventada, inclusive wrappers/representações sem contraparte semântica. | Nova representação contratual comparável ou teste independente que demonstre correspondência semântica. |
| CANDIDATE-LOCAL / W09 | Manter restrito ao protótipo; não equivale a snapshot integral SMS nem a identidade/owner/effect completos. | Evidência contratual e executável de identidade, owner, effect e cobertura integral dos dispositivos/estado relevantes. |
| W06 | Relação/fase física UNKNOWN. | Medição física reproduzível ou fonte primária suficiente que discrimine a relação temporal. |
| W07 | Relação física B/C UNKNOWN/BLOCKED; sem precedência inferida por ordem de inserção. | Medição física ou documentação primária que estabeleça a relação e suas condições. |
| C16 / CPU-time | SYNTHETIC_EXPERIMENT; CPU-time Windows SKIPPED_COARSE_RESOLUTION; sem heap nativo/RSS/churn, runtime Rust, hardware SMS, frame pacing ou 60 FPS. | Instrumentação validada com resolução adequada e campanha específica para a métrica/ambiente cuja alegação se pretenda fazer. |
| schedule_microstep | Cobertura funcional separada; sem benchmark pareado e sem alegação de microtiming físico. | Benchmark comparável orientado a hipótese ou evidência física necessária a uma alegação nova. |
| P-A/P-D/P-E | NO CANDIDATE SELECTED; resultados sintéticos não definem vencedor universal. | Nova matriz comparável, hipótese explícita, workloads representativos e evidência de desempenho do runtime-alvo. |

**Estado F-08 na referência congelada `992581ced068d0f243355013aba553c20d12d46d`: RATIFICADO PELO RESPONSÁVEL** quanto aos limites e gatilhos desta matriz, após resposta explícita “Aprovado, prossiga ao terminar os gates”. A ratificação não aprova R3, não seleciona candidato e não altera os gates seguintes. A aceitação histórica de 09/12 permanece preservada como decisão anterior, com seu próprio SHA/CI.

**Gate:** R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nenhum código de produção CHRONOS/V2 autorizado. Nenhuma alteração em R1 ou oracle R2.


## Addendum — proveniência da publicação da proposta F-08 pela PR #1649 (11/12/2026; estado pré-ratificação)

A PR [#1649](https://github.com/leonardo201800478/SUN/pull/1649) integrou este addendum por squash merge, SHA `27175847b288d95e3f7fd73879acf263b2fb5173`. HEAD documental validado `5a8d85f7a34c4c56e1e7e9d958f55340652ab722`; CI #48892227068 SUCCESS. Change-impact, documentation patch hygiene e quality/unit supervisor PASS; workflow validation, protótipos R3, isolamento V1, oracle R2, PSG, Rust workspace e PowerShell SKIPPED. A proposta F-08 e seus gatilhos de reabertura estão publicados na `main`, mas **não ratificados**. A aceitação histórica de 09/12 permanece distinta da ratificação no SHA de fechamento. R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED.


## Addendum — ratificação explícita F-08 no SHA congelado (11/12/2026)

O responsável ratificou a matriz de limites F-08 após congelamento da `main` em `992581ced068d0f243355013aba553c20d12d46d`. A resposta “Aprovado, prossiga ao terminar os gates” é registrada como aprovação da matriz de limites/gatilhos de reabertura publicada acima. Escopo ratificado: FUP-01/V3 PARTIAL; NOT COMPARABLE sem equivalência inventada; W09 CANDIDATE-LOCAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED sem precedência inferida por ordem de inserção; C16 sintético e CPU-time SKIPPED_COARSE_RESOLUTION; ausência de benchmark pareado para `schedule_microstep`; P-A/P-D/P-E NO CANDIDATE SELECTED. Aplicam-se os gatilhos objetivos de reabertura da tabela F-08.

**Limite da decisão:** ratificação de escopo residual somente. Não é aprovação formal do gate R3, não inicia R4, não aprova R5, não seleciona candidato e não autoriza código de produção CHRONOS/V2.


## Addendum — Etapa A pós-auditoria concluída / READY FOR EXTERNAL AUDIT (11/12/2026)

No SHA `1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4`, a CI [#48893665651](https://github.com/leonardo201800478/SUN/actions/runs/48893665651) passou e gerou o artifact `sun-v2-r3-source-1505c5f77c1371770a9ebd14e1ccf2cfdb9aa7a4` (ID `16577857915`). O ZIP fonte interno tem SHA-256 `9f78ba9a5e739e994e0f7a51014ecff57f153bf7dcbb1d705756a8b8cefff607`; o artifact externo tem digest `1f623a394b0005a695b98611d32da234503b8e407a980e26be4bf29cd6f8ef8b`. O pacote contém 1.101/1.101 blobs da árvore Git, incluindo 87 arquivos R3, 10 workflows e os documentos temporais; ZIP externo/interno íntegros, proveniência `push`/`main` conferida e links locais auditados resolvidos.

**Etapa A CONCLUÍDA; READY FOR EXTERNAL AUDIT.** Isso não aprova R3. R3 HOLD / NÃO APROVADO; R4 NÃO INICIADO; R5 NÃO APROVADO; NO CANDIDATE SELECTED. Nova auditoria externa independente é obrigatória antes de qualquer decisão de R3.


---

## Addendum de governança — auditoria externa rodada 3 (12/12/2026)

O relatório externo da rodada 3 examinou apenas o índice e parte truncada do bundle de histórico/pesquisa. Os seis bundles técnicos não foram recebidos; nenhum código Rust/Python foi inspecionado; execução `NOT RUN`; validação criptográfica independente `NOT VERIFIED`. O parecer é `INCONCLUSIVE — INSUFFICIENT ACCESS / DELIVERY BLOCKED`, não um finding de defeito no código.

O pacote-fonte do SHA solicitado `b6acdeb1f4cd0e1649b59bc714a57073e2c82266` está disponível no artifact GitHub #16578743908, gerado pelo CI #48894568219 (job de source package SUCCESS). O brief atualizado e a matriz da ocorrência estão em `R3_EXTERNAL_AUDIT_ROUND3_REQUEST.md` e `R3_EXTERNAL_AUDIT_ROUND3_DISPOSITION_20261212.md`. O auditor deve confirmar acesso e leitura real antes de qualquer parecer técnico.

Disposições: F-AUD2-01 OPEN/NOT VERIFIED; F-AUD2-02 PARTIAL/NOT FULLY REASSESSED; F-AUD2-03 CONFIRMED apenas como limitação de acesso desta rodada. W05/FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 sintético; NO CANDIDATE SELECTED.

**Gate R3: HOLD / NÃO APROVADO. R4: NÃO INICIADO. R5: NÃO APROVADO.** Este addendum não aprova gate, não seleciona candidato e não autoriza produção CHRONOS/V2. A transição para R4 depende de parecer externo suficientemente completo e aprovação formal de R3.


---

## 14. Closeout vigente do Gate R3 — aprovação com limitações aceitas (12/12/2026)

### 14.1 Referência exata e autoridade

- **Snapshot técnico publicado na main:** merge SHA `96facb4635fd0b4a7f014df153633d1a9df88de1`.
- **HEAD validado da PR #1657:** `1dce14e51407ff74855a020784a139cd29817b9b`; a árvore Git do merge é idêntica à árvore do HEAD validado.
- **CI vinculada ao HEAD exato:** [#48930902013](https://github.com/leonardo201800478/SUN/actions/runs/48930902013) — SUCCESS.
- **Artefato de validação:** #16598291154; relatório geral `PASS`, suíte R3 540/540, zero falhas e zero erros.
- **Artefato C16:** #16598226597; 96 pontos, 30 amostras por ponto, saída equivalente P-A/P-D em todos os pontos; digest ZIP `sha256:ec5b35cfcbe7ae05385836cc5047da96a26e2451a99e8435b8537168969c3e4b`.
- **Pacote-fonte exato:** #16598161468, gerado no mesmo run e associado ao HEAD validado.
- **Autoridade:** em 12/12/2026, o responsável delegou autoridade total de condução e decisão do projeto e autorizou o início imediato de R4 após a conclusão de R3. Sob essa delegação, esta decisão de gate é registrada no snapshot acima.

### 14.2 Evidência de saída

| Critério | Resultado | Limite |
|---|---|---|
| R1 v0.3.22 | APROVADO, preservado | Nenhum contrato foi alterado nesta fase |
| R2 v0.3.22 | APROVADO, preservado | O job R2 foi SKIPPED nesta CI por path applicability; não é uma nova execução R2 |
| Suíte funcional R3 | 540/540 PASS, 0 falhas/erros | Protótipos descartáveis Python, Windows x64 |
| Rastreabilidade FUP-01 | PARTIAL — aceito | NOT COMPARABLE e relações transitivas permanecem explícitas |
| C16 | Coberto nos escopos sintéticos disponíveis | CPU-time SKIPPED_COARSE_RESOLUTION; tracemalloc não mede churn total/RSS/native heap |
| P-A/P-D/P-E | NO CANDIDATE SELECTED | P-D teve maior custo p50 na maioria dos novos pontos de lifecycle; não é ranking universal |
| W06 | UNKNOWN — aceito | Nenhuma fase física inferida |
| W07 | UNKNOWN / BLOCKED — aceito | Benchmark de microstep mede custo sintético, não ordem física B/C |
| W09 | CANDIDATE-LOCAL — aceito | Não equivale a snapshot integral da máquina SMS |
| Hardware/runtime | NOT RUN / NOT VALIDATED | Nenhuma alegação de fidelidade física, Rust runtime ou 60 FPS |

CI #48930902013: V2 change-impact, R3 disposable prototype suite, workflow validation, V1 isolation, source package e Windows x64 quality/unit regression = PASS. R2 full-suite, Rust workspace, PowerShell, PSG e documentation hygiene = SKIPPED por aplicabilidade; nenhum SKIPPED é contado como PASS. O relatório confirma R1/R2 protected-content hashes PASS e worktree CLEAN antes/depois.

### 14.3 C16 — conclusão técnica

R1 §16.14 agora possui observações sintéticas separadas para avanço/catch-up, sincronização, publicação, admissão/arbitragem de cancelamento, dispatch, microsteps, snapshot/restore e replay, nos escopos comparáveis disponíveis. O novo pareamento P-A/P-D mede publicação contextual, cancelamento, arbitragem, dispatch, completion e microstep admission. Os resultados exatos e a interpretação estão em `R3_C16_RESOURCE_AUDIT.md` §14.

O resultado de performance não seleciona candidato. P-D apresentou mediana de razão p50 acima de 1,0 nas seis famílias medidas, exceto três fixtures de admissão de cancelamento; a medição é Python sintética e específica ao runner Windows. O projeto preserva P-A/P-D/P-E como alternativas sem vencedor.

### 14.4 Inspeção externa

A tentativa externa da rodada 3 permanece registrada como `INCONCLUSIVE — INSUFFICIENT ACCESS / DELIVERY BLOCKED`; ela não é convertida em PASS, FAIL ou finding técnico. Conforme a instrução atual do responsável, inspeção externa não é requisito automático de gate: só será considerada ao final de uma fase e se uma questão material exigir independência que CI, testes, rastreabilidade e revisão interna não forneçam.

Para R3, não foi identificada questão residual cuja resposta externa alteraria a decisão permitida pelo gate: nenhum candidato é selecionado, nenhum comportamento físico é afirmado e todas as limitações relevantes foram explicitamente aceitas. Portanto, **não solicitar nova inspeção externa para R3**.

### 14.5 Decisão formal

**APPROVED WITH ACCEPTED LIMITATIONS**

**Gate R3: APROVADO COM LIMITAÇÕES ACEITAS.** A aprovação fecha somente a fase de protótipos descartáveis, rastreabilidade e evidências C16 nos escopos declarados. FUP-01 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT; NO CANDIDATE SELECTED.

**R4: INICIADO** sob a autorização de transição já concedida. **R5: NÃO APROVADO / BLOCKED até R4 aprovado.** Nenhuma nova produção CHRONOS/V2 é autorizada antes de R5 vigente aprovado. A aprovação de R3 não escolhe arquitetura, não aprova MachineTime(u128), estrutura de agenda, dispatcher, fases físicas ou snapshot integral SMS.
