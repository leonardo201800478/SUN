# CHRONOS R4 — matriz de reprodução e disposição dos findings

**Data:** 30/11/2026
**Base main do candidato:** `54b67c642d60f1b4896be5f2040dc38affb5ab97`
**HEAD do candidato antes desta atualização documental/teste:** `a17f56645293ef20867f38876c9f476696c369a0`
**Gate:** R4 IN PROGRESS — NOT APPROVED
**R5:** BLOCKED — NO CANDIDATE SELECTED

> Esta matriz registra inspeção direta dos contratos, protótipos descartáveis, testes e execuções GitHub Actions. FACT descreve texto/código/log efetivamente inspecionado; OBSERVATION descreve comportamento reproduzido em teste; INFERENCE é interpretação; UNKNOWN identifica semântica ou evidência não estabelecida. CI verde não transforma hipótese em contrato e jobs SKIPPED permanecem NOT RUN.

## 1. Resumo executivo

| Finding | Severidade | Evidência atual | Disposição |
|---|---:|---|---|
| R4-001 — governança/revisão independente | P1 | Relatório Gemini recebido e triado para SHA histórico `2fbfdb...`; follow-up do candidato atual ainda não executado | OPEN — revisão externa do SHA candidato e aceitação do gate pendentes |
| R4-010 — COMMIT/irreversibilidade | P1 | Alternativa C autorizada; `IrreversibilityBoundary` e testes candidate-local | IMPLEMENTADO NO CANDIDATO; revisão externa e aceitação do gate pendentes |
| R4-011 — invariantes TransactionBook | P1 | S10 corrigido; S8/S9, preflight global/target-local e atomicidade cobertos no candidato | IMPLEMENTADO/DISPOSTO NO CANDIDATO; revisão externa e aceitação do gate pendentes |
| R4-012 — canonicalização W09 | P2 | Frações não reduzidas e estado semântico inválido rejeitados; atomicidade restore/replay; escopo candidate-local disposto | CORRIGIDO NO CANDIDATO; revisão externa e aceitação do gate pendentes |
| P-A — tipos numéricos exatos | P2 / triagem | Validadores P-A/R2 têm políticas diferentes em dois domínios | INVESTIGAR — sem impacto de gameplay demonstrado |
| P-A — comutatividade | P2 / triagem | Causal sync usa flags por evento; microsteps usa relação por par | UNKNOWN quanto ao alcance normativo da flag |

## 2. R4-010 — COMMIT, irreversible e cancelamento

### 2.1 Contrato aprovado — FACT

R1 v0.3.18, §7.3:

- SAMPLE e COMMIT são marcadores independentes e monotônicos.
- SAMPLE captura valor/condição uma vez na fronteira declarada.
- COMMIT aplica efeito de escrita/acknowledge/subefeito exatamente uma vez na fronteira declarada.
- Marcador aplicado não volta a pendente.
- Cancelamento só é permitido antes do primeiro efeito marcado como irreversível pelo contrato da operação.
- SAMPLE fecha a janela de cancelamento somente quando o contrato da operação o classifica como irreversível.
- Falha após efeitos irreversíveis preserva o conjunto exato aplicado/pendente; não há rollback.

R1 não define nominalmente `TxMarker.irreversible`, não declara literalmente que todo COMMIT é irreversível e não especifica se a flag booleana se aplica a COMMIT, SAMPLE ou ambos.

### 2.2 Comportamento de implementação — FACT / OBSERVATION

Inspeção de `verification/r2_reference/transaction_reference.py`, `benchmarks/r3/p_a_transactions.py` e `benchmarks/r3/r3_transaction_core.py`:

- `_validate_spec()` aceita COMMIT com `irreversible=False`.
- `commit_effect()` registra o efeito no ledger committed.
- `cancel()` rejeita qualquer transação com ledger committed não vazio.
- Para SAMPLE, `cancel()` consulta a flag `irreversible`.
- Os testes `test_commit_false_is_accepted_but_commit_effect_blocks_cancel` e `test_sample_irreversible_flag_changes_cancel_result` caracterizam essa assimetria.

A CI #46233738063 no SHA `325e12833d3575bb53746557e97de24a22942a92` executou R3 413/413 Linux e Windows e R2 independente 256/256. A CI #46235656852 no SHA `a6e8a30bce666c132b74c14226cafc861e1e7faa` executou R3 412/412 Linux e Windows e R2 256/256 em Linux e Windows. Os testes confirmam o comportamento atual, não que seja a única interpretação normativa possível.

### 2.3 Discriminante adicional de COMMIT flag — OBSERVATION

A PR [#1313](https://github.com/leonardo201800478/SUN/pull/1313) adicionou `test_commit_irreversible_flag_does_not_change_cancel_after_commit` ao harness P-A/R2. O teste executa COMMIT com `irreversible=False` e `True`, aplica o efeito e tenta cancelar. Nos dois casos, P-A e R2 retornam `LateInput`, preservam o livro e mantêm o ledger committed.

CI #46281476530 SUCCESS no SHA `ca08ae3cec538a87d3a90d3fcdebaf20783e5106`:
- R3 descartável: 411/411 Linux e 411/411 Windows; o novo discriminante passou em ambos.
- R2 independente: 256/256 Linux.
- R2 Python Windows: 256/256.
- Corpus canônico/replayável/W05 Linux/Windows equivalence: SUCCESS.
- Rust quality/unit regression: SUCCESS.
- Hardware/runtime, subsistemas SMS e frame pacing: SKIPPED.

O teste fortalece a OBSERVATION de que a flag não altera a cancelabilidade após COMMIT aplicado. Ele não transforma a Opção A em FACT normativo. R1 §16.7.5 fala no primeiro efeito irreversível, mas não define o campo Python nem declara literalmente que todo COMMIT é intrinsecamente irreversível.

### 2.4 Disposição

**R4-010 permanece P1 / OPEN.**

A Opção A da nota `R4_010_COMMIT_SEMANTICS_DECISION.md` é uma INFERENCE candidata: COMMIT aplicado fecha a janela de cancelamento; `irreversible` tem semântica efetiva para SAMPLE e é redundante em COMMIT. Ela preserva o comportamento atual e não inventa rollback, mas precisa de decisão explícita e eventual esclarecimento normativo controlado.

Não alterar R1/R2 durante R4. Não rejeitar COMMIT false nem permitir cancelamento pós-COMMIT por inferência. T6–T10 da nota de decisão são reforços de teste ainda não demonstrados por uma CI dedicada nesta matriz.

## 3. R4-011 — TransactionBook, restore e recuperação

### 3.1 Correção-base e S8/S9

A correção-base de invariantes cruzadas do TransactionBook foi integrada anteriormente pela PR #1303. O código atual em `r3_transaction_core.py::_validate_book()` verifica, entre outros pontos:

- WAITING exige fonte de WAIT e não pode reter ready frontier;
- READY exige a próxima fronteira pendente e progresso igual ao instante dessa fronteira;
- estados diferentes de WAITING/READY não podem reter ready frontier ou wait source;
- CREATED não pode conter progresso/efeitos;
- FAILED exige diagnóstico não vazio;
- COMPLETED não pode reter marcadores ou budgets pendentes;
- CANCELLED não pode conter COMMIT ou SAMPLE marcado como irreversível.

PR #1306 adiciona testes S8/S9 sem modificar o protótipo:

- S8 rejeita CANCELLED com `ready_marker` residual e com `wait_source` residual em capture e restore; rejeição preserva estado ativo e não publica estado restaurado.
- S9 verifica recuperação explícita de FAILED preservando diagnóstico, ledger committed e contador de recovery.

**Limite encontrado na primeira versão S9:** o fixture original já tinha todos os marcadores aplicados; portanto, não exercitava um prefixo committed com sufixo pendente.

Foi acrescentado um teste S9 suplementar em `test_r4_s8_s9_discriminants.py`: falha após o primeiro COMMIT, recuperação explícita, snapshot/restore e retomada do segundo COMMIT sem reaplicar o primeiro. Esse teste passou em R3 Linux/Windows 414/414 no SHA `9d0f498c462f55814de9eae2a3993a0044faf486`, CI #46279433851. R2 independente e R2 Python Windows também passaram. Os jobs de hardware/runtime/workspace permaneceram SKIPPED.

### 3.2 S10 — ordem do ledger e regressão de progresso

**Contrato aplicável — FACT:** R1 §16.7.4 determina que a retomada começa no primeiro marco ainda não realizado e não pode repetir marcos/efeitos anteriores. R1 §16.7.7 exige preservar a lista exata de efeitos comprometidos e pendentes no erro/restore. A sequência ordenada do descritor, portanto, não pode ser violada por um ledger restaurado.

**Hipótese adversarial a reproduzir:** o validador confere que cada SAMPLE/COMMIT pertence ao descritor e não está duplicado, mas não exige que o conjunto aplicado seja um prefixo da sequência ordenada de marcadores.

O código atual constrói `completed` como união dos IDs sampled/committed e calcula `pending_markers`; usa a primeira fronteira pendente para validar READY e COMPLETED, mas não rejeita explicitamente um ledger em que um COMMIT posterior já esteja aplicado enquanto um SAMPLE anterior permaneça pendente em FAILED/IN_PROGRESS.

Além disso, `reach_next_marker()` verifica se o instante solicitado retrocede em relação ao progresso atual e se o instante solicitado alcançou o próximo marcador. Não verifica explicitamente se o próximo marcador pendente está atrás do progresso já registrado. Se um artefato inválido desse tipo for aceito e recuperado, há risco de o progresso ser rebaixado para o instante do marcador anterior.

Foi acrescentado S10 como teste de caracterização na branch `research/r4-010-011-s8-s9-discriminants`: cria ledger FAILED com SAMPLE@1 pendente e COMMIT@2 aplicado, executa capture/restore, recovery e tenta alcançar SAMPLE@1. **OBSERVATION reproduzida:** o artefato é aceito, a recuperação é aceita e `reach_next_marker()` rebaixa `progress_common` de 2 para 1. Como o estado restaurado viola a regra de retomada pelo primeiro marco pendente de R1 §16.7.4, a aceitação do estado é uma violação candidate-local do contrato R1, não apenas uma preferência de canonicalização.

CI #46279648294 concluiu SUCCESS no SHA `b26484f5ac613d6789c5209b384f61ad3c11af48`: R3 415/415 Linux e Windows; R2 independente e R2 Python Windows SUCCESS; Rust quality/unit regression SUCCESS. Jobs de hardware/runtime/workspace SKIPPED. Finding rastreado na [issue #1311](https://github.com/leonardo201800478/SUN/issues/1311).

Classificar como extensão P1 de R4-011, agora reproduzida e contrária a R1 §16.7.4: o restore aceita ledger fora de ordem e a retomada permite `pending_marker.at_common < progress_common`. A correção proposta deve validar prefixo ordenado dos marcadores e rejeitar fronteira pendente anterior ao progresso, sem rollback e sem alterar R1/R2/protótipos durante R4.

### 3.3 Disposição

**R4-011 permanece P1 / OPEN.** S8/S9 têm evidência positiva; isso não fecha o finding enquanto a revisão completa de invariantes e a caracterização S10 não estiverem concluídas. Não generalizar os testes candidate-local para snapshot integral da máquina SMS.

## 4. R4-012 — canonicalização racional W09

### 4.1 Implementação — FACT

Em `r3_candidate_snapshots.py`:

- Encoder serializa `Fraction` em par `[numerator, denominator]`; o objeto Python `Fraction` já está normalizado.
- Decoder verifica lista de dois inteiros e denominador positivo, mas constrói `Fraction(n, d)` sem exigir que o par recebido já esteja reduzido.
- `_decode_artifact()` verifica digest, JSON canônico, metadados, tipos e invariantes do estado, mas não compara o payload original com uma reserialização canônica do estado tipado.
- `restore()` e `replay_from_snapshot()` compartilham o decoder.

### 4.2 Reprodução — OBSERVATION

Os testes adicionados pela PR #1309 alteram um par reduzido `[n,d]` para `[2n,2d]`, preservam JSON canônico e recalculam SHA-256. P-D e P-E aceitam o artefato em restore e replay, retornando o mesmo estado racional, embora a reserialização do estado produza bytes diferentes.

CI #46235656852 no SHA `a6e8a30bce666c132b74c14226cafc861e1e7faa`:
- R3: 412/412 Linux e 412/412 Windows;
- R2 independente: 256/256 Linux e 256/256 Windows;
- corpora canônico/replayável/W05 com equivalência Linux/Windows: SUCCESS;
- hardware/runtime, workspace e subsistemas SMS: SKIPPED.

### 4.3 Disposição

**R4-012 permanece P2 / OPEN — finding candidate-local reproduzido.**

Recomendação para correção posterior: após decodificar e validar o estado, reserializar com o encoder canônico e exigir igualdade byte a byte com o payload recebido. A validação GCD do par racional pode ser uma defesa local adicional, mas reserialização integral verifica também a canonicalização de tipos compostos.

Não classificar como falha de autenticação, integridade criptográfica, comportamento físico ou violação demonstrada de R1: R1 não prescreve o formato JSON candidate-local. Não alterar protótipos durante R4.

## 5. Leads adicionais do parecer Gemini

### 5.1 Tipos numéricos exatos — OBSERVATION / UNKNOWN

A inspeção encontrou políticas diferentes:

- `p_a_instruction_catchup.py` usa `isinstance(value, (int, Fraction)) and not isinstance(value, bool)`, enquanto `chronos_reference.py` usa tipos exatos.
- `p_a_microsteps.py` exige `type(value) is int or type(value) is Fraction`, enquanto `microstep_reference.py` aceita subclasses via `isinstance`.
- `p_a_deadline_lifecycle.py` e `deadline_reference.py` usam a política `isinstance` com exclusão de bool.
- `p_a_causal_sync.py` e `causal_reference.py` exigem tipos exatos.

Isso é uma divergência real de validadores no limite de subclasses de `int`/`Fraction`; ainda não foi demonstrado impacto em entradas ordinárias, nem se subclasses são admissíveis pelo contrato R1. Classificar P2/triagem. Próxima verificação: testes discriminantes com subclasses numéricas em cada par P-A/R2, sem alterar o oráculo.

### 5.2 Comutatividade — HYPOTHESIS / UNKNOWN

`p_a_causal_sync.py` permite desempate estável quando ambos os eventos simultâneos têm `commutative=True`. `p_a_microsteps.py` usa `AStepPairConstraint` e exige relação explícita por par; seu campo booleano é documentado como metadado R2-compatível, não como prova de comutatividade par-a-par.

R2 também possui flags por evento nos modelos causal/microstep. A diferença de representação não prova por si só defeito: é necessário esclarecer se a flag individual significa “comuta com todos os eventos simultâneos” ou se R1 exige uma relação par-a-par. Não alterar o modelo nem declarar equivalência sem teste discriminante e leitura normativa.

## 6. Auditoria de CIs e limites

| PR / SHA | CI | Resultado verificável | Limite |
|---|---|---|---|
| #1306 / `325e12833d3575bb53746557e97de24a22942a92` | #46233738063 | SUCCESS; R3 413/413 Linux/Windows; R2 256/256 | Hardware/runtime/workspace SKIPPED |
| #1306 / `9d0f498c462f55814de9eae2a3993a0044faf486` | #46279433851 | SUCCESS; R3 414/414 Linux/Windows; S9 prefix/suffix restore test passou | S10 ainda não estava incluído nesse SHA |
| #1307 / `5b3fd065ca1a384e196e10a9ed734235face790e` | #46271597292 | SUCCESS; higiene documental | R2/R3/hardware/runtime/workspace SKIPPED |
| #1308 / `3f27ea6c15663297effca9ebe2e20b6b11d5075d` | #46234425142 | SUCCESS; higiene documental | R2/R3/hardware/runtime SKIPPED |
| #1309 / `a6e8a30bce666c132b74c14226cafc861e1e7faa` | #46235656852 | SUCCESS; R3 412/412 Linux/Windows; R2 256/256 | Hardware/runtime/workspace SKIPPED |
| #1310 / `104c4349ea0f7e3907ddae5a2f19c0a8a62c2bf8` | #46278813653 | SUCCESS; change impact e documentação | R2/R3/hardware/runtime/workspace SKIPPED |
| #1306 / `b26484f5ac613d6789c5209b384f61ad3c11af48` | #46279648294 | PENDING nesta atualização | S10 aguardando execução |

Jobs SKIPPED são NOT RUN, não PASS. Testes Python sintéticos não provam implementação Rust, comportamento de hardware, frame pacing ou 60 FPS.

## 7. Governança R4-001

Os pareceres Gemini, Claude e DeepSeek são artefatos consultivos. Eles não equivalem a GitHub review APPROVED, assinatura humana ou aprovação formal independente do gate.

O parecer DeepSeek declarou não ter acessado o repositório, os SHAs, os diffs, os documentos normativos ou os artefatos CI; sua contribuição é conceitual/processual e não conta como reprodução de código.

A inexistência de revisor humano disponível não converte automaticamente pareceres de IA em aprovação. Para mudar o critério de saída, o responsável pelo projeto precisa registrar explicitamente:
1. que o conjunto de pareceres de IA é consultivo;
2. quem assume a decisão e os riscos residuais;
3. quais evidências executáveis são obrigatórias;
4. quais findings podem permanecer UNKNOWN e sob que restrições;
5. se a governança alternativa satisfaz ou substitui formalmente a exigência anterior de revisão independente.

Até essa decisão, R4-001 permanece BLOCKER.

## 8. Disposição consolidada

- R4-001: BLOCKER / OPEN.
- R4-010: P1 / OPEN — Opção A é INFERENCE candidata.
- R4-011: P1 / OPEN — S8/S9 e S10 caracterizados; S10 reproduz regressão de progresso.
- R4-012: P2 / OPEN — comportamento de canonicalização reproduzido.
- Leads P-A de tipos/comutatividade: triagem, sem mudança de código.
- R4: IN PROGRESS — NOT APPROVED.
- R5: BLOCKED.
- NO CANDIDATE SELECTED.
- Nenhum código de produção CHRONOS/V2 autorizado antes de R5.


### 5.3 Subclasses numéricas — divergência P-A/R2 em microsteps

**FACT — validadores inspecionados no HEAD `main`:**
- `benchmarks/r3/p_a_microsteps.py::_exact` exige `type(value) is int or type(value) is Fraction`.
- `verification/r2_reference/microstep_reference.py::_exact` aceita `isinstance(value, (int, Fraction))`, excluindo `bool`.
- Para valores builtin `int` e `Fraction`, ambos aceitam.
- Para subclasses de `int` e `Fraction`, P-A rejeita e R2 aceita.
- A inspeção dos validadores adjacentes mostrou `p_a_instruction_catchup`/R2 temporal usando `isinstance`, e causal P-A/R2 usando tipos exatos; deadline P-A/R2 também usam `isinstance`. A divergência de política detectada e testada é localizada em microsteps.

**OBSERVATION — teste executado:**
- PR [#1312](https://github.com/leonardo201800478/SUN/pull/1312), SHA `3b370f8dd7dcf33ad7f67d1160916e5d5381eaa2`.
- CI #46281206904: **SUCCESS**.
- R3 descartável: 414/414 Linux e 414/414 Windows; os quatro testes discriminantes passaram em ambas as plataformas.
- R2 independente: 256/256 Linux; R2 Python Windows: 256/256.
- Corpus canônico/replayável/W05 Linux/Windows equivalence: SUCCESS.
- Rust quality/unit regression: SUCCESS.
- Subsistemas SMS/hardware/runtime, frame pacing e workspace: SKIPPED.

**Limite normativo:** R1 especifica coordenadas temporais exatas e proíbe float/bool como verdade temporal nos modelos de referência, mas não define subclasses Python como parte do domínio de entrada. Portanto, esta diferença é uma divergência de aceitação na fronteira de representação entre P-A e R2, não uma violação R1 demonstrada. Classificação P2/triagem; nenhuma implementação foi alterada.

**Disposição:** manter R2 imutável; decidir em revisão de interface se o contrato de representação dos modelos Python exige tipos builtin estritos ou admite subclasses numéricas. Não usar este finding para selecionar candidato ou bloquear R5 isoladamente.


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

---

## 9. Addendum — mitigação do risco common-mode (ADV-R4-03), 30/11/2026

O finding ADV-R4-03 do relatório Gemini não demonstrou cópia de código nem um defeito específico em R2. Ele identificou um risco metodológico real: R2 e R3 podem compartilhar uma interpretação incorreta do mesmo contrato R1 e, por isso, um teste diferencial pode passar sem detectar a ambiguidade.

Para reduzir essa dependência, foi acrescentada a suíte `benchmarks/r3/test_r4_03_r1_axiomatic_invariants.py`. Ela **não importa R2 nem P-A** e verifica diretamente resultados esperados derivados de R1 v0.3.18 e da disposição autorizada R4-010/C:

1. retry de admissão com ID/descritor idênticos é idempotente; reutilização divergente é InvalidInput sem mutação;
2. SAMPLE captura uma vez e retry retorna o valor originalmente amostrado;
3. COMMIT registra o efeito uma única vez;
4. falha/recovery preserva o prefixo committed e retoma apenas o sufixo pendente;
5. progresso não pode regredir;
6. cancelamento antes da fronteira preserva efeitos aplicados e encerra somente o sufixo;
7. cancelamento após fronteira explicitamente aplicada retorna LateInput sem mutação.

**Classificação:** mitigação executável parcial do risco ADV-R4-03; não prova independência total do desenho de R2/R3, não substitui revisão externa e não altera R2. O revisor deve conferir os axiomas diretamente contra R1, tentar falsificar os testes e verificar se a própria suíte não codifica pressupostos além do contrato.

**Validação:** a execução R3 Linux/Windows do SHA `a17f56645293ef20867f38876c9f476696c369a0` já concluiu a etapa de testes com SUCCESS; a CI #46416767288 ainda estava em andamento quanto aos demais jobs R2/artefatos. Este resultado não é o SHA final após esta atualização. A CI completa no novo HEAD é obrigatória.

**Estado do risco:** PARTIALLY MITIGATED / REVIEW PENDING. R2 permanece imutável. R4 NOT APPROVED; R5 BLOCKED.

---

## 10. Addendum — status do candidato consolidado e CI (30/11/2026)

Este addendum supersede a leitura operacional do addendum 9, que registrava o estado intermediário do SHA `a17f56645293ef20867f38876c9f476696c369a0` enquanto a CI ainda estava em execução.

**Candidato validado neste registro:** `d3934c0d15f29fd5a091fc3e4ce6bacc60d7f49b`  
**Base main:** `54b67c642d60f1b4896be5f2040dc38affb5ab97`  
**PR:** #1353, Draft, não mesclada; comparação 134 ahead / 0 behind.

**CI:** [#46418539143 SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46418539143). Evidências vinculadas ao SHA exato:
- R3 completo: **490/490 Linux e 490/490 Windows**.
- R2 independente: **256/256 Linux**; R2 Python Windows: **256/256**.
- Corpora canônico, replayable e W05 equivalentes byte a byte entre plataformas.
- Change-impact, Documentation patch hygiene e Rust quality/unit-regression: PASS.
- Artefatos R4 Linux/Windows: `expected_sha == head_sha == d3934c0d15f29fd5a091fc3e4ce6bacc60d7f49b`; R1/R2 protegidos inalterados; worktree limpo.
- Runner não executa R2 por si só (R2 é validado pelos jobs CI separados); hardware e produção CHRONOS: NOT RUN, conforme gates.

**Mitigações de findings:**
- ADV-R4-03: `test_r4_03_r1_axiomatic_invariants.py` contém sete propriedades derivadas de R1 e não importa R2/P-A. Mitigação parcial do risco common-mode, não prova independência total.
- R4-010: teste adicional rejeita atomicamente fronteira declarada no mesmo instante ou antes do efeito-alvo, conforme a disposição autorizada §2.1.
- R4-003/W05: `R4_003_W05_SCOPE_DISPOSITION_2026-11-30.md` mantém FUP-01 PARTIAL e enumera estados/operações não comparáveis; owner acceptance pending.

**Limite de validade:** os resultados acima pertencem exclusivamente ao SHA d3934c0. Se a branch receber qualquer commit posterior, inclusive documental, esse novo HEAD precisa de sua própria CI; nunca transferir o PASS de d3934c0.

**Gate:** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED. R4-001 aguarda revisão Gemini do HEAD final; R4-010/011/012 aguardam revisão independente e aceitação; R4-003 permanece PARTIAL até revisão e aceitação explícita da limitação. W06 UNKNOWN; W07 UNKNOWN/BLOCKED; R4-006/W09 candidate-local.