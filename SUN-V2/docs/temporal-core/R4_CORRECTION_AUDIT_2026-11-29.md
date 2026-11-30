# R4 — auditoria corretiva e consolidação de evidências (29/11/2026)

**Status:** auditoria documental candidate-local; NÃO é aprovação de R4
**SHA de código auditado:** `90a631fe244e104adeeab3811b6bb36c3d2990ed`
**Baseline comparativa:** `c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8`
**Branch desta documentação:** `docs/r4-corrective-audit-20261129`
**Escopo:** R1 v0.3.18, referência R2, protótipo R3, testes/CI e findings R4-010/R4-011.
**Limite:** nenhuma alteração em R1/R2, nenhum código de produção e nenhuma decisão normativa é introduzida por este documento.

---

## 1. Resultado executivo

A auditoria do estado atual confirma:

1. `main` está em `90a631fe244e104adeeab3811b6bb36c3d2990ed`. O compare com `c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8` mostra exatamente um commit à frente, somente com a adição de `R4_INDEPENDENT_REVIEW_DOSSIER.md`.
2. O protótipo R3 atual contém os 13 mutadores públicos listados na seção 4. Os nomes alternativos fornecidos no escopo da tarefa não aparecem como funções públicas nem como aliases nesse módulo; a atribuição literal ao PDF Gemini não foi confirmada.
3. A PR #1326 comprova atomicidade candidate-local dos caminhos negativos exercitados nos 13 mutadores. Isso não comprova preflight global.
4. A PR #1325 caracteriza preflight global em apenas três mutadores: `submit`, `reach_next_marker` e `recover`. Nos outros dez, o mutador pode alterar a transação-alvo enquanto preserva uma irmã inválida.
5. R4-011/S10 foi corrigido no protótipo R3 pela PR #1322. A fronteira `pending.at_common == progress_common` permanece válida; somente `pending.at_common < progress_common` é rejeitada.
6. S8 e S9 têm caracterização explícita, mas não disposição normativa formal.
7. R4-010 recebeu disposição normativa explícita do responsável em 2026-11-29: alternativa C, separando aplicação do efeito (COMMIT) da irreversibilidade. O efeito aplicado permanece no ledger; a flag de irreversibilidade determina se ele fecha a janela de cancelamento. A implementação R3 ainda precisa ser alinhada e testada.
8. R2 permanece byte-a-byte inalterado em relação à baseline documental `c9dd091`; R1 conserva o conteúdo normativo v0.3.18 aprovado.
9. Não há revisão independente formal APPROVED vinculada ao SHA candidato.
10. A árvore recursiva SUN-V2 no SHA 90a631f contém 156 entradas, somente em docs/benchmarks/tests/verification e arquivos de governança; não há .rs, Cargo.toml, src/ ou native/ sob SUN-V2. Não há código de produção V2 nessa árvore. R4 continua IN PROGRESS — NOT APPROVED; R5 continua BLOCKED.

## 2. Baseline, proveniência e limites da auditoria Gemini

### 2.1 SHA efetivo

O histórico recente do GitHub identifica `90a631fe244e104adeeab3811b6bb36c3d2990ed` como HEAD de `main`.

Compare `c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8...90a631fe244e104adeeab3811b6bb36c3d2990ed`:

- Status: `ahead`
- `ahead_by=1`, `behind_by=0`
- Um arquivo alterado: adição de `SUN-V2/docs/temporal-core/R4_INDEPENDENT_REVIEW_DOSSIER.md`
- Nenhum arquivo R1, R2, R3 ou produção foi alterado nesse intervalo.

### 2.2 Relatório original do Gemini

O relatório original foi localizado na Library do usuário como **“Pronto audite tudo.pdf”**, com 13 páginas e data de 29/11/2026. Seu título é “REVISÃO TÉCNICA INDEPENDENTE — SUN V2 / CHRONOS — GATE R4”.

O relatório declara inspeção estática de SUN-main.zip (1.006 entradas; 17.216.943 bytes descompactados), SHA exato UNKNOWN por ausência de metadados .git, último SHA conhecido e25c29727acf14fab4ffefa55fd18f8eb6140c23, testes/benchmarks NOT RUN e ausência de acesso a GitHub Actions e runtime Python/Rust.

Uma segunda versão relacionada, “Crie essa resposta em um markdown.pdf”, tem 11 páginas e declara limitações ainda mais amplas: nenhum arquivo do repositório foi lido diretamente nem executado. Ela acrescenta R4-ENV-000 e R4-GOV-001, tratados na seção 14.

Consequências:
- O confronto integral do conteúdo disponível está na seção 14.
- O relatório original não inspecionou o SHA atual 90a631fe244e104adeeab3811b6bb36c3d2990ed.
- Os nomes alternativos de métodos citados no escopo do trabalho não aparecem explicitamente em nenhum dos dois PDFs localizados. Sua atribuição literal ao Gemini permanece UNKNOWN; a verificação objetiva no módulo R3 confirma que não são métodos públicos nem aliases.
- O relatório externo é uma revisão estática sem SHA exato e sem execução de testes; não satisfaz sozinho R4-001.

Referência de governança e confronto histórico: [issue #1311](https://github.com/leonardo201800478/SUN/issues/1311).

### 2.3 Matriz de confronto disponível

| Afirmação / tema atribuído ao relatório | Evidência atual no repositório | Divergência / classificação | Ação |
|---|---|---|---|
| Inventário alternativo de mutadores | Os nomes `arm_sample`, `sample_effect`, `arm_commit`, `suspend_wait`, `resolve_wait`, `retry`, `close`, `finalize` foram fornecidos no escopo desta tarefa; não aparecem como métodos públicos/aliases no módulo R3 e não foram localizados literalmente nos dois PDFs Gemini | FACT quanto ao módulo; atribuição dos nomes ao PDF Gemini UNKNOWN | Usar os 13 métodos públicos reais e não inventar equivalências |
| R4-011/S10 é um defeito de ledger/progresso | Reprodução histórica PR #1306; correção integrada pela PR #1322 e testes atuais | S10 estava confirmado na baseline histórica e foi corrigido no R3 atual | Manter evidência histórica e validar o SHA exato de submissão |
| COMMIT false deveria ser rejeitado ou permitir cancelamento | R1 §§7.3/16.7; R2/R3 aceitam false e bloqueiam cancelamento após commit aplicado | Ambiguidade normativa real; nenhuma alternativa aprovada | Manter R4-010 OPEN e solicitar disposição formal |
| Todos os mutadores precisam fazer preflight global | PR #1325 caracteriza apenas o comportamento atual; R1 não define preflight global do TransactionBook | OBSERVATION, não violação normativa demonstrada | Não converter caracterização em requisito |
| Atomicidade negativa não existe nos 13 mutadores | PR #1326 testa rejeições nos 13 e exige identidade/igualdade integral | A afirmação seria incompatível com a evidência candidate-local atual para os caminhos exercitados | Usar matriz rastreável; não declarar exaustividade |
| S8/S9 são violações inequívocas | PR #1324 caracteriza ambos; R1 não especifica diretamente os campos internos `ready_marker`, `wait_source` e a semântica de retenção do campo `failure` | FACT de comportamento; disposição normativa UNKNOWN | Manter R4-011 OPEN |
| Snapshot P-D/P-E não preserva prefixo/sufixo parcial | PR #1328 testa round-trip válido SAMPLE aplicado / COMMIT pendente | Cobertura candidate-local atual PASS para os campos explicitamente comparados | Não promover a snapshot integral SMS |
| Marcadores simultâneos têm precedência por inserção | PR #1324 aceita ambas as permutações dos descritores; o teste não prova ordem física | UNKNOWN; aceitação de ledger não é evidência de precedência | Não inferir ordem causal |

## 3. R1 e R2 — integridade dos oráculos

### 3.1 R1

O arquivo atual de R1 contém o status administrativo de aprovação e o registro formal da seção 21. Comparando o corpo normativo com o conteúdo aprovado identificado pelo SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, após excluir o cabeçalho administrativo de status e o apêndice de aprovação, o conteúdo normativo é idêntico.

- Versão normativa: v0.3.18.
- Estado: APROVADO.
- Nenhuma alteração semântica em R1 foi realizada nesta auditoria.

### 3.2 R2

Arquivo: `SUN-V2/verification/r2_reference/transaction_reference.py`.

- Blob SHA em `main`: `c3d535b9757f625d2911c2a240b071edb2079d42`.
- Blob SHA na baseline `c9dd091`: `c3d535b9757f625d2911c2a240b071edb2079d42`.
- Resultado: byte/blob idêntico entre a baseline e o HEAD auditado.

R2 e R3 continuam implementações separadas. R2 não importa R3 como oráculo. Nenhuma alteração em R2 é proposta.

## 4. Inventário real dos 13 mutadores públicos

Implementação: `SUN-V2/benchmarks/r3/r3_transaction_core.py`
Blob atual: `c6032a51e4d6c14340bc108bd16d66e8179ad064`

Teste: `SUN-V2/benchmarks/r3/test_r4_mutator_failure_atomicity.py`
Blob atual: `d214e44487985b4f12ff3a950dd6e61133ab4cac`

O helper `assert_rejected_unchanged()` verifica, em cada caminho negativo exercitado:

1. código de resultado esperado;
2. identidade do objeto: `result.book is before`;
3. igualdade integral: `result.book == before`.

| Mutador público | Implementação | Teste negativo individual | Cenário negativo exercitado | Identidade | Igualdade integral | CI |
|---|---|---|---|---|---|---|
| `submit` | `def submit` | `test_submit_rejections_preserve_book` | descritor com tempo inválido; reutilização de ID com descritor divergente | PASS | PASS | PASS #11570 |
| `start` | `def start` | `test_start_rejections_preserve_book` | identidade ausente; transição a partir de estado terminal | PASS | PASS | PASS #11570 |
| `enter_waiting` | `def enter_waiting` | `test_enter_waiting_rejections_preserve_book` | fonte WAIT inválida; estado diferente de IN_PROGRESS | PASS | PASS | PASS #11570 |
| `release_waiting` | `def release_waiting` | `test_release_waiting_rejections_preserve_book` | identidade ausente / estado ou fonte incompatível | PASS | PASS | PASS #11570 |
| `reach_next_marker` | `def reach_next_marker` | `test_reach_next_marker_rejections_preserve_book` | livro inválido, identidade ausente ou fronteira/estado inválido nos cenários exercitados | PASS | PASS | PASS #11570 |
| `sample_marker` | `def sample_marker` | `test_sample_marker_rejections_preserve_book` | marcador inexistente/tipo incorreto/valor inválido ou fronteira não alcançada | PASS | PASS | PASS #11570 |
| `commit_effect` | `def commit_effect` | `test_commit_effect_rejections_preserve_book` | marcador COMMIT inválido ou não alcançado | PASS | PASS | PASS #11570 |
| `consume_base_time` | `def consume_base_time` | `test_consume_base_time_rejections_preserve_book` | duração inválida, excesso de orçamento ou estado inválido | PASS | PASS | PASS #11570 |
| `consume_tw` | `def consume_tw` | `test_consume_tw_rejections_preserve_book` | identidade ausente, fonte inválida ou orçamento TW esgotado | PASS | PASS | PASS #11570 |
| `complete` | `def complete` | `test_complete_blocked_and_invalid_rejections_preserve_book` | conclusão bloqueada por trabalho pendente; identidade ausente | PASS | PASS | PASS #11570 |
| `cancel` | `def cancel` | `test_cancel_late_and_terminal_rejections_preserve_book` | cancelamento após commit irreversível; estado terminal | PASS | PASS | PASS #11570 |
| `fail` | `def fail` | `test_fail_invalid_and_terminal_rejections_preserve_book` | diagnóstico vazio, identidade ausente, transição terminal | PASS | PASS | PASS #11570 |
| `recover` | `def recover` | `test_recover_non_failed_rejection_preserves_book` | recovery fora de FAILED; identidade ausente | PASS | PASS | PASS #11570 |

### 4.1 CI e limite da cobertura

PR #1326:

- SHA de teste: `d1bb472089a1bec89ccea83dabb82239c19ed6ca`.
- CI #11570 / run `46296142381`: SUCCESS.
- R2 independente Linux: SUCCESS.
- R2 Python Windows: SUCCESS.
- R3 Linux: SUCCESS.
- R3 Windows: SUCCESS.
- Equivalência dos corpora canônico, replayável e W05 Linux/Windows: SUCCESS.
- Status obrigatório Rust quality and unit regression: SUCCESS.
- Jobs de runtime/hardware, VDP, PSG, YM2413, CPAL, Slint/WGPU, SDL3 e frame pacing: SKIPPED, não PASS.

A evidência cobre os caminhos negativos explicitamente exercitados. Não prova todas as combinações de argumentos/estados e não equivale a prova formal geral.

### 4.2 Helpers privados e relações de chamada

Inventário de funções top-level em r3_transaction_core.py (blob c6032a51e4d6c14340bc108bd16d66e8179ad064):

| Helper privado | Responsabilidade | Relação com mutadores |
|---|---|---|
| _exact | Aceita int/Fraction exatos; rejeita float e bool | Usado por _validate_spec, _validate_book, reach_next_marker e consumo de duração |
| _validate_spec | Valida tipo do descritor, identidade, payload, geração, tempos, budgets e coleção/ordem dos marcadores | Chamado por submit e por _validate_book |
| _validate_book | Valida TransactionBook, unicidade, descritores, ledgers, lifecycle, prefixo causal e monotonicidade | Chamado por submit, reach_next_marker, recover e capture/restore via r3_candidate_snapshots |
| _find | Busca transação pela identidade estável | Usado pelos mutadores que operam sobre transação existente |
| _store | Cria novo TransactionBook substituindo somente a transação-alvo | Caminhos positivos que alteram uma transação; preserva os demais registros |
| _result | Constrói TxResult imutável | Todos os mutadores e caminhos de rejeição |
| _completed_markers | União de IDs SAMPLE e COMMIT já aplicados | Usado por complete; a validação do livro constrói conjunto equivalente para invariantes |

Não há outros helpers top-level além desses e dos 13 mutadores. Tipos/classes auxiliares são TxState, TxCode, MarkerKind, TxMarker, TxSpec, Transaction, TransactionBook e TxResult.

A relação de preflight global é deliberadamente assimétrica:
- submit chama _validate_book antes de _validate_spec;
- reach_next_marker chama _validate_book antes de procurar/alcançar a fronteira;
- recover chama _validate_book antes da transição FAILED → IN_PROGRESS;
- capture/restore usam a validação do livro no módulo de snapshots;
- os outros dez mutadores fazem lookup e validações locais, sem _validate_book universal.

Essa assimetria é FACT de implementação; não é, por si só, requisito de R1.

### 4.3 Independência das fixtures e duplicação

Inspeção de test_r4_mutator_failure_atomicity.py:
- 13 métodos de teste distintos, um para cada mutador público; nenhum nome de teste duplicado.
- Não existe setUp compartilhado nem fixture global de TransactionBook.
- Cada método constrói seus próprios objetos Transaction/TransactionBook localmente.
- Alguns métodos agrupam mais de um caminho negativo dentro do mesmo teste (por exemplo submit, start, release_waiting, sample_marker, consume_tw, cancel e fail). Em alguns desses casos o segundo caminho reutiliza o mesmo livro após a primeira rejeição; o helper verifica identidade e igualdade integral após cada chamada, portanto o estado não foi alterado entre os cenários.
- Os testes não são 13 processos isolados nem uma prova combinatória completa; são 13 métodos separados com cenários negativos selecionados.
- Não foi identificada duplicação literal de métodos de teste. Há sobreposição intencional entre a atomicidade por mutador (#1326) e caracterizações específicas de invariantes (#1324/#1322), mas elas verificam propriedades diferentes.

**Limite importante:** a evidência de identidade é sobre o objeto TransactionBook retornado (result.book is before), além de igualdade integral (result.book == before). O helper não afirma identidade de cada objeto Transaction interno em todos os caminhos.

## 5. Preflight global — matriz independente da atomicidade

Teste: `test_public_mutator_global_book_preflight_matrix` em `test_r4_mutator_global_preflight.py`.
PR #1325: HEAD `e9312fec0049a9e14c116a8728909888e8f49a60`; CI #11568 / run `46294405510` SUCCESS.

Cenário: TransactionBook contém uma transação-alvo válida e uma transação irmã CANCELLED deliberadamente inválida, com `ready_marker` residual.

| Mutador | Resultado observado no alvo válido com irmã inválida | Preflight global observado | Exigência R1 |
|---|---|---|---|
| `submit` | InvalidInput; não admite novo pedido | Sim | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `start` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `enter_waiting` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `release_waiting` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `reach_next_marker` | InvariantViolation | Sim | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `sample_marker` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `commit_effect` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `consume_base_time` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `consume_tw` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `complete` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `cancel` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `fail` | OK; altera o alvo | Não | UNKNOWN / NEEDS FORMAL DISPOSITION |
| `recover` | InvariantViolation | Sim | UNKNOWN / NEEDS FORMAL DISPOSITION |

**Conclusão normativa:** R1 define comportamento de transações, identidade, ledgers, efeitos e retomada; não define explicitamente uma estrutura global chamada TransactionBook nem exige que todo mutador faça preflight de todas as transações irmãs antes de operar localmente. Portanto, não há base suficiente para classificar a ausência de preflight global nos dez mutadores como violação de R1.

Atomicidade de rejeição e preflight global são propriedades diferentes. A primeira tem evidência candidate-local PASS nos caminhos negativos exercitados dos 13 mutadores. A segunda permanece NEEDS FORMAL DISPOSITION.

## 6. R4-010 — COMMIT e irreversibilidade

**Issue:** [#1318](https://github.com/leonardo201800478/SUN/issues/1318)
**Estado:** P1 / OPEN.

### 6.1 Texto normativo relevante

R1 §7.3 define marcadores SAMPLE e COMMIT como registros monotônicos e exige que o cancelamento só seja permitido antes do primeiro efeito marcado como irreversível pelo contrato da operação. Também diz que SAMPLE só fecha a janela de cancelamento quando o contrato da operação classifica a amostragem como irreversível.

R1 §16.7 exige identidade e exactly-once para SAMPLE/COMMIT, retomada pelo primeiro marco não realizado, preservação de efeitos aplicados e proibição de rollback fictício após o primeiro efeito irreversível.

R1 não define nominalmente o campo Python `TxMarker.irreversible` nem afirma literalmente que todo marcador COMMIT é intrinsecamente irreversível.

### 6.2 Comportamento observado

`_validate_spec()` aceita COMMIT com `irreversible=False` e também com `True`. `commit_effect()` registra o efeito no ledger. `cancel()` verifica se `tx.committed` não está vazio, sem consultar a flag do marcador COMMIT. A flag é consultada para SAMPLE.

| Caso | R2/R3 observado | Classificação |
|---|---|---|
| COMMIT false antes da aplicação | descritor aceito; cancelamento antes de aplicar o efeito permanece permitido | FACT de implementação |
| COMMIT true antes da aplicação | descritor aceito; cancelamento antes de aplicar o efeito permanece permitido | FACT de implementação |
| COMMIT false após aplicação | cancel() retorna LateInput; ledger preservado | FACT de implementação |
| COMMIT true após aplicação | cancel() retorna LateInput; ledger preservado | FACT de implementação |
| SAMPLE false após aplicação | cancel() retorna OK no discriminante executado | FACT de implementação |
| SAMPLE true após aplicação | cancel() retorna LateInput; livro preservado | FACT de implementação |
| Retry do mesmo COMMIT | retorna OK sem adicionar o mesmo ID novamente | FACT de implementação |
| Retry do mesmo SAMPLE | retorna o valor previamente amostrado sem nova amostragem | FACT de implementação |
| Falha parcial/recovery | ledger aplicado é preservado; recovery é explícito e a retomada usa marcadores pendentes | FACT de implementação nos testes pertinentes |

Testes R3 originais em `SUN-V2/benchmarks/r3/test_r4_adversarial_characterization.py`:

- `test_commit_false_is_accepted_but_commit_effect_blocks_cancel`.
- `test_commit_true_blocks_cancel`.
- `test_sample_irreversible_flag_changes_cancel_result`.
- CI #11490 e #11491: R3 410/410 Linux e Windows; R2 independente e R2 Python Windows SUCCESS. Os jobs de runtime/hardware não aplicáveis foram SKIPPED.

Complemento diferencial PR #1313, arquivo `test_p_a_transactions.py`:

- Teste: `test_commit_irreversible_flag_does_not_change_cancel_after_commit`.
- SHA: `ca08ae3cec538a87d3a90d3fcdebaf20783e5106`.
- CI #46281476530: SUCCESS.
- R3: 411/411 Linux e Windows; R2: 256/256 Linux e Windows; corpora equivalentes; Rust quality/unit regression SUCCESS.
- Hardware/runtime e frame pacing: SKIPPED.

O cancelamento de COMMIT false/true antes da aplicação foi confirmado por inspeção do fluxo de `cancel()` (nenhum commit registrado e nenhuma amostra irreversível); não foi localizado um teste discriminante separado que isole esse instante pré-aplicação.

O diferencial R2/R3 não resolve a ambiguidade porque os dois modelos compartilham a mesma interpretação operacional.

### 6.3 Disposição normativa autorizada — alternativa C

**Decisão:** em 2026-11-29, o responsável pelo projeto autorizou explicitamente a alternativa **C — separar aplicação do efeito e irreversibilidade**. A decisão é registrada em [R4_010_DISPOSITION_2026-11-29.md](R4_010_DISPOSITION_2026-11-29.md).

A distinção normativa é:

1. **COMMIT aplicado** registra que o efeito identificado foi aplicado exatamente uma vez. O ledger de commits é monotônico e deve ser preservado em retry, falha, recuperação, cancelamento e snapshot/restore.
2. **Irreversibilidade** é uma propriedade explícita do contrato do efeito/operação. Não é inferida apenas da existência de um registro COMMIT.
3. Um COMMIT aplicado com `irreversible=true` cruza a fronteira de irreversibilidade e fecha a janela de cancelamento. Um cancelamento posterior é rejeitado como `LateInput`, sem mutar a transação ou o ledger.
4. Um COMMIT aplicado com `irreversible=false` não fecha, por si só, a janela. Se nenhum outro efeito irreversível tiver sido aplicado, o cancelamento pode encerrar o sufixo ainda pendente, preservando integralmente o prefixo de efeitos já aplicados e seus resultados.
5. Cancelamento não desfaz efeitos aplicados. Não existe rollback implícito, fictício ou por truncamento do ledger. Se uma operação exigir desfazer um efeito reversível, deverá declarar e executar uma compensação explícita, identificada e exatamente uma vez; a compensação também declara sua própria irreversibilidade.
6. A mesma distinção entre valor amostrado/aplicado e irreversibilidade permanece válida para SAMPLE: o resultado amostrado é preservado; a flag contratual determina se a amostragem fecha a janela de cancelamento.
7. A semântica de estado terminal, snapshot/restore e recovery deve preservar o prefixo aplicado e identificar o sufixo cancelado. Não se pode reexecutar nem apagar o prefixo ao recuperar ou restaurar.

**Fundamentação:** esta leitura aplica diretamente R1 §§7.3 e 16.7: cancelamento depende do primeiro efeito que o contrato da operação marca como irreversível; efeitos aplicados devem ser preservados e rollback fictício após a fronteira irreversível é proibido. A decisão não altera o texto aprovado de R1 v0.3.18.

**Limite de compatibilidade:** R2 permanece byte-a-byte inalterado e conserva seu comportamento anterior como referência histórica. Como R2 e R3 compartilhavam a interpretação operacional antiga, a comparação diferencial R2/R3 não será usada como oráculo normativo para este caso específico. A validação deverá incluir vetores independentes derivados desta disposição, sem modificar R2.

**Status do finding:** decisão normativa DISPÕE a ambiguidade, mas R4-010 permanece **OPEN — IMPLEMENTATION ALIGNMENT / TEST EVIDENCE PENDING** até que o protótipo descartável R3 e seus testes reflitam esta semântica, incluindo COMMIT false/true, prefixo preservado, cancelamento tardio, retry, falha/recovery e snapshot/restore. Nenhuma alteração de produção é autorizada.

### 6.4 Complemento de cobertura — PR #1333

A inspeção dos testes existentes mostrou que SAMPLE → COMMIT já era exercitado em `test_w08_full_sample_commit_wait_tw_and_completion_lifecycle`, incluindo retry do primeiro SAMPLE e do COMMIT. Não havia um teste discriminante explícito para COMMIT → SAMPLE.

A PR [#1333](https://github.com/leonardo201800478/SUN/pull/1333) acrescentou `test_commit_then_sample_order_is_supported_by_r2_and_r3`:
- COMMIT@1 (`irreversible=True`) antes de SAMPLE@2 (`irreversible=False`);
- comparação dos códigos e estado normalizado R2/R3 após cada operação;
- retry do COMMIT sem duplicação;
- retry do SAMPLE preservando o primeiro valor;
- conclusão com ambos os ledgers preservados.

A mesma PR acrescentou `test_current_models_allow_cancel_before_commit_application_for_both_flags`, que caracteriza o comportamento atual R2/R3 antes de aplicar COMMIT com flags false/true. O teste está explicitamente marcado como observação dos modelos; não decide se COMMIT false é um descritor normativamente válido.

**CI #11590 / run `46301762280`, SHA `069ff9e9004d7b90b48009ea735fe60bf0c4bb9f`:**
- R2 independente Linux: 256/256 PASS.
- R2 Python Windows: 256/256 PASS.
- R3 Linux: 444/444 PASS.
- R3 Windows: 444/444 PASS.
- Emissão P-A e W05, corpora canônico/replayável/W05 Linux/Windows byte-equivalent: PASS.
- Rust quality/unit regression: PASS.
- Jobs de runtime/hardware, VDP, PSG, YM2413, CPAL, Slint/WGPU, SDL3 e frame pacing: SKIPPED.

O teste adiciona cobertura da ordem COMMIT → SAMPLE nos protótipos e no oráculo independente, mas não altera a semântica de cancelamento após COMMIT aplicado. A disposição C foi autorizada posteriormente; R4-010 permanece OPEN até o alinhamento do R3 e a evidência discriminante especificada em 6.3.

## 7. R4-011 — lifecycle S8/S9 e resíduos normativos

**Issue:** [#1311](https://github.com/leonardo201800478/SUN/issues/1311)
**Estado:** P1 / OPEN.

### 7.1 S8 — CANCELLED com campos residuais

Testes PR #1324:

- `test_cancelled_with_residual_ready_marker_is_rejected`
- `test_cancelled_with_residual_wait_source_is_rejected`

A PR [#1334](https://github.com/leonardo201800478/SUN/pull/1334) acrescenta testes de capture/restore para os dois resíduos usando envelope canônico com checksum válido. CI #11591 / run `46301909196`, SHA `65827fb2cb417cdcc896f4f0fa53c2f07aa54928`: R2 independente Linux 256/256 PASS; R2 Python Windows 256/256 PASS; R3 Linux 444/444 PASS; R3 Windows 444/444 PASS; corpora canônico/replayável/W05 byte-identical PASS; Rust quality/unit regression PASS. Jobs de hardware/runtime SKIPPED. Isso amplia a evidência de snapshot candidate-local, mas não decide a exigência normativa de R1 para os campos internos.

O validador R3 rejeita CANCELLED com `ready_marker` ou `wait_source` residual. Isso é FACT de implementação/teste. Os dois testes chamam `_validate_book()` diretamente; não demonstram, por si sós, capture/restore público de um estado S8 forjado.

R1 §§7.2 e 7.4 definem CANCELLED como terminal e proíbem reativar a transação/generation. Não especificam nominalmente esses dois campos internos do protótipo nem dizem expressamente que devem ser zerados.

**Disposição:** manter a rejeição como invariante candidate-local coerente com a ausência de fronteira ativa/WAIT em estado terminal; a exigência normativa específica de limpar esses campos é UNKNOWN e precisa de confirmação formal.

### 7.2 S9 — diagnóstico de falha residual

Testes PR #1324:

- `test_nonterminal_failure_diagnostic_is_currently_accepted`
- `test_recovery_preserves_historical_failure_diagnostic`

O validador aceita `failure` residual em IN_PROGRESS e recovery FAILED → IN_PROGRESS preserva o diagnóstico. Isso é FACT de implementação/teste. O teste de aceitação chama `_validate_book()` diretamente; o teste de retenção executa `recover()` diretamente. Eles não estabelecem, por si sós, o comportamento de snapshot/restore para todas as combinações S9.

R1 §7.4 exige preservar erro/motivo em snapshot de Falha e recuperar explicitamente somente marcos pendentes. Não exige expressamente limpar o diagnóstico após recovery, nem define se o campo representa erro ativo ou histórico.

**Disposição:** a retenção histórica é defensável para auditoria e preservação de diagnóstico, mas o campo único `failure` tem semântica ambígua. É necessário decidir se ele significa “falha corrente” (que poderia ser limpo ao recuperar) ou “último diagnóstico” (que deve permanecer). Não alterar o protótipo até disposição formal.

## 8. Snapshots P-D/P-E, prefixo/sufixo e causalidade

PR #1328:

- SHA de teste: `8d557133413776f0ceb2706943b9a94e35ee1b71`.
- Merge: `9931ffc98dda79c3de27d2738adad91c80572980`.
- CI #11574 / run `46296490321`: SUCCESS.

Testes:

- `test_pd_valid_partial_ledger_round_trip_preserves_state`
- `test_pe_valid_partial_ledger_round_trip_preserves_state`
- `test_pending_commit_remains_executable_after_restore`

Evidência candidate-local:

| Campo | P-D | P-E |
|---|---|---|
| Identidade/geração | preservadas | preservadas |
| Progresso | 1 | 1 |
| Estado | IN_PROGRESS | IN_PROGRESS |
| Prefixo SAMPLE | aplicado e preservado | aplicado e preservado |
| Sufixo COMMIT | pendente | pendente |
| Cursor de entrada | 19 | 23 |
| Continuação após restore | COMMIT aplicado sem repetir SAMPLE | round-trip preserva o sufixo pendente; continuação não é reivindicada além do teste executado |

Limites: snapshot candidate-local dos modelos P-D/P-E; não é snapshot integral da máquina SMS, CPU, IRQ, VDP ou PSG.

### 8.1 S10 e monotonicidade

PR #1322:

- SHA de teste: `54075ed0973bcee3bac6e894947903412d2e18e9`.
- Merge: `666228445fd6751afb7e2c2080e896ae4de47b33`.
- CI #11560 / run `46291210349`: SUCCESS.
- R2 independente e R2 Python Windows: SUCCESS.
- R3 Linux e Windows: SUCCESS.
- Equivalência dos corpora canônico/replayável/W05: SUCCESS.
- Rust quality/unit regression: SUCCESS.
- Jobs de runtime/hardware e Rust workspace: SKIPPED.

**Proveniência/governança:** o `R4_CORRECTION_EXECUTION_PLAN.md` registra que correções R3 deveriam aguardar disposição formal independente. A PR #1322, porém, integrou a correção S10 enquanto R4-011 continuava OPEN. A issue #1311 registra o merge e a validação, mas não contém uma disposição formal anterior específica autorizando essa exceção. Isso não invalida tecnicamente a correção — ela implementa diretamente R1 §16.7.4 e não altera R1/R2 —, mas deixa uma lacuna de rastreabilidade de governança. Registrar explicitamente se a autoridade considerou a regra R1 suficiente para autorizar a correção candidate-local, ou se houve autorização separada fora do histórico GitHub. Não presumir nenhuma das duas hipóteses.

A correção R3:
- valida a ordem causal do ledger aplicado;
- rejeita o primeiro marco pendente quando `pending.at_common < progress_common`;
- valida o TransactionBook antes de recovery;
- impede regressão em `reach_next_marker()`;
- mantém `pending.at_common == progress_common` como fronteira válida.

Teste `test_equal_progress_boundary_is_valid` comprova a igualdade. Testes S10 também cobrem rejeição do ledger fora de ordem, recovery inválido, exactly-once, P-D/P-E e empate sem precedência inferida.

### 8.2 Marcadores simultâneos

PR #1324 inclui `test_equal_time_marker_ledger_accepts_both_descriptor_permutations`: ambas as permutações de ledger são aceitas.

Isso não prova que a ordem de execução dos efeitos simultâneos seja independente da ordem do descritor. O método `reach_next_marker()` seleciona o primeiro marcador pendente na sequência declarada do descritor. Sem uma relação causal explícita, não se deve promover essa seleção a precedência física.

**Estado:** UNKNOWN para a precedência de efeitos simultâneos sem relação causal declarada. A cobertura atual prova aceitação das permutações testadas, não causalidade física. Não adicionar ordenação elétrica ou microtiming por inferência.

## 9. CI — estados e limites por SHA

| Evidência | SHA exato de teste | Resultado aplicável | Limites |
|---|---|---|---|
| PR #1313 / R4-010 | `ca08ae3cec538a87d3a90d3fcdebaf20783e5106` | R3 Linux/Windows, R2 Linux/Windows, corpora e Rust quality PASS | Hardware/runtime SKIPPED |
| PR #1322 / S10 | `54075ed0973bcee3bac6e894947903412d2e18e9` | R2, R3 Linux/Windows, corpora e Rust quality PASS | Hardware/runtime e Rust workspace SKIPPED |
| PR #1325 / preflight | `e9312fec0049a9e14c116a8728909888e8f49a60` | R2, R3 Linux/Windows, corpora e Rust quality PASS | Caracterização, não requisito normativo |
| PR #1326 / atomicidade | `d1bb472089a1bec89ccea83dabb82239c19ed6ca` | R2, R3 Linux/Windows, corpora e Rust quality PASS | Caminhos negativos exercitados, não exaustividade |
| PR #1328 / snapshots | `8d557133413776f0ceb2706943b9a94e35ee1b71` | R2, R3 Linux/Windows, corpora e Rust quality PASS | Snapshot parcial candidate-local |
| PR #1331 / dossiê | `90a631fe244e104adeeab3811b6bb36c3d2990ed` | Documentation patch hygiene, impact classification e Rust quality PASS | R2/R3, Rust workspace e hardware/runtime SKIPPED |
| PR #1333 / COMMIT→SAMPLE, recovery e T-R4-010-DISC-01 | `57547ef5ed6b360556a6ec7c4a3a29303cd138e4` | CI #11606: R2 256/256 Linux/Windows; R3 446/446 Linux/Windows; corpora canônico/replayável/W05 equivalentes; Rust quality PASS | Runtime/hardware SKIPPED |
| PR #1335 / vetores residuais Gemini | `ac5927a3094e7bb5d201e673b315f0f819d740ca` | CI #11598: R2 256/256 Linux/Windows; R3 444/444 Linux/Windows; corpora equivalentes; Rust quality PASS | Hardware/runtime SKIPPED |
| PR #1332 / pacote documental | HEAD atual da PR (SHA deve ser resolvido diretamente no GitHub antes do merge) | CI #11607 PASS pertence ao SHA anterior `2ab3cdc7be301fb4550952e5b1528802cfe28a86`; não há run observado para o HEAD atual na última consulta | Latest SHA docs hygiene NOT RUN/NOT OBSERVED; R2/R3/corpora/runtime SKIPPED no run anterior |
| PR #1337 / sincronização de governança | `9216d0c80364f513b934bb39f2a2fea0c073114a` | CI #11603: Documentation patch hygiene PASS; Change impact classification PASS; Rust quality/unit regression PASS | R2/R3/corpora/runtime SKIPPED |
| PR #1334 / S8 capture/restore | `65827fb2cb417cdcc896f4f0fa53c2f07aa54928` | R2 256/256 Linux/Windows; R3 444/444 Linux/Windows; corpora canônico/replayável/W05 equivalentes; Rust quality PASS | Hardware/runtime SKIPPED |

**Regra de SHA:** os PASS de PRs anteriores pertencem aos SHAs de teste indicados. Não são transferidos como PASS para `90a631f`. No SHA atual `90a631f`, o workflow do dossiê executou checks documentais e o status obrigatório Rust quality; R2/R3 e hardware foram SKIPPED. O status agregado Rust não prova execução CHRONOS.

Nenhum teste local foi executado nesta auditoria via clone de repositório. Os resultados acima são estados de GitHub Actions verificados nos runs identificados.

## 10. Findings e disposições pendentes

| Finding | Estado após auditoria | Próxima ação |
|---|---|---|
| R4-001 — revisão independente formal | BLOCKER | Obter revisor independente que inspecione o SHA exato e publique review formal |
| R4-010 — COMMIT/irreversibilidade | P1 / OPEN | Responsável deve deliberar A/B/C; nenhuma alteração até autorização |
| R4-011 — S8/S9/preflight | P1 / OPEN | Responsável deve deliberar semântica dos campos residuais e preflight global |
| R4-012 — snapshot candidate-local | P2 / OPEN — issue #1336 | Deliberar formalmente se o limite candidate-local é suficiente para R4 ou se há critério adicional de integração; não ampliar para snapshot SMS integral por inferência |
| R4-GOV-001 — governança | PARTIAL: tree scan V2 sem código de produção PASS; sincronização de status documental em PR #1337 ainda não integrada | Revisar/merge PR #1337 após CI e revisão; revalidar no SHA final |
| S10 — ledger/progresso | Correção integrada no R3; evidência CI no SHA da PR #1322 | Manter regressões e revalidar no SHA candidato exato de submissão |
| Atomicidade negativa 13 mutadores | PASS candidate-local nos caminhos exercitados | Preservar escopo; não alegar exaustividade |
| Preflight global | OBSERVATION; NEEDS FORMAL DISPOSITION | Não converter em requisito sem decisão |
| P-D/P-E parcial válido | PASS candidate-local nos campos/casos testados | Não alegar snapshot integral |
| Simultaneidade sem causalidade | UNKNOWN | Não inferir precedência por posição/inserção |

## 11. Critérios para próxima rodada

1. O relatório original Gemini foi localizado e confrontado na seção 14; revisor independente deve refutar/confirmar as classificações contra o SHA final.
2. Registrar a disposição formal de R4-010 (A/B/C ou alternativa justificada).
3. Registrar a disposição formal de R4-011 para S8, S9 e preflight global.
4. Revisar as PRs de testes R3 já abertas (#1333, #1334, #1335) e a PR documental de sincronização (#1337); não alterar R1/R2.
5. Executar R2 Linux, R2 Python Windows, R3 Linux/Windows, corpora e quality no SHA exato candidato.
6. Distinguir SKIPPED/NOT RUN de PASS em cada job.
7. Solicitar revisão independente formal no SHA final.
8. Somente após aprovação explícita de R4 iniciar R5.

**Conclusão:** a evidência atual é significativamente mais completa do que a inspeção estática externa sem SHA e sem testes, mas ainda não permite aprovação R4. R4-010, R4-011 e R4-001 permanecem abertos/bloqueantes. Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.


## 14. Confronto integral com o relatório original do Gemini

### 14.1 Proveniência do artefato externo

O relatório original foi localizado na Library do usuário como **“Pronto audite tudo.pdf”**, PDF de 13 páginas, intitulado “REVISÃO TÉCNICA INDEPENDENTE — SUN V2 / CHRONOS — GATE R4”, datado de 29/11/2026.

O próprio relatório declara:
- artefato analisado: SUN-main.zip, 1.006 entradas e 17.216.943 bytes descompactados;
- SHA exato do ZIP: UNKNOWN, porque o arquivo não contém .git;
- último SHA conhecido nos documentos: e25c29727acf14fab4ffefa55fd18f8eb6140c23;
- testes e benchmarks: NOT RUN;
- ausência de acesso remoto ao GitHub Actions e de interpretador Python/Rust.

A Library também contém um segundo PDF, “Crie essa resposta em um markdown.pdf”, de 11 páginas, com uma versão relacionada do parecer. Ele declara que nenhum arquivo do repositório foi lido diretamente e acrescenta R4-ENV-000 e R4-GOV-001. Ambos os PDFs foram confrontados; o de 13 páginas é a fonte primária para os findings detalhados R4-010/R4-011/R4-012.

O relatório não declara ter inspecionado o SHA atual 90a631fe244e104adeeab3811b6bb36c3d2990ed. O compare real do GitHub confirma que e25c297...c9dd091 está 11 commits à frente (sem commits de divergência), e c9dd091...90a631f acrescenta apenas o dossiê R4 (#1331). Portanto, o pacote Gemini é anterior às correções/testes seguintes:

| Commit | PR | Mudança posterior à fotografia Gemini |
|---|---:|---|
| 645cf221b079b8c793f8dace6f0f22bd8ddef634 | #1319 | Plano de correção R4-010/R4-011 |
| 184404a1dcb5e9ab766a4e9c5004a0a21999b74e | #1321 | Status obrigatório de quality gate |
| 666228445fd6751afb7e2c2080e896ae4de47b33 | #1322 | Correção S10 no protótipo R3 |
| 00386ba250866176372ae473002d5a0b9e06700e | #1323 | Mapeamento de cobertura residual S10 |
| dba4f6758171d16f6fd50add766c4ce2121d4d60 | #1324 | Caracterização S8/S9, snapshots parciais e descritores simultâneos |
| ff0407edc0c76171f52313863c7c16790a80c7b5 | #1325 | Caracterização do preflight global dos 13 mutadores |
| bc6c00a2ef0e6d62938c72b54448428609d81840 | #1326 | Atomicidade das rejeições negativas dos 13 mutadores |
| 1ee7fe2a8556b1a7bd0405d98227aa794c528fa4 | #1327 | Consolidação documental da evidência de atomicidade |
| 9931ffc98dda79c3de27d2738adad91c80572980 | #1328 | Round-trip válido parcial P-D/P-E |
| d58d28a548502b80237f8c6e6344fcf6f1b95d07 | #1329 | Consolidação documental de snapshots/resíduos |
| c9dd0919be61b86607cdaa6d09e5bcf490f2aaa8 | #1330 | Reclassificação documental de atomicidade negativa e preflight |

O commit 90a631fe244e104adeeab3811b6bb36c3d2990ed (#1331) acrescenta o dossiê de revisão independente. Assim, S10 foi encontrado no estado anterior e corrigido depois; #1324–#1328 adicionaram caracterizações que não existiam no ZIP Gemini.

### 14.2 Matriz de confronto por finding

| Finding Gemini | Afirmação do relatório | Evidência atual no GitHub | Divergência / classificação | Ação |
|---|---|---|---|---|
| R4-ENV-000 — acesso do revisor | O segundo PDF declara que o ambiente Gemini não tinha acesso a GitHub, filesystem ou runtime | Nesta sessão, GitHub foi acessado e CI/arquivos foram inspecionados; o bloqueio era específico do ambiente Gemini | FACT sobre a limitação daquele revisor; não é blocker do projeto nem do ambiente atual | Não importar o blocker ambiental para o estado atual; registrar a limitação de proveniência do PDF |
| R4-001 — independência | A revisão preliminar interna não substitui revisão independente formal vinculada ao SHA final; o ZIP não tinha SHA | O Gemini declarou independência, mas não fixou SHA e não executou CI. O pacote atual ainda não tem parecer independente final aprovado no SHA candidato | CONFIRMADO como blocker de governança. O relatório Gemini é independente como autoria declarada, mas não satisfaz o requisito de SHA exato + evidência dinâmica | Solicitar revisão formal independente do SHA final, sem atribuir a esta auditoria a independência que ela não possui |
| R4-010 — COMMIT | R2/R3 aceitam COMMIT false, mas bloqueiam cancelamento após qualquer COMMIT | R1 §7.3 condiciona a barreira ao primeiro efeito marcado irreversível; não declara que todo COMMIT é intrinsecamente irreversível | FACT de implementação confirmado; a ambiguidade recebeu disposição C autorizada em 2026-11-29. R2 permanece intacto; R3 precisa alinhar-se à decisão | Atualizar apenas o protótipo descartável R3 e os testes independentes; manter R4-010 OPEN até validação |
| R4-011 — S10 | Estado SAMPLE@1 pendente + COMMIT@2 aplicado + progresso 2 é aceito em capture/restore/recover; retomada reduz progresso 2→1 | Reproduzido historicamente em PR #1306, SHA e92ee69...; corrigido candidate-localmente em PR #1322. _validate_book() agora valida ledger/prefixo e progresso; recover() valida o livro; reach_next_marker() impede regressão. CI #11560 passou no SHA da PR #1322 | Finding S10 CONFIRMADO na fotografia Gemini e CORRIGIDO no R3 atual. Não é evidência de hardware físico | Preservar regressões; R4-011 permanece OPEN apenas para disposições restantes e revisão formal, não por S10 ainda reproduzir |
| R4-012 — snapshot | P-D/P-E são snapshots candidate-local, não snapshot completo da máquina SMS; atomicidade/limites devem ser explicitados | O escopo de R3 e os documentos W09 já delimitam projeções/snapshots candidate-local. P-D/P-E parciais têm round-trip validado; S8 residual também tem capture/restore testado pela PR #1334 | FACT de limitação de escopo, não defeito de snapshot integral prometido. Não se pode alegar cobertura de VRAM/CRAM/Z80/PSG/YM2413 | Manter limite explícito no pacote R4; não ampliar escopo para snapshot SMS integral |
| R4-GOV-001 — consistência documental de gates | O segundo PDF pede verificar README, PROJECT_INSTRUCTIONS, ROADMAP e backlog no SHA fixado | A auditoria encontrou snapshots de governança desatualizados que ainda descreviam S10 como reproduzindo no R3. A varredura recursiva da árvore SUN-V2 no SHA 90a631f encontrou 156 entradas em docs/benchmarks/tests/verification, sem .rs, Cargo.toml, src/ ou native/: FACT, nenhum código de produção V2 sob SUN-V2 nesse SHA. A PR #1337 contém addenda nos quatro documentos principais para sincronizar o status; CI #11603 validou higiene documental, classificação de impacto e Rust quality no SHA da PR. A PR continua aberta; main ainda mantém os textos históricos até merge | PARTIAL: ausência de código de produção V2 sob SUN-V2 PASS; sincronização documental ainda não integrada | Integrar PR #1337 após revisão e confirmar novamente no SHA final |
| W05 | Benchmarks exercitam principalmente fechamento básico de watermark e não provam rajadas de cancelamento, gerações tardias e todas as operações | R3_FOLLOWUP_BACKLOG.md registra FUP-01 como PARCIAL; a matriz atual cobre operações comparáveis selecionadas, mantendo cenários não comparáveis e limites de benchmark | OBSERVATION válida sobre benchmark; não demonstra por si só violação de R1 nem invalida os testes diferenciais existentes | Preservar FUP-01/PARTIAL e delimitar métricas de benchmark; não declarar equivalência exaustiva |
| W03/W04 | Ordem de inserção em estruturas/iteradores pode criar precedência em empates sem aresta causal | FUP-02 registra cobertura diferencial para casos comparáveis e mantém W06 UNKNOWN/W07 UNKNOWN-BLOCKED. Teste de permutação de descritores R4 aceita ambas as permutações, mas não prova igualdade de execução física | Risco metodológico válido; não há evidência suficiente de precedência física nem prova de que todos os caminhos sejam invariantes à inserção | Manter UNKNOWN quando não houver relação causal declarada; não impor ordenação por conveniência |
| W08 | Bridge transacional usa fixtures abstratas, não integração end-to-end com barramento/WAIT físico SMS | FUP-03 e R3_FUP03_W08_BOUNDARY_AUDIT.md delimitam TransactionBook/ResourceLedger/bridge como modelos abstratos; integração física de barramento não foi demonstrada | FACT de limitação de escopo. Não é defeito do modelo candidate-local se o escopo declarado for respeitado | Não alegar validação de barramento físico; preservar como limitação |
| W09 | Snapshot/replay é projeção candidate-local, não serialização completa SMS | Projeções P-D/P-E e testes W09 cobrem estados de candidatos, não máquina integral | FACT de limitação de escopo, alinhada ao desenho R3 | Manter a distinção candidate-local vs. máquina SMS completa |
| W06/W07 | Fase/microtiming e precedência elétrica simultânea continuam sem evidência física | Documentação de discrepâncias e backlog continuam com W06 UNKNOWN e W07 UNKNOWN/BLOCKED | CONFIRMADO como incerteza aberta; não transformar em fato por inferência de software | Preservar UNKNOWN/BLOCKED e exigir evidência física antes de qualquer conclusão |
| PERF-01 | Benchmarks Python headless não provam 60 FPS Rust, frame pacing ou input-to-photon | Backlog/benchmark R3 documentam protótipos Python sintéticos e métricas não comparáveis ao runtime Rust/GUI | CONFIRMADO como limite metodológico | Não usar benchmarks R3 para aprovar performance de runtime; medir após implementação autorizada e integrada |

### 14.3 Correção do confronto de R4-010 com o texto literal de R1

A inspeção direta de R1 v0.3.18 mostra que §7.3:
- descreve SAMPLE e COMMIT como ledgers monotônicos independentes;
- define cancelamento antes do primeiro efeito que o contrato da operação marque como irreversível;
- afirma que SAMPLE só fecha a janela de cancelamento quando o contrato da operação o classifica como irreversível.

O texto não declara literalmente que todo COMMIT seja intrinsecamente irreversível, nem define o campo de implementação irreversible como um atributo normativo obrigatório de COMMIT.

Assim:
- FACT: o validador aceita COMMIT false;
- FACT: cancel() bloqueia após qualquer COMMIT aplicado;
- FACT: SAMPLE false e true têm resultados diferentes no cancelamento;
- UNKNOWN: se COMMIT false deve ser inválido, ou se deve permitir cancelamento apenas do sufixo ainda pendente preservando o efeito já aplicado.

A auditoria Gemini identificou corretamente a assimetria, mas sua classificação de “violação de R1 §7.3” precisa ser rebaixada para tensão normativa a deliberar, não violação já provada.

### 14.4 Teste discriminante adicional proposto pelo Gemini

O relatório propõe T-R4-010-DISC-01: SAMPLE@1 → COMMIT@2(irreversible=False) → SAMPLE@3, aplicar COMMIT@2 e chamar cancel() antes do SAMPLE@3.

A PR #1333 agora inclui um teste candidate-local com esse vetor, comparando R2 e R3 e verificando:
- o SAMPLE prefixo permanece no ledger;
- o COMMIT false permanece aplicado;
- o SAMPLE sufixo permanece pendente;
- o estado permanece IN_PROGRESS;
- o cancelamento atual retorna LateInput e não altera o livro.

Esse teste caracteriza o comportamento existente, não declara qual resultado é normativamente correto. CI #11596 / run 46303132690 concluiu SUCCESS no SHA anterior a706c9aef11437d43ff1f1fe3033a4a988c4a0c3: R2 independente Linux 256/256; R2 Python Windows 256/256; R3 Linux 445/445; R3 Windows 445/445; corpora canônico/replayável/W05 equivalentes entre plataformas; Rust quality/unit regression SUCCESS. Jobs de runtime/hardware SKIPPED. Posteriormente, a PR #1333 foi atualizada para o SHA 57547ef5ed6b360556a6ec7c4a3a29303cd138e4 e acrescentou test_commit_then_sample_partial_failure_recovers_exactly_once, cobrindo COMMIT-prefixo, falha, recovery, retry e SAMPLE-sufixo. CI #11606 / run 46303765007 concluiu SUCCESS no SHA 57547ef5ed6b360556a6ec7c4a3a29303cd138e4: R2 independente Linux 256/256; R2 Python Windows 256/256; R3 Linux 446/446; R3 Windows 446/446; corpora canônico/replayável/W05 equivalentes; Rust quality/unit regression SUCCESS. Jobs de runtime/hardware SKIPPED. Os PASS anteriores continuam vinculados aos seus SHAs.

### 14.5 Testes adicionais S10 propostos pelo Gemini

O relatório propõe também:
1. múltiplos marcos pendentes simultâneos em at_common == progress_common após recovery, com permutação de inserção;
2. capture() imediatamente após mutação corrompida em memória, antes de FAILED.

A evidência atual prova que ambas as permutações de descritor simultâneo são aceitas e que a fronteira de igualdade é válida. Não prova que a execução após recovery de múltiplos marcadores independentes seja invariável à permutação de inserção. Antes da PR #1335, também não havia teste dedicado exatamente ao momento “mutação corrompida em memória antes de FAILED”; esse vetor foi acrescentado como teste de capture P-D/P-E.

Os dois vetores foram acrescentados na PR #1335, SHA ac5927a3094e7bb5d201e673b315f0f819d740ca. CI #11598 / run 46303274995 concluiu SUCCESS: R2 independente Linux 256/256; R2 Python Windows 256/256; R3 Linux 444/444; R3 Windows 444/444; corpora canônico/replayável/W05 equivalentes; Rust quality/unit regression SUCCESS. Jobs de hardware/runtime SKIPPED. O vetor de permutação foi escrito como OBSERVATION do comportamento de seleção candidate-local, não como exigência de igualdade de ordem nem como precedência física. Não introduzir ordenação física ou requisito de canonicalização sem disposição formal.

### 14.6 Estado consolidado do relatório Gemini

- R4-001: permanece BLOCKER.
- R4-010: assimetria reproduzida; disposição normativa pendente.
- R4-011/S10: corrigido candidate-localmente no R3; restante de S8/S9/preflight aguarda disposição.
- R4-012: limitação de escopo candidate-local documentada, não falha de snapshot integral.
- R4-GOV-001: varredura recursiva de SUN-V2 sem código Rust/Cargo/src/native PASS no SHA 90a631f; status documental aguarda merge da PR #1337.
- W05: FUP-01 PARTIAL; benchmark limitado.
- W03/W04: FUP-02 com limites e UNKNOWN mantidos.
- W08: FUP-03 abstrato; sem integração física end-to-end.
- W09: FUP-04 candidate-local; não máquina SMS completa.
- W06/W07: UNKNOWN / BLOCKED.
- PERF-01: benchmarks sintéticos não demonstram performance do runtime Rust.

Nenhum item desta seção promove R4. A revisão do Gemini é uma fonte independente útil de perguntas, mas seu próprio relatório reconhece ausência de SHA e execução; não substitui a revisão formal final.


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

## Registro de validação do candidato R3 consolidado — CI #46341490676

**SHA validado:** `d9bb30520904c6fec32a428e2d2acd0fd0dabeaf`  
**Resultado:** SUCCESS — [GitHub Actions #46341490676](https://github.com/leonardo201800478/SUN/actions/runs/46341490676).

- R3: 482 testes PASS em Linux e 482 em Windows.
- P-A canonical/replayable corpus generation: 211 testes PASS em cada plataforma.
- W05 crosswalk: 7 testes PASS em cada plataforma.
- R2 independente Linux: 256 testes, 0 falhas, 0 erros, mutation_status PASS.
- R2 Python Windows: 256 testes, 0 falhas, 0 erros, mutation_status PASS.
- Canonical: 177 fixtures / 1.610 cuts; trace digest `fa81d7ad7a533fe88c2d17bdd8ccda77e960811297abaef5307381c880f2e32c`.
- Replayable: 30 fixtures / 143 operações/cuts; corpus digest `ed039c1985d1a0d1dee518a33bfcbbefd3713368e040e113f4b8d856c255e215`.
- W05: 87 fixtures / 116 cuts; trace digest `6ab6e5118e8aeaf74186d361b1bd4b75bc8c156cf014c5e9fc494acdbc66c3fb`.
- Job de equivalência confirmou byte-identidade Linux/Windows: canonical file SHA-256 `1aa9f5c40eccb0ca09fe77f071fd9dd40b53e489df0f07b6996668b3800d74df`; replayable `43ea38fe2478721cb068197699de40a8cb0195f759569c8ea8a06bd890a80a34`; W05 `314f04672c8f741cd24f8b659c66275d42d30b1c337a05b94a732aef9c50fcc4`.
- Change impact, documentation patch hygiene e Rust quality/unit-regression meta-gate: PASS.
- W06–W09 funcionais PASS. CPU-time Windows `SKIPPED_COARSE_RESOLUTION`; não há comparação de performance cross-platform.
- P-A/P-D/P-E são experimentos sintéticos candidate-local. Não validam hardware SMS, 60 FPS Rust, frame pacing ou input-to-photon.
- Rust workspace regression, Z80, SMS/VDP, PSG, YM2413, SDL3, CPAL, Slint/WGPU e scheduler/frame-pacing de hardware foram SKIPPED por path applicability. SKIPPED não é PASS.

Esta validação está vinculada exclusivamente ao SHA acima. Qualquer delta posterior, inclusive documental, requer CI própria no novo SHA. R4-001 continua BLOCKER; R4 NOT APPROVED; R5 BLOCKED.
