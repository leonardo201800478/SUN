# CHRONOS R4 — revisão adversarial

- **Gate:** R4 — revisão adversarial de contratos, oráculo, protótipos, evidências, riscos e performance
- **Estado:** **IN PROGRESS — NOT APPROVED**
- **Resultado desta rodada:** revisão adversarial preliminar concluída; revisão externa Gemini no SHA publicado em main pendente
- **Main-base da auditoria:** `c90df09d7b649afc2f35f1826165647482b4c99e`
- **HEAD validado do pacote R4 e protótipos:** `74773e797dc066c6eaaca11d78800aca7930c5d5`
- **CI de validação:** #11490 — SUCCESS (R3 410/410 Linux e Windows; R2 independente e R2 Python Windows SUCCESS; corpora Linux/Windows byte-idênticos)
- **HEAD do código R3 medido:** `e10fb58a8304bf449001ec74e1997a21077ed13d`
- **Merge do benchmark R3:** `c159ac1a22171b6e67aa03d170809b1f75171b8c`
**Data:** 29/11/2026

> Este documento registra uma auditoria adversarial executada pelo agente que também preparou o pacote R3. Portanto, é uma **auto-revisão técnica**, não a revisão externa Gemini exigida pela política vigente. Não deve ser tratada como aprovação formal de R4.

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
| R4-001 | BLOCKER | Independência da revisão | **OPEN** | Ainda não há relatório de revisão externa Gemini vinculado ao SHA completo publicado em `main`. Os reviews registrados nas PRs de fechamento são COMMENTED; receipts Codex anteriores também são COMMENTED e vinculados a commits anteriores. A auto-revisão do autor não satisfaz o requisito. Não é exigida revisão humana; o revisor externo padrão é o Gemini. |
| R4-002 | P1 | Governança documental | **CORRIGIDO NESTA PR** | O topo do backlog e a seção final de progresso ainda diziam R3 IN PROGRESS e descreviam W05/W08/W09 como não medidos, apesar do closeout e CI #46217265563. A documentação histórica foi preservada, mas explicitamente marcada como supersedida; os status atuais foram sincronizados. |
| R4-003 | P1 | W05 / watermark | **OPEN — ESCOPO PARCIAL EXPLÍCITO** | A matriz R2→P-A→P-D contém linhas PARTIAL, ABSENT e NOT COMPARABLE. O benchmark cobre somente basic `close_watermark`; não cobre a arbitragem completa de cancelamentos, todo contexto de participantes, `claim_next()` sem watermark ou `schedule_microstep`. O closeout não pode ser interpretado como equivalência integral W05. |
| R4-004 | P1 | W08 / TransactionBook | **PASS COM LIMITES** | R1 §7 define identidade estável e geração no descritor; retry com mesmo ID e descritor divergente é InvalidInput. Não há base normativa para tratar geração de transação como mecanismo de substituição de deadline. A decisão de não inventar capacidade/eviction do TransactionBook está documentada. A ponte de recursos é fixture-supplied, um transaction/reservation, e não é integração causal end-to-end com barramento SMS. |
| R4-005 | P1 | W08 / ResourceLedger | **PASS COM LIMITE SEMÂNTICO** | Capacity/amount são unidades abstratas fornecidas pelo cenário. Não representam bytes, ciclos, slots ou limite físico SMS. Reserva/commit/falha são cobertos para o subconjunto modelado; TransactionBook recovery e ResourceLedger recovery têm resultados diferentes e permanecem `IncomparableRecovery`. A ponte não os executa como uma operação equivalente. |
| R4-006 | P1 | W09 / snapshot e replay | **OPEN — NÃO EQUIVALENTE AO R2** | P-D/P-E possuem envelopes candidate-local com integridade, validação de metadados, restore e replay atômico. Não há equivalência semântica integral P-D/P-E→P-A/R2 nem snapshot de máquina SMS (CPU/IRQ/VDP/PSG). `cross_candidate_comparable=false` é obrigatório para as métricas locais. |
| R4-007 | P1 | W06/W07 | **UNKNOWN / BLOCKED PRESERVADO** | Não foi encontrada evidência física nova para fase W06 ou relação W07 B/C. Os controles são sintéticos. Não promover a PASS, não inferir fase, precedência elétrica ou microtiming. |
| R4-008 | P2 | Performance | **PASS PARA O ESCOPO DECLARADO** | CI #46217265563 contém 40 pontos/plataforma e 30 amostras/ponto: 18 W05 basic P-D/P-A, 18 W03/W04 P-E/P-A, 1 W08 TransactionBook, 1 ResourceLedger R3/R2 e 2 W09 candidate-local. W08 bridge/recovery não é cronometrado por não comparabilidade. CPU-time Windows é SKIPPED_COARSE_RESOLUTION. Os dados não selecionam candidato nem demonstram Rust, hardware ou 60 FPS. |
| R4-009 | P2 | Independência do oráculo R2 | **PASS NA EVIDÊNCIA CI; REVISÃO EXTERNA PENDENTE** | CI #46217265563 executou a suíte R2 independente e os testes R3 aplicáveis com sucesso nos runners declarados. Isso não substitui revisão externa do desenho/independência do oráculo, nem permite alterar R2 durante R4. |
| R4-010 | P1 | W08 / semântica de irreversibilidade | **OPEN — DESCRITOR AMBÍGUO / VALIDAÇÃO INCOMPLETA** | `_validate_spec()` aceita `COMMIT` com `irreversible=false`; porém `commit_effect()` e `cancel()` tratam qualquer COMMIT registrado como efeito irreversível, tanto no R2 quanto no P-A/R3. R1 §7.3 diz que o cancelamento só é permitido antes do primeiro efeito marcado como irreversível pelo contrato da operação, mas não define o campo de protótipo `TxMarker.irreversible` nem se todo COMMIT é implicitamente irreversível. O diferencial R2/R3 não detecta a ambiguidade compartilhada. Não alterar R2 nem permitir cancelamento após COMMIT sem decisão normativa explícita. |
| R4-011 | P1 | W09 / invariantes do TransactionBook | **CORREÇÃO S10 INTEGRADA; DISPOSIÇÃO SEMÂNTICA E GEMINI PENDENTES** | A falha S10 originalmente reproduzida na PR #1306 foi corrigida no protótipo descartável pela PR #1322 (merge `666228445fd6751afb7e2c2080e896ae4de47b33`, CI #11560 SUCCESS): validação do prefixo causal, rejeição de predecessor pendente atrás do progresso, preflight em `recover()` e `reach_next_marker()`, sem mutação/regressão. A matriz posterior foi ampliada pelas PRs #1324–#1329 (S8/S9, snapshots parciais, atomicidade negativa e preflight global). R4-011 permanece P1/OPEN para disposição normativa de S8/S9 e do preflight global, além da revisão Gemini; não porque o defeito S10 original permaneça sem correção. Ver `R4_011_S10_RESIDUAL_AUDIT.md`. Evidência candidate-local não prova hardware SMS. |

### 2.1 R4-001 — bloqueio formal

A consulta histórica aos reviews das PRs #1291, #1292, #1293, #1294, #1296, #1297, #1289 e #1298 não encontrou estado `APPROVED`; há reviews `COMMENTED` do autor e receipts automatizados Codex em commits anteriores. Esses registros não constituem a revisão externa Gemini agora definida como padrão. Não há requisito de review humano nem de Codex.

**Ação necessária:** integrar o pacote documental/código pertinente em `main` após CI e auto-revisão; gerar ZIP completo a partir do SHA publicado; enviar ao Gemini com escopo e critérios; registrar o relatório e analisar cada achado. Outras IAs podem complementar se houver créditos/tokens. R4-001 permanece BLOCKER até a revisão externa ser recebida e seus achados terem disposição documentada. Não exigir revisão humana e não converter parecer de IA automaticamente em aprovação do gate.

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
4. Manter o caso `COMMIT + irreversible=false` como teste discriminante e registrar a decisão e vinculá-la ao relatório Gemini quando a revisão externa for realizada.


### 2.5 R4-011 — S10: correção integrada e questões residuais

A reprodução da PR #1306 (HEAD `e92ee69def4177e5f9e5786c9d5a539227883948`, CI #46282428349 SUCCESS) é a **caracterização histórica do defeito**, não o estado atual do código. Ela demonstrou que um ledger `SAMPLE@1 → COMMIT@2` podia registrar COMMIT antes do predecessor, permitir recovery inválido e regredir `progress_common`.

**Correção integrada na main:** PR #1322, merge `666228445fd6751afb7e2c2080e896ae4de47b33`, CI #11560 SUCCESS. O protótipo descartável `r3_transaction_core.py` agora:
- rejeita ledger em que um efeito posterior concluído salta predecessor causal ainda pendente;
- rejeita primeiro marcador pendente estritamente anterior a `progress_common`, preservando a igualdade de fronteira;
- valida o TransactionBook antes de `recover()` e `reach_next_marker()`;
- retorna `InvariantViolation` sem substituir o livro inválido nem regredir o progresso.

A evidência executável inclui `test_r4_s10_correction.py`, além dos testes de caracterização, atomicidade dos mutadores, snapshots P-D/P-E e S8/S9. PRs #1324–#1329 ampliaram a matriz; a rastreabilidade e as limitações estão no addendum do documento [R4_011_S10_RESIDUAL_AUDIT.md](R4_011_S10_RESIDUAL_AUDIT.md).

**O que ainda permanece aberto em R4-011:** (a) disposição normativa sobre `failure` residual em estado não terminal e retenção do diagnóstico após recovery (S8/S9); (b) se/onde preflight global de transações irmãs é exigido, sem presumir que R1 imponha validação global a todo mutador; (c) revisão adversarial externa do SHA completo. Esses itens não devem ser confundidos com a reprodução S10 original, cuja correção candidate-local já está integrada.

A simultaneidade sem relação causal/fase explícita permanece UNKNOWN; não inferir precedência pela posição no tuple/lista. A evidência é de protótipo Python descartável: não prova snapshot integral da máquina SMS, microtiming físico nem equivalência integral P-D/P-E→R2. R1 e R2 permanecem imutáveis; produção continua bloqueada até R5.

### 2.4 R4-011 — invariantes cruzadas do TransactionBook

**Evidência da baseline:** na main-base `c90df09d7b649afc2f35f1826165647482b4c99e`, `_validate_book()` validava forma, tipos e unicidade, mas aceitava estados de controle incoerentes com os ledgers. A captura e a restauração candidate-local herdavam essa lacuna.

**Correção no protótipo descartável (PR #1303, HEAD validado `129c8d17d5518159fdcd6a0b774b6714b1fe604a`):**
- `_validate_book()` passou a impor as relações normativas de R1 §§7.2–7.4 para WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED.
- Os testes verificam rejeição já em `capture()` e também em `restore()` usando payload canônico com SHA-256 recalculado, evitando que integridade de envelope seja confundida com validade semântica.
- A restauração rejeitada preserva o estado ativo e não publica `restored_state`.
- Foram corrigidos os fixtures de projeção TransactionBook→R2: o caso COMPLETED agora inclui marcador amostrado, duração-base e budgets completos, em vez de usar um registro terminal incoerente.

**Evidência CI:** #11490 SUCCESS; suíte R3 410/410 em Linux e 410/410 em Windows; referência R2 independente SUCCESS e R2 Python Windows SUCCESS; equivalência byte a byte dos corpora canônico, replayável e W05 SUCCESS.

**Disposição histórica da PR #1303:** as invariantes cruzadas iniciais foram implementadas no protótipo R3, mas a caracterização S10 posterior revelou os resíduos descritos acima. A correção adicional desses resíduos foi integrada depois pela PR #1322; consultar a seção 2.5 e os addenda do `R4_011_S10_RESIDUAL_AUDIT.md`. Isso não estabelece snapshot completo de máquina SMS nem equivalência integral P-D/P-E→R2. R2 permanece imutável.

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
1. Uma revisão externa Gemini for registrada no SHA exato do pacote.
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
- R4-011: a falha S10 foi corrigida no protótipo descartável R3 pela PR #1322 e coberta por testes posteriores (#1324–#1329). O finding permanece P1/OPEN somente para disposição normativa dos resíduos S8/S9 e preflight global, além da revisão Gemini; ver seção 2.5 e `R4_011_S10_RESIDUAL_AUDIT.md`.
- R4-001 continua BLOCKER até revisão externa Gemini do SHA exato publicado em `main` e disposição documentada dos achados.
- Nenhum candidato foi selecionado.
- R5 não foi iniciado nem aprovado.
- Nenhum código de produção CHRONOS/V2 foi criado ou autorizado.

**Próxima ação:** integrar o pacote pertinente em `main` após CI e auto-revisão; gerar ZIP completo do SHA publicado; solicitar revisão Gemini; dispor os findings e emitir o closeout R4 somente se todos os critérios forem satisfeitos.

---

## 7. Addendum — candidato consolidado R4 e diretrizes permanentes do projeto (30/11/2026)

**Natureza deste addendum:** atualização de rastreabilidade baseada no estado do repositório, issues e PRs consultados em 30/11/2026. Não é o relatório externo Gemini e não substitui a revisão solicitada. As seções anteriores preservam a auditoria histórica; em caso de conflito de status, este addendum registra o estado mais recente conhecido.

### 7.1 Identidade e validação do candidato consolidado

- **PR de consolidação:** [#1353 — R4: consolidate CHRONOS candidate and dispositions 010–012](https://github.com/leonardo201800478/SUN/pull/1353).
- **HEAD candidato validado:** `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`.
- **CI:** [#46341991551 — SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46341991551), associada ao SHA exato acima.
- **R3:** 482/482 testes PASS em Linux e 482/482 em Windows.
- **R2 independente Linux:** 256 testes, 0 falhas/erros, mutation checks PASS.
- **R2 Python Windows:** 256 testes, 0 falhas/erros, mutation checks PASS.
- **P-A corpus:** 211 testes PASS por plataforma; W05 crosswalk: 7 testes PASS por plataforma.
- **Corpus canônico:** 177 fixtures / 1.610 cuts; trace digest `fa81d7ad7a533fe88c2d17bdd8ccda77e960811297abaef5307381c880f2e32c`.
- **Corpus replayable:** 30 fixtures / 143 operações; digest `ed039c1985d1a0d1dee518a33bfcbbefd3713368e040e113f4b8d856c255e215`.
- **W05:** 87 fixtures / 116 cuts; digest `6ab6e5118e8aeaf74186d361b1bd4b75bc8c156cf014c5e9fc494acdbc66c3fb`.
- Equivalência byte a byte dos corpora canônico, replayable e W05 entre Linux/Windows: PASS.
- Change impact, documentation patch hygiene e quality/unit-regression meta-gate aplicável: PASS.
- W06–W09 funcionais: PASS nos testes sintéticos aplicáveis. Windows CPU-time: `SKIPPED_COARSE_RESOLUTION`, não PASS.
- Jobs de hardware/runtime Rust, Z80, SMS/VDP, PSG, YM2413, SDL3, CPAL, Slint/WGPU e frame pacing: SKIPPED por path applicability; não são PASS e não demonstram runtime ou hardware.

**Limite de identidade:** a PR #1353 permanece Draft e não mesclada no registro consultado. Portanto, `a00ef5...` é o HEAD do candidato R3 consolidado, não deve ser apresentado como SHA publicado em `main` nem usado como `REVIEW_SHA` final até que o pacote seja publicado e o ZIP correspondente seja gerado. Resultados de CI só valem para esse SHA exato.

### 7.2 R4-010 — disposição autorizada: alternativa C

Em 29/11/2026, o responsável autorizou a alternativa C, separando aplicação do efeito de irreversibilidade.

- SAMPLE/COMMIT registra a aplicação exactly-once do efeito. Essa aplicação, isoladamente, não determina a irreversibilidade.
- A irreversibilidade passa a ser uma fronteira explícita e independente, identificada por `IrreversibilityBoundary(identity, effect_marker_identity, at_common)`.
- O ledger de fronteiras aplicadas é separado do ledger de efeitos SAMPLE/COMMIT.
- A fronteira exige efeito correspondente previamente aplicado, instante exato, identidade válida, cronologia monotônica e ausência de marcadores causais pendentes no instante ou antes dele.
- Retry idêntico é idempotente; retry divergente, fronteira duplicada ou aplicação fora do instante declarado deve ser rejeitada sem mutação.
- Cancelamento antes da fronteira preserva o prefixo de efeitos já aplicados e encerra somente o sufixo pendente; não há rollback nem compensação implícita.
- Após a fronteira ser aplicada, cancelamento retorna LateInput sem mutação.
- Se cancelamento ocorrer exatamente no instante de uma fronteira elegível ainda não resolvida, retorna BLOCKED sem mutação; não se inventa precedência pela ordem de chamada.
- O avanço não pode pular uma fronteira pendente; capture/restore não pode aceitar progresso posterior a ela.
- Snapshot R3 candidate-local atualizado para schema v2.

**Estado:** implementação e testes candidate-local estão no candidato consolidado #1353. R4-010 permanece P1/OPEN até revisão externa Gemini do SHA publicado, análise dos achados e aceitação formal do responsável. A decisão C não altera R1/R2 nem autoriza código de produção.

### 7.3 R4-011 — S8/S9 e política de preflight autorizadas

A disposição de 30/11/2026 fixa:

- **S8:** estado CANCELLED não retém `ready_marker` nem `wait_source`.
- **S9:** `failure` após recovery é diagnóstico histórico; `state` governa o lifecycle atual.
- **Preflight global:** somente `submit`, `reach_next_marker`, `recover`, `capture` e `restore` validam o livro completo.
- **Target-local:** os demais 11 mutadores públicos validam apenas a transação-alvo, rejeitam alvo inválido atomicamente e preservam irmãos inválidos; não os removem, reparam ou normalizam.
- O conjunto consolidado contém 14 mutadores públicos: 3 com preflight global e 11 target-local. O mutador `apply_irreversibility_boundary()` pertence ao grupo target-local.
- `_find()` e `_store()` não podem dereferenciar irmãos estruturalmente malformados; devem preservar objetos não-alvo literalmente.

A matriz adversarial inclui alvo válido + irmão inválido, alvo inválido + irmão válido e irmãos estruturalmente malformados. A atomicidade de rejeição permanece uma propriedade distinta da política de preflight global.

**S10:** a falha original de ledger fora de ordem e regressão de `progress_common` foi corrigida candidate-locally pela PR #1322 e permanece coberta por regressões. Não reclassificar a reprodução histórica como defeito ainda presente no HEAD atual sem nova reprodução.

**Estado:** a política foi autorizada e incorporada ao candidato #1353. R4-011 permanece P1/OPEN até revisão Gemini e aceitação formal; os testes de caracterização não decidem sozinhos a semântica normativa.

### 7.4 R4-012 — canonicalização W09 e limite de snapshot

A correção candidate-local consolidada:

- rejeita frações racionais equivalentes, mas não reduzidas, no decoder;
- exige denominador positivo e tipos inteiros exatos;
- exercita restore e replay P-D/P-E com digest recalculado;
- verifica atomicidade, preservação do estado ativo e do cursor quando a restauração/reprodução é rejeitada;
- rejeita TransactionBook semanticamente inválido mesmo quando o envelope JSON é canônico e o SHA-256 está correto.

**Limite de escopo deliberado:** P-D/P-E são snapshots candidate-local dos estados efetivamente modelados. Não incluem CPU/Z80, barramento, IRQ/NMI, VDP/VRAM/CRAM, PSG, YM2413 ou estado do host. A disposição do responsável aceita esse limite para R4 e proíbe expandir R3 para simular um snapshot integral da máquina SMS. Isso **não** satisfaz nem reduz R1 §7.4, §11, §16.10 ou C11 quanto ao snapshot integral; a validação end-to-end da máquina permanece para a integração posterior a R5.

**Estado:** R4-012 permanece P2/OPEN até revisão externa Gemini e aceitação formal. SHA-256 é integridade do payload, não autenticação, prova de equivalência semântica ou evidência física.

### 7.5 Findings residuais que não podem ser apagados pela consolidação

| Finding | Estado a preservar | Limite obrigatório |
|---|---|---|
| R4-001 | BLOCKER | Ainda não existe relatório Gemini formal vinculado ao SHA completo publicado em main. |
| R4-003 / W05 | PARTIAL / OPEN | A cobertura não equivale a todos os contratos de deadline/cancelamento; manter linhas PARTIAL, ABSENT e NOT COMPARABLE. |
| R4-006 / W09 | OPEN COM LIMITE EXPLÍCITO | P-D/P-E candidate-local não são snapshot integral SMS nem equivalência integral P-D/P-E→R2. |
| R4-007 / W06 | UNKNOWN | Não há base para inferir fase física. |
| R4-007 / W07 | UNKNOWN / BLOCKED | Não há base para inferir relação física B/C. |
| R4-GOV-001 | CORRIGIDO DOCUMENTALMENTE NESTA PR; REVALIDAR NO SHA FINAL | README, PROJECT_INSTRUCTIONS, ROADMAP, R4 review e prompt Gemini foram sincronizados com o candidato #1353 e as diretrizes vigentes. A política VALIDATION_AND_EXTERNAL_REVIEW_POLICY já contém as regras de revisão externa, evidência sem hardware físico e compatibilidade futura. Conferir novamente o conjunto no SHA final publicado em main. |

### 7.6 Resultado da tentativa de revisão automatizada e estado de R4-001

Na PR #1353, a solicitação `@codex review` foi tentada no SHA `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`. O serviço reportou limite de uso e não produziu parecer técnico. O estado foi FAILED/sem relatório, não APPROVED, não clean review e não ausência de findings.

Isso não substitui a revisão externa padrão Gemini. O blocker R4-001 permanece até que o Gemini receba o ZIP completo do SHA publicado em `main`, confirme sua identidade, produza o relatório com escopo e severidades e que cada achado receba disposição documentada. A revisão não aprova automaticamente o gate.

### 7.7 Diretrizes permanentes adicionais do responsável do projeto

As seguintes decisões são requisitos de produto e governança de longo prazo; **não ampliam o escopo funcional do R4 nem autorizam antecipar sistemas**:

1. **Gemini como revisor externo padrão:** quando revisão externa for solicitada, enviar ZIP completo associado ao SHA exato publicado em `main`. Não há requisito de revisão humana. Outras IAs podem complementar se houver disponibilidade e benefício técnico. Parecer de IA não substitui CI, testes ou aprovação explícita do responsável.
2. **Validação sem hardware físico:** não há orçamento para consoles, placas de captura ou analisadores lógicos. Testes físicos não são pré-requisito de R4/R5. UNKNOWN físico deve permanecer UNKNOWN; não alegar medição que não ocorreu.
3. **Capturas públicas:** vídeo, imagem ou áudio público de hardware real pode complementar evidência. Registrar origem/URL, título, sistema/região, contexto, método e limitações. Pixels/áudio apresentados não demonstram por si só estados internos, fase elétrica ou timing de barramento.
4. **Emuladores sob demanda:** MAME, ares, Gearsystem, jgenesis, BlastEm, MEKA, Genesis Plus GX, PicoDrive e outros são referências comparativas seletivas para impasses semânticos, divergências, bugs e incompatibilidades específicas. Não executar uma bateria de todos os emuladores a cada mudança, não decidir por maioria e não elevar concordância entre emuladores a FACT físico.
5. **Compatibilidade contemporânea:** o objetivo futuro inclui jogos comerciais e também homebrew, ports, conversões e hacks. Mega Drive e 32X têm comunidades ativas de conversões; Sega CD permanece relevante para títulos que exploram áudio digital e recursos de CD.
6. **PicoDrive:** quando for a referência prática principal ou única para um título específico, deve ser considerado para investigação de compatibilidade/bugs, registrando versão/commit, perfil, ROM/hash, cenário, observáveis e limitações.
7. **Sequência preservada:** SMS continua como prioridade atual; SG-1000 somente após estabilização do SMS; Game Gear, Mega Drive, Sega CD e 32X dependem de fases e gates futuros aprovados. Nenhuma dessas metas autoriza implementação antes de sua fase.

Essas diretrizes devem ser lidas em conjunto com `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md` e `VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md`. Se houver divergência, prevalecem os documentos normativos vigentes e a sequência de gates; este addendum não cria uma nova autorização de escopo.

### 7.8 Disposição consolidada desta atualização

- R4 permanece **IN PROGRESS — NOT APPROVED**.
- R4-001 permanece **BLOCKER**.
- R4-010 permanece **P1/OPEN**, com alternativa C autorizada e implementação candidate-local presente no candidato consolidado.
- R4-011 permanece **P1/OPEN**, com S8/S9 e política de preflight formalmente dispostas pelo responsável e implementadas candidate-locally no candidato consolidado.
- R4-012 permanece **P2/OPEN**, com correção de canonicalização e limite candidate-local de snapshot documentados.
- R4-003 permanece PARTIAL; R4-006 permanece limitado a snapshots candidate-local; W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
- Nenhum candidato de produção foi selecionado. O SHA da PR #1353 é um candidato R3 descartável para revisão, não uma decisão de arquitetura.
- R5 permanece BLOCKED.
- Nenhum código de produção CHRONOS/V2 está autorizado antes da aprovação formal de R5.

**Próxima ação:** publicar o candidato consolidado #1353 em main após auto-revisão e validação final; gerar o ZIP completo do SHA publicado; solicitar revisão Gemini; registrar o relatório e dispor cada finding antes de qualquer decisão de R4.


---

## 8. Addendum — triagem do relatório externo Gemini (30/11/2026)

### 8.1 Identidade, escopo e validade do alvo

- **Relatório recebido:** `CHRONOS R4 Adversarial Review and Input_Enhanced Architecture Specification.md`.
- **SHA revisado declarado pelo relatório:** `2fbfdb3412f6172902ba3cc330571ddb72ea4eab`.
- **Integridade declarada:** o relatório informa que o ZIP contém exatamente esse commit e que o prompt Gemini versionado foi seguido.
- **Relação com a branch atual:** o SHA revisado é ancestral direto de `main`; o único commit posterior na comparação consultada é documental. Os blobs dos arquivos de implementação examinados para esta triagem permanecem idênticos entre o SHA revisado e `main`.
- **Status consultado:** o check `Rust quality and unit regression` para o SHA revisado está SUCCESS. O pacote ZIP não contém logs detalhados; portanto, o status do check não substitui a inspeção dos logs nem comprova jobs não representados nesse status.
- **Veredito externo:** CONDICIONADO / NÃO APROVADO INCONDICIONALMENTE. Esse veredito é preservado. A triagem abaixo não aprova R4 nem R5.

A PR #1353 contém a alternativa C de R4-010 no candidato R3 descartável `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`, mas esse código não fazia parte do SHA revisado pelo Gemini e não está em `main`. Na consulta atual, a PR #1353 permanece Draft, com CI SUCCESS no seu próprio HEAD, porém divergente da base atual (126 commits à frente e 3 atrás). Seu resultado de CI não é transferido para `main`; a branch precisa ser reconciliada e revalidada antes de qualquer decisão de integração.

### 8.2 Disposição técnica dos sete achados

| Achado Gemini | Triagem no código do SHA auditado | Disposição |
|---|---|---|
| **ADV-R4-01 — HIGH** `commit_transaction(..., irreversible=False)`, undo journal descartado | **Parcialmente válido no tema; mecanismo descrito não corresponde ao código.** O arquivo `r3_transaction_core.py` não contém `TransactionCoordinator` nem `commit_transaction`. Contém `commit_effect(book, identity, marker_id)`; o campo `TxMarker.irreversible` é aceito no descritor, e o COMMIT aplicado é registrado no ledger. O cancelamento após qualquer COMMIT aplicado é bloqueado. Isso corresponde à ambiguidade já registrada como R4-010: o campo do protótipo e a fronteira de irreversibilidade precisavam de semântica explícita. Não existe no contrato uma exigência genérica de undo journal pós-COMMIT; a recomendação de adicionar compensação não será adotada. | **MAPEAR PARA R4-010; NÃO ACEITAR A DESCRIÇÃO DE IMPLEMENTAÇÃO/UNDO JOURNAL.** A alternativa C autorizada pelo responsável separa aplicação exactly-once de SAMPLE/COMMIT e fronteira explícita de irreversibilidade. Está implementada somente no candidato #1353 e exige revisão do SHA reconciliado. |
| **ADV-R4-02 — HIGH** atomicidade de `ParticipantState`, `applied_mutators` e falha em `rollback()` | **Não reproduzido.** Os símbolos `ParticipantState`, `TransactionCoordinator`, `applied_mutators` e o caminho `rollback()` descrito não existem no arquivo indicado no SHA auditado. A implementação é um modelo imutável baseado em `TransactionBook` e funções que retornam novos estados. | **NOT REPRODUCED / NÃO É FINDING VÁLIDO CONTRA O ARQUIVO INDICADO.** Não criar `CoordinatorFaultState` nem pilha de rollback com base neste relato. Se Gemini indicar outro caminho/arquivo e evidência concreta, reabrir a análise. |
| **ADV-R4-03 — HIGH** isomorfismo entre oráculo R2 e R3 | **Risco metodológico plausível.** R2 e R3 são implementações separadas, mas modelam estados e marcadores semelhantes a partir do mesmo contrato R1. A independência de código não equivale a independência de especificação; uma ambiguidade compartilhada pode escapar ao diferencial, como demonstra o tema R4-010. | **ACEITAR COMO LIMITAÇÃO/RISCO, NÃO COMO PROVA DE DEFEITO NO R2.** Preservar R2 imutável. Para reduzir modo comum, usar invariantes axiomáticos e casos discriminantes derivados diretamente dos contratos aprovados e revisar a semântica sem copiar nem reescrever o oráculo. |
| **ADV-R4-04 — MEDIUM** claims órfãos no `ResourceLedger` após S10 | **Não reproduzido como descrito.** `ResourceLedger` mantém reservas por identidade própria e declara expressamente ser separado do `TransactionBook`; seu esquema não contém `transaction_id` nem vínculo com transações descartadas. Os snapshots P-D/P-E são candidate-local e não declaram serializar o ResourceLedger ou a máquina inteira. | **NOT REPRODUCED / FORA DO MODELO ATUAL.** Não adicionar reconciliação baseada em `transaction_id` inexistente. Uma futura integração entre ledger de recursos e transações exigirá contrato explícito de propriedade, vínculo e snapshot antes de existir finding verificável. |
| **ADV-R4-05 — MEDIUM** `max(participant.local_tick, tick)` mascara regressão | **Não reproduzido.** A expressão e o `ParticipantState.local_tick` descritos não existem no `r3_transaction_core.py` do SHA auditado. | **NOT REPRODUCED.** Não introduzir `CausalViolationError` para corrigir código que não existe. Manter os testes e invariantes de monotonicidade realmente presentes em S10. |
| **ADV-R4-06 — MEDIUM** harness R4 somente Python, sem vetores Rust | **Fato confirmado.** `run_r4_validation.py` executa a suíte unittest dos protótipos R3 em Python, protege hashes de R1/R2 e declara não executar código CHRONOS de produção. | **ACEITAR COMO LIMITAÇÃO DE FASE, NÃO BLOQUEIO R4.** R3 é prototipagem descartável; produção Rust está bloqueada até R5. Exportação de vetores canônicos para `cargo test` é uma proposta válida para o plano de integração pós-R5, sujeita ao contrato e ao formato aprovados, não uma correção a antecipar em R4. |
| **ADV-R4-07 — LOW** ausência de workloads multi-master de MD/CD/32X | **Observação correta sobre o corpus sintético, mas não aplicável ao escopo atual.** W00–W09 são fixtures abstratos; não simulam contenção real de plataformas ainda não integradas. | **DEFERRED / NÃO É GATE R4.** Não ampliar o corpus R3 com cenários de Mega Drive, Sega CD ou 32X nesta fase. Se uma futura fase de plataforma exigir arbitragem multi-master, criar workloads sintéticos específicos dessa fase, guiados por evidência e sem alegar medição física. |

### 8.3 Itens UNKNOWN e verificação adicional

- **CI do SHA auditado:** o check combinado consultado no GitHub reporta `Rust quality and unit regression: success`. Os logs detalhados não estavam no ZIP e a consulta disponível não retornou runs PR-triggered para esse SHA; portanto, não declarar que todos os jobs possíveis foram executados ou que o relatório de CI foi integralmente reconstituído.
- **Concorrência real multi-thread:** permanece UNKNOWN para o runtime CHRONOS, que ainda não existe como implementação de produção. Os protótipos Python são single-threaded. A segurança de memória, ingestão concorrente e determinismo independente do escalonamento devem ser validados na implementação Rust/host após R5.
- **Workloads físicos multi-master:** permanecem fora da evidência atual e não são pré-requisito físico; a ausência de hardware real deve continuar explícita.

### 8.4 Efeito sobre os gates e próximos passos

1. O relatório externo foi recebido e está vinculado ao SHA declarado; R4-001 deixa de estar bloqueado pela ausência de relatório, mas a disposição final dos achados e a aceitação do responsável ainda estão pendentes.
2. R4-010 continua OPEN até que o candidato com alternativa C seja reconciliado com `main`, revalidado no SHA final e submetido a revisão externa desse SHA.
3. R4-011 continua OPEN até a revisão do candidato reconciliado e a aceitação formal da disposição S8/S9/preflight.
4. R4-012 continua OPEN até revisão do candidato reconciliado e aceitação formal do limite de snapshot candidate-local.
5. R4-003/W05 permanece PARTIAL; R4-006/W09 permanece candidate-local; W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
6. R4 permanece **IN PROGRESS — NOT APPROVED**. R5 permanece **BLOCKED**. Nenhum código de produção CHRONOS/V2 está autorizado.

---

## 9. Addendum — triagem da proposta de Input, periféricos e camada Enhanced

A Parte II do relatório Gemini é tratada como proposta arquitetural, não como decisão aprovada. A análise revisada e as restrições de escopo estão em [INPUT_AND_ENHANCED_ARCHITECTURE.md](../architecture/INPUT_AND_ENHANCED_ARCHITECTURE.md). Em especial, polling 1–8 kHz, `EventQueue` sem alocações, servo PI, Run-Ahead, parser `.cht` e injeção direta de H/V não são requisitos aprovados nem autorizam implementação antes de R5.


---

## 8. Addendum — triagem do relatório externo Gemini (30/11/2026)

### 8.1 Identidade, escopo e validade do alvo

- **Relatório recebido:** `CHRONOS R4 Adversarial Review and Input_Enhanced Architecture Specification.md`.
- **SHA revisado declarado pelo relatório:** `2fbfdb3412f6172902ba3cc330571ddb72ea4eab`.
- **Integridade declarada:** o relatório informa que o ZIP contém exatamente esse commit e que o prompt Gemini versionado foi seguido.
- **Relação com a branch atual:** o SHA revisado é ancestral direto de `main`; o único commit posterior na comparação consultada é documental. Os blobs dos arquivos de implementação examinados para esta triagem permanecem idênticos entre o SHA revisado e `main`.
- **Status consultado:** o check `Rust quality and unit regression` para o SHA revisado está SUCCESS. O pacote ZIP não contém logs detalhados; portanto, o status do check não substitui a inspeção dos logs nem comprova jobs não representados nesse status.
- **Veredito externo:** CONDICIONADO / NÃO APROVADO INCONDICIONALMENTE. Esse veredito é preservado. A triagem abaixo não aprova R4 nem R5.

A PR #1353 contém a alternativa C de R4-010 no candidato R3 descartável `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`, mas esse código não fazia parte do SHA revisado pelo Gemini e não está em `main`. Na consulta atual, a PR #1353 permanece Draft, com CI SUCCESS no seu próprio HEAD, porém divergente da base atual (126 commits à frente e 3 atrás). Seu resultado de CI não é transferido para `main`; a branch precisa ser reconciliada e revalidada antes de qualquer decisão de integração.

### 8.2 Disposição técnica dos sete achados

| Achado Gemini | Triagem no código do SHA auditado | Disposição |
|---|---|---|
| **ADV-R4-01 — HIGH** `commit_transaction(..., irreversible=False)`, undo journal descartado | **Parcialmente válido no tema; mecanismo descrito não corresponde ao código.** O arquivo `r3_transaction_core.py` não contém `TransactionCoordinator` nem `commit_transaction`. Contém `commit_effect(book, identity, marker_id)`; o campo `TxMarker.irreversible` é aceito no descritor, e o COMMIT aplicado é registrado no ledger. O cancelamento após qualquer COMMIT aplicado é bloqueado. Isso corresponde à ambiguidade já registrada como R4-010: o campo do protótipo e a fronteira de irreversibilidade precisavam de semântica explícita. Não existe no contrato uma exigência genérica de undo journal pós-COMMIT; a recomendação de adicionar compensação não será adotada. | **MAPEAR PARA R4-010; NÃO ACEITAR A DESCRIÇÃO DE IMPLEMENTAÇÃO/UNDO JOURNAL.** A alternativa C autorizada pelo responsável separa aplicação exactly-once de SAMPLE/COMMIT e fronteira explícita de irreversibilidade. Está implementada somente no candidato #1353 e exige revisão do SHA reconciliado. |
| **ADV-R4-02 — HIGH** atomicidade de `ParticipantState`, `applied_mutators` e falha em `rollback()` | **Não reproduzido.** Os símbolos `ParticipantState`, `TransactionCoordinator`, `applied_mutators` e o caminho `rollback()` descrito não existem no arquivo indicado no SHA auditado. A implementação é um modelo imutável baseado em `TransactionBook` e funções que retornam novos estados. | **NOT REPRODUCED / NÃO É FINDING VÁLIDO CONTRA O ARQUIVO INDICADO.** Não criar `CoordinatorFaultState` nem pilha de rollback com base neste relato. Se Gemini indicar outro caminho/arquivo e evidência concreta, reabrir a análise. |
| **ADV-R4-03 — HIGH** isomorfismo entre oráculo R2 e R3 | **Risco metodológico plausível.** R2 e R3 são implementações separadas, mas modelam estados e marcadores semelhantes a partir do mesmo contrato R1. A independência de código não equivale a independência de especificação; uma ambiguidade compartilhada pode escapar ao diferencial, como demonstra o tema R4-010. | **ACEITAR COMO LIMITAÇÃO/RISCO, NÃO COMO PROVA DE DEFEITO NO R2.** Preservar R2 imutável. Para reduzir modo comum, usar invariantes axiomáticos e casos discriminantes derivados diretamente dos contratos aprovados e revisar a semântica sem copiar nem reescrever o oráculo. |
| **ADV-R4-04 — MEDIUM** claims órfãos no `ResourceLedger` após S10 | **Não reproduzido como descrito.** `ResourceLedger` mantém reservas por identidade própria e declara expressamente ser separado do `TransactionBook`; seu esquema não contém `transaction_id` nem vínculo com transações descartadas. Os snapshots P-D/P-E são candidate-local e não declaram serializar o ResourceLedger ou a máquina inteira. | **NOT REPRODUCED / FORA DO MODELO ATUAL.** Não adicionar reconciliação baseada em `transaction_id` inexistente. Uma futura integração entre ledger de recursos e transações exigirá contrato explícito de propriedade, vínculo e snapshot antes de existir finding verificável. |
| **ADV-R4-05 — MEDIUM** `max(participant.local_tick, tick)` mascara regressão | **Não reproduzido.** A expressão e o `ParticipantState.local_tick` descritos não existem no `r3_transaction_core.py` do SHA auditado. | **NOT REPRODUCED.** Não introduzir `CausalViolationError` para corrigir código que não existe. Manter os testes e invariantes de monotonicidade realmente presentes em S10. |
| **ADV-R4-06 — MEDIUM** harness R4 somente Python, sem vetores Rust | **Fato confirmado.** `run_r4_validation.py` executa a suíte unittest dos protótipos R3 em Python, protege hashes de R1/R2 e declara não executar código CHRONOS de produção. | **ACEITAR COMO LIMITAÇÃO DE FASE, NÃO BLOQUEIO R4.** R3 é prototipagem descartável; produção Rust está bloqueada até R5. Exportação de vetores canônicos para `cargo test` é uma proposta válida para o plano de integração pós-R5, sujeita ao contrato e ao formato aprovados, não uma correção a antecipar em R4. |
| **ADV-R4-07 — LOW** ausência de workloads multi-master de MD/CD/32X | **Observação correta sobre o corpus sintético, mas não aplicável ao escopo atual.** W00–W09 são fixtures abstratos; não simulam contenção real de plataformas ainda não integradas. | **DEFERRED / NÃO É GATE R4.** Não ampliar o corpus R3 com cenários de Mega Drive, Sega CD ou 32X nesta fase. Se uma futura fase de plataforma exigir arbitragem multi-master, criar workloads sintéticos específicos dessa fase, guiados por evidência e sem alegar medição física. |

### 8.3 Itens UNKNOWN e verificação adicional

- **CI do SHA auditado:** o check combinado consultado no GitHub reporta `Rust quality and unit regression: success`. Os logs detalhados não estavam no ZIP e a consulta disponível não retornou runs PR-triggered para esse SHA; portanto, não declarar que todos os jobs possíveis foram executados ou que o relatório de CI foi integralmente reconstituído.
- **Concorrência real multi-thread:** permanece UNKNOWN para o runtime CHRONOS, que ainda não existe como implementação de produção. Os protótipos Python são single-threaded. A segurança de memória, ingestão concorrente e determinismo independente do escalonamento devem ser validados na implementação Rust/host após R5.
- **Workloads físicos multi-master:** permanecem fora da evidência atual e não são pré-requisito físico; a ausência de hardware real deve continuar explícita.

### 8.4 Efeito sobre os gates e próximos passos

1. O relatório externo foi recebido e está vinculado ao SHA declarado; R4-001 deixa de estar bloqueado pela ausência de relatório, mas a disposição final dos achados e a aceitação do responsável ainda estão pendentes.
2. R4-010 continua OPEN até que o candidato com alternativa C seja reconciliado com `main`, revalidado no SHA final e submetido a revisão externa desse SHA.
3. R4-011 continua OPEN até a revisão do candidato reconciliado e a aceitação formal da disposição S8/S9/preflight.
4. R4-012 continua OPEN até revisão do candidato reconciliado e aceitação formal do limite de snapshot candidate-local.
5. R4-003/W05 permanece PARTIAL; R4-006/W09 permanece candidate-local; W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
6. R4 permanece **IN PROGRESS — NOT APPROVED**. R5 permanece **BLOCKED**. Nenhum código de produção CHRONOS/V2 está autorizado.

---

## 9. Addendum — triagem da proposta de Input, periféricos e camada Enhanced

A Parte II do relatório Gemini é tratada como proposta arquitetural, não como decisão aprovada. A análise revisada e as restrições de escopo estão em [INPUT_AND_ENHANCED_ARCHITECTURE.md](../architecture/INPUT_AND_ENHANCED_ARCHITECTURE.md). Em especial, polling 1–8 kHz, `EventQueue` sem alocações, servo PI, Run-Ahead, parser `.cht` e injeção direta de H/V não são requisitos aprovados nem autorizam implementação antes de R5.
