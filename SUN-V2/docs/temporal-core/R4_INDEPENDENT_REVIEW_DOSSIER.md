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

## Addendum — atualização após auditoria corretiva e confronto Gemini (29/11/2026)

Este dossiê permanece um pacote de revisão, não uma aprovação de R4. A baseline documental de referência c9dd091 continua sendo a baseline comparativa declarada; a main observada na auditoria corretiva foi 90a631fe244e104adeeab3811b6bb36c3d2990ed.

### Atualização de estado

- R0: APROVADO.
- R1: APROVADO, v0.3.18; conteúdo normativo inalterado.
- R2: APROVADO; referência independente imutável.
- R3: READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.
- R4: IN PROGRESS — NOT APPROVED.
- R5: BLOCKED.

### Correções/evidências após a baseline deste dossiê

- PR #1322 corrigiu S10 no protótipo R3. CI #11560 / run 46291210349, SHA de teste 54075ed0973bcee3bac6e894947903412d2e18e9: R2/R3 Linux/Windows e corpora aplicáveis PASS. A regressão de progresso 2→1 não deve ser tratada como reproduzível no R3 atual.
- PR #1325 caracteriza preflight global em três mutadores e ausência nos outros dez; não é requisito normativo R1 demonstrado.
- PR #1326 prova atomicidade candidate-local nos caminhos negativos exercitados dos 13 mutadores.
- PR #1328 reforça round-trip parcial válido P-D/P-E.
- PR #1333 adiciona COMMIT→SAMPLE, falha parcial/recovery e T-R4-010-DISC-01; CI #11606 SUCCESS no SHA 57547ef5ed6b360556a6ec7c4a3a29303cd138e4 (R2 256/256 Linux/Windows, R3 446/446 Linux/Windows, corpora equivalentes, Rust quality PASS).
- PR #1334 acrescenta capture/restore de resíduos S8; CI #11591 SUCCESS.
- PR #1335 acrescenta vetores Gemini de capture antes de FAILED e seleção simultânea após recovery; CI #11598 SUCCESS (R2 256/256 Linux/Windows, R3 444/444 Linux/Windows, corpora equivalentes, Rust quality PASS).
- PR #1337 sincroniza snapshots de governança após S10; CI #11603 docs hygiene, impact classification e Rust quality PASS.
- Issue #1336 rastreia R4-012 como limite de snapshot candidate-local que aguarda disposição.

### Relatório Gemini

O relatório original de 13 páginas foi localizado como “Pronto audite tudo.pdf”. Ele analisou SUN-main.zip sem SHA exato, registrou último SHA conhecido e25c29727acf14fab4ffefa55fd18f8eb6140c23 e testes NOT RUN. Uma segunda versão relacionada de 11 páginas foi também confrontada. A matriz integral está em R4_CORRECTION_AUDIT_2026-11-29.md, seção 14.

### Disposições ainda ausentes

- R4-001: revisão independente formal vinculada ao SHA candidato final.
- R4-010 / issue #1318: decisão formal A/B/C ou alternativa fundamentada para COMMIT/irreversibilidade.
- R4-011 / issue #1311: disposições S8/S9 e preflight global; S10 está corrigido no R3.
- R4-012 / issue #1336: aceitar formalmente snapshot candidate-local como limite R4 ou definir critério adicional em fase apropriada.
- R4-GOV-001: PR #1337 ainda não integrada; a árvore SUN-V2 em main SHA 90a631f não contém .rs, Cargo.toml, src/ ou native/, apenas docs/benchmarks/tests/verification.

As PRs #1332/#1333/#1334/#1335/#1337 permanecem em branches separadas e Draft na última consulta. Não transferir seus resultados para main até merge. Nenhuma alteração em R1/R2 ou código de produção foi feita.

**R4 permanece IN PROGRESS — NOT APPROVED. R5 permanece BLOCKED.**
