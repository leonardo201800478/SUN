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


---

## 10. Addendum pós-PR #1322 — rastreabilidade da matriz residual (2026-11-29)

**SHA de referência:** `666228445fd6751afb7e2c2080e896ae4de47b33` (main, após integração da correção S10 pela PR #1322).
**Código R3:** `SUN-V2/benchmarks/r3/r3_transaction_core.py`, blob `c6032a51e4d6c14340bc108bd16d66e8179ad064`.
**Teste de correção:** `SUN-V2/benchmarks/r3/test_r4_s10_correction.py`, blob `0b8d3c54fb3b77c2191b1f356fd90d33e009227f`.
**Caracterização:** `SUN-V2/benchmarks/r3/test_r4_adversarial_characterization.py`, blob `c03c1dea500030dc90ba93350e2631a63298f195`.
**CI:** workflow #11560, validado no HEAD de PR #1322 antes do merge; R2 reference Windows PASS, R3 Linux/Windows PASS, corpora canônico/replayável/W05 equivalentes entre plataformas e status obrigatório `Rust quality and unit regression` SUCCESS. Jobs não aplicáveis foram SKIPPED.
**Escopo:** esta seção é uma auditoria de rastreabilidade dos testes já integrados. Não altera código, contratos, oráculo ou gate.

### 10.1 Cobertura verificável dos 17 cenários

| # | Cenário residual | Teste/evidência atual | Estado da cobertura |
|---:|---|---|---|
| 1 | SAMPLE pendente anterior ao COMMIT aplicado | `test_validator_rejects_skipped_predecessor` | **PASS** — rejeição do prefixo causal inválido |
| 2 | COMMIT aplicado com predecessor obrigatório pendente | Mesmo teste #1; fixture COMMIT@2 aplicado / SAMPLE@1 pendente | **PASS** — mesmo discriminante causal, não é um caso independente |
| 3 | Primeiro marcador pendente anterior ao progresso salvo | `test_validator_rejects_pending_marker_behind_progress`; `test_reach_next_marker_rejects_invalid_book_without_regression` | **PASS** — validação e guarda de monotonicidade |
| 4 | Recovery direto sobre livro inválido | `test_recovery_rejects_invalid_book_without_mutation` | **PASS** — retorna InvariantViolation antes de FAILED → IN_PROGRESS |
| 5 | Recovery sobre livro válido | `test_valid_ordered_prefix_recovers_and_commits_exactly_once` | **PASS** — retoma SAMPLE/COMMIT pendentes sem repetir SAMPLE |
| 6 | Restore P-D com ledger inválido | `test_pd_and_pe_restore_reject_invalid_ledger_atomically` (subteste P-D) | **PASS** — rejeição sem substituir estado ativo |
| 7 | Restore P-E com ledger inválido | Mesmo teste #6 (subteste P-E) | **PASS** — rejeição sem substituir estado ativo |
| 8 | Capture com ledger inválido | `test_pd_and_pe_capture_reject_the_same_invalid_ledger` | **PASS** — P-D/P-E retornam INVALID_INPUT sem artefato |
| 9 | Falha de validação sem mutação parcial | PR #1326: rejeições negativas dos 13 mutadores; PR #1325: caracterização com irmão inválido | **PASS** — atomicidade candidate-local dos caminhos negativos exercitados nos 13 mutadores; a matriz de irmão inválido é uma observação separada, não uma exigência normativa presumida |
| 10 | Falha de recovery preserva livro, diagnóstico e ledger | `test_recovery_rejects_invalid_book_without_mutation`; PR #1326 `test_recover_non_failed_rejection_preserves_book` | **PASS** — recovery S10 retorna o mesmo objeto imutável (`is`), preservando integralmente todos os campos; rejeição fora de FAILED também verifica identidade e igualdade integral |
| 11 | Marco pendente igual ao progresso salvo | `test_equal_progress_boundary_is_valid` | **PASS** — igualdade aceita sem regressão |
| 12 | Marco posterior após predecessor realizado | `test_valid_ordered_prefix_recovers_and_commits_exactly_once` | **PASS** — sequência SAMPLE@1 → COMMIT@2 |
| 13 | Retry de efeito já aplicado | Mesmo teste #12 | **PASS** — retry de COMMIT é idempotente e não duplica ledger |
| 14 | Snapshot após aplicação parcial válida preserva prefixo/sufixo | PR #1324 `test_valid_partial_sample_snapshot_round_trip_p_d_and_p_e`; PR #1328 `test_pd_valid_partial_ledger_round_trip_preserves_state`, `test_pe_valid_partial_ledger_round_trip_preserves_state` | **PASS** — round-trip válido P-D/P-E demonstrado; PR #1328 reforça assertions de identidade, geração, progresso, ledgers, estado e cursor |
| 15 | Restore preserva identidade, progresso e ledgers | PR #1324 compara estado restaurado integral ao original; PR #1328 verifica explicitamente identity/generation, `progress_common`, `sampled`, `committed`, `state` e `input_cursor` | **PASS** — preservação candidate-local demonstrada em P-D e P-E; não implica snapshot integral da máquina SMS |
| 16 | Marcadores simultâneos sem causalidade conhecida | PR #1324 `test_equal_time_marker_ledger_accepts_both_descriptor_permutations` | **PASS** — ambas as permutações dos descritores são aceitas; não infere precedência física nem resolve ordenação de efeitos |
| 17 | Atomicidade entre operações negativas | PR #1326: matriz de 13 mutadores; PR #1325: matriz de preflight global | **PASS** — rejeições negativas exercitadas nos 13 mutadores retornam o mesmo TransactionBook e preservam igualdade integral; mutação aceita com irmão inválido é questão separada de preflight global |

**Resultado após PRs #1324, #1325, #1326 e #1328:** as 17 linhas da matriz têm cobertura candidate-local PASS para os cenários discriminantes efetivamente executados. Isso não significa 17 testes independentes, cobertura exaustiva de todo o espaço de estados, aprovação normativa ou prova de hardware. #1/#2 compartilham fixture; #6/#7 são subtestes P-D/P-E; #12/#13 compartilham teste de recovery/retry. #9/#10/#17 são sustentadas pela matriz negativa de 13 mutadores da PR #1326, com a identidade do objeto tornando a verificação de recovery S10 mais forte que a comparação de campos selecionados.

### 10.2 S8/S9 — caracterização integrada; disposição normativa pendente

PR #1324 adicionou testes explícitos no arquivo `SUN-V2/benchmarks/r3/test_r4_residual_characterization.py`:

- **S8:** `test_cancelled_with_residual_ready_marker_is_rejected` e `test_cancelled_with_residual_wait_source_is_rejected` verificam a rejeição de ambos os campos residuais em CANCELLED.
- **S9:** `test_nonterminal_failure_diagnostic_is_currently_accepted` fixa a observação de que `failure` residual em IN_PROGRESS é aceito pelo validador; `test_recovery_preserves_historical_failure_diagnostic` confirma que FAILED → IN_PROGRESS preserva o diagnóstico histórico.

Classificação: cobertura de caracterização candidate-local **PASS** para os quatro comportamentos exercitados. Isso não resolve a semântica normativa do diagnóstico após recovery nem determina se `failure` residual em estado não terminal deve ser permitido. S8/S9 deixam de ser lacunas de teste, mas continuam **NEEDS FORMAL DISPOSITION**.

### 10.3 Próxima fatia autorizável e limites

1. Manter os testes de round-trip P-D/P-E (#14/#15), simultaneidade (#16) e S8/S9 como regressões candidate-local.
2. Completar a matriz de atomicidade (#9/#10/#17) sem transformar caracterização em exigência normativa de preflight global antes da disposição formal.
3. Obter disposição normativa explícita para `failure` residual em estado não terminal e preservação do diagnóstico após recovery.
4. Rodar CI Linux/Windows e R2 independente no SHA exato de cada alteração. Nenhum resultado anterior é transferido para SHA novo.

**Estado de governança preservado:** R4-011 continua P1/OPEN até a matriz residual e revisão independente formal. R4-010 permanece P1/OPEN. R4-001 permanece BLOCKER. R4 não aprovado; R5 bloqueado. R1 e R2 permanecem intocados; nenhum código de produção CHRONOS/V2 foi introduzido.


### 10.4 Addendum pós-PR #1326 — atomicidade dos caminhos negativos (2026-11-29)

**PR:** #1326 — `test(chronos-r3): characterize mutator failure atomicity` (merged normalmente).
**SHA testado:** `d1bb472089a1bec89ccea83dabb82239c19ed6ca`.
**Merge squash:** `bc6c00a2ef0e6d62938c72b54448428609d81840`.
**CI:** workflow #11570 / run `46296142381` — SUCCESS.

Jobs aplicáveis:
- CHRONOS R2 independent reference tests (Linux): SUCCESS.
- CHRONOS R2 Python reference tests (Windows): SUCCESS.
- CHRONOS R3 disposable prototype tests (Linux): SUCCESS.
- CHRONOS R3 disposable prototype tests (Windows): SUCCESS.
- Canonical, replayable e W05 corpora Linux/Windows: byte-identical, SUCCESS.
- Status obrigatório `Rust quality and unit regression`: SUCCESS.

Jobs de runtime/hardware não aplicáveis foram SKIPPED; não contam como PASS e não fornecem evidência de hardware SMS.

#### Cobertura acrescentada

Arquivo: `SUN-V2/benchmarks/r3/test_r4_mutator_failure_atomicity.py`.

A suíte percorre os 13 mutadores públicos (`submit`, `start`, `enter_waiting`, `release_waiting`, `reach_next_marker`, `sample_marker`, `commit_effect`, `consume_base_time`, `consume_tw`, `complete`, `cancel`, `fail`, `recover`) com cenários negativos adequados a cada operação. As rejeições exercitadas verificam simultaneamente:

1. código de resultado esperado;
2. identidade do objeto `TransactionBook` retornado igual à entrada;
3. igualdade integral do conteúdo retornado com o livro original.

Foram exercitados, conforme aplicável, identidade ausente, argumento inválido, transição/estado inválido, orçamento esgotado, cancelamento tardio, conclusão bloqueada e recovery fora de FAILED.

**Classificação:** FACT de implementação/teste para os caminhos negativos efetivamente executados. Isso demonstra atomicidade local desses rejeitados no protótipo R3 imutável; não demonstra todas as combinações possíveis nem transforma os testes em prova formal geral.

#### Limites que permanecem

- O teste não estabelece que todo mutador deva validar globalmente transações irmãs inválidas. A matriz global de PR #1325 permanece uma observação separada: `submit`, `reach_next_marker` e `recover` fazem preflight global; os outros dez podem modificar o alvo válido preservando o irmão inválido.
- A atomicidade dos caminhos negativos não resolve o comportamento de operações aceitas em livros globalmente inválidos.
- Não foram alterados R1, R2, o core de transações, protótipos ou código de produção.
- A revisão Codex não foi concluída por limite de uso; não há aprovação independente decorrente dela.

#### Disposição atualizada

A evidência reduz a lacuna de cobertura da atomicidade negativa dos mutadores, mas não fecha R4-011. A semântica normativa de preflight global continua pendente de disposição R4; S8/S9, round-trip válido parcial P-D/P-E (#14/#15) e permutações simultâneas (#16) também permanecem com as lacunas já registradas.

**R4-011 permanece P1/OPEN. R4 permanece IN PROGRESS — NOT APPROVED; R5 permanece BLOCKED.**


---

## 10.5 Addendum pós-PR #1328 — fechamento de cobertura válida de snapshots e reauditoria dos resíduos (2026-11-29)

**PR:** #1328 — `test(chronos-r3): cover valid partial snapshot round trips`
**Branch:** `test/r3-valid-partial-snapshot-roundtrip`
**SHA validado:** `8d557133413776f0ceb2706943b9a94e35ee1b71`
**Merge squash:** `9931ffc98dda79c3de27d2738adad91c80572980`
**CI:** workflow #11574 / run `46296490321` — SUCCESS.

### Evidência de CI no SHA exato

- CHRONOS R2 independent reference tests — Linux: SUCCESS.
- CHRONOS R2 Python reference tests — Windows: SUCCESS.
- CHRONOS R3 disposable prototype tests — Linux: SUCCESS.
- CHRONOS R3 disposable prototype tests — Windows: SUCCESS.
- Canonical, replayable e W05 corpus equivalence Linux/Windows: SUCCESS.
- Required status `Rust quality and unit regression`: SUCCESS.
- Jobs de runtime/hardware não aplicáveis: SKIPPED; não contabilizados como PASS.

O PR estava OPEN, não Draft, com `mergeable=true`, base `main` em `1ee7fe2a8556b1a7bd0405d98227aa794c528fa4` e HEAD exato acima. Foi integrado por squash, sem bypass, com merge commit `9931ffc98dda79c3de27d2738adad91c80572980`.

### Cobertura nova e relação com PR #1324

A PR #1324 já havia introduzido:
- round-trip válido parcial P-D/P-E em `test_valid_partial_sample_snapshot_round_trip_p_d_and_p_e`;
- S8: rejeição de CANCELLED com `ready_marker` e com `wait_source` residual;
- S9: aceitação observada de `failure` em estado não terminal e preservação do diagnóstico após recovery;
- #16: ambas as permutações dos descritores de marcadores simultâneos aceitas, sem inferir precedência física.

A PR #1328 adiciona uma suíte mais discriminante e explícita para #14/#15:
- P-D: round-trip preserva identidade, geração, progresso 1, estado IN_PROGRESS, SAMPLE aplicado, COMMIT pendente e cursor 19;
- P-E: os mesmos campos são preservados, com cursor 23;
- continuação P-D: após restore, COMMIT pode ser aplicado sem repetir SAMPLE; o ledger final contém o SAMPLE original e o COMMIT aplicado.

**Correção da auditoria anterior:** as classificações antigas de #14 AUSENTE, #15 PARCIAL, #16 PARCIAL e S8/S9 NOT COVERED estavam desatualizadas em relação ao conteúdo efetivamente integrado pela PR #1324. Este addendum e as linhas revisadas da matriz prevalecem sobre essas classificações antigas.

### Limites

- Evidência candidate-local de serialização e lifecycle nos modelos P-D/P-E; não é prova de snapshot integral de máquina SMS nem de comportamento físico.
- Ambas as permutações de descritores simultâneos são aceitas; isso não define a ordem de execução de efeitos simultâneos.
- S8/S9 têm testes de caracterização, mas a semântica normativa de `failure` residual e retenção do diagnóstico continua sem disposição formal.
- #9/#10/#17 continuam PARCIAIS: a suíte de PR #1326 cobre rejeições negativas dos 13 mutadores, mas não prova todas as combinações nem decide preflight global em mutadores que aceitam uma operação sobre livro com irmão inválido.

### Disposição atualizada

A cobertura candidate-local de #14, #15 e #16 passa a PASS; S8/S9 têm caracterização explícita. Permanecem como trabalho aberto a atomicidade abrangente (#9/#10/#17), a disposição normativa S8/S9, a revisão independente formal do pacote R4 e a resolução dos outros findings.

**Issue #1311 permanece OPEN/P1. R4-011 não está fechado. R4 permanece IN PROGRESS — NOT APPROVED; R5 permanece BLOCKED. R1/R2 e código de produção CHRONOS/V2 não foram alterados.**


---

## 10.6 Addendum pós-PR #1329 — reclassificação da atomicidade candidate-local (2026-11-29)

**Baseline documental:** merge da PR #1329, `d58d28a548502b80237f8c6e6344fcf6f1b95d07`.
**Evidências de teste preservadas:**
- PR #1325, HEAD `e9312fec0049a9e14c116a8728909888e8f49a60`, merge `ff0407edc0c76171f52313863c7c16790a80c7b5`: matriz dos 13 mutadores com TransactionBook contendo irmão deliberadamente inválido.
- PR #1326, HEAD `d1bb472089a1bec89ccea83dabb82239c19ed6ca`, merge `bc6c00a2ef0e6d62938c72b54448428609d81840`: atomicidade de rejeições negativas nos 13 mutadores; CI #11570 / run `46296142381` SUCCESS.
- PR #1329: correção documental e consolidação da rastreabilidade, CI #11577 / run `46296880342` SUCCESS no SHA documental anterior à presente atualização; esta nova PR terá sua própria CI.

### Correção da classificação #9/#10/#17

A leitura conjunta das PRs #1325 e #1326 permite separar duas propriedades que a redação anterior misturava:

1. **Atomicidade de rejeição:** quando um mutador rejeita uma operação, o resultado deve preservar o TransactionBook de entrada.
2. **Preflight global:** se um livro contém uma transação irmã inválida, um mutador que poderia alterar uma transação-alvo válida deve rejeitar a operação ou pode operar localmente preservando a irmã inválida?

A PR #1326 cobre a primeira propriedade nos 13 mutadores: cada rejeição exercitada verifica código esperado, identidade do objeto retornado e igualdade integral do conteúdo. Para `recover()` sobre o livro S10 inválido, `test_recovery_rejects_invalid_book_without_mutation` já verifica `result.book is book`; como o TransactionBook é imutável, isso preserva o livro completo, não apenas os campos FAILED/progresso/COMMIT citados na descrição antiga.

A PR #1325 caracteriza separadamente a segunda propriedade em uma matriz dos 13 mutadores. Observa preflight global em `submit`, `reach_next_marker` e `recover`; os outros dez podem modificar a transação-alvo e preservar a transação irmã inválida. Essa é uma **OBSERVATION** do protótipo R3. Não prova, por si só, que R1 exige preflight global para todo mutador.

### Reclassificação

- **#9 — PASS:** atomicidade candidate-local das rejeições negativas exercitadas nos 13 mutadores.
- **#10 — PASS:** recovery inválido S10 preserva a identidade integral do livro; recovery fora de FAILED também tem igualdade integral exercitada.
- **#17 — PASS:** a matriz de rejeições negativas percorre os 13 mutadores e verifica identidade/igualdade integral.
- **Preflight global:** comportamento caracterizado nos 13 mutadores, mas **NEEDS FORMAL DISPOSITION** quanto à exigência normativa. Não deve ser contado como falha de atomicidade de rejeição.

Com isso, a matriz de 17 cenários tem cobertura candidate-local PASS para os discriminantes executados. A classificação PASS não significa exaustividade de todas as combinações/valores, prova formal, validação de hardware ou disposição normativa do preflight global.

### Resíduos ainda abertos

1. Disposição normativa de S8/S9, especialmente `failure` residual em estado não terminal e retenção do diagnóstico após recovery.
2. Disposição normativa sobre preflight global em mutadores com transação irmã inválida.
3. Revisão independente formal do pacote R4 no SHA exato; Codex não concluiu revisão devido limite de uso.
4. R4-010 / issue #1318: semântica de COMMIT e irreversibilidade ainda não deliberada.
5. R4-001: bloqueador de revisão independente permanece sem resolução.

**Issue #1311 continua OPEN/P1 até as disposições formais e revisão independente. R4 continua IN PROGRESS — NOT APPROVED; R5 continua BLOCKED. Nenhuma alteração em R1/R2, protótipos ou produção foi feita.**


---

## 11. Disposição formal autorizada — S8, S9 e preflight global (2026-11-30)

**Autorização:** usuário aprovou a disposição proposta para R4-011 em 2026-11-30. Esta autorização permite consolidar a semântica e implementar/testar somente o protótipo descartável R3. Não aprova R4/R5 e não autoriza código de produção.

### 11.1 S8 — CANCELLED sem resíduos de controle

Uma transação em `CANCELLED` não pode reter:
- `ready_marker`;
- `wait_source`.

Ambos representam uma fronteira/obrigação de controle ativa e são incompatíveis com o estado terminal cancelado. O validador compartilhado rejeita qualquer ocorrência. A operação `cancel()` limpa os dois campos antes de publicar o estado `CANCELLED`.

**Classificação:** FACT candidate-local, com testes regressivos existentes e teste de disposição em `test_r4_011_disposition_policy.py`.

### 11.2 S9 — diagnóstico histórico após recovery

O campo `failure` representa o último diagnóstico de falha conhecido, não o estado de lifecycle atual. Após `FAILED → IN_PROGRESS`:
- o estado passa a `IN_PROGRESS`;
- o contador de recovery incrementa;
- o diagnóstico anterior permanece como metadado histórico;
- sua presença não implica que a transação continue em `FAILED`.

Uma falha posterior pode registrar novo diagnóstico pelo caminho explícito de `fail()`. O estado de lifecycle é governado exclusivamente por `state`.

**Classificação:** decisão semântica candidate-local autorizada; coberta por `test_s9_recovered_failure_diagnostic_is_historical_metadata`. Não se altera R1 §7.4/§16.7 nem o modelo independente R2.

### 11.3 Escopo normativo de preflight

A política aprovada distingue validação global do livro e validação local da transação-alvo.

**Preflight global obrigatório** antes de produzir qualquer artefato ou transição:
1. `submit()`;
2. `reach_next_marker()`;
3. `recover()`;
4. `capture()` de snapshot P-D/P-E;
5. `restore()` de snapshot P-D/P-E.

Se qualquer transação do livro estiver estrutural ou semanticamente inválida, essas operações rejeitam sem publicar estado derivado, avançar progresso, alterar ledgers ou criar/publicar artefato.

**Validação local da transação-alvo** para:
- `start()`;
- `enter_waiting()`;
- `release_waiting()`;
- `sample_marker()`;
- `commit_effect()`;
- `consume_base_time()`;
- `consume_tw()`;
- `complete()`;
- `cancel()`;
- `fail()`.

Esses mutadores não são bloqueados apenas pela existência de uma transação irmã inválida. Devem validar a transação-alvo, rejeitar atomicamente quando ela própria for inválida e preservar integralmente os demais registros do livro. Não devem reparar, remover ou normalizar a transação irmã.

Essa distinção é uma disposição explícita para o protótipo R3; não é inferida somente da observação histórica da matriz de 13 mutadores.

### 11.4 Testes de regressão adicionados

- `test_s8_cancelled_transaction_cannot_retain_ready_or_wait_metadata`;
- `test_s9_recovered_failure_diagnostic_is_historical_metadata`;
- `test_capture_and_restore_validate_the_entire_book_for_pd_and_pe`;
- matriz `test_public_mutator_global_book_preflight_matrix` atualizada para refletir a política aprovada.

A matriz de atomicidade negativa dos 13 mutadores permanece separada e não é substituída pela política de preflight. A caracterização S10 e os testes P-D/P-E existentes permanecem obrigatórios.

### 11.5 Limites e estado do finding

- Candidate-local R3 somente.
- R1 v0.3.18 e R2 permanecem byte a byte inalterados.
- Nenhum código de produção CHRONOS/V2, CPU, bus, VDP, PSG, scheduler ou host foi alterado.
- Empates temporais sem relação causal explícita permanecem UNKNOWN; nenhuma precedência é derivada da ordem de inserção.
- CI aplicável Linux/Windows e revisão independente no SHA exato continuam obrigatórios.
- R4-011 permanece **P1 / OPEN** até CI, revisão independente e aceitação formal.
- R4 permanece **IN PROGRESS — NOT APPROVED**; R5 permanece **BLOCKED**.


---

## 12. Addendum — target-local mutator validation gap and correction (2026-11-30)

A source-level review of PR #1352 at HEAD `90d641ac680af452ad21654c4f969443c43842ab` found that §11.3's target-local policy was only partially implemented: the public-mutator matrix proved that valid targets could proceed while preserving an invalid sibling, but the ten target-local mutators did not validate the target's complete local invariants before mutation.

### Correction candidate

- Added `_validate_transaction(tx)`, reusing the existing transaction invariant validator against a one-record TransactionBook. This validates the target's complete local state without inspecting unrelated siblings.
- Added target validation before mutation/idempotent success in `start`, `enter_waiting`, `release_waiting`, `sample_marker`, `commit_effect`, `consume_base_time`, `consume_tw`, `complete`, `cancel` and `fail`.
- Invalid targets return `InvariantViolation` and the original immutable TransactionBook without mutation.
- The five global-preflight operations remain unchanged: `submit`, `reach_next_marker`, `recover`, snapshot `capture` and `restore`.
- Extended `test_r4_mutator_global_preflight.py` with an invalid-target/valid-book case for each of the ten target-local mutators. Every case asserts `InvariantViolation`, object identity of the returned book, and full equality.

### Limits and validation status

This is a candidate-local R3 correction only. It does not alter R1/R2 or production CHRONOS/V2 code. It does not establish physical SMS behavior.

The correction requires a fresh full applicable CI run on its new exact HEAD. Until that run completes and the implementation receives independent review, R4-011 remains P1/OPEN, R4 remains NOT APPROVED, and R5 remains BLOCKED.


### Follow-up test strengthening (2026-11-30)

The negative target-local matrix now includes a valid sibling alongside each malformed target. Every one of the ten operations must reject with `InvariantViolation`, return the exact original immutable book, and preserve the valid sibling unchanged. This complements the opposite direction already covered by the positive matrix (valid target with invalid sibling). The new test-only delta requires its own CI on the resulting exact HEAD.


### Addendum — novo mutador R4-010 sob a política target-local (2026-11-30)

A implementação R4-010 adicionou o mutador público `apply_irreversibility_boundary()` depois da matriz histórica dos 13 mutadores. Portanto, o candidato consolidado tem agora 14 mutadores públicos: os três preflight globais autorizados (`submit`, `reach_next_marker`, `recover`) e **11 target-local** (os dez originais mais `apply_irreversibility_boundary`).

A revisão do candidato encontrou que a nova operação ainda chamava `_validate_book()` globalmente. Isso contrariava a disposição R4-011. A implementação foi corrigida para localizar e validar apenas a transação-alvo com `_validate_transaction()`, usando `_find()`/`_store()` robustos e preservando irmãs inválidas.

Novos testes cobrem para a fronteira de irreversibilidade:
- alvo válido + irmã semanticamente inválida: operação executa e preserva a irmã;
- alvo inválido + irmã válida: `InvariantViolation`, livro original preservado;
- alvo válido + irmãs estruturalmente malformadas: operação executa sem exceção e preserva os objetos irmãos.

A matriz histórica dos 13 mutadores permanece evidência dos 13 métodos originais; a operação nova recebe cobertura própria. A CI do SHA consolidado deve validar os 14 em conjunto.


---

## 16. Disposição R4 vigente — reconciliação histórica (12/12/2026)

A disposição vigente é a registrada em `R4_INITIAL_FINDINGS_20261212.md`, seção 7: **R4-011 CLOSED WITH ACCEPTED LIMITATIONS para o protótipo descartável**. O status P1/OPEN presente nas seções históricas deste documento descreve o estado anterior à revisão de R4 e não deve ser lido como o status atual do gate.

Escopo exato da disposição:
- A política de preflight global e mutação target-local está aceita para P-D/P-E e para os métodos explicitamente cobertos pelos testes.
- O resultado não prova preflight universal de todos os mutadores, não cria uma regra física de hardware e não seleciona arquitetura de produção.
- O modelo permanece candidate-local; a integração com CPU Z80, barramento real, dispositivos e snapshot integral da máquina depende de R5.
- O histórico S10, os casos negativos e as limitações originais permanecem preservados; este addendum apenas atualiza a disposição do finding.

A evidência de validação é a suíte R3/R4 registrada em `R4_INITIAL_FINDINGS_20261212.md` e CI #48930902013. A disposição não promove R4: N02 permanece OPEN/HIGH, R4 BLOCKED/NOT APPROVED e R5 BLOCKED.
