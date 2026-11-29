# Plano de execução — correção R4-010 e R4-011

**Baseline:** `main` em `e25c29727acf14fab4ffefa55fd18f8eb6140c23` (2026-11-29).
**Escopo:** somente CHRONOS R3 descartável, contratos já aprovados e evidências de revisão.
**Estado:** plano de trabalho; NÃO é disposição formal dos findings, aprovação R4/R5 ou autorização para alterar R1/R2/protótipos enquanto R4 estiver sob revisão.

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
- Gemini: parecer consultivo; não substitui revisão formal no SHA exato nem evidência de execução.
- Arquivos de referência: R1 `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`; R2 `SUN-V2/verification/r2_reference/transaction_reference.py`; protótipo `SUN-V2/benchmarks/r3/r3_transaction_core.py`; testes R3 e caminhos P-D/P-E de snapshot.

## 3. Workstream R4-010 — semântica de COMMIT e irreversibilidade

### FACTs estabelecidos
1. R1 §7.3 condiciona o cancelamento ao primeiro efeito que o contrato da operação classifica como irreversível.
2. R1 §16.7.5 impede cancelamento que simule rollback após o primeiro efeito irreversível.
3. R1 §16.7.3 exige identidade e exactly-once por efeito committed; não declara nominalmente que todo COMMIT é intrinsecamente irreversível nem define o campo Python `irreversible`.
4. R2 e R3 aceitam `COMMIT + irreversible=False`; após aplicar qualquer COMMIT, `cancel()` retorna `LateInput`. O comportamento é observado, mas sua correspondência normativa precisa ser deliberada.

### Decisão necessária antes de editar código
A revisão independente deve escolher explicitamente uma alternativa ou propor uma terceira:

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
| P0 | Congelar baseline, inventariar testes e obter revisão independente | SHA e evidências fixados |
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
- [ ] Revisor independente inspecionou o SHA exato e registrou decisão.
- [ ] R4 só muda de estado por aprovação formal; R5 não é promovido implicitamente.

## 7. Riscos e bloqueios

- **R4-001:** continua BLOCKER enquanto não existir revisão independente formal vinculada ao SHA exato.
- **R4-010:** não implementar A apenas porque R2/R3 já se comportam assim; a semântica deve ser aprovada.
- **R4-011:** não generalizar prefixo total de ledger para marcadores simultâneos sem causalidade declarada.
- **Snapshots:** P-D e P-E devem rejeitar antes de publicar estado restaurado; validar atomicidade de cada fronteira.
- **Governança:** testes de protótipo não demonstram hardware físico SMS e não autorizam produção.

## 8. Próxima ação autorizada

Esta PR adiciona apenas o plano. Após a disposição formal e independente dos findings, abrir PRs separadas para (1) testes adversariais, (2) correção R3, e (3) sincronização documental. Não misturar decisão normativa, implementação e aprovação do gate no mesmo commit.


---

## Addendum — atualização de execução em 29/11/2026

Este plano preserva a baseline histórica indicada no cabeçalho (`e25c297...`). O estado atual deve ser lido em conjunto com `R4_CORRECTION_AUDIT_2026-11-29.md`.

- A correção S10 no protótipo R3 foi integrada posteriormente pela PR #1322. Ela impõe a monotonicidade explícita de R1 §16.7.4 e mantém `pending.at_common == progress_common` válido; somente `pending.at_common < progress_common` é rejeitado.
- CI #11560 / run `46291210349`, SHA de teste `54075ed0973bcee3bac6e894947903412d2e18e9`: R2 Linux/Windows, R3 Linux/Windows e corpora aplicáveis PASS; jobs de runtime/hardware e Rust workspace SKIPPED.
- A issue #1311 continua OPEN por S8/S9/preflight. A issue #1318 continua OPEN por R4-010. Nenhuma dessas disposições normativas foi tomada por este addendum.
- O histórico acessível não contém disposição formal específica anterior ao merge da PR #1322 que explique a exceção à regra de aguardar disposição formal. A auditoria corretiva registra essa lacuna de governança; não presume autorização externa ao GitHub.
- Nenhuma alteração em R1/R2, nenhum código de produção CHRONOS/V2 e nenhuma promoção de gate ocorreram.

O plano original não foi reescrito; este addendum apenas sincroniza o estado posterior e preserva a rastreabilidade histórica.
