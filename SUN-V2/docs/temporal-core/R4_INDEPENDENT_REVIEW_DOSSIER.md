# R4 — pacote de revisão adversarial independente

**Status:** MATERIAL DE REVISÃO — NÃO É APROVAÇÃO DE R4
**Baseline de referência:** `main` em `c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8`
**Data de consolidação:** 2026-11-29
**Escopo:** evidências candidate-local R3, contratos R1 aprovados e modelo independente R2; sem alteração de R1/R2, protótipos ou produção.

> Este documento organiza a revisão. Não escolhe semântica normativa, não declara findings encerrados e não autoriza correções. Cada conclusão deve ser vinculada ao SHA exato efetivamente revisado.

---

## 1. Decisão de gate e limites

- **R0:** APROVADO (24/11/2026), escopo documental.
- **R1:** APROVADO na versão v0.3.18, sem autorização de produção.
- **R2:** APROVADO; referência independente deve permanecer imutável durante R4.
- **R3:** READY FOR R4; protótipos são descartáveis.
- **R4:** IN PROGRESS — NOT APPROVED.
- **R5:** BLOCKED.

**Regra de saída:** R4 só pode ser aprovado após revisão adversarial independente do SHA candidato, disposições formais para ambiguidades normativas, findings críticos resolvidos ou explicitamente aceitos pelo responsável, evidências reproduzíveis e decisão registrada. Nenhum código de produção CHRONOS/V2 antes de R5.

## 2. Baseline e proveniência

| Item | Referência | Interpretação |
|---|---|---|
| Main de referência | `c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8` | Baseline documental atual; não é, por si só, um candidato R4 aprovado |
| PR #1324 | merge `dba4f6758171d16f6fd50add766c4ce2121d4d60` | Caracterizações S8/S9, round-trip parcial P-D/P-E e permutações de descritores simultâneos |
| PR #1325 | caracterização de preflight global | Observação: `submit`, `reach_next_marker` e `recover` fazem preflight global; dez outros mutadores podem alterar o alvo válido mantendo irmão inválido |
| PR #1326 | SHA `d1bb472089a1bec89ccea83dabb82239c19ed6ca`; merge `bc6c00a2ef0e6d62938c72b54448428609d81840` | Rejeições negativas exercitadas nos 13 mutadores preservam identidade e igualdade integral do TransactionBook |
| PR #1328 | SHA `8d557133413776f0ceb2706943b9a94e35ee1b71`; merge `9931ffc98dda79c3de27d2738adad91c80572980` | Round-trip válido parcial P-D/P-E, incluindo identidade, geração, progresso, estado, ledgers e cursor |
| PR #1330 | SHA `195ae460ce3202e56a3886e00bdfc33d2e29b099`; merge `c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8` | Reclassificação documental de atomicidade negativa; preflight global permanece questão separada |

### CI e interpretação

- PR #1324 / CI #11565: checks pertinentes registrados como PASS.
- PR #1325: evidência de caracterização; não converter observação em requisito normativo.
- PR #1326 / CI #11570 / run `46296142381`: R2 independente Linux e Python Windows, R3 Linux/Windows, equivalência dos corpora Linux/Windows e status obrigatório Rust quality/unit regression SUCCESS.
- PR #1328 / CI #11574 / run `46296490321`: R2 independente Linux e Python Windows, R3 Linux/Windows, equivalência dos corpora e status obrigatório Rust quality/unit regression SUCCESS.
- PR #1330 / CI #11579 / run `46297768351`: higiene documental e status obrigatório Rust quality/unit regression SUCCESS; jobs Rust/R2/R3 não aplicáveis foram SKIPPED.
- Jobs de runtime/hardware, VDP, PSG, YM2413, CPAL, Slint/WGPU e frame pacing que constem como SKIPPED **não são PASS** e não fornecem evidência de hardware SMS.
- O status agregado consultado para o SHA de main lista o contexto obrigatório `Rust quality and unit regression: success`; isso não substitui a leitura dos workflows de cada PR nem prova cobertura de hardware.

## 3. Findings e questões ainda abertas

### 3.1 R4-001 — revisão independente formal ausente

**Estado:** BLOCKER.

O parecer externo previamente recebido não inspecionou o repositório, Git, CI ou testes; registrou SHA UNKNOWN e testes NOT RUN, recomendando BLOCKED. Portanto, é opinião preliminar, não revisão do candidato.

**Critérios para remover o blocker:**
1. Revisor independente acessa o repositório e inspeciona o SHA candidato exato.
2. Confere contratos R1, modelo R2, protótipos R3, evidências/CI e diffs relevantes.
3. Executa ou verifica de forma reproduzível os testes aplicáveis e registra os não executados como NOT RUN/SKIPPED, nunca PASS.
4. Publica parecer formal com SHA, escopo, método, findings, severidade e decisão.
5. A revisão não pode ser substituída por autoavaliação do autor nem por este documento.

### 3.2 R4-010 / Issue #1318 — COMMIT e irreversibilidade

**Estado:** P1 / OPEN; semântica normativa não resolvida.

**FACT normativo:** R1 §§7.3 e 16.7.5 condicionam cancelamento ao primeiro efeito que o contrato da operação classifique como irreversível. R1 §16.7.3 exige identidade e exactly-once para efeito committed, mas não declara que todo COMMIT é intrinsecamente irreversível nem define nominalmente o campo `irreversible`.

**FACT de implementação:** R2 e R3 aceitam `COMMIT + irreversible=False`; depois de qualquer COMMIT aplicado, `cancel()` retorna `LateInput`. PR #1313 caracterizou COMMIT false/true; CI #46281476530 SUCCESS no SHA `ca08ae3cec538a87d3a90d3fcdebaf20783e5106`.

**Alternativas para deliberação — nenhuma selecionada:**
- A: COMMIT representa efeito aplicado não cancelável; rejeitar ou derivar `irreversible=False` para COMMIT.
- B: COMMIT pode ser aplicado e cancelável; definir precisamente o efeito do cancelamento no ledger e nos marcos pendentes, sem rollback.
- C: separar aplicação e irreversibilidade em descritores distintos, somente se A/B forem insuficientes.

**Revisão deve verificar:** matriz COMMIT false/true antes/depois da aplicação; SAMPLE false/true; retry; falha parcial; recovery; consistência entre R1, R2 e R3. A alternativa A permanece INFERENCE, não FACT.

### 3.3 R4-011 / Issue #1311 — lifecycle, S8/S9, preflight e atomicidade

**Estado:** P1 / OPEN.

A matriz S10 possui cobertura candidate-local PASS para os discriminantes exercitados nas PRs #1324–#1328. Isso não é cobertura exaustiva, aprovação normativa ou prova de hardware.

**Subitens que exigem disposição formal:**
- **S8:** rejeição de CANCELLED com `ready_marker` residual e com `wait_source` residual está caracterizada por testes; a disposição normativa precisa ser confirmada.
- **S9:** o protótipo aceita `failure` residual em estado não terminal e preserva diagnóstico histórico após recovery. Os testes caracterizam o comportamento, mas não decidem se ele é permitido pelo contrato.
- **Preflight global:** PR #1325 observou preflight global em três mutadores e ausência dele em dez. PR #1326 demonstra atomicidade dos caminhos negativos exercitados. Não inferir que R1 exige preflight global de todos os mutadores.
- **Simultaneidade:** ambas as permutações de descritores simultâneos são aceitas. Isso não prova precedência física nem ordem de efeitos sem relação causal explícita.

**Revisão deve verificar:** coerência entre o texto R1 e cada disposição; preservação de P-D/P-E; exactly-once; limites de UNKNOWN; ausência de regressão de progresso; e distinção entre atomicidade de rejeição e preflight global.

## 4. Matriz de evidências candidate-local

| Tema | Evidência | O que permite afirmar | O que NÃO permite afirmar |
|---|---|---|---|
| Prefixo causal e progresso S10 | Correção e testes rastreados na auditoria R4-011 | Os discriminantes exercitados rejeitam ledger fora de ordem e regressão | Exhaustividade de todos os estados |
| Recovery inválido | Teste verifica identidade do livro imutável na rejeição | O caminho negativo exercitado não publica livro alterado | Que toda transição válida/ inválida foi explorada |
| Mutadores negativos | PR #1326, 13 mutadores | Rejeições testadas preservam identidade e igualdade integral | Obrigação de preflight global para mutações aceitas |
| P-D/P-E parcial válido | PR #1324 e #1328 | Campos explicitamente comparados sobrevivem ao round-trip | Snapshot integral da máquina SMS |
| S8/S9 | PR #1324 | Comportamentos atuais estão caracterizados | Disposição normativa concluída |
| Marcadores simultâneos | PR #1324 | Ambas as permutações testadas são aceitas | Precedência física ou ordem causal |
| COMMIT irreversível | PR #1313 | Comportamento de R2/R3 para combinações exercitadas | Semântica normativa inequívoca |

Documento de rastreabilidade detalhado: [R4_011_S10_RESIDUAL_AUDIT.md](R4_011_S10_RESIDUAL_AUDIT.md). Plano de correção candidate-local: [R4_CORRECTION_EXECUTION_PLAN.md](R4_CORRECTION_EXECUTION_PLAN.md), PR #1319. Esses documentos são evidência de trabalho, não decisões de gate.

## 5. Checklist obrigatório do revisor independente

O revisor deve responder cada item com **PASS / FAIL / BLOCKED / NOT RUN**, evidência e SHA:

1. O SHA revisado é exatamente o candidato declarado? O diff em relação à baseline foi inspecionado?
2. R1 v0.3.18 foi lido como contrato aprovado, sem tratar rascunhos anteriores como autoridade?
3. R2 é independente do protótipo R3 e permaneceu imutável?
4. A evidência de R3 não foi promovida a fato físico de SMS?
5. R4-010: a semântica de COMMIT/irreversibilidade está decidida formalmente ou permanece blocker?
6. R4-011: S8/S9, preflight global, atomicidade negativa e fronteiras de snapshot/recovery têm disposições coerentes?
7. Igualdade de timestamp não foi convertida em precedência por ordem de inserção?
8. UNKNOWN e limitações de perfil foram preservados?
9. Os testes aplicáveis foram executados no SHA exato em Linux e Windows? SKIPPED/NOT RUN estão explicitamente separados de PASS?
10. Os corpora canônico, replayável e W05 foram comparados entre plataformas quando aplicável?
11. Foram verificadas regressões nos contratos R1/R2 e nos protótipos sem alterar os oráculos?
12. Há riscos residuais, falsos positivos, cobertura parcial ou premissas não demonstradas?
13. O parecer recomenda APPROVE R4, REQUEST CHANGES ou BLOCKED, com justificativa objetiva?

## 6. Ordem segura de trabalho após a revisão

1. Receber revisão independente formal vinculada ao SHA exato.
2. Registrar disposições normativas para R4-010 e R4-011 sem modificar retroativamente R1/R2.
3. Se autorizado formalmente, corrigir somente o protótipo descartável e os testes correspondentes.
4. Rodar CI aplicável em Linux/Windows e preservar evidência de R2 independente.
5. Solicitar nova revisão independente do SHA corrigido.
6. Submeter decisão de R4; somente após aprovação formal iniciar R5.
7. Não criar código de produção CHRONOS/V2 antes do R5.

## 7. Estado final deste pacote

Este pacote é **preparação para revisão**, não revisão independente concluída. R4-001 continua BLOCKER; R4-010 e R4-011 continuam P1/OPEN; R4 permanece IN PROGRESS — NOT APPROVED; R5 permanece BLOCKED. Nenhuma semântica normativa foi escolhida e nenhuma alteração em R1, R2, protótipos ou produção é autorizada por este documento.


---

## 8. Addendum — candidato consolidado R4 (2026-11-30)

O trabalho foi consolidado em uma única branch candidata, derivada da implementação R4-010/C e integrando as correções R4-011 e R4-012. A referência histórica acima continua útil para a proveniência, mas não descreve o estado atual das disposições.

### Disposições registradas

- **R4-010 / issue #1318:** alternativa C autorizada pelo responsável do projeto em 2026-11-29. O modelo R3 separa o efeito SAMPLE/COMMIT da fronteira explícita de irreversibilidade, com identidade e instante próprios; aplicação do efeito não implica, por si só, irreversibilidade.
- **R4-011 / issue #1311:** disposição autorizada em 2026-11-30. S8 rejeita CANCELLED com fronteira WAIT/READY residual; S9 mantém `failure` como diagnóstico histórico enquanto `state` governa lifecycle; preflight global é restrito a `submit`, `reach_next_marker`, `recover`, `capture` e `restore`; demais mutadores validam apenas o alvo e preservam irmãos inválidos sem repará-los.
- **R4-012 / issue #1336:** snapshots P-D/P-E aceitos em R4 somente como candidate-local. Isso não satisfaz R1 C11 nem prova snapshot integral SMS; o requisito end-to-end permanece para integração posterior a R5. Decoder rejeita racionais não reduzidos e restore semântico inválido de forma atômica.

### Candidato consolidado

- Branch: `r4/consolidated-candidate-20261130`.
- Base: SHA `152a908855560abb69bda8a889122d95da7882fd` (HEAD validado da implementação R4-010/C).
- A branch integra o helper target-local, validação dos 11 mutadores target-local (10 originais + apply_irreversibility_boundary), preservação estrutural de irmãos inválidos, matriz S8/S9/preflight, canonicalização W09 e testes de restore semântico.
- **SHA final e CI:** serão registrados após o término da CI do PR consolidado; nenhum resultado de PR/branch anterior é transferido para esse SHA.

### Resíduos e limites

- R4-001 permanece BLOCKER até parecer independente formal no SHA consolidado exato.
- W06 permanece UNKNOWN; W07 permanece UNKNOWN/BLOCKED. Nenhum comportamento físico ou desempenho é inferido.
- Jobs de hardware/runtime SKIPPED não são PASS.
- R1/R2 permanecem imutáveis; nenhum código de produção CHRONOS/V2 é alterado.
- R4 permanece NOT APPROVED e R5 BLOCKED até revisão independente, resolução de findings e closeout formal.

Este addendum substitui, para o estado atual, as classificações históricas de R4-010/011/012 nas seções anteriores, sem apagar a proveniência nem as limitações registradas.


### Evidências complementares integradas ao candidato #1353

- `test_r4_010_commit_then_sample_order.py`: execução candidate-local de COMMIT@1 → SAMPLE@2 e recuperação após falha, preservando o commit aplicado sem duplicação e mantendo `failure` como diagnóstico histórico.
- `test_r4_gemini_residual_vectors.py`: captura P-D/P-E rejeita livro IN_PROGRESS com COMMIT aplicado antes de SAMPLE predecessor; o vetor de marcadores simultâneos registra OBSERVATION de seleção por ordem do descritor, sem inferir precedência física.
- `test_r4_pa_numeric_subclass_discriminants.py`: subclass de int/Fraction é rejeitada por P-A e aceita por R2. Classificação: OBSERVATION de representação Python; R1 exige tempo exato, mas não define aceitação de subclasses. Não alterar R2 nem uniformizar por conveniência.
- Os testes S8 por capture/restore estão no arquivo `test_r4_adversarial_characterization.py`; a disposição S8/S9/preflight está coberta também por `test_r4_011_disposition_policy.py`.

Esses testes preservam o histórico das PRs #1333/#1334/#1335/#1312, mas foram adaptados ao descritor explícito de irreversibilidade da alternativa C. O candidato consolidado não reutiliza os antigos argumentos booleanos de `TxMarker`.


### Addendum — novo mutador R4-010 sob a política target-local (2026-11-30)

A implementação R4-010 adicionou o mutador público `apply_irreversibility_boundary()` depois da matriz histórica dos 13 mutadores. Portanto, o candidato consolidado tem agora 14 mutadores públicos: os três preflight globais autorizados (`submit`, `reach_next_marker`, `recover`) e **11 target-local** (os dez originais mais `apply_irreversibility_boundary`).

A revisão do candidato encontrou que a nova operação ainda chamava `_validate_book()` globalmente. Isso contrariava a disposição R4-011. A implementação foi corrigida para localizar e validar apenas a transação-alvo com `_validate_transaction()`, usando `_find()`/`_store()` robustos e preservando irmãs inválidas.

Novos testes cobrem para a fronteira de irreversibilidade:
- alvo válido + irmã semanticamente inválida: operação executa e preserva a irmã;
- alvo inválido + irmã válida: `InvariantViolation`, livro original preservado;
- alvo válido + irmãs estruturalmente malformadas: operação executa sem exceção e preserva os objetos irmãos.

A matriz histórica dos 13 mutadores permanece evidência dos 13 métodos originais; a operação nova recebe cobertura própria. A CI do SHA consolidado deve validar os 14 em conjunto.


## Addendum — fronteira pendente não pode ser ultrapassada (2026-11-30)

A revisão adversarial detectou que um efeito COMMIT/SAMPLE já aplicado podia ter uma fronteira de irreversibilidade declarada ainda pendente; `reach_next_marker()` poderia avançar para um marcador posterior e tornar impossível aplicar a fronteira no instante exato. Um snapshot também poderia preservar progresso posterior à fronteira sem registrá-la como aplicada.

Correção candidate-local:
- `reach_next_marker()` retorna BLOCKED, sem mutação, quando a próxima fronteira elegível e não aplicada ocorre estritamente antes do próximo marcador pendente.
- `_validate_book()` rejeita uma fronteira elegível ainda não aplicada quando `boundary.at_common < progress_common`; capture/restore/recover herdam a rejeição pelo preflight global.
- A igualdade `boundary.at_common == progress_common` continua válida para permitir aplicação exata da fronteira.
- Se o próximo marcador ocorrer exatamente no instante da fronteira, ele continua alcançável; a fronteira só pode ser aplicada depois de resolver esse marcador, preservando a regra de não inferir precedência por inserção.

Regressões adicionadas em `test_r4_010_explicit_boundaries.py`: não pular fronteira antes de marcador posterior, igualdade no instante da fronteira, e rejeição por capture/restore em P-D/P-E de progresso já posterior a uma fronteira pendente. A CI do SHA consolidado deve validar este delta.


### Tie no instante exato da fronteira

A fronteira pendente e o pedido de cancelamento podem observar o mesmo instante sem relação causal declarada. Para não atribuir precedência física à ordem de chamada, `cancel()` retorna BLOCKED quando uma fronteira elegível não aplicada está no instante atual (`boundary.at_common <= progress_common`). O proprietário deve resolver a fronteira explicitamente; após aplicação, cancelamento retorna LateInput. Antes do instante da fronteira, cancelamento continua permitido. Isso é uma política conservadora candidate-local, não uma afirmação sobre precedência elétrica.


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
