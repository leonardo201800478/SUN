# R4-011 / S10 — auditoria adversarial da correção residual

**Projeto:** SUN V2 / CHRONOS R3 descartável  
**Finding:** R4-011 — TransactionBook lifecycle, ledger ordering and restore  
**Severidade proposta:** P1 permanece aberta até correção e revisão independente  
**Status deste documento:** evidência e disposição técnica proposta; NÃO é aprovação de R4  
**Baseline de reprodução:** PR #1306, commit `e92ee69def4177e5f9e5786c9d5a539227883948`  
**CI de reprodução:** #46282428349 — SUCCESS  
**Baseline de implementação inspecionada:** main após PR #1303/#1304; `r3_transaction_core.py` blob `2e5e8a8955f9b935c85a6603e8fcc5fea1adac0e`  
**R1 normativo:** v0.3.18 aprovado; publicação em main pela PR #1281, merge `88e105d6495f7f5105502e53666a7b0d29f77572`

---

## 1. Sumário executivo

A PR #1303 corrigiu um conjunto real de inconsistências cruzadas entre `TxState` e os campos de controle/ledgers. A correção foi integrada ao protótipo descartável R3 e validada por CI #11490/#11491. Ela **não** implementou, porém, a validação da ordem dos efeitos aplicados em relação aos marcos obrigatórios, nem a validação do TransactionBook na entrada de `recover()`, nem a proteção contra regressão de `progress_common` em `reach_next_marker()`.

A reprodução S10 na PR #1306 demonstra que essas lacunas permanecem na implementação integrada após PR #1303:

1. cronograma declarado: `SAMPLE@1 → COMMIT@2`;
2. ledger forjado: `COMMIT` aplicado, `SAMPLE` pendente;
3. progresso salvo: `progress_common = 2`;
4. capture/restore P-D e P-E aceitam o livro;
5. recovery direto aceita o livro sem validar sua consistência;
6. a retomada seleciona `SAMPLE@1` e reduz o progresso para 1.

**Conclusão técnica:** a afirmação documental de que R4-011 está corrigido deve ser refinada. As invariantes de estado/controle adicionadas por PR #1303 estão presentes, mas S10 demonstra uma insuficiência residual independente: coerência da ordem do ledger, validação pré-recovery e monotonicidade do progresso.

Este finding continua candidate-local. Não é evidência de comportamento físico SMS.

## 2. Estado GitHub e proveniência

| Artefato | Estado/evidência |
|---|---|
| PR #1303 | Integrada; merge `a637c0b6c7fb7af3be14b8155f845abdbb52421f` |
| CI #11490 | SUCCESS; R3 410/410 Linux e Windows |
| CI #11491 | SUCCESS; R3 410/410 Linux e Windows |
| PR #1304 | Sincronização documental; merge `d0281a1368b87ea3b603db1049908b7ad3355206` |
| PR #1306 | Aberta/Draft; somente caracterização em `test_r4_s8_s9_discriminants.py` |
| HEAD caracterizador | `e92ee69def4177e5f9e5786c9d5a539227883948` |
| CI #46282428349 | SUCCESS; R3 417/417 Linux e Windows; R2 independente 256/256 Linux; R2 Python Windows sem falhas/erros; corpora e quality PASS |
| Issue #1311 | OPEN — P1 |

Na CI #46282428349, jobs de hardware/runtime, workspace, VDP, PSG, YM2413, CPAL, Slint/WGPU, SDL3 e frame pacing foram SKIPPED. Não são PASS e não constituem evidência para este finding.

A PR #1306 altera apenas testes. Nenhum protótipo, R1, R2 ou código de produção foi alterado por ela.

## 3. Confronto normativo R1

### 3.1 Requisitos diretamente aplicáveis

- **§7.3:** falha após efeitos irreversíveis preserva o conjunto exato aplicado/pendente; não simula rollback.
- **§7.4:** snapshot preserva próxima fronteira, progresso, ledger de commits, conjunto pendente, identidade/geração e diagnóstico. Restore de Falha retoma somente marcos pendentes.
- **§7.6:** restore não reaplica marcadores já aplicados; recuperação de Falha é explícita e não repete marcadores.
- **§16.7.2:** retry idêntico não avança nem reaplica efeito; recuperação explícita é comando distinto.
- **§16.7.4:** “A retomada começa no primeiro marco ainda não realizado.” Não pode repetir leitura amostrada, escrita, acknowledge ou efeito já comprometido.
- **§16.7.7:** erro entre efeitos parciais preserva a lista exata de efeitos comprometidos e pendentes; restore retoma apenas os pendentes.

O ledger S10 viola a fronteira de retomada: o primeiro marco pendente é SAMPLE@1, mas o progresso salvo já é 2 e um marco posterior, COMMIT@2, consta como aplicado. A retomada não pode retroceder para esse marco nem aceitar a inconsistência como estado restaurável.

### 3.2 Simultaneidade e UNKNOWN

S10 usa instantes estritamente distintos (1 e 2); a ordenação temporal do caso não depende de desempate por inserção.

Não generalizar esse resultado para marcos simultâneos. A posição em tuple/lista, por si só, não prova precedência física. Sem relação causal ou fase explícita, preservar UNKNOWN. A implementação/proposta de correção não deve inventar microtiming, fase elétrica ou precedência para empates.

## 4. Auditoria do código integrado após PR #1303

### 4.1 `_validate_book()`

A validação atual verifica:
- tipo/estrutura do TransactionBook e das transações;
- identidade única;
- tipos e limites básicos de progresso/duração/TW;
- identidade, tipo e duplicidade de SAMPLE/COMMIT nos respectivos ledgers;
- coerência cruzada de WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED.

A validação constrói `completed` e `pending_markers`, mas não verifica que os marcos já aplicados respeitam a ordem causal/obrigatória do cronograma. Também não rejeita o primeiro marco pendente quando `pending_marker.at_common < progress_common`.

Assim, o patch de PR #1303 resolve as condições que adicionou, mas não cobre a invariante S10.

### 4.2 `recover()`

A função localiza a transação e verifica se está em FAILED; em seguida cria IN_PROGRESS e incrementa `recoveries`. Não chama `_validate_book()` antes da transição.

O caminho direto, portanto, pode transformar um livro semanticamente inválido em estado executável. A imutabilidade das dataclasses preserva o objeto de entrada, mas isso não torna válida a transição produzida.

### 4.3 `reach_next_marker()`

A função rejeita quando o argumento `at_common` é menor que o progresso atual. Depois seleciona o primeiro marco pendente e, se o argumento já alcançou esse marco, grava `progress_common = pending.at_common`.

Falta verificar a fronteira inversa: o marco pendente não pode estar atrás do progresso já registrado. Por isso, com `at_common=2`, `progress_common=2` e SAMPLE@1 pendente, a função retorna READY e grava progresso 1.

### 4.4 P-D e P-E

Os caminhos de snapshot chamam a validação compartilhada do TransactionBook. A mesma lacuna semântica afeta P-D e P-E; uma correção duplicada em cada caminho seria divergente e desnecessária.

## 5. Evidência reproduzível S10

Teste principal:

`SUN-V2/benchmarks/r3/test_r4_s8_s9_discriminants.py::test_s10_characterizes_out_of_order_commit_ledger_regressing_progress_after_restore`

Reproduções adicionais no mesmo arquivo:
- `test_s10_p_e_snapshot_path_accepts_the_same_out_of_order_ledger`
- `test_s10_direct_recovery_accepts_invalid_ledger_and_allows_progress_regression`

Resultados observados na CI #46282428349:
- P-D capture: aceita e produz artefato.
- P-D restore: aceita e publica estado restaurado com progresso 2, SAMPLE pendente e COMMIT aplicado.
- Recovery após restore: aceita FAILED → IN_PROGRESS.
- Retomada: retorna READY para SAMPLE e reduz progresso para 1.
- P-E capture/restore: aceita o mesmo ledger inválido.
- Recovery direto: aceita o ledger inválido sem snapshot e permite a mesma regressão.
- Objeto imutável de entrada continua com FAILED/progresso 2; o resultado derivado, contudo, é inválido.

Classificação:
- Aceitação em P-D/P-E e recovery direto: **FACT de implementação/teste**.
- Redução de progresso observada: **FACT de implementação/teste**.
- Violação dos requisitos de retomada e preservação de ledger: **violação do contrato normativo R1 no modelo candidate-local**.
- Consequência física em hardware SMS: **UNKNOWN / não alegada**.

## 6. Correção mínima proposta — ainda NÃO autorizada

Esta seção descreve o trabalho técnico necessário após a disposição formal de R4. Não é autorização para alterar o protótipo agora.

### A. Validação do ledger

1. Verificar a coerência entre marcos aplicados e a sequência obrigatória declarada.
2. Rejeitar marco posterior aplicado enquanto predecessor obrigatório anterior permanece pendente.
3. Rejeitar primeiro marco pendente anterior ao progresso salvo.
4. Fazer todas as validações antes de qualquer transição/mutação.
5. Manter uma única implementação compartilhada para capture/restore P-D/P-E.

A relação de predecessor deve vir do contrato/cronograma. Para instantes estritamente distintos, usar a ordem temporal declarada. Para instantes iguais sem relação causal/fase explícita, não inferir precedência por posição de lista; preservar UNKNOWN.

### B. Recovery

- Validar o TransactionBook completo antes de FAILED → IN_PROGRESS.
- Em livro inválido, retornar erro determinístico de invariante e preservar o estado de entrada.
- Em livro válido, preservar diagnóstico histórico, identidade/geração, prefixo committed e sufixo pending.
- Recovery não reaplica efeitos; somente marcos pendentes permanecem elegíveis.

### C. Retomada

Antes de definir READY ou atualizar progresso:
- rejeitar `pending_marker.at_common < progress_common` como InvariantViolation;
- aceitar `pending_marker.at_common == progress_common` como fronteira válida;
- manter a regra de não retroceder progresso.

### D. Atomicidade

Capture, restore, recovery, retomada e falha de validação devem fazer preflight completo antes de publicar qualquer estado derivado. Entrada inválida não pode produzir artefato parcial, trocar estado ativo, incrementar recovery, mudar ledger ou alterar progresso.

## 7. Matriz obrigatória para a correção futura

| # | Cenário | Resultado obrigatório |
|---:|---|---|
| 1 | SAMPLE pendente anterior ao COMMIT aplicado | Rejeitar livro |
| 2 | COMMIT aplicado com predecessor obrigatório pendente | Rejeitar livro |
| 3 | Progresso salvo posterior ao primeiro marco pendente | InvariantViolation, sem mutação |
| 4 | Recovery direto sobre livro inválido | Rejeitar antes de FAILED → IN_PROGRESS |
| 5 | Recovery sobre livro válido | Retomar somente pendências |
| 6 | Restore P-D com ledger inválido | Rejeitar, estado ativo preservado |
| 7 | Restore P-E com ledger inválido | Rejeitar, estado ativo preservado |
| 8 | Capture com ledger inválido | Sem artefato |
| 9 | Falha de validação | Nenhuma mutação parcial |
| 10 | Falha de recovery | Livro/diagnóstico/ledger inalterados |
| 11 | Marco pendente igual ao progresso salvo | Aceitar fronteira |
| 12 | Marco posterior após predecessor realizado | Aceitar sequência válida |
| 13 | Retry de efeito já aplicado | Idempotente, sem reaplicação |
| 14 | Snapshot após aplicação parcial válida | Preservar prefixo e sufixo |
| 15 | Restore | Preservar identidade, progresso e ledgers |
| 16 | Marcos simultâneos sem relação causal conhecida | UNKNOWN; não inferir ordem por inserção |
| 17 | Atomicidade entre operações | Provar não mutação em todos os caminhos negativos |

S8 e S9 devem permanecer como regressões obrigatórias. A cobertura atual de S8/S9/S10 caracteriza o estado anterior; ela não substitui os testes negativos de correção acima.

## 8. Disposição R4 recomendada

**R4-011: manter P1/OPEN como insuficiência residual S10.**

Justificativa:
- PR #1303 corrigiu invariantes cruzadas de estado, mas não a ordem dos ledgers.
- A PR #1306 reproduz aceitação indevida em P-D, P-E e recovery direto.
- A regressão de progresso é observável e contradiz R1 §16.7.4.
- A preservação do conjunto committed/pending é exigida por R1 §16.7.7.
- A correção ainda não foi implementada nem validada.
- Não há revisão independente formal aprovada para o pacote R4.

Condições para reclassificar R4-011:
1. disposição formal de R4 autorizando a correção do protótipo descartável;
2. implementação mínima compartilhada, sem alterar R1/R2;
3. matriz da seção 7 executada em Linux e Windows;
4. S8/S9/S10 sem regressão;
5. R2 independente permanece imutável e passa novamente;
6. revisão independente no SHA exato confirma aderência a R1 e ausência de falsos positivos.

**Gate R4 permanece IN PROGRESS — NOT APPROVED. R5 permanece BLOCKED. Nenhum código de produção CHRONOS/V2 está autorizado.**

## 9. Próximas ações permitidas

- Anexar esta análise à trilha R4-011/issue #1311.
- Manter PR #1306 como caracterização, sem converter seus testes de observação em correção.
- Solicitar revisão independente do finding residual S10 e do pacote R4 no SHA exato.
- Após disposição formal, corrigir somente o protótipo descartável dentro do escopo autorizado.

Nenhuma alteração em R1, R2, protótipos ou produção foi realizada por este documento.
