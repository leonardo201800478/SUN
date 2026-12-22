# CHRONOS R4 — revisão adversarial

> **Nota de governança — 04/12/2026:** este documento preserva o registro técnico/histórico de revisão adversarial R4, incluindo findings, waivers e limitações aceitas. Após reset de governança determinado pelo responsável, o estado vigente de R4 é **NÃO APROVADO**. Este closeout/decisão anterior não conta como aprovação atual nem autoriza transição para o próximo gate ou código de produção. Não apagar nem reinterpretar os resultados históricos; revalidá-los contra R1 atual quando aplicável.

> **Estado operacional vigente — 12/12/2026:** R3 foi APROVADO COM LIMITAÇÕES ACEITAS no closeout `R3_CLOSEOUT.md`; R4 está **IN PROGRESS — NÃO APROVADO**. A revisão atual é conduzida em `R4_RESTART_PLAN_20261212.md` e as disposições iniciais estão em `R4_INITIAL_FINDINGS_20261212.md`. Findings, waivers e decisões deste documento permanecem históricos até revalidação contra R1 v0.3.22, R2 v0.3.22 e R3 vigente.

- **Gate:** R4 — revisão adversarial de contratos, oráculo, protótipos, evidências, riscos e performance
- **Estado histórico do relatório:** IN PROGRESS — NOT APPROVED na revisão original. **Estado vigente do gate R4: IN PROGRESS — NÃO APROVADO**, conforme `R4_RESTART_PLAN_20261212.md` após R3 aprovado.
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
| R4-001 | BLOCKER | Independência da revisão | **RELATÓRIO RECEBIDO; FOLLOW-UP DO SHA CANDIDATO PENDENTE** | O relatório Gemini foi recebido para o SHA histórico `2fbfdb3412f6172902ba3cc330571ddb72ea4eab` e os sete achados foram triados. O candidato consolidado atual exige nova revisão vinculada ao HEAD exato da PR #1353; o relatório antigo não cobre as correções posteriores. Não é exigida revisão humana; o revisor externo padrão é o Gemini. |
| R4-002 | P1 | Governança documental | **CORRIGIDO NESTA PR** | O topo do backlog e a seção final de progresso ainda diziam R3 IN PROGRESS e descreviam W05/W08/W09 como não medidos, apesar do closeout e CI #46217265563. A documentação histórica foi preservada, mas explicitamente marcada como supersedida; os status atuais foram sincronizados. |
| R4-003 | P1 | W05 / watermark | **PARTIAL — DISPOSIÇÃO DE ESCOPO PROPOSTA; OWNER ACCEPTANCE PENDING** | A matriz FUP-01 inventaria os 80 métodos R2-T06 e os casos R2-T15 aplicáveis, com crosswalk das operações comparáveis. As lacunas restantes — Failed não representado em P-D, `claim_next()` sem W candidate-local, `schedule_microstep` sem contraparte, profile/wrapper ausentes e alguns malformed/lifecycle sem paridade um-a-um — não devem ser convertidas artificialmente em PASS. Ver `R4_003_W05_SCOPE_DISPOSITION_2026-11-30.md`. O finding só pode ser encerrado como PARTIAL — ACCEPTED LIMITATION após revisão independente e aceitação explícita do responsável. |
| R4-004 | P1 | W08 / TransactionBook | **PASS COM LIMITES** | R1 §7 define identidade estável e geração no descritor; retry com mesmo ID e descritor divergente é InvalidInput. Não há base normativa para tratar geração de transação como mecanismo de substituição de deadline. A decisão de não inventar capacidade/eviction do TransactionBook está documentada. A ponte de recursos é fixture-supplied, um transaction/reservation, e não é integração causal end-to-end com barramento SMS. |
| R4-005 | P1 | W08 / ResourceLedger | **PASS COM LIMITE SEMÂNTICO** | Capacity/amount são unidades abstratas fornecidas pelo cenário. Não representam bytes, ciclos, slots ou limite físico SMS. Reserva/commit/falha são cobertos para o subconjunto modelado; TransactionBook recovery e ResourceLedger recovery têm resultados diferentes e permanecem `IncomparableRecovery`. A ponte não os executa como uma operação equivalente. |
| R4-006 | P1 | W09 / snapshot e replay | **OPEN — NÃO EQUIVALENTE AO R2** | P-D/P-E possuem envelopes candidate-local com integridade, validação de metadados, restore e replay atômico. Não há equivalência semântica integral P-D/P-E→P-A/R2 nem snapshot de máquina SMS (CPU/IRQ/VDP/PSG). `cross_candidate_comparable=false` é obrigatório para as métricas locais. |
| R4-007 | P1 | W06/W07 | **UNKNOWN / BLOCKED PRESERVADO** | Não foi encontrada evidência física nova para fase W06 ou relação W07 B/C. Os controles são sintéticos. Não promover a PASS, não inferir fase, precedência elétrica ou microtiming. |
| R4-008 | P2 | Performance | **PASS PARA O ESCOPO DECLARADO** | CI #46217265563 contém 40 pontos/plataforma e 30 amostras/ponto: 18 W05 basic P-D/P-A, 18 W03/W04 P-E/P-A, 1 W08 TransactionBook, 1 ResourceLedger R3/R2 e 2 W09 candidate-local. W08 bridge/recovery não é cronometrado por não comparabilidade. CPU-time Windows é SKIPPED_COARSE_RESOLUTION. Os dados não selecionam candidato nem demonstram Rust, hardware ou 60 FPS. |
| R4-009 | P2 | Independência do oráculo R2 | **PASS NA EVIDÊNCIA CI; REVISÃO EXTERNA PENDENTE** | CI #46217265563 executou a suíte R2 independente e os testes R3 aplicáveis com sucesso nos runners declarados. Isso não substitui revisão externa do desenho/independência do oráculo, nem permite alterar R2 durante R4. |
| R4-010 | P1 | W08 / semântica de irreversibilidade | **ALTERNATIVA C AUTORIZADA E IMPLEMENTADA NO CANDIDATO; REVIEW PENDING** | A disposição normativa separa aplicação exactly-once de SAMPLE/COMMIT da fronteira explícita de irreversibilidade. O candidato usa `IrreversibilityBoundary`, ledger separado, instante declarado, cancelamento do sufixo antes da fronteira e LateInput após fronteira aplicada, sem rollback implícito. R1/R2 permanecem inalterados. Revisão independente do SHA candidato e aceitação formal do gate pendentes. |
| R4-011 | P1 | W09 / invariantes do TransactionBook | **S10 CORRIGIDO; S8/S9 E PREFLIGHT DISPOSTOS/TESTADOS NO CANDIDATO; REVIEW PENDING** | O candidato consolida validação do prefixo causal, predecessor pendente, monotonicidade, preflight global em `submit`/`reach_next_marker`/`recover`/`capture`/`restore`, mutadores target-local e proteção de irmãos estruturalmente malformados. S8 rejeita READY/WAIT residual em CANCELLED; S9 mantém `failure` como diagnóstico histórico; atomicidade e restore P-D/P-E são testados. A disposição autorizada está em `R4_011_S10_RESIDUAL_AUDIT.md`. Revisão independente e aceitação do gate pendentes; evidência candidate-local não prova hardware SMS. |
| R4-012 | P2 | W09 / canonicalização e escopo de snapshot | **CORRIGIDO CANDIDATE-LOCALLY; REVIEW PENDING** | Decoder rejeita frações não reduzidas e tipos numéricos não exatos; restore/replay inválidos preservam atomicamente estado ativo e cursor. P-D/P-E continuam snapshots candidate-local, não snapshot integral SMS nem satisfação completa de R1 C11. Revisão independente e aceitação do gate pendentes. |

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

## Addendum técnico preservado do candidato consolidado PR #1353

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



---

## Nota de reconciliação da branch candidata — 30/11/2026

A branch foi reconciliada com a `main` em `54b67c642d60f1b4896be5f2040dc38affb5ab97`, preservando o candidato R3 `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611` como primeiro parent e incorporando as atualizações recentes de CI e governança como segundo parent. O relatório detalhado de CI #46341991551 valida exclusivamente o SHA candidato anterior `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`; **não** valida este merge commit. Uma nova execução integral da CI no HEAD reconciliado é obrigatória. R4 permanece IN PROGRESS — NOT APPROVED; R4-001 permanece BLOCKER; R5 permanece BLOCKED. Nenhum código de produção CHRONOS/V2 foi introduzido ou autorizado.

---

## 10. Addendum — status atual do candidato e pendências externas (30/11/2026)

### 10.1 SHA e CI validados

- PR #1353: https://github.com/leonardo201800478/SUN/pull/1353 (Draft; não mesclada).
- HEAD validado neste registro: `d3934c0d15f29fd5a091fc3e4ce6bacc60d7f49b`.
- Base `main`: `54b67c642d60f1b4896be5f2040dc38affb5ab97`; comparação 134 ahead / 0 behind.
- CI #46418539143 SUCCESS: R3 490/490 Linux e Windows; R2 independente 256/256 Linux; R2 Python Windows 256/256; corpora canônico/replayable/W05 equivalentes; hygiene, change-impact e Rust quality PASS.
- Artefatos R4 Linux/Windows confirmam identidade exata de checkout, R1/R2 protegidos inalterados e worktree limpo.
- SKIPPED, não PASS: Rust workspace, Z80, PSG, VDP, YM2413, SDL3, CPAL, WGPU, scheduler stress e SMS frame pacing. Hardware e produção CHRONOS: NOT RUN.

Esses resultados pertencem somente ao SHA d3934c0. Qualquer commit posterior requer CI própria; a CI não aprova R4 nem seleciona candidato temporal.

### 10.2 Disposição dos achados Gemini

| Achado | Disposição | Pendência real |
|---|---|---|
| ADV-R4-01 | Mapeado para R4-010; alternativa C implementada candidate-locally | Revisão Gemini do HEAD final e aceitação do gate |
| ADV-R4-02 | Não reproduzido: símbolos/funções citados ausentes no arquivo indicado | Fechado contra o alvo declarado; reabrir somente com reprodução concreta |
| ADV-R4-03 | Mitigação parcial por sete axiomas R1 sem imports R2/P-A | Revisão adversarial da independência dos axiomas; não declarar risco eliminado |
| ADV-R4-04 | Não reproduzido: ResourceLedger separado, sem transaction_id e fora do snapshot candidate-local | Fechado contra o modelo declarado |
| ADV-R4-05 | Não reproduzido: expressão/tipo citados ausentes | Fechado contra o alvo declarado |
| ADV-R4-06 | Harness Python descartável confirmado | Deferido pós-R5; não é blocker R4 |
| ADV-R4-07 | Workloads sintéticos e escopo SMS confirmados | Deferido para fases futuras; não ampliar escopo atual |

### 10.3 Pendências de R4 que não podem ser apagadas por CI

1. **R4-001:** revisão Gemini de acompanhamento do HEAD final da PR #1353, com ZIP exato, inventário de arquivos, linhas, reprodução e classificação PASS/FAIL/BLOCKED/NOT RUN. O relatório original cobre apenas `2fbfdb3412f6172902ba3cc330571ddb72ea4eab`.
2. **R4-003/W05:** PARTIAL. A proposta `R4_003_W05_SCOPE_DISPOSITION_2026-11-30.md` mantém explicitamente Failed não representado, claim_next sem W, schedule_microstep sem contraparte e outros casos NOT COMPARABLE. Encerramento como PARTIAL — ACCEPTED LIMITATION exige revisão independente e aceitação explícita do responsável.
3. **R4-006/W09:** snapshots P-D/P-E candidate-local; não são snapshot integral SMS nem satisfazem R1 C11.
4. **R4-010/011/012:** correções/disposições candidate-local implementadas e CI PASS no SHA d3934c0; revisão independente do HEAD final e aceitação formal ainda pendentes.
5. **W06:** UNKNOWN. **W07:** UNKNOWN/BLOCKED. Não inferir fase física, precedência ou microtiming sem evidência.

**Gate:** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED; NO CANDIDATE SELECTED. Nenhum código de produção CHRONOS/V2 antes de R5.

**Prompt Gemini de acompanhamento:** [GEMINI_R4_FOLLOWUP_PROMPT.md](https://github.com/leonardo201800478/SUN/blob/docs/r4-gemini-triage-input-architecture-20261130/SUN-V2/benchmarks/r3/GEMINI_R4_FOLLOWUP_PROMPT.md). O prompt fixa o SHA/ZIP de revisão; se o HEAD da PR mudar, gerar novo prompt/ZIP e CI.

---

## 11. Addendum — publicação em main e revisão externa do SHA publicado (30/11/2026)

### 11.1 Publicação e CI do candidato

- PR #1353: https://github.com/leonardo201800478/SUN/pull/1353 — MERGED.
- HEAD da PR: `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`.
- Merge commit em `main`: `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`.
- CI #46420151895 no HEAD da PR: SUCCESS — R3 490/490 Linux e Windows; R2 independente 256/256 Linux; R2 Python 256/256 Windows; corpora canônico/replayable/W05 equivalentes; hygiene, change-impact e Rust quality/unit regression PASS.
- CPAL, SDL3, WGPU, scheduler stress, SMS frame pacing, Z80, PSG, VDP, YM2413 e Rust workspace: SKIPPED/NOT RUN, não PASS.

### 11.2 Reavaliação do relatório Gemini de acompanhamento

O relatório Gemini recebido em 30/11/2026 revisou o HEAD da PR `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`, não o merge commit publicado. Veredito: **CONDITIONAL**; não aprova R4 nem R5.

Disposições reportadas:
- ADV-R4-01: NOT REPRODUCED / resolvido no escopo R4-010/C.
- ADV-R4-02: NOT REPRODUCED (símbolos citados ausentes).
- ADV-R4-03: PARTIALLY CONFIRMED; mitigação parcial pelos sete axiomas R1; FUP-01/W05 permanece PARTIAL.
- ADV-R4-04: NOT REPRODUCED; ResourceLedger separado.
- ADV-R4-05: NOT REPRODUCED.
- ADV-R4-06: DEFERRED pós-R5 (harness Python não valida Rust de produção).
- ADV-R4-07: DEFERRED fora do escopo SMS atual.
- R4-010/C, R4-011 e R4-012 foram avaliados favoravelmente como correções candidate-local, sujeitos à aceitação do responsável.
- Limitação do modelo: a regra estrita `boundary.at_common > effect_marker.at_common` não representa eventos causais distintos no mesmo common coordinate; documentar como limitação do modelo candidato, sem inferir precedência física.
- W05/FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
- P-D/P-E são snapshots candidate-local, não snapshot integral da máquina SMS e não satisfazem R1 C11.

Limitação de proveniência do próprio review: o ZIP fornecido ao Gemini não continha diff bruto integral contra a base nem logs JSON completos da CI. O parecer usou snapshot de código, hashes e declarações de CI. Portanto, não promover o relatório a review completa do merge SHA.

### 11.3 R4-001 permanece BLOCKER

A política do projeto requer revisão Gemini sobre o ZIP completo do SHA exato publicado em `main`. Como o relatório acima avaliou o HEAD da PR antes do merge, é necessário repetir a revisão sobre:

- SHA publicado: `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`.
- ZIP: https://github.com/leonardo201800478/SUN/archive/b4a3659a98cfd7efdae27e0f68591fca34f2fc40.zip
- Escopo: repositório integral, diff em relação à base de main anterior ao merge, R1/R2/R3, matriz R4, evidências, artefatos de CI, invariantes e limitações.

O pacote/relatório deve preservar findings PASS/FAIL/BLOCKED/NOT RUN, severidade, caminho/linhas, reprodução, limitações e SHA. O review anterior não deve ser tratado como substituto.

### 11.4 Estado do gate

**R4 IN PROGRESS — NOT APPROVED. R5 BLOCKED. NO CANDIDATE SELECTED.**

R4-003/W05 continua PARTIAL; R4-006/W09 permanece candidate-local; W06 UNKNOWN; W07 UNKNOWN/BLOCKED. R4-010/011/012 continuam aguardando aceitação formal após review do SHA publicado. Nenhum código de produção CHRONOS/V2 foi introduzido ou autorizado.


---

## Addendum — aceite formal das disposições Gemini e proveniência (30/11/2026)

**Parecer independente:** `gemini-code-1796045847883.md`, revisão Gemini de 30/11/2026.
**Alvo verificado:** merge publicado em `main`, SHA `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`; HEAD de conteúdo da PR #1353 `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`.
**Veredito técnico:** `CONDITIONAL`. O parecer não aprova R4/R5, não seleciona candidato e não autoriza produção.

### Decisão formal do responsável

Em 30/11/2026, o responsável pelo projeto respondeu **“prossiga”** à solicitação de aceite formal das disposições R4-010/C, R4-011 e R4-012. Essa resposta é registrada como aceite explícito dessas três disposições, estritamente nos limites do relatório Gemini e da documentação abaixo:

- **R4-010/C — ACEITO COM LIMITES:** aplicação exactly-once de SAMPLE/COMMIT separada da fronteira explícita de irreversibilidade. Sem rollback ou compensação implícita. A condição `boundary.at_common > effect_marker.at_common` permanece; eventos causais distintos na mesma coordenada temporal ficam fora do modelo candidato. Não inferir precedência física.
- **R4-011 — ACEITO COM LIMITES:** disposições S8/S9, preflight global restrito, mutadores target-local, atomicidade e correções S10 aceitos como evidência do protótipo descartável R3. Não constituem validação de hardware ou de runtime de produção.
- **R4-012 — ACEITO COM LIMITES:** canonicalização, decode, restore e replay candidate-local aceitos. P-D/P-E não satisfazem isoladamente R1 C11 e não são snapshots integrais da máquina SMS.

### Limitações preservadas sem promoção de status

- W05 / FUP-01: `PARTIAL`.
- W06: `UNKNOWN`.
- W07: `UNKNOWN / BLOCKED`.
- W09 P-D/P-E: `CANDIDATE-LOCAL`; snapshot integral SMS permanece trabalho futuro.
- Eventos causais distintos com o mesmo `at_common`: fora do modelo candidato.
- Hardware físico, concorrência real, runtime Rust e 60 FPS: `NOT VALIDATED`.
- Decisão de candidato: `NO CANDIDATE SELECTED`.

### Mitigação de FINDING-R4-PUB-01 — manifesto de proveniência

A ausência de diff bruto e logs JSON dentro do ZIP foi confirmada como limitação do pacote offline, não como ausência de evidência no GitHub. A rastreabilidade complementar foi obtida diretamente nas fontes do repositório:

- Merge publicado: `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`.
- Merge documental posterior (PR #1360): `ef6875867353939f95dbfb7a5a6eed02f3bcf71f`.
- Compare base/candidato: [54b67c64...b4a3659](https://github.com/leonardo201800478/SUN/compare/54b67c642d60f1b4896be5f2040dc38affb5ab97...b4a3659a98cfd7efdae27e0f68591fca34f2fc40), API reportou 140 commits ahead, 0 behind.
- Patch da PR #1353: [PR #1353](https://github.com/leonardo201800478/SUN/pull/1353) (patch/diff disponível via GitHub).
- CI: [run #46420151895](https://github.com/leonardo201800478/SUN/actions/runs/46420151895); SHA validado do run: `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`.
- O inventário abaixo registra os artefatos publicados pelo run, com ID, digest declarado pelo GitHub e SHA do workflow. A existência dos artefatos é confirmada; o conteúdo bruto de todos os artefatos não foi reexecutado nem revalidado individualmente nesta disposição.

| Artefato | ID | Digest GitHub | Workflow head SHA |
|---|---:|---|---|
| chronos-r3-p-a-replayable-linux-46420151895 | 15379350133 | sha256:b7fa0a8bb691718e289af75a86f43754b3f809e5a810a5edb5370b766f29fbd1 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-w05-crosswalk-linux-46420151895 | 15379350128 | sha256:8a4bdc25a18f4da6e069b575c8c29d4bf2f293f875e91a66624b247c940d19f7 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r4-validation-linux | 15379335073 | sha256:be41d71200e80ec01a6e96dc11a23b680301a1a8709195bddb80eeb739d0d679 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-pd-pe-windows-46420151895 | 15379285402 | sha256:21199e8714e6fbe81784501d4ddd17185382b0fc2576226f3531e6c6bb998bff | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w08-linux-46420151895 | 15379250268 | sha256:1df42643d529d4c0ea184a2d723e4b6dbbb990c2ce77e81d6c6a4b50dc4ad286 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-deadlines-windows-46420151895 | 15379160468 | sha256:4ee654beae3d87403cb237695a107eb2cf83ca7db040b2ca108a8d63f67bc5e6 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-causal-linux-46420151895 | 15379105369 | sha256:85d3107105a03839e6dd1683a42e918e9285c073a4cb57a6445a2c25b3ac80df | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w08-windows-46420151895 | 15378995774 | sha256:7338f21661db20eeccf86802d1ccac4b98d5c35052d74614a9e1838105d93bbd | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w06-linux-46420151895 | 15378945588 | sha256:b7e4cd1ff8b82c1d8db713d00bf75b0352cdfe95c23f5408aa5270b87c69ca00 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w06-windows-46420151895 | 15378865903 | sha256:ed832bd95aba9c6cad28cbaaa20b1709bd1a5d3d60065d40e3d653835ba64bf8 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r2-linux-46420151895 | 15378551208 | sha256:0fc495a86f1ba444041cf376661f418c7d220190704075d0832654376bc74a91 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-pd-pe-linux-46420151895 | 15378342334 | sha256:34f6dd1ad6e0fee0b02ed1d0af20dfa83875fceb833b5ce463c47a7fd1daf138 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w07-windows-46420151895 | 15378308939 | sha256:740e86227ab65232839010d4bb6a9e3867c2d95875e8bde38f44e8e4143f05f7 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w07-linux-46420151895 | 15378203544 | sha256:416789df874d55fc88facb63b2390cd6aa8dc4d14128d91245993a8c047cfc59 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-w05-crosswalk-windows-46420151895 | 15378074476 | sha256:c963a52c584855992eda2f606222862da179cf191f9ff393d3898758e29bb081 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-deadlines-linux-46420151895 | 15378003865 | sha256:3853fe3a14b7a14c7c63fedb3e5fdcbefc864b7701ac0457a43c7c68b45504c0 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w09-windows-46420151895 | 15377954709 | sha256:14391e26323e49a69a43bb29e6bdd604d0906b8755da23b673cd3c7071f2f3f9 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-causal-windows-46420151895 | 15377839683 | sha256:0d100a541755584bf4a118bbfea675f3495ba0414f3ed32519dad8037580f5dd | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-replayable-windows-46420151895 | 15377824856 | sha256:5652fd0039d7ffe2f7eca52e8cc4c49a28c2adba6f480d431541059fd5bca4b2 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-baseline-windows-46420151895 | 15377809726 | sha256:3d62e869a7949614943b1c0c2a5e1ffb5e3ebb3de0836d245450fc9b2c7114dc | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r4-validation-windows | 15377704915 | sha256:2344b4e3f7ff41c466d46a437975bab26b3377d6b8095b7a03a34e328bd0e301 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-trace-windows-46420151895 | 15377699985 | sha256:94d965cf9cc98847b28ea069dc5f6b9ce322c7028c61f602192a1db6071cf359 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-trace-linux-46420151895 | 15377599134 | sha256:7148442c193cffd5a1ecaf2cef8bd0c56083d47c529d1cc249e4a83fd87b357f | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-w09-linux-46420151895 | 15377559194 | sha256:c9a84f4096afc501b366c381b722baedf44ffdfa632c3d271e03603bf5d63548 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r2-windows-46420151895 | 15377544238 | sha256:91c701d55c8f299aa7201284acbc5539553aa164cf15eec96021aeaf39897734 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |
| chronos-r3-p-a-baseline-linux-46420151895 | 15377334716 | sha256:729d7c22cd8b85d8166022620971fa093e9adc3073490729baacf977d1c90769 | d2425744d1c1c10bb2f2e3c6c5110cc437d913c9 |

**Estado de FINDING-R4-PUB-01:** `MITIGATED — EXTERNAL PROVENANCE RECORDED`. O ZIP permanece uma exportação de árvore de trabalho, não um pacote autossuficiente com .git, diff e logs. O diff e os metadados de CI podem ser consultados pelas referências externas acima. Não afirmar que logs JSON foram incorporados ao ZIP.

### Estado dos gates após o aceite

O aceite das disposições não equivale a aprovação de gate. **R4 permanece `IN PROGRESS — NOT APPROVED`; R5 permanece `BLOCKED`.** R4-001 exige registro/triagem completa do parecer e closeout formal; os critérios restantes de saída R4 devem ser verificados antes de qualquer decisão de aprovação. Nenhum código de produção CHRONOS/V2 está autorizado antes de R5.


---

## 12. Closeout R4 — decisão do responsável (30/11/2026)

**Decisão:** **R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS.** Este closeout substitui os estados históricos IN PROGRESS / NOT APPROVED registrados nas seções anteriores. A aprovação é uma decisão de gate do responsável, apoiada nas correções, testes, CI e parecer Gemini já recebidos; não é uma declaração de equivalência integral, validação física ou aprovação de produção.

### 12.1 Decisão sobre a revisão externa (R4-001)

O responsável decide **não solicitar uma nova rodada Gemini para o mesmo conjunto de findings**. A revisão recebida em 30/11/2026 foi CONDITIONAL e identificou limitações já documentadas. O responsável aceita encerrar R4 com base nesse parecer, nas correções posteriores integradas em main, no aceite formal de R4-010/C, R4-011 e R4-012 e na proveniência GitHub/CI registrada neste documento.

- **R4-001: WAIVED BY PROJECT OWNER — ACCEPTED PROCESS LIMITATION.**
- A revisão Gemini recebida não é reclassificada como APPROVED nem como revisão integral do merge SHA.
- A ausência de uma segunda revisão do ZIP do SHA publicado é registrada como waiver explícito do responsável, não como finding tecnicamente resolvido nem como PASS.
- Não abrir nova solicitação Gemini para repetir a revisão, salvo se surgir novo defeito reproduzível ou mudança material de escopo/código que exija nova análise.

### 12.2 Disposição final dos findings

| Finding | Disposição final R4 | Limite preservado |
|---|---|---|
| R4-001 | WAIVED BY OWNER | Sem segunda revisão Gemini do SHA publicado; parecer CONDITIONAL existente permanece com seu escopo/proveniência originais |
| R4-002 | CLOSED — CORRECTED | Governança documental sincronizada |
| R4-003 | CLOSED — PARTIAL, ACCEPTED LIMITATION | FUP-01/W05 continua PARTIAL; casos sem contraparte permanecem NOT REPRESENTED / NOT COMPARABLE |
| R4-004 | CLOSED — PASS WITH LIMITS | TransactionBook não ganha semântica de eviction/substituição não definida |
| R4-005 | CLOSED — PASS WITH LIMITS | ResourceLedger usa unidades abstratas e não representa capacidade física SMS |
| R4-006 | CLOSED — ACCEPTED LIMITATION | P-D/P-E são snapshots candidate-local; não satisfazem isoladamente R1 C11 nem representam snapshot integral SMS |
| R4-007 | CLOSED — UNKNOWN / BLOCKED ACCEPTED | W06 UNKNOWN e W07 UNKNOWN/BLOCKED; nenhuma fase física ou precedência foi inferida |
| R4-008 | CLOSED — PASS WITH LIMITS | Performance medida apenas nos workloads sintéticos e comparáveis declarados; não prova Rust ou 60 FPS |
| R4-009 | CLOSED — PASS WITH LIMITS | Evidência de execução R2 independente aceita dentro do escopo CI; não é certificação universal do oráculo |
| R4-010 | CLOSED — OWNER ACCEPTED WITH LIMITS | Alternativa C e fronteira explícita candidate-local; empates causais no mesmo common coordinate permanecem fora do modelo |
| R4-011 | CLOSED — OWNER ACCEPTED WITH LIMITS | S8/S9, preflight, mutadores target-local e S10 aceitos como evidência de protótipo R3 |
| R4-012 | CLOSED — OWNER ACCEPTED WITH LIMITS | Canonicalização/restore/replay P-D/P-E candidate-local; sem snapshot integral da máquina |

### 12.3 Condições e limites que permanecem verdadeiros

- W05/FUP-01 permanece **PARTIAL**; não declarar equivalência integral R2↔P-D.
- W06 permanece **UNKNOWN**; W07 permanece **UNKNOWN/BLOCKED**.
- W09 P-D/P-E permanece **CANDIDATE-LOCAL**; snapshot integral SMS e satisfação de R1 C11 não foram demonstrados.
- Eventos causalmente distintos no mesmo `at_common` continuam fora do modelo candidato; não inferir precedência física pela ordem de inserção.
- Hardware físico, concorrência real, runtime Rust, subsistemas SMS e frame pacing de 60 FPS permanecem **NOT VALIDATED / NOT RUN**, conforme os jobs efetivamente executados.
- R1 v0.3.18 e R2 aprovado permanecem imutáveis.
- **NO CANDIDATE SELECTED** permanece. O closeout R4 não escolhe P-A/P-D/P-E nem aprova uma arquitetura final.
- Nenhum código de produção CHRONOS/V2 é autorizado por este closeout.

### 12.4 Transição para R5

**R4 está encerrado. R5 permanece BLOCKED / NOT STARTED.** A próxima etapa é exclusivamente R5: deliberação arquitetural final, seleção explícita de candidato, ADRs e plano de integração, considerando os limites aceitos acima. Não reabrir R4 apenas para tentar converter UNKNOWN, PARTIAL ou NOT COMPARABLE em PASS; reabrir somente diante de evidência nova que altere materialmente a decisão.

**Autoridade:** decisão explícita do responsável pelo projeto em 30/11/2026: “Se corrigiu finalize a R4, nao temos o que fazer, se mandar ele revisar vai apontar as mesmas brechas”.


---

## 13. Reinício vigente de R4 após closeout R3 — 12/12/2026

O histórico das seções anteriores, incluindo os findings R4-001…R4-012, waivers e closeout de 30/11/2026, é preservado sem alteração. Ele não constitui aprovação do gate R4 na sequência vigente após o reset de governança.

R3 foi aprovado com limitações aceitas no closeout de 12/12/2026, snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`. R4 foi iniciado imediatamente após esse fechamento sob a delegação de autoridade total do responsável.

**Plano normativo vigente:** [R4_RESTART_PLAN_20261212.md](R4_RESTART_PLAN_20261212.md). Ele reavalia R1 v0.3.22, R2 v0.3.22 e R3 vigente. Não copiar automaticamente status ou waivers históricos: cada finding deve ser confrontado com os contratos e evidências atuais.

**Prioridades iniciais:** R4-N01 (representação/overflow, resto/fase e conversões checked) e R4-N02 (marcadores COMMIT, irreversibilidade e janela de cancelamento). Em paralelo, confirmar que a proposta arquitetural não depende de W06 físico ou W07 B/C, ambos UNKNOWN/BLOCKED, e que W09 permanece candidate-local.

**Inspeção externa:** não solicitada durante R4. Somente será considerada no fechamento da fase e se uma questão material exigir independência além da evidência interna.

**Estado atual:** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED / NOT APPROVED; NO CANDIDATE SELECTED; nenhuma produção CHRONOS/V2 antes de R5.

## Addendum — R4 restart 12/12/2026: N02 candidate progress and R4-A..F review

Current main after PR #1667: `2dd0c140d6f8e824ddb20c0a07ec3e0c6308cb52`. PR #1667 integrated the candidate-local coincident-boundary extension; its exact validated head was `d94ab573296292b7244928633685dec02aabe908`, CI #48934644166 SUCCESS.

The new candidate tests distinguish effect COMMIT from irreversibility, allow coincident SAMPLE/COMMIT boundaries as one immutable transition, preserve later boundaries, reject same-instant unordered peer markers, block cancellation at an unresolved boundary frontier, and preserve snapshots/recovery in P-D/P-E. Full R3/R4 Python suite: 550/550 PASS on Windows Server 2025 x64 / Python 3.14.10. R1/R2 protected hashes remained unchanged.

**N02 is still OPEN/HIGH.** The model can represent the boundary relation, but no complete SMS1 operation/device/profile mapping exists for memory destinations, mapper writes, VDP data/status accesses, PSG writes, I/O control, controller/counter reads and device-side INT acknowledge. PR #1551 provides partial Ares/MAME PSG implementation evidence but does not measure the Z80 I/O commit boundary. The existing Rust bus-core candidate still hardcodes COMMIT irreversibility and a transaction-wide `cancellable_after_sample` boolean. Global A(E) remains outside TransactionBook and must be coordinated using all participants.

R4-A..F review: A=N01 pass with limitation/N02 open; B=N03 accepted with W06/W07 unknown and A(E) global; C=N08/N09 pass with scope but Rust ledger not selected; D=N04/R4-011/R4-012 candidate-local only; E=N05 synthetic with no winner; F=N07 structural separation without runtime integration.

**Gate decision remains R4 IN PROGRESS / BLOCKED — NOT APPROVED; R5 BLOCKED.** No external auditor is requested now because the remaining blocker is missing operation-level hardware/compatibility evidence. Continue internal evidence work; no production CHRONOS/V2 changes before R5.
