# CHRONOS R4 — revisão adversarial

- **Gate:** R4 — revisão adversarial de contratos, oráculo, protótipos, evidências, riscos e performance
- **Estado:** **IN PROGRESS — NOT APPROVED**
- **Resultado desta rodada:** revisão adversarial preliminar concluída; aprovação independente formal pendente
- **Main-base da auditoria:** `c90df09d7b649afc2f35f1826165647482b4c99e`
- **HEAD validado do pacote R4 e protótipos:** `74773e797dc066c6eaaca11d78800aca7930c5d5`
- **CI de validação:** #11490 — SUCCESS (R3 410/410 Linux e Windows; R2 independente e R2 Python Windows SUCCESS; corpora Linux/Windows byte-idênticos)
- **HEAD do código R3 medido:** `e10fb58a8304bf449001ec74e1997a21077ed13d`
- **Merge do benchmark R3:** `c159ac1a22171b6e67aa03d170809b1f75171b8c`
**Data:** 29/11/2026

> Este documento registra uma auditoria adversarial executada pelo agente que também preparou o pacote R3. Portanto, é uma **auto-revisão técnica**, não a revisão independente exigida pelo FUP-06. Não deve ser tratada como aprovação formal de R4.

## 1. Escopo e método

A revisão confrontou:
- R1 v0.3.18 aprovado, especialmente §§7.1–7.4 (identidade, geração, lifecycle, sample/commit, restore e cortes suportados);
- R2 aprovado e imutável, incluindo TransactionBook, ResourceLedger, atomicidade, snapshot/replay e resultados de erro;
- R3 closeout, matrizes de rastreabilidade W05/W03-W04/W08/W09, backlog, progresso P-D/P-E e código dos protótipos descartáveis;
- CI #46217265563 e o benchmark pareado associado;
- histórico de reviews e threads das PRs #1291, #1292, #1293, #1294, #1296, #1297, #1289 e #1298.

A revisão não executou ROM, hardware SMS, VDP, Z80, PSG, runtime Rust ou frame pacing. Os jobs CI marcados SKIPPED permanecem NOT RUN.

## 2. Findings

| ID | Severidade | Área | Estado | Conclusão adversarial |
|---|---|---|---|---|
| R4-001 | BLOCKER | Independência da revisão | **OPEN** | Não há review APPROVED independente no HEAD integrado. Os reviews registrados nas PRs de fechamento são COMMENTED; receipts Codex anteriores também são COMMENTED e vinculados a commits anteriores. O FUP-06 registra tentativa bloqueada por limite de uso. Esta auto-revisão não satisfaz o requisito. |
| R4-002 | P1 | Governança documental | **CORRIGIDO NESTA PR** | O topo do backlog e a seção final de progresso ainda diziam R3 IN PROGRESS e descreviam W05/W08/W09 como não medidos, apesar do closeout e CI #46217265563. A documentação histórica foi preservada, mas explicitamente marcada como supersedida; os status atuais foram sincronizados. |
| R4-003 | P1 | W05 / watermark | **OPEN — ESCOPO PARCIAL EXPLÍCITO** | A matriz R2→P-A→P-D contém linhas PARTIAL, ABSENT e NOT COMPARABLE. O benchmark cobre somente basic `close_watermark`; não cobre a arbitragem completa de cancelamentos, todo contexto de participantes, `claim_next()` sem watermark ou `schedule_microstep`. O closeout não pode ser interpretado como equivalência integral W05. |
| R4-004 | P1 | W08 / TransactionBook | **PASS COM LIMITES** | R1 §7 define identidade estável e geração no descritor; retry com mesmo ID e descritor divergente é InvalidInput. Não há base normativa para tratar geração de transação como mecanismo de substituição de deadline. A decisão de não inventar capacidade/eviction do TransactionBook está documentada. A ponte de recursos é fixture-supplied, um transaction/reservation, e não é integração causal end-to-end com barramento SMS. |
| R4-005 | P1 | W08 / ResourceLedger | **PASS COM LIMITE SEMÂNTICO** | Capacity/amount são unidades abstratas fornecidas pelo cenário. Não representam bytes, ciclos, slots ou limite físico SMS. Reserva/commit/falha são cobertos para o subconjunto modelado; TransactionBook recovery e ResourceLedger recovery têm resultados diferentes e permanecem `IncomparableRecovery`. A ponte não os executa como uma operação equivalente. |
| R4-006 | P1 | W09 / snapshot e replay | **OPEN — NÃO EQUIVALENTE AO R2** | P-D/P-E possuem envelopes candidate-local com integridade, validação de metadados, restore e replay atômico. Não há equivalência semântica integral P-D/P-E→P-A/R2 nem snapshot de máquina SMS (CPU/IRQ/VDP/PSG). `cross_candidate_comparable=false` é obrigatório para as métricas locais. |
| R4-007 | P1 | W06/W07 | **UNKNOWN / BLOCKED PRESERVADO** | Não foi encontrada evidência física nova para fase W06 ou relação W07 B/C. Os controles são sintéticos. Não promover a PASS, não inferir fase, precedência elétrica ou microtiming. |
| R4-008 | P2 | Performance | **PASS PARA O ESCOPO DECLARADO** | CI #46217265563 contém 40 pontos/plataforma e 30 amostras/ponto: 18 W05 basic P-D/P-A, 18 W03/W04 P-E/P-A, 1 W08 TransactionBook, 1 ResourceLedger R3/R2 e 2 W09 candidate-local. W08 bridge/recovery não é cronometrado por não comparabilidade. CPU-time Windows é SKIPPED_COARSE_RESOLUTION. Os dados não selecionam candidato nem demonstram Rust, hardware ou 60 FPS. |
| R4-009 | P2 | Independência do oráculo R2 | **PASS NA EVIDÊNCIA CI; REVISÃO EXTERNA PENDENTE** | CI #46217265563 executou a suíte R2 independente e os testes R3 aplicáveis com sucesso nos runners declarados. Isso não substitui revisão externa do desenho/independência do oráculo, nem permite alterar R2 durante R4. |
| R4-010 | P1 | W08 / semântica de irreversibilidade | **OPEN — DESCRITOR AMBÍGUO / VALIDAÇÃO INCOMPLETA** | `_validate_spec()` aceita `COMMIT` com `irreversible=false`; porém `commit_effect()` e `cancel()` tratam qualquer COMMIT registrado como efeito irreversível, tanto no R2 quanto no P-A/R3. R1 §7.3 diz que o cancelamento só é permitido antes do primeiro efeito marcado como irreversível pelo contrato da operação, mas não define o campo de protótipo `TxMarker.irreversible` nem se todo COMMIT é implicitamente irreversível. O diferencial R2/R3 não detecta a ambiguidade compartilhada. Não alterar R2 nem permitir cancelamento após COMMIT sem decisão normativa explícita. |
| R4-011 | P1 | W09 / validação de invariantes do TransactionBook | **PARCIALMENTE CORRIGIDO — RESÍDUO S10 OPEN; REVISÃO INDEPENDENTE PENDENTE** | PR #1303 corrigiu invariantes cruzadas de `TxState` e ledgers (WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED) no protótipo descartável. A reprodução posterior S10, registrada na PR #1306 e CI #46282428349 (417/417 R3 Linux/Windows), demonstrou uma insuficiência residual: `_validate_book()` não rejeita ledger fora da sequência obrigatória; `recover()` não valida o livro antes de FAILED → IN_PROGRESS; `reach_next_marker()` pode reduzir `progress_common`. P-D, P-E e recovery direto aceitam o estado inválido. Ver `R4_011_S10_RESIDUAL_AUDIT.md`. R4-011 permanece P1/OPEN até disposição formal, correção autorizada e revisão independente. Nenhuma evidência de hardware SMS é alegada. |

### 2.1 R4-001 — bloqueio formal

A consulta aos reviews das PRs #1291, #1292, #1293, #1294, #1296, #1297, #1289 e #1298 não encontrou estado `APPROVED`. Há reviews `COMMENTED` do autor e receipts automatizados Codex em commits anteriores. O backlog FUP-06 já registra que a revisão independente não foi concluída por limite de uso.

**Ação necessária:** solicitar revisão independente do pacote e do HEAD exato desta PR. Se o serviço Codex continuar indisponível, o estado permanece BLOCKED até revisão humana independente. Não converter comentário técnico do autor em aprovação.

### 2.2 R4-002 — consistência documental

Foram sincronizados:
- `R3_PD_PE_PROGRESS.md`: mantém os cortes históricos, identifica CI #11222 como histórico e aponta R3_CLOSEOUT/CI #46217265563 como estado vigente;
- `R3_FOLLOWUP_BACKLOG.md`: status R3 READY FOR R4, FUP-05 atualizado para 40 pontos e limitações, FUP-06 em andamento e FUP-07 bloqueado.

A atualização não fecha FUP-01..FUP-05 por declaração: cada limitação permanece explicitamente registrada.

### 2.3 R4-010 — semântica de irreversibilidade do COMMIT não está fechada

**Evidência normativa:** R1 §7.3 exige cancelamento somente antes do primeiro efeito irreversível e preservação dos efeitos já comprometidos. O contrato não define um campo normativo `TxMarker.irreversible`; esse campo pertence ao protótipo R3. R1 também diz que amostragem só encerra a janela de cancelamento quando o contrato da operação a classifica como irreversível.

**Evidência de implementação:** `r3_transaction_core.py::_validate_spec` aceita `MarkerKind.COMMIT` com `irreversible=False`. `commit_effect()` aplica o efeito no marco e registra o commit; `cancel()` bloqueia quando `tx.committed` não está vazio. O oráculo R2 e o candidato P-A usam a mesma regra: qualquer commit registrado bloqueia cancelamento; a flag `irreversible` é consultada para amostras, não para o ledger de commits. Portanto, os testes diferenciais podem passar porque compartilham a mesma interpretação.

**Classificação:** FACT quanto à aceitação do descritor e ao comportamento comum R2/P-A/R3; UNKNOWN quanto à interpretação normativa do campo do protótipo. R1 §7.3 não especifica se todo COMMIT é implicitamente irreversível ou se a flag também deveria controlar o cancelamento após commit. Não inferir reversibilidade física nem alterar R2.

**Evidência de teste:** CI #11490 SUCCESS, com o teste discriminante `COMMIT + irreversible=false` e controles `COMMIT true`/`SAMPLE false|true` executados na suíte R3 (410/410 Linux e Windows). O resultado confirma o comportamento atual, não resolve a semântica normativa.

**Tratamento obrigatório:**
1. Manter R2 imutável e preservar o comportamento atual de cancelamento após COMMIT enquanto a decisão estiver aberta.
2. Obter decisão normativa explícita: COMMIT é irreversível por definição no contrato de operação, tornando `irreversible=false` contraditório; ou existem commits reversíveis e o contrato precisa definir o efeito de cancelamento sem rollback.
3. Depois da decisão, alinhar validação e testes de R3 sem inventar semântica de hardware.
4. Manter o caso `COMMIT + irreversible=false` como teste discriminante e registrar a decisão/revisão independente.


### 2.5 R4-011 — insuficiência residual S10 (2026-11-29)

A reprodução ampliada da PR #1306 (HEAD `e92ee69def4177e5f9e5786c9d5a539227883948`, CI #46282428349 SUCCESS) encontrou uma lacuna que não era coberta pela correção da PR #1303:

- `_validate_book()` não valida a ordem dos efeitos aplicados em relação aos predecessores obrigatórios nem rejeita primeiro marco pendente anterior a `progress_common`.
- `recover()` não executa a validação completa do TransactionBook antes de FAILED → IN_PROGRESS.
- `reach_next_marker()` pode selecionar um marco pendente atrás do progresso salvo e reduzi-lo.
- O mesmo ledger inválido é aceito pelos caminhos P-D e P-E de capture/restore e por recovery direto.

Reprodução: cronograma `SAMPLE@1 → COMMIT@2`, ledger com COMMIT aplicado e SAMPLE pendente, `progress_common=2`. Capture/restore e recovery aceitam o estado; retomada seleciona SAMPLE@1 e grava progresso 1.

A violação é candidate-local e confronta R1 §§7.3, 7.4, 7.6 e 16.7.2/4/7. A simultaneidade sem relação causal/fase explícita permanece UNKNOWN; não inferir precedência pela posição no tuple/lista.

**Disposição atual:** R4-011 permanece P1/OPEN como insuficiência residual S10. A auditoria completa, matriz de 17 testes e correção mínima proposta estão em [R4_011_S10_RESIDUAL_AUDIT.md](R4_011_S10_RESIDUAL_AUDIT.md). Não alterar R1/R2 nem protótipos antes da disposição formal de R4; não há autorização para código de produção antes de R5.

### 2.4 R4-011 — invariantes cruzadas do TransactionBook

**Evidência da baseline:** na main-base `c90df09d7b649afc2f35f1826165647482b4c99e`, `_validate_book()` validava forma, tipos e unicidade, mas aceitava estados de controle incoerentes com os ledgers. A captura e a restauração candidate-local herdavam essa lacuna.

**Correção no protótipo descartável (PR #1303, HEAD validado `129c8d17d5518159fdcd6a0b774b6714b1fe604a`):**
- `_validate_book()` passou a impor as relações normativas de R1 §§7.2–7.4 para WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED.
- Os testes verificam rejeição já em `capture()` e também em `restore()` usando payload canônico com SHA-256 recalculado, evitando que integridade de envelope seja confundida com validade semântica.
- A restauração rejeitada preserva o estado ativo e não publica `restored_state`.
- Foram corrigidos os fixtures de projeção TransactionBook→R2: o caso COMPLETED agora inclui marcador amostrado, duração-base e budgets completos, em vez de usar um registro terminal incoerente.

**Evidência CI:** #11490 SUCCESS; suíte R3 410/410 em Linux e 410/410 em Windows; referência R2 independente SUCCESS e R2 Python Windows SUCCESS; equivalência byte a byte dos corpora canônico, replayável e W05 SUCCESS.

**Disposição histórica da correção parcial PR #1303:** as invariantes cruzadas de estado/ledger descritas acima foram implementadas no protótipo candidate-local R3. A reprodução S10 posterior (PR #1306; CI #46282428349) demonstrou insuficiência residual em ledger ordering, recovery e monotonicidade do progresso; portanto, essa correção não fecha R4-011. Ver `R4_011_S10_RESIDUAL_AUDIT.md`. Isso não estabelece snapshot completo de máquina SMS nem equivalência integral P-D/P-E→R2. R2 permanece imutável.

## 3. Checagem dos contratos normativos

### Identidade e geração — R1 §7

- A identidade estável identifica a requisição; geração integra o descritor.
- Repetição do mesmo ID e descritor idêntico é idempotente.
- Mesmo ID com descritor divergente é InvalidInput antes de mutação.
- A substituição de geração em W05 (deadlines) não pode ser transportada por analogia para W08 (transações).
- A implementação R3 preserva essa distinção; nenhuma evidência autoriza semântica de supersession de transação.

### Exactly-once — R1 §§7.2–7.4

- **R4-010:** `_validate_spec()` aceita `COMMIT + irreversible=false`, mas R2 e P-A bloqueiam cancelamento após qualquer commit registrado. R1 §7.3 não define o campo de protótipo nem esclarece se COMMIT é implicitamente irreversível. A ambiguidade compartilhada permanece OPEN; não alterar R2 nem inventar comportamento alternativo.

- SAMPLE e COMMIT são marcadores independentes e monotônicos.
- Retry não deve repetir amostragem nem efeito irreversível.
- Falha parcial preserva prefixo aplicado e sufixo pendente; recuperação exige comando explícito.
- Os testes R3 cobrem o lifecycle lógico selecionado, mas não estabelecem timing físico do barramento ou integração com um dispositivo SMS.

### Snapshot e replay — R1 §7.4 e W09

- **R4-011:** correção parcial no protótipo candidate-local R3 (PR #1303, CI #11481); S10 posterior (PR #1306, CI #46282428349) comprova resíduo P1/OPEN em ledger ordering, `recover()` e monotonicidade do progresso. A auditoria residual foi integrada pela PR #1314 (merge `ea068848baa179088573cb5dd127d4deb0841211`). Revisão independente ainda pendente; não equivale a snapshot completo SMS nem a equivalência integral com R2.

- Snapshot candidate-local não equivale a snapshot completo da máquina.
- Cortes não serializáveis/ambíguos não podem gerar artefato parcial.
- Digest SHA-256 valida integridade do payload, não autenticidade nem equivalência semântica entre modelos.
- A evidência atual cobre P-D/P-E isoladamente; a equivalência integral contra R2 continua não estabelecida.

## 4. Checagem dos benchmarks

- **CI:** #46217265563 — SUCCESS no HEAD `e10fb58a8304bf449001ec74e1997a21077ed13d`.
- **Matriz:** 40 pontos por plataforma; 30 amostras por ponto.
- **Windows CPU-time:** `SKIPPED_COARSE_RESOLUTION`.
- **Linux CPU-time:** MEASURED.

Interpretação permitida:
- comparar somente operações com fixture e saída equivalentes;
- ler W09 apenas dentro de cada candidato;
- excluir a bridge/recovery W08 da comparação;
- manter resultados como OBSERVATION de protótipos Python sintéticos.

Interpretação proibida:
- selecionar P-A/P-D/P-E globalmente por esses números;
- declarar ganho de Rust, frame pacing, input-to-photon ou 60 FPS;
- extrapolar para clock, WAIT ou microtiming físico SMS.

**Decisão de candidato:** NO CANDIDATE SELECTED.

## 5. Critérios de saída R4

R4 só pode ser aprovado quando:
1. Uma revisão independente formal for registrada no SHA exato do pacote.
2. Findings BLOCKER/P1 forem corrigidos ou tiverem aceitação explícita e rastreável do responsável, sem reclassificar UNKNOWN como PASS.
3. As matrizes W05/W08/W09 continuarem distinguindo cobertura direta, parcial, ausente e não comparável.
4. O oráculo R2 permanecer imutável e independente.
5. Benchmarks mantiverem protocolo, fixtures, quantis e limitações; nenhuma conclusão de hardware/performance nativa for extrapolada.
6. O closeout R4 e a decisão de gate forem publicados em PR, com CI e SHA exatos.

## 6. Disposição desta rodada

**R4: IN PROGRESS — NOT APPROVED.**

- R4-002 foi corrigido documentalmente nesta branch.
- R4-003, R4-006 e R4-007 permanecem limitações técnicas explícitas; não há evidência para promovê-las a equivalência física ou completa.
- R4-004/R4-005 são aceitos somente dentro do escopo abstrato documentado, sem afirmação de integração física.
- R4-010 permanece P1 aberto: a combinação aceita `COMMIT + irreversible=false` não tem semântica normativa/operacional explicitada; R2/P-A/R3 bloqueiam após qualquer commit registrado, mas o contrato R1 §7.3 não define o alcance da flag.
- R4-011 teve correção parcial de invariantes cruzadas no protótipo descartável R3 (PR #1303), mas a reprodução posterior S10 demonstrou insuficiência residual P1/OPEN em ledger ordering, recovery e monotonicidade do progresso; ver `R4_011_S10_RESIDUAL_AUDIT.md`. A correção residual não está autorizada até disposição formal de R4.
- R4-001 continua BLOCKER até revisão independente formal.
- Nenhum candidato foi selecionado.
- R5 não foi iniciado nem aprovado.
- Nenhum código de produção CHRONOS/V2 foi criado ou autorizado.

**Próxima ação:** revisão independente desta PR. Após o parecer, corrigir os findings e emitir o closeout R4 somente se todos os critérios forem satisfeitos.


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


### Matriz de status atualizada — candidato consolidado #1353 (2026-11-30)

| Finding | Status atual | Evidência/disposição | Condição de saída |
|---|---|---|---|
| R4-001 | **BLOCKER / OPEN** | Não existe review APPROVED independente no SHA consolidado | Parecer externo formal no SHA exato |
| R4-002 | **CORRIGIDO NO CANDIDATO** | README, PROJECT_INSTRUCTIONS, ROADMAP e R3_CLOSEOUT sincronizados por addenda | CI documental no SHA final e review |
| R4-003 | **OPEN — PARTIAL SCOPE** | W05 permanece parcial; nenhum claim de equivalência integral | Revisor aceita explicitamente a limitação ou exige cobertura adicional |
| R4-004 | **PASS COM LIMITES** | TransactionBook candidate-local; sem alegação de integração física | Revalidar diff e regressões no SHA final |
| R4-005 | **PASS COM LIMITE SEMÂNTICO** | ResourceLedger usa unidades abstratas; recovery incomparável permanece declarado | Revalidar que nenhuma equivalência física foi inferida |
| R4-006 | **DISPOSIÇÃO DE ESCOPO REGISTRADA; REVIEW PENDENTE** | P-D/P-E são candidate-local; não equivalem a R2 integral nem satisfazem R1 C11 de máquina | Revisor aceita a fronteira e mantém snapshot SMS integral como requisito futuro |
| R4-007 | **UNKNOWN / BLOCKED PRESERVADO** | W06 UNKNOWN; W07 UNKNOWN/BLOCKED; empate sem causalidade não ganha precedência física | Manter UNKNOWN/BLOCKED; nenhuma promoção por inferência |
| R4-008 | **PASS NO ESCOPO SINTÉTICO DECLARADO** | Benchmarks Python e limites de resolução documentados | Nenhum claim de Rust, 60 FPS ou frame pacing |
| R4-009 | **PASS NA EVIDÊNCIA CI; REVIEW EXTERNO PENDENTE** | R2 executado independentemente e imutável; divergência de subclasses P-A/R2 registrada como OBSERVATION | Revisor verifica independência e classifica divergências |
| R4-010 | **IMPLEMENTAÇÃO CANDIDATE-LOCAL; CI CONSOLIDADA PENDENTE** | Alternativa C autorizada; fronteira explícita separada do efeito; testes de ordem, retry, failure/recovery, ledger e snapshots | CI #1353 + review formal |
| R4-011 | **IMPLEMENTAÇÃO CANDIDATE-LOCAL; CI CONSOLIDADA PENDENTE** | S8/S9/preflight dispostos; 11 mutadores target-local (10 originais + apply_irreversibility_boundary); irmãos inválidos preservados; S10 corrigido historicamente e coberto | CI #1353 + review formal |
| R4-012 | **DISPOSIÇÃO DE ESCOPO + CORREÇÃO CANDIDATE-LOCAL; CI PENDENTE** | Canonicalização W09, restore semântico e limite candidate-local documentados | CI #1353 + review formal |
| R4-GOV-001 | **CORRIGIDO NO CANDIDATO; CI PENDENTE** | Quatro documentos de governança sincronizados e addenda de findings incluídos | CI documental no SHA final e review |
| R4-ENV-000 | **NÃO É BLOCKER DO PROJETO** | Limitação do ambiente do relatório externo Gemini | Preservar como limitação de proveniência |

**Interpretação:** somente R4-001 é blocker incontornável neste momento. R4-003/006/007 são limitações explícitas que o revisor deve avaliar e o responsável deve aceitar ou mandar ampliar. Não converter PARTIAL/UNKNOWN/BLOCKED em PASS. R4 continua NOT APPROVED até o parecer independente e decisão formal do gate.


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
