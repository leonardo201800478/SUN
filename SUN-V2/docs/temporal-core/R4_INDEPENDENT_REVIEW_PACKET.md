# CHRONOS R4 — pacote para revisão independente

**Finalidade:** fornecer a um revisor independente o escopo, os artefatos e as perguntas discriminantes da revisão adversarial R4. Este pacote não é uma aprovação e não substitui o parecer do revisor.

## 1. Alvo de revisão e fixação do SHA

- **Repositório:** `leonardo201800478/SUN`
- **Branch de referência:** `main`
- **Último HEAD de main verificado:** `33c76459e8fe91951c7d4bdde3c45fbe925cd25c` (após PRs #1314, #1315 e #1316).
- **Auditoria residual S10:** integrada pela PR #1314, merge SHA `ea068848baa179088573cb5dd127d4deb0841211`.
- **Sincronização README/ROADMAP:** PR #1315, merge SHA `bcf5330e1e10a320883411edb05a62ee02a4292a`.
- **Sincronização das instruções e pacote R4:** PR #1316, merge SHA `33c76459e8fe91951c7d4bdde3c45fbe925cd25c`.
- **Estado do gate:** R4 IN PROGRESS — NOT APPROVED
- **R3:** READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED
- **R5:** BLOCKED
- **Auditoria preliminar:** [R4_ADVERSARIAL_REVIEW.md](R4_ADVERSARIAL_REVIEW.md)
- **Backlog:** [R3_FOLLOWUP_BACKLOG.md](R3_FOLLOWUP_BACKLOG.md)
- **Contratos normativos:** [R1_TEMPORAL_CONTRACTS.md](R1_TEMPORAL_CONTRACTS.md)
- **Modelo independente:** [R2_REFERENCE_MODEL.md](R2_REFERENCE_MODEL.md), testes e closeout R2
- **Fechamento R3:** [R3_CLOSEOUT.md](R3_CLOSEOUT.md), matrizes W05/W03-W04/W08/W09, protótipos e CI #46217265563

Antes de iniciar a revisão, o revisor deve resolver a referência `main`, registrar o SHA exato observado e comparar com o último HEAD verificado acima. Esse HEAD contém a baseline técnica, a caracterização S10 da PR #1306, a auditoria integrada pela PR #1314 e as sincronizações documentais das PRs #1315/#1316. A baseline inclui a correção parcial candidate-local R4-011 da PR #1303 e a sincronização documental anterior pela PR #1304. Se `main` avançar, inspecionar o diff desde o SHA indicado e atualizar o alvo de revisão; a aprovação deve estar vinculada ao SHA exato efetivamente revisado, nunca apenas ao nome da branch.

## 2. Independência e método

A revisão preliminar foi feita pelo mesmo agente que preparou parte do pacote R3. Ela é auto-revisão e **não** satisfaz FUP-06/R4-001.

O revisor independente deve:
1. Ler R1, R2 e R3 diretamente, sem aceitar este pacote como substituto das fontes.
2. Tentar falsificar as conclusões e reproduzir os casos discriminantes.
3. Distinguir requisito normativo, propriedade do modelo, comportamento do protótipo e evidência física.
4. Não alterar R2 para fazer o candidato passar; divergências devem ser registradas e submetidas a decisão normativa.
5. Preservar W06 UNKNOWN, W07 UNKNOWN/BLOCKED e todos os limites PARTIAL/NOT COMPARABLE.
6. Registrar findings com severidade, arquivo/linha, reprodução, impacto, recomendação e SHA exato.
7. Emitir review formal no GitHub para o SHA revisado: APPROVED, COMMENTED ou REQUEST_CHANGES. Comentário sem review formal não fecha R4-001.

## 3. Findings prioritários para refutação

### R4-010 — semântica de COMMIT e irreversibilidade (P1)

**Arquivos:**
- `SUN-V2/benchmarks/r3/r3_transaction_core.py`
- `SUN-V2/verification/r2_reference/transaction_reference.py`
- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`, §7.3

**Evidência executada na baseline e mantida no alvo:**
- `TxMarker` possui o campo `irreversible`; `_validate_spec()` aceita `MarkerKind.COMMIT` com `irreversible=False`.
- O teste discriminante confirma que COMMIT false é aceito, mas `commit_effect()` seguido de `cancel()` retorna `LateInput` e preserva o livro sem mutação.
- COMMIT true também bloqueia cancelamento. SAMPLE false permite cancelamento após a amostragem; SAMPLE true retorna `LateInput`.
- R2 e P-A também bloqueiam cancelamento após qualquer commit registrado; a flag é consultada para amostras, não para o ledger de commits. O diferencial R2/R3 não revela essa semântica compartilhada.
- CI #11490 executou os testes em Linux e Windows (410/410 por plataforma); CI #11491 repetiu a suíte no HEAD final do pacote, também SUCCESS.

**Perguntas ao revisor:**
1. O tipo `COMMIT` é, por definição, sempre irreversível no contrato R1 §7.3?
2. Se sim, `COMMIT + irreversible=false` deve ser rejeitado como descritor inválido?
3. Se não, qual semântica permite essa combinação sem representar rollback fictício e como o cancelamento deve tratá-la?
4. O atributo `irreversible` deve ser restrito a SAMPLE, generalizado a efeitos, ou removido/renomeado do modelo?
5. Quais casos de teste distinguem COMMIT irreversível, SAMPLE irreversível, SAMPLE observacional e cancelamento antes/depois do primeiro efeito irreversível?

**Limite:** R1 §7.3 não define nominalmente o campo Python `TxMarker.irreversible` nem esclarece se todo COMMIT é implicitamente irreversível. A semântica permanece UNKNOWN; não alterar R2 nem promover o comportamento candidato por inferência.

### R4-011/S10 — ledger ordering, recovery e monotonicidade (P1 residual)

**Reprodução posterior à correção da PR #1303:**
- Cronograma: `SAMPLE@1 → COMMIT@2`.
- Ledger inconsistente: COMMIT aplicado, SAMPLE pendente; `progress_common=2`.
- P-D capture/restore aceita o estado e mantém o ledger inconsistente.
- P-E capture/restore aceita o mesmo estado pelo validador compartilhado.
- Recovery direto aceita FAILED → IN_PROGRESS sem validar o TransactionBook.
- `reach_next_marker()` seleciona SAMPLE@1 e reduz o progresso de 2 para 1.

**Evidência:** PR #1306, HEAD `e92ee69def4177e5f9e5786c9d5a539227883948`; CI #46282428349 SUCCESS, R3 417/417 Linux e Windows; R2 independente 256/256 Linux e R2 Python Windows sem falhas/erros. Hardware/runtime e integrações foram SKIPPED, não PASS.

**Perguntas adicionais ao revisor:**
1. `_validate_book()` rejeita qualquer marco aplicado com predecessor obrigatório anterior ainda pendente?
2. O primeiro marco pendente é consistente com o progresso salvo, inclusive fronteira igual permitida?
3. `recover()` valida atomicamente o livro antes de FAILED → IN_PROGRESS e preserva diagnóstico, identidade, committed prefix e pending suffix?
4. `reach_next_marker()` rejeita `pending_marker.at_common < progress_common`, preservando `==`?
5. P-D, P-E e recovery direto compartilham a mesma regra de validação, sem caminhos divergentes?
6. Empates temporais sem relação causal/fase explícita permanecem UNKNOWN, sem precedência inferida pela posição em lista?

**Disposição provisória:** R4-011 permanece P1/OPEN como insuficiência residual S10 até decisão formal, correção autorizada e revisão independente. Não alterar R1/R2 nem protótipos durante R4 sem disposição formal. Nenhum código de produção CHRONOS/V2 antes de R5.

**Artefato detalhado:** `R4_011_S10_RESIDUAL_AUDIT.md`.

### R4-011 — invariantes semânticas do TransactionBook no snapshot/restore (P1)

**Arquivos:**
- `SUN-V2/benchmarks/r3/r3_transaction_core.py`, `_validate_book()`
- `SUN-V2/benchmarks/r3/r3_candidate_snapshots.py`, `_validate_candidate()`, `capture()`, `_decode_artifact()`, `restore()`
- `SUN-V2/benchmarks/r3/test_r3_candidate_snapshots.py`
- `SUN-V2/benchmarks/r3/test_r4_adversarial_characterization.py`
- R1 §§7.2–7.4, 16.7, 16.8 e 16.10

**Finding da baseline, corrigido no protótipo R3 pela PR #1303:** `_validate_book()` agora valida as relações cruzadas de WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED antes de capture/restore. A suíte negativa verifica:
- WAITING sem `wait_source` é rejeitado;
- READY sem `ready_marker` ou apontando para marcador já concluído é rejeitado;
- FAILED sem diagnóstico é rejeitado;
- COMPLETED com marcadores/duração/TW pendentes é rejeitado;
- CANCELLED com efeito irreversível e CREATED com progresso/efeitos prematuros são rejeitados.

**Perguntas ao revisor:**
1. Quais invariantes cruzadas são exigidas diretamente por R1 e quais são decisões internas do protótipo?
2. O restore deve rejeitar atomicamente cada combinação impossível de estado/ledger?
3. Como representar falha seguida de recuperação explícita, preservando o erro histórico sem confundir o estado atual?
4. Como validar que READY aponta para o próximo marcador ainda não realizado?
5. Quais testes negativos cobrem estados forjados com checksum SHA-256 recalculado?
6. O conjunto de validações é suficiente para capture e restore, sem confundir integridade de bytes com validade semântica?

**Evidência:** CI #11490 e #11491 SUCCESS; R3 410/410 Linux e 410/410 Windows; R2 independente e R2 Python Windows SUCCESS; corpora canônico/replayável/W05 byte-idênticos. Para cada estado inválido, `capture()` retorna `INVALID_INPUT`; um envelope canônico forjado com SHA-256 recalculado é rejeitado por `restore()` como incompatível, preservando o estado ativo e deixando `restored_state` ausente. A correção permanece candidate-local; não prova snapshot integral SMS nem equivalência completa com R2.

**Limite:** snapshot W09 é candidate-local, não snapshot de máquina SMS. Não exigir que este protótipo serialize CPU/IRQ/VDP/PSG que não fazem parte dos estados P-D/P-E.

## 4. Matriz de revisão restante

| Área | Pergunta adversarial mínima | Limite que deve ser preservado |
|---|---|---|
| W05 | Cancelamento, admissão, watermark, microsteps, gerações e operações sem contraparte estão cobertos? | Benchmark mede somente basic `close_watermark`; não declarar equivalência W05 integral |
| W03/W04 | P-E preserva dependências, participantes, horizontes e relações comutativas sem depender da ordem de inserção? | Comparação apenas para cenários efetivamente pareados |
| W08 | Retry, WAIT, sample/commit, falha parcial, recovery e bridge preservam identidade e exactly-once? | `IncomparableRecovery`; orçamento abstrato; bridge não é barramento SMS end-to-end |
| W09 | Capture/restore/replay preservam cortes, cursor, ledgers e falhas atomicamente? | Candidate-local; `cross_candidate_comparable=false`; não é snapshot completo de máquina |
| W06/W07 | Alguma conclusão tenta preencher lacunas físicas sem evidência? | W06 UNKNOWN; W07 UNKNOWN/BLOCKED |
| Performance | Os benchmarks comparam apenas saídas equivalentes e cargas idênticas? | Python sintético; Windows CPU-time SKIPPED; não prova Rust ou 60 FPS |
| R2 | O oráculo continua independente, imutável e protegido contra alterações oportunistas? | Não modificar R2 silenciosamente |

## 5. Critério de parecer

O parecer independente deve declarar explicitamente:
- SHA exato revisado e identidade do revisor;
- arquivos, contratos e testes inspecionados;
- findings confirmados, rejeitados ou reformulados com justificativa;
- casos reproduzidos e resultados;
- limitações que permanecem UNKNOWN/PARTIAL/NOT COMPARABLE;
- recomendação final: APPROVE R4, REQUEST CHANGES ou BLOCKED, com razões.

R4 só pode ser fechado após a revisão independente formal, tratamento dos blockers e registro de decisão para cada finding P1. R5 continua bloqueado até closeout R4 aprovado. Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.


## 6. Vetores de reprodução adversarial e resultados observados

Os casos T1–T5 e S1–S4/S5–S7 foram executados nos protótipos descartáveis R3 pela CI #11490/#11491 em Linux e Windows; S5–S7 são cobertos por um único teste COMPLETED combinado. S8–S9 permanecem vetores propostos, ainda NOT RUN. Os resultados são observações de implementação, não uma decisão normativa nem evidência física. O código R2 permaneceu imutável.

### 6.1 R4-010 — COMMIT, flag `irreversible` e cancelamento

Use os módulos `r3_transaction_core.py` e `verification/r2_reference/transaction_reference.py`.

| Caso | Descritor/estado | Pergunta discriminante |
|---|---|---|
| T1 | `COMMIT + irreversible=False`, antes do marco | O descritor é aceito? Se sim, qual semântica foi atribuída à flag? |
| T2 | T1; alcançar o marco, executar `commit_effect` e depois `cancel` | O cancelamento é bloqueado apesar da flag falsa? O efeito é considerado irreversível pelo contrato ou apenas pelo nome da operação? |
| T3 | `SAMPLE + irreversible=False`; amostrar e cancelar | A amostragem é observacional ou constitui efeito irreversível neste perfil? |
| T4 | `SAMPLE + irreversible=True`; amostrar e cancelar | O cancelamento é bloqueado após o primeiro SAMPLE marcado irreversível? |
| T5 | `COMMIT + irreversible=True`; commit e cancelamento | Controle positivo para o caminho de commit irreversível. |

**Registro obrigatório:** resultado de validação, estado antes/depois, código de retorno do cancelamento, efeito/ledger preservado e diferença R2/R3. Não basta o diferencial passar: R2 e R3 podem compartilhar a mesma interpretação. O parecer deve decidir explicitamente se COMMIT é sempre irreversível e, portanto, a flag deve ser removida/derivada ou a combinação falsa rejeitada; ou se COMMIT reversível existe, com definição de cancelamento/compensação que não simule rollback.

### 6.2 R4-011 — coerência cruzada de estado e ledgers

Construa um `TransactionBook` válido e derive variantes imutáveis com `dataclasses.replace`. S1–S7 foram passados pelos caminhos públicos de `capture()` e `restore()`; S8–S9 ainda precisam de execução pelo revisor. Faça também o teste de validação direta para separar rejeição na captura de rejeição no restore.

| Caso | Mutação isolada | Invariante a verificar |
|---|---|---|
| S1 | `state=WAITING, wait_source=None` | WAITING exige fonte identificada e preservada. |
| S2 | `state=READY, ready_marker=None` | READY exige fronteira atual identificada. |
| S3 | `state=READY, ready_marker` apontando para marcador já concluído ou não sendo o próximo pendente | READY deve apontar para o próximo marco ainda não realizado. |
| S4 | `state=FAILED, failure=None` | FAILED preserva diagnóstico de falha. |
| S5 | `state=COMPLETED` com marcador pendente | COMPLETED exige todos os marcadores realizados. |
| S6 | **COBERTO JUNTO COM S5** — `base_consumed < duration_base` | COMPLETED exige duração base integral. |
| S7 | **COBERTO JUNTO COM S5** — TW automático/externo abaixo do orçamento | COMPLETED exige ambos os orçamentos satisfeitos. |
| S8 | **NOT RUN** — `state=CANCELLED` com `ready_marker` ou `wait_source` residual | Estado terminal não deve reter uma fronteira ativa/fonte de espera, se essa condição for normativa. |
| S9 | **NOT RUN** — estado não terminal com `failure` residual | A semântica do diagnóstico após recuperação explícita deve ser definida; não presumir que o histórico de falha deva ser apagado. |

**Atomicidade do restore:** para cada artefato inválido, confirme que o estado ativo permanece byte/valor-equivalente, `restored_state` permanece ausente e nenhum replay parcial é aplicado. Um digest recalculado não deve transformar um estado semanticamente inválido em válido.

**Classificação:** separar invariantes diretamente exigidos por R1 §§7.2–7.4 dos invariantes adicionais de representação do protótipo. Se R1 não determinar uma condição, registrar como decisão de modelo/UNKNOWN, não como violação normativa.

### 6.3 Resultados observados e classificação

**R4-010 — CI #11490/#11491:**
- T1: COMMIT false é aceito pelo descritor — FACT.
- T2: após `commit_effect`, `cancel` retorna `LateInput`; o livro/ledger não é mutado — FACT.
- T3: SAMPLE false é amostrado e o cancelamento retorna OK — FACT.
- T4: SAMPLE true é amostrado e o cancelamento retorna `LateInput`, sem mutação — FACT.
- T5: COMMIT true é comprometido e o cancelamento retorna `LateInput`, sem mutação — FACT.
- R2 e P-A também bloqueiam cancelamento após qualquer commit registrado. A flag é consultada para amostras, mas não para commits — FACT de implementação compartilhada.
- Interpretação normativa sobre COMMIT false e alcance da flag — UNKNOWN; permanece R4-010/P1 OPEN.

**R4-011 — CI #11490/#11491:**
- S1–S4 e S5–S7 (um único caso COMPLETED combinado) foram executados como testes negativos. Capture rejeita os estados incoerentes; restore rejeita payload canônico com SHA-256 recalculado e preserva o estado ativo — FACT de implementação/teste.
- A correspondência exata de cada invariante com R1 §§7.2–7.4 e a ausência de falsos positivos permanecem sujeitas à revisão independente.

**Reprodutibilidade:** CI #11490 SUCCESS no SHA `74773e797dc066c6eaaca11d78800aca7930c5d5`; CI #11491 SUCCESS no SHA `191581e1fd2d217112d509134d7a69bb7ea948bd`. PR #1303 integrou a correção no merge `a637c0b6c7fb7af3be14b8155f845abdbb52421f`; PR #1304 sincronizou a documentação no merge `d0281a1368b87ea3b603db1049908b7ad3355206`.

O parecer independente ainda deve registrar SHA efetivamente revisado, comandos/testes reproduzidos, resultados, mutações, limitações e classificação FACT/OBSERVATION/INFERENCE/UNKNOWN.


---

## Addendum de consolidação R4 — 2026-11-30

Este addendum supersede os status históricos acima quando divergirem do estado atual, preservando a proveniência e os limites originais.

### Candidato único

- PR: [#1353 — R4: consolidate CHRONOS candidate and dispositions 010–012](https://github.com/leonardo201800478/SUN/pull/1353)
- Branch: `r4/consolidated-candidate-20261130`
- Base: `152a908855560abb69bda8a889122d95da7882fd`, implementação R4-010/C previamente validada.
- SHA final e CI: atualizar após a última alteração e execução integral no candidato consolidado. Resultados de PRs anteriores não são transferidos.

### Disposições e correções consolidadas

1. **R4-010 / issue #1318 — alternativa C autorizada em 2026-11-29:** aplicação exactly-once de SAMPLE/COMMIT é separada da fronteira explícita de irreversibilidade. O ledger de efeitos é preservado; cancelamento só é bloqueado após fronteira explicitamente aplicada. Sem rollback/compensação implícita.
2. **R4-011 / issue #1311 — S8/S9/preflight autorizados em 2026-11-30:** CANCELLED não retém READY/WAIT residual; failure após recovery é diagnóstico histórico e state governa lifecycle; preflight global restrito a submit/reach_next_marker/recover/capture/restore; demais mutadores validam somente o alvo e preservam irmãos inválidos, inclusive estruturalmente malformados.
3. **R4-012 / issue #1336 — escopo disposto em 2026-11-30:** P-D/P-E são snapshots candidate-local. Não satisfazem R1 C11 nem demonstram snapshot integral SMS. Essa validação end-to-end permanece requisito posterior a R5. Decoder W09 rejeita racionais não reduzidos; restore semântico inválido é rejeitado atomicamente.
4. **R4-GOV-001:** README, PROJECT_INSTRUCTIONS, ROADMAP e R3_CLOSEOUT recebem addenda de status no candidato #1353. Revalidar no SHA final.

### Evidência adicional preservada

- Ordem COMMIT→SAMPLE e falha/recovery exactly-once: `test_r4_010_commit_then_sample_order.py`.
- Vetores Gemini residuais: capture de livro corrompido antes de FAILED e observação de seleção por ordem do descritor em marcadores simultâneos. A segunda permanece OBSERVATION; não demonstra precedência física.
- P-A numeric subclass: divergência de aceitação entre P-A e R2 é OBSERVATION de representação Python; R1 não especifica subclasses. R2 permanece imutável.
- S8 capture/restore, S9, S10, atomicidade e matrizes de mutadores preservadas no candidato.

### Critérios do parecer independente

O revisor deve inspecionar R1 v0.3.18, R2 imutável, o diff integral do candidato, testes, artefatos e CI; validar cada disposição; tentar falsificar as propriedades; classificar cada resultado PASS/FAIL/BLOCKED/NOT RUN; manter W06 UNKNOWN, W07 UNKNOWN/BLOCKED e hardware/runtime SKIPPED; e publicar review formal no GitHub para o SHA exato. Esta auditoria/documentação não é a revisão independente.

**Estado:** R4-001 continua BLOCKER até parecer independente formal. R4 NOT APPROVED; R5 BLOCKED. Nenhum código de produção CHRONOS/V2 foi introduzido.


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
