# CHRONOS R4 — revisão adversarial

- **Gate:** R4 — revisão adversarial de contratos, oráculo, protótipos, evidências, riscos e performance
- **Estado:** **IN PROGRESS — NOT APPROVED**
- **Resultado desta rodada:** revisão adversarial preliminar concluída; aprovação independente formal pendente
- **Main-base da auditoria:** `c90df09d7b649afc2f35f1826165647482b4c99e`
- **HEAD R3 com correção W09 e testes:** `129c8d17d5518159fdcd6a0b774b6714b1fe604a`
- **CI de validação:** #11481 — SUCCESS (R3 409/409 Linux e Windows; R2 independente e R2 Python Windows SUCCESS; corpora Linux/Windows byte-idênticos)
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
| R4-010 | P1 | W08 / semântica de irreversibilidade | **CORRIGIDO NO PROTÓTIPO R3 — MAPEAMENTO DE MODELO PENDENTE DE REVISÃO INDEPENDENTE** | R1 §7.3 permite cancelamento até o primeiro efeito classificado como irreversível pelo contrato da operação; não declara todo COMMIT automaticamente irreversível. O R3 agora define `TxMarker.irreversible` como a codificação candidate-local dessa classificação para SAMPLE e COMMIT. `cancel()` consulta os marcadores efetivamente aplicados: COMMIT/SAMPLE false permite cancelamento preservando o ledger (sem rollback); true retorna LateInput. Testes discriminantes cobrem os quatro casos. Isso é uma decisão de representação do protótipo, não um campo literal de R1 nem prova de reversibilidade física. R2 permanece imutável. |
| R4-011 | P1 | W09 / validação de invariantes do TransactionBook | **CORRIGIDO NO PROTÓTIPO R3 — REVISÃO INDEPENDENTE PENDENTE** | `_validate_book()` agora valida coerência cruzada de `TxState` e ledgers antes de capture/restore: WAITING exige fonte, READY exige a próxima fronteira pendente no instante correto, FAILED exige diagnóstico, COMPLETED exige marcadores/duração/TW completos, CREATED não pode conter progresso/efeitos e CANCELLED não pode conter efeito irreversível. Testes negativos exercitam capture e restore com envelope canônico e digest válido, verificando rejeição e preservação do estado ativo. CI #11481 SUCCESS em Linux/Windows. A correção é limitada ao protótipo descartável; não prova snapshot integral de máquina SMS nem equivalência integral com R2. |

### 2.1 R4-001 — bloqueio formal

A consulta aos reviews das PRs #1291, #1292, #1293, #1294, #1296, #1297, #1289 e #1298 não encontrou estado `APPROVED`. Há reviews `COMMENTED` do autor e receipts automatizados Codex em commits anteriores. O backlog FUP-06 já registra que a revisão independente não foi concluída por limite de uso.

**Ação necessária:** solicitar revisão independente do pacote e do HEAD exato desta PR. Se o serviço Codex continuar indisponível, o estado permanece BLOCKED até revisão humana independente. Não converter comentário técnico do autor em aprovação.

### 2.2 R4-002 — consistência documental

Foram sincronizados:
- `R3_PD_PE_PROGRESS.md`: mantém os cortes históricos, identifica CI #11222 como histórico e aponta R3_CLOSEOUT/CI #46217265563 como estado vigente;
- `R3_FOLLOWUP_BACKLOG.md`: status R3 READY FOR R4, FUP-05 atualizado para 40 pontos e limitações, FUP-06 em andamento e FUP-07 bloqueado.

A atualização não fecha FUP-01..FUP-05 por declaração: cada limitação permanece explicitamente registrada.

### 2.3 R4-010 — classificação de irreversibilidade do COMMIT

**Evidência normativa:** R1 §7.3 define cancelamento permitido somente antes do primeiro efeito marcado como irreversível pelo contrato da operação. O texto também explicita que uma amostragem só encerra a janela de cancelamento quando a operação a classifica como irreversível. R1 não define o campo de protótipo `TxMarker.irreversible`, nem declara todo marcador COMMIT automaticamente irreversível.

**Decisão de representação no protótipo R3:** `TxMarker.irreversible` codifica a classificação de irreversibilidade definida pelo contrato da operação, independentemente de o marco ser SAMPLE ou COMMIT. O campo é uma representação candidate-local; não é um registrador ou atributo físico do SMS.

**Correção implementada:**
- `commit_effect()` aplica e registra o efeito exatamente uma vez; a irreversibilidade é determinada pelo marcador, não pelo nome COMMIT.
- `cancel()` consulta os marcadores SAMPLE e COMMIT já aplicados. Se nenhum estiver marcado irreversível, permite cancelamento e preserva os efeitos já comprometidos; não simula rollback.
- Se qualquer marcador aplicado estiver marcado irreversível, o cancelamento retorna LateInput sem mutação.
- Testes discriminantes cobrem COMMIT false/true e SAMPLE false/true. Um round-trip W09 adicional confirma que CANCELLED pode preservar um COMMIT reversível.

**Classificação:** FACT quanto ao comportamento observado/implementado; INFERENCE quanto ao mapeamento do campo R3 para a classificação do contrato da operação em R1 §7.3. A revisão independente deve validar essa representação e verificar que nenhum cenário suportado exige semântica adicional. A correção não altera R2 e não afirma que um efeito de hardware SMS seja fisicamente reversível.

**Disposição:** correção candidate-local implementada; R4-010 permanece sujeita à revisão independente formal. R2 continua imutável.


### 2.4 R4-011 — invariantes cruzadas do TransactionBook

**Evidência da baseline:** na main-base `c90df09d7b649afc2f35f1826165647482b4c99e`, `_validate_book()` validava forma, tipos e unicidade, mas aceitava estados de controle incoerentes com os ledgers. A captura e a restauração candidate-local herdavam essa lacuna.

**Correção no protótipo descartável (PR #1303, HEAD validado `129c8d17d5518159fdcd6a0b774b6714b1fe604a`):**
- `_validate_book()` passou a impor as relações normativas de R1 §§7.2–7.4 para WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED.
- Os testes verificam rejeição já em `capture()` e também em `restore()` usando payload canônico com SHA-256 recalculado, evitando que integridade de envelope seja confundida com validade semântica.
- A restauração rejeitada preserva o estado ativo e não publica `restored_state`.
- Foram corrigidos os fixtures de projeção TransactionBook→R2: o caso COMPLETED agora inclui marcador amostrado, duração-base e budgets completos, em vez de usar um registro terminal incoerente.

**Evidência CI:** #11481 SUCCESS; suíte R3 409/409 em Linux e 409/409 em Windows; referência R2 independente SUCCESS e R2 Python Windows SUCCESS; equivalência byte a byte dos corpora canônico, replayável e W05 SUCCESS.

**Disposição:** R4-011 está corrigido no escopo do TransactionBook candidate-local R3. A revisão independente ainda precisa confirmar que as invariantes implementadas refletem corretamente R1 e que nenhum caso suportado foi rejeitado indevidamente. Isso não estabelece snapshot completo de máquina SMS nem equivalência integral P-D/P-E→R2. R2 permanece imutável.

## 3. Checagem dos contratos normativos

### Identidade e geração — R1 §7

- A identidade estável identifica a requisição; geração integra o descritor.
- Repetição do mesmo ID e descritor idêntico é idempotente.
- Mesmo ID com descritor divergente é InvalidInput antes de mutação.
- A substituição de geração em W05 (deadlines) não pode ser transportada por analogia para W08 (transações).
- A implementação R3 preserva essa distinção; nenhuma evidência autoriza semântica de supersession de transação.

### Exactly-once — R1 §§7.2–7.4

- **R4-010:** corrigido no protótipo R3: `TxMarker.irreversible` representa a classificação do contrato de operação para SAMPLE e COMMIT; cancelamento após marcadores false preserva o ledger sem rollback, enquanto marcadores true bloqueiam como LateInput. R1 §7.3 sustenta o critério de irreversibilidade, mas não define esse campo candidate-local. O mapeamento permanece sujeito à revisão independente.

- SAMPLE e COMMIT são marcadores independentes e monotônicos.
- Retry não deve repetir amostragem nem efeito irreversível.
- Falha parcial preserva prefixo aplicado e sufixo pendente; recuperação exige comando explícito.
- Os testes R3 cobrem o lifecycle lógico selecionado, mas não estabelecem timing físico do barramento ou integração com um dispositivo SMS.

### Snapshot e replay — R1 §7.4 e W09

- **R4-011:** corrigido no protótipo candidate-local R3 (PR #1303, CI #11481 SUCCESS): validação cruzada de WAITING/READY/FAILED/COMPLETED/CREATED/CANCELLED e testes de rejeição em capture/restore com digest válido. Revisão independente ainda pendente; não equivale a snapshot completo SMS nem a equivalência integral com R2.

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
- R4-010 foi corrigido no protótipo R3 com mapeamento explícito de `TxMarker.irreversible` para o contrato de operação de R1 §7.3; a decisão de representação permanece sujeita à revisão independente.
- R4-011 foi corrigido no protótipo descartável R3 (PR #1303, CI #11481 SUCCESS); permanece sujeito à revisão independente e limitado ao escopo candidate-local.
- R4-001 continua BLOCKER até revisão independente formal.
- Nenhum candidato foi selecionado.
- R5 não foi iniciado nem aprovado.
- Nenhum código de produção CHRONOS/V2 foi criado ou autorizado.

**Próxima ação:** revisão independente desta PR. Após o parecer, corrigir os findings e emitir o closeout R4 somente se todos os critérios forem satisfeitos.
