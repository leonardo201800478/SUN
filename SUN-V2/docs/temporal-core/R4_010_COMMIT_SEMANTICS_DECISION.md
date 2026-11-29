# R4-010 — decisão de semântica COMMIT / irreversibilidade

**Estado:** NOTA DE DECISÃO PARA REVISÃO INDEPENDENTE — NÃO NORMATIVA  
**Data:** 29/11/2026  
**Base consultada:** `main` em `24154793dbc940c6be0c47b696f422e51e11e896`  
**R1 aprovado:** v0.3.18, conteúdo aprovado em `ac912f342ff303b3fdc554b90d00e85b23d86c76`  
**R2:** aprovado e imutável durante R4  
**Finding:** R4-010 / P1 / OPEN  
**Produção CHRONOS/V2:** NÃO AUTORIZADA

> Esta nota não altera R1, R2 ou os protótipos. Organiza a evidência e apresenta uma interpretação candidata para o revisor independente. Não fecha R4-010.

## 1. Pergunta a resolver

O descritor de transação possui marcadores `SAMPLE` e `COMMIT`, ambos com campo booleano `irreversible`. O modelo aceita `COMMIT + irreversible=false`; depois de aplicar o COMMIT, o cancelamento retorna `LateInput` e preserva o ledger.

A pergunta não é se o comportamento atual é determinístico — isso está demonstrado. A pergunta é **qual é o significado normativo do campo `irreversible` em um marcador COMMIT** e se um COMMIT aplicado sempre fecha a janela de cancelamento.

## 2. Evidência normativa — FACT

Fonte: `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`, §7.3, linhas 191–201 no blob `aa37cb8239f37b9f2a8765b3090a2e40bb37f252`.

R1 estabelece:

1. SAMPLE e COMMIT são marcadores monotônicos e independentes no ledger.
2. SAMPLE captura valor/condição exatamente uma vez na fronteira declarada.
3. COMMIT aplica efeito de escrita/acknowledge/subefeito exatamente uma vez na fronteira declarada.
4. Marcador aplicado não volta a pendente.
5. Cancelamento é permitido somente antes do primeiro efeito marcado como irreversível pelo contrato da operação.
6. SAMPLE só fecha a janela de cancelamento quando o contrato da operação o classifica como irreversível.
7. Falha após efeitos irreversíveis preserva o conjunto exato aplicado/pendente; não há rollback.

**Ausência normativa relevante:** R1 não define um campo chamado `TxMarker.irreversible`, não declara literalmente que todo COMMIT é irreversível e não especifica se a classificação booleana se aplica a COMMIT, SAMPLE ou ambos.

R1 descreve o significado de COMMIT como aplicação de um efeito exatamente uma vez. A irreversibilidade do COMMIT para fins de cancelamento é uma interpretação a ser explicitada, não uma citação literal do contrato atual.

## 3. Evidência de implementação — FACT

### 3.1 Oráculo independente R2

Fonte: `SUN-V2/verification/r2_reference/transaction_reference.py`, blob `c3d535b9757f625d2911c2a240b071edb2079d42`.

- `Marker.irreversible` existe e tem default `False`.
- `_validate_spec()` valida que o campo seja booleano, mas não restringe o valor por `MarkerKind`.
- `commit_effect()` aceita somente marcador `COMMIT` e registra o efeito no ledger committed.
- `cancel()` rejeita quando `tx.committed` não está vazio; para SAMPLE, consulta `marker.irreversible`.
- Portanto, `COMMIT + irreversible=false` é aceito e, depois de aplicado, bloqueia cancelamento.
- O teste `test_cancel_after_commit_is_late_and_preserves_partial_ledger` usa COMMIT com o default `False` e espera `LateInput`.
- O teste `test_irreversible_sample_closes_cancel_window_only_when_declared` diferencia SAMPLE false (cancelável) de SAMPLE true (LateInput).

### 3.2 Candidato P-A e protótipo compartilhado P-D/P-E

Os módulos `p_a_transactions.py` e `r3_transaction_core.py` reproduzem a mesma regra:

- O validador aceita o booleano em ambos os tipos de marcador.
- COMMIT aplicado é registrado no ledger e qualquer registro committed bloqueia cancelamento.
- A flag é consultada para amostras, não para commits.
- O teste R4-010 confirma COMMIT false aceito, COMMIT seguido de cancelamento como LateInput, SAMPLE false cancelável e SAMPLE true não cancelável.

**Limite:** R2, P-A e R3 compartilham a mesma interpretação. O diferencial passa, mas não pode por si só provar que essa interpretação é a única permitida por R1.

## 4. Classificação FACT / INFERENCE / UNKNOWN

| Afirmação | Classificação | Base |
|---|---|---|
| R1 define SAMPLE e COMMIT como marcadores independentes e monotônicos | FACT | R1 §7.3 |
| R1 define que COMMIT aplica o efeito exatamente uma vez | FACT | R1 §7.3 |
| R1 define nominalmente `TxMarker.irreversible` | FACT: NÃO | O campo não aparece como elemento normativo de R1 |
| R2 aceita COMMIT com flag false e o cancelamento após commit é LateInput | FACT | Código/testes R2 |
| P-A/R3 têm o mesmo comportamento | FACT | Código/testes R3 |
| Todo COMMIT é intrinsecamente irreversível para fins de cancelamento | INFERENCE candidata | Compatível com a aplicação exactly-once e com a ausência de rollback, mas não escrito literalmente em R1 |
| COMMIT false deveria permitir cancelamento | UNKNOWN / NÃO DEMONSTRADO | Nenhum contrato define como preservar o efeito já aplicado sem rollback e encerrar a transação |
| A flag se destina somente a SAMPLE | INFERENCE candidata | Só SAMPLE consulta a flag na implementação; R1 explicita que SAMPLE fecha a janela apenas se classificado como irreversível |

## 5. Interpretações possíveis

### Opção A — COMMIT é intrinsecamente irreversível (RECOMENDADA PARA DECISÃO)

Semântica proposta:

- Atingir um marcador COMMIT aplica um efeito observável exatamente uma vez.
- O efeito committed não é desfeito pelo cancelamento da transação.
- Portanto, qualquer COMMIT aplicado fecha a janela de cancelamento, independentemente do valor legado de `irreversible`.
- `irreversible` controla a semântica de SAMPLE; em COMMIT é redundante e não deve alterar cancelabilidade.
- Uma operação que precise de reversão deve declarar outro protocolo explícito, não reinterpretar COMMIT como reversível.

**Vantagens:**
- Preserva o comportamento já testado do oráculo R2 e de P-A/R3.
- É compatível com o significado de COMMIT como aplicação exactly-once de efeito.
- Não inventa rollback, compensação ou remoção de efeitos.
- Não exige alterar o oráculo R2 durante R4.

**Custo/pendência:** R1 precisa de esclarecimento normativo em revisão controlada: COMMIT aplicado fecha a janela de cancelamento; a flag booleana é aplicável a SAMPLE, não a COMMIT. A forma concreta do descritor poderá ser simplificada em revisão futura, mas não agora.

### Opção B — a flag governa também COMMIT

Semântica proposta:

- COMMIT false aplicaria um efeito que não fecha a janela de cancelamento.
- O cancelamento posterior teria que definir o destino do efeito já aplicado.
- Para não simular rollback, o contrato teria que permitir estado CANCELLED com efeito committed preservado e proibir efeitos futuros.
- Snapshot/restore, falha parcial e replay teriam que preservar essa combinação.

**Problema:** R1 não define essa transição, R2 rejeita cancelamento após qualquer commit e não há semântica demonstrada de reversão/compensação. Essa opção exigiria revisão normativa e novo oráculo independente; não pode ser adotada por inferência nem em R4.

### Opção C — introduzir classe explícita de efeito reversível/compensável

Semântica proposta:

- COMMIT continua significando efeito aplicado exatamente uma vez.
- Uma classe separada descreveria reversibilidade/compensação, com dono, efeito compensatório, ordenação causal, falha e replay definidos.
- O cancelamento não apagaria o commit; executaria protocolo compensatório explicitamente modelado.

**Problema:** adiciona novo contrato, estados e obrigações causais. Não há evidência de hardware ou requisito de gameplay SMS que justifique isso nesta fase. É escopo futuro, não solução rápida para R4-010.

## 6. Recomendação técnica

**Recomendo submeter a Opção A ao revisor independente**, com esta redação conceitual:

> Um marcador COMMIT representa a aplicação de um efeito. Uma vez aplicado, o efeito permanece no ledger e não pode ser desfeito por cancelamento; portanto, qualquer COMMIT aplicado fecha a janela de cancelamento. A classificação `irreversible` é significativa para SAMPLE, cujo valor observado pode ou não constituir efeito irreversível conforme o contrato da operação. O campo legado em COMMIT não altera a semântica de cancelamento e deve ser tratado como redundante até uma revisão controlada do descritor.

Essa recomendação é **INFERENCE/PROPOSTA**, não FACT já aprovado. O revisor pode rejeitá-la; nesse caso, R4-010 permanece aberto até uma definição normativa diferente.

## 7. Matriz mínima de testes discriminantes

| ID | Cenário | Resultado esperado sob Opção A |
|---|---|---|
| T1 | COMMIT false, antes da fronteira | Descriptor aceito no modelo legado; nenhum efeito aplicado; cancelamento antes do marco permitido |
| T2 | COMMIT false, fronteira alcançada, commit aplicado, cancelamento | LateInput; ledger committed preservado; estado sem mutação |
| T3 | COMMIT true, fronteira alcançada, commit aplicado, cancelamento | LateInput; controle positivo; ledger preservado |
| T4 | SAMPLE false, amostrado, cancelamento | OK; valor sampled preservado; nenhum commit |
| T5 | SAMPLE true, amostrado, cancelamento | LateInput; estado sem mutação |
| T6 | SAMPLE false seguido de COMMIT false; após COMMIT, cancelar | LateInput por causa do COMMIT, não do SAMPLE |
| T7 | Falha após COMMIT e antes do próximo marco | FAILED preserva committed prefix e pending suffix; recovery explícito não reaplica commit |
| T8 | Snapshot depois de COMMIT e antes da conclusão | Restore preserva ledger committed; replay não reaplica o efeito |
| T9 | Retry idêntico depois de COMMIT | Retorna estado existente; não reaplica efeito |
| T10 | Mesmo ID com descriptor divergente | InvalidInput antes de mutação |

**Observação:** T1–T5 já têm evidência no pacote R4-010. T6–T10 são reforços úteis para tornar explícita a causa do bloqueio e a preservação do ledger. Nenhum teste substitui a decisão normativa.

## 8. Impacto em R1/R2/R3 e governança

1. Não alterar R1 v0.3.18 nesta PR.
2. Não alterar o oráculo R2 aprovado durante R4.
3. Não modificar protótipos concorrentes P-A/P-D/P-E nesta nota.
4. Submeter a Opção A ao revisor independente como interpretação candidata.
5. Se aceita, preparar uma revisão controlada/errata de R1 que declare explicitamente a irreversibilidade do COMMIT aplicado e o alcance da flag SAMPLE.
6. Somente após aprovação formal da alteração normativa, atualizar os modelos/testes conforme a nova versão do contrato e revalidar R2/R3 por processo versionado.
7. Se o revisor rejeitar a Opção A, manter R4-010 OPEN e produzir uma proposta normativa alternativa antes de qualquer alteração de código.

## 9. Relação com os protótipos paralelos

A auditoria das branches FUP-01..FUP-05 confirmou que os arquivos relevantes foram integrados à `main` pelas PRs #1290–#1297. As branches de pesquisa permanecem divergentes por histórico de squash merge e não devem ser mescladas novamente.

Esta nota é documental e isolada; não modifica arquivos de protótipo nem conflita com o trabalho paralelo já integrado.

## 10. Disposição

- **R4-010:** OPEN / P1 — aguardando parecer independente.
- **Interpretação recomendada:** Opção A, COMMIT aplicado fecha cancelamento; flag `irreversible` tem semântica efetiva para SAMPLE.
- **R1:** inalterado.
- **R2:** inalterado.
- **R3:** inalterado.
- **R5:** BLOCKED até conclusão formal de R4.
- **Produção CHRONOS/V2:** não autorizada.

**Esta nota organiza uma decisão possível; não a toma em nome do gate.**
