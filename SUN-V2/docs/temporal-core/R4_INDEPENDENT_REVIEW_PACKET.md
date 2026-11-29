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

## Addendum — atualização após confronto do relatório Gemini (29/11/2026)

### Relatório externo localizado

O relatório original foi localizado na Library como “Pronto audite tudo.pdf” (13 páginas; 29/11/2026). Ele declara inspeção estática de SUN-main.zip, SHA exato UNKNOWN, último SHA conhecido e25c29727acf14fab4ffefa55fd18f8eb6140c23 e todos os testes/benchmarks NOT RUN.

O relatório é uma fonte independente de perguntas e observações, mas não satisfaz sozinho R4-001: não identifica o SHA completo do conteúdo inspecionado e não possui execução dinâmica.

A matriz completa de confronto está em R4_CORRECTION_AUDIT_2026-11-29.md, seção 14. O revisor deve reavaliar cada finding contra o conteúdo atual, não copiar o status do ZIP antigo.

### Correções/evidências posteriores à fotografia Gemini

- PR #1322: S10 corrigido no protótipo R3; a regressão histórica progress_common 2 -> 1 não deve ser tratada como ainda reproduzível no HEAD atual.
- PR #1325: matriz de preflight global dos 13 mutadores; observação de implementação, não requisito R1 presumido.
- PR #1326: atomicidade candidate-local nos caminhos negativos exercitados dos 13 mutadores.
- PR #1328: round-trip parcial P-D/P-E reforçado.
- PR #1333: caracterização COMMIT→SAMPLE, cancelamento pré-aplicação e vetor T-R4-010-DISC-01. A revisão deve verificar o SHA final e CI da última atualização.
- PR #1334: capture/restore de resíduos S8 em P-D/P-E, CI #11591 SUCCESS.
- PR #1335: vetores adicionais Gemini para capture de livro corrompido em IN_PROGRESS e observação de seleção de fronteira simultânea após recovery; CI #11598 SUCCESS no SHA ac5927a3094e7bb5d201e673b315f0f819d740ca (R2 256/256 Linux/Windows; R3 444/444 Linux/Windows; corpora equivalentes; Rust quality PASS; hardware/runtime SKIPPED).
- PR #1337: addenda de governança nos quatro documentos principais para corrigir status S10 obsoleto; CI #11603 SUCCESS em docs hygiene, impact classification e Rust quality; PR permanece aberta.

### Correção de interpretação R4-010

R1 §7.3 não declara literalmente que todo COMMIT é intrinsecamente irreversível. Define a barreira de cancelamento pelo primeiro efeito que o contrato da operação classifica como irreversível e especifica a condição para SAMPLE. Portanto, a assimetria R2/R3 é FACT, mas a classificação de violação normativa ainda exige disposição formal. Nenhuma alternativa A/B/C foi selecionada.

### Fixação do candidato

O HEAD de main verificado durante esta atualização é 90a631fe244e104adeeab3811b6bb36c3d2990ed. As PRs #1332, #1333, #1334, #1335 e #1337 estão em branches separadas e ainda não integradas. Não usar o SHA acima como candidato final se qualquer uma delas for integrada.

Antes da revisão formal:
1. resolver o HEAD de main depois da integração/rejeição das PRs documentais e de testes;
2. registrar o SHA completo;
3. comparar todos os arquivos do pacote e os diffs desde a baseline;
4. executar/revalidar as suítes no SHA exato;
5. solicitar parecer de revisor sem autoria do trabalho, com review formal vinculada ao SHA.

A issue #1336 rastreia R4-012 como limite de snapshot candidate-local que aguarda disposição formal. O pacote permanece material de revisão. R4 NOT APPROVED; R5 BLOCKED.
