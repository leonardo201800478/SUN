# Plano de execução — correção R4-010 e R4-011

**Baseline:** `main` em `e25c29727acf14fab4ffefa55fd18f8eb6140c23` (2026-11-29).
**Escopo:** somente CHRONOS R3 descartável, contratos já aprovados e evidências de revisão.
**Estado:** plano histórico de execução. A correção candidate-local S10 descrita na seção 4 foi integrada pela PR #1322; os testes adicionais foram integrados pelas PRs #1324–#1329. Este plano não é disposição formal dos findings nem aprovação R4/R5. A seção 9 registra o estado posterior e prevalece em caso de divergência com as etapas originalmente propostas.

> **Nota de precedência:** este documento foi escrito antes da integração da correção S10. Não interpretar as frases históricas “nenhuma correção” ou “correções candidatas após disposição” como descrição do código atual. R1/R2 permanecem imutáveis e nenhum código de produção CHRONOS/V2 foi autorizado.

## 1. Objetivo e limites

Resolver as duas lacunas candidate-local sem contaminar o oráculo R2, sem inventar semântica temporal e sem introduzir código de produção.

Invariantes:
- R1 v0.3.18 e R2 permanecem imutáveis.
- Nenhum código de produção CHRONOS/V2 antes de R5 aprovado.
- Nenhuma correção nos protótipos R3 antes da disposição formal e independente de R4-010/R4-011.
- Não adicionar rollback, compensação ou efeitos implícitos.
- Preservar igualdade de fronteira: `pending.at_common == progress_common` é válida; a regressão problemática é estritamente `pending.at_common < progress_common`.
- Não inferir precedência física de marcadores simultâneos por ordem de inserção. Se não houver causalidade especificada, manter UNKNOWN.

## 2. Baseline e proveniência

- Main SHA: `e25c29727acf14fab4ffefa55fd18f8eb6140c23`.
- R4-011/S10: issue #1311; caracterização histórica em PR #1306, SHA `e92ee69def4177e5f9e5786c9d5a539227883948`, CI #46282428349 SUCCESS.
- R4-010: análise semântica em PR #1308; teste discriminante COMMIT false/true em PR #1313, SHA `ca08ae3cec538a87d3a90d3fcdebaf20783e5106`, CI #46281476530 SUCCESS.
- Gemini: revisor técnico externo padrão quando a revisão for solicitada. Deve receber ZIP completo gerado a partir do SHA exato publicado em `main`; o relatório deve identificar esse SHA e o escopo analisado. O parecer não substitui CI, testes ou evidência de execução, nem aprova automaticamente o gate. Outras IAs podem complementar se houver créditos/tokens.
- Arquivos de referência: R1 `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`; R2 `SUN-V2/verification/r2_reference/transaction_reference.py`; protótipo `SUN-V2/benchmarks/r3/r3_transaction_core.py`; testes R3 e caminhos P-D/P-E de snapshot.

## 3. Workstream R4-010 — semântica de COMMIT e irreversibilidade

### FACTs estabelecidos
1. R1 §7.3 condiciona o cancelamento ao primeiro efeito que o contrato da operação classifica como irreversível.
2. R1 §16.7.5 impede cancelamento que simule rollback após o primeiro efeito irreversível.
3. R1 §16.7.3 exige identidade e exactly-once por efeito committed; não declara nominalmente que todo COMMIT é intrinsecamente irreversível nem define o campo Python `irreversible`.
4. R2 e R3 aceitam `COMMIT + irreversible=False`; após aplicar qualquer COMMIT, `cancel()` retorna `LateInput`. O comportamento é observado, mas sua correspondência normativa precisa ser deliberada.

### Decisão necessária antes de editar código
A revisão externa Gemini deve analisar e recomendar explicitamente uma alternativa ou propor uma terceira:

- **Alternativa A (recomendada para deliberação, ainda INFERENCE):** todo marcador COMMIT representa aplicação efetiva de um efeito não cancelável. O descritor deve rejeitar `COMMIT + irreversible=False` ou tornar a propriedade derivada/não configurável. Após qualquer COMMIT aplicado, cancelamento retorna `LateInput`. A flag permanece relevante para SAMPLE quando o contrato da operação classificar a amostragem como irreversível.
- **Alternativa B:** COMMIT pode representar efeito aplicado mas cancelável. Nesse caso, o contrato deve definir precisamente o significado de cancelamento após esse COMMIT, preservação do efeito já aplicado, tratamento dos marcadores pendentes e ausência de rollback. A flag deve governar o comportamento de forma coerente.
- **Alternativa C:** separar explicitamente “efeito aplicado” de “irreversibilidade/cancelabilidade” por um descritor mais preciso, somente se a revisão demonstrar que A/B não representam os contratos existentes. Não introduzir um terceiro estado por conveniência.

### Matriz mínima após disposição
- COMMIT false antes da aplicação: validação/resultado definido pela alternativa aprovada.
- COMMIT true antes da aplicação: validação/resultado definido pela alternativa aprovada.
- COMMIT false aplicado → cancel.
- COMMIT true aplicado → cancel.
- SAMPLE false aplicado → cancel.
- SAMPLE true aplicado → cancel.
- SAMPLE seguido de COMMIT e COMMIT seguido de SAMPLE quando o cronograma da operação explicitamente permitir.
- Retry idempotente do mesmo marcador; nenhum efeito duplicado.
- Falha após efeito parcial e recuperação; nenhum efeito committed reaplicado.
- Entradas inválidas devem falhar sem mutação.

R2 não será alterado para “concordar” com R3. Se o contrato aprovado não determinar o resultado, o caso fica bloqueado até decisão formal; não se codifica uma inferência como FACT.

## 4. Workstream R4-011 — coerência do ledger e monotonicidade

### Correções candidatas após disposição
1. Fortalecer `_validate_book()` para validar coerência entre cronograma declarado, ledger aplicado e primeiro marco pendente.
2. Rejeitar livro em que um efeito posterior esteja aplicado enquanto um predecessor obrigatório permaneça pendente, respeitando a ordem causal explicitamente declarada para aquela transação.
3. Rejeitar estado com primeiro marcador pendente em `at_common < progress_common`.
4. Validar o livro antes de `FAILED → IN_PROGRESS` em `recover()`; falha deve retornar resultado determinístico sem alterar o objeto/livro de entrada.
5. Em `reach_next_marker()`, rejeitar a regressão se o próximo marcador pendente estiver antes do progresso salvo. Não reduzir `progress_common`.
6. Preservar `pending.at_common == progress_common` como fronteira válida.
7. Manter identidade, geração, diagnóstico de falha, prefixo aplicado e sufixo pendente; não reaplicar SAMPLE/COMMIT.

### Matriz de testes R4-011
- Ledger SAMPLE@1 → COMMIT@2: prefixo vazio válido.
- SAMPLE aplicado, COMMIT pendente: válido.
- SAMPLE e COMMIT aplicados: válido quando os demais campos e tempos forem consistentes.
- COMMIT aplicado com SAMPLE predecessor pendente: inválido.
- Primeiro pendente em tempo igual ao progresso: válido.
- Primeiro pendente em tempo anterior ao progresso: inválido.
- Captura P-D e P-E de estado inválido: rejeitar atomicamente, sem artefato.
- Restore P-D e P-E de estado inválido: rejeitar atomicamente, sem publicar estado parcial.
- Recovery direto de FAILED inválido: rejeitar sem mutação.
- `reach_next_marker()` em estado inválido: `InvariantViolation`, livro idêntico ao de entrada.
- Recovery válido após SAMPLE aplicado: retomar apenas o próximo marco pendente.
- Retry do marco já aplicado: idempotente, sem reaplicação.
- Fronteiras simultâneas sem precedência causal demonstrada: UNKNOWN; não impor ordem por inserção.
- Regressões S8/S9 e lifecycle cross-state existentes.

## 5. Sequência de execução e gates

| Fase | Entrega | Gate de saída |
|---|---|---|
| P0 | Congelar baseline, inventariar testes e preparar revisão externa Gemini | SHA e evidências fixados |
| P1 | Disposição formal de R4-010 e R4-011 | Alternativas e invariantes aprovadas/rejeitadas com justificativa |
| P2 | Implementação isolada em branch R3 descartável | Sem R1/R2/prod alterados |
| P3 | Testes unitários/adversariais, P-D/P-E, S8/S9/S10 | Todos os casos aplicáveis PASS; nenhum SKIPPED contado como PASS |
| P4 | Diferencial R2/P-A/P-D/P-E e análise de divergências | Equivalência explicada; R2 imutável |
| P5 | Revisão independente do SHA final + CI | Findings resolvidos ou explicitamente remanescentes |
| P6 | Atualização documental e submissão de R4 | Somente revisor/autoridade formal pode aprovar R4; R5 segue separado |

## 6. Critérios de aceite

- [ ] A decisão R4-010 está vinculada ao texto normativo e não depende de inferência silenciosa.
- [ ] S10 não é mais aceito em captura, restore ou recovery.
- [ ] Nenhum caminho reduz `progress_common`.
- [ ] Igualdade na fronteira continua válida.
- [ ] Operações inválidas são atomicamente rejeitadas.
- [ ] Exactly-once, retry e preservação de ledger são mantidos.
- [ ] P-D/P-E, S8/S9/S10 e testes de regressão passam em Linux e Windows.
- [ ] R2 permanece byte-a-byte intocado.
- [ ] Nenhum código de produção foi introduzido.
- [ ] Gemini inspecionou o ZIP correspondente ao SHA exato publicado em `main`; relatório e disposição de achados foram registrados.
- [ ] R4 só muda de estado por aprovação formal; R5 não é promovido implicitamente.

## 7. Riscos e bloqueios

- **R4-001:** continua BLOCKER enquanto não existir revisão técnica externa Gemini vinculada ao SHA exato.
- **R4-010:** não implementar A apenas porque R2/R3 já se comportam assim; a semântica deve ser aprovada.
- **R4-011:** não generalizar prefixo total de ledger para marcadores simultâneos sem causalidade declarada.
- **Snapshots:** P-D e P-E devem rejeitar antes de publicar estado restaurado; validar atomicidade de cada fronteira.
- **Governança:** testes de protótipo não demonstram hardware físico SMS e não autorizam produção.

## 8. Próxima ação autorizada

Esta PR adiciona apenas o plano. Após a disposição formal e independente dos findings, abrir PRs separadas para (1) testes adversariais, (2) correção R3, e (3) sincronização documental. Não misturar decisão normativa, implementação e aprovação do gate no mesmo commit.


## 9. Addendum — estado após PRs #1322 e #1324–#1329 (2026-11-30)

A correção S10 candidate-local deixou de ser apenas proposta: foi integrada na PR #1322, merge SHA `666228445fd6751afb7e2c2080e896ae4de47b33`, com CI #11560 SUCCESS. O código em `SUN-V2/benchmarks/r3/r3_transaction_core.py` valida o prefixo causal do ledger, rejeita predecessor pendente anterior ao progresso e valida o livro antes de `recover()` e `reach_next_marker()`.

A cobertura posterior está distribuída em:
- PR #1322: regressões S10, monotonicidade e recovery;
- PR #1324: caracterização residual S8/S9, simultaneidade e round-trip parcial inicial;
- PR #1325: caracterização do preflight global nos 13 mutadores;
- PR #1326: atomicidade das rejeições negativas dos 13 mutadores;
- PR #1328: round-trip parcial P-D/P-E mais discriminante;
- PR #1329: reclassificação documental de atomicidade versus preflight global.

**Estado técnico:** os cenários S10 executados e listados na matriz atual têm cobertura candidate-local PASS; isso não é prova formal, exaustividade nem evidência física. **R4-011 continua P1/OPEN** até decisão normativa sobre S8/S9 e sobre o alcance do preflight global, além da revisão externa Gemini no SHA completo. Não implementar nova semântica por inferência.

**R4-010 permanece P1/OPEN** até decisão normativa sobre `COMMIT + irreversible=false`. R4-001 permanece BLOCKER até o relatório Gemini ser recebido e seus achados dispostos. R4 não aprovado; R5 bloqueado. Nenhuma alteração em R1/R2 nem código de produção CHRONOS/V2.
