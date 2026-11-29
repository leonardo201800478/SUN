# CHRONOS R4 — pacote para revisão independente

**Finalidade:** fornecer a um revisor independente o escopo, os artefatos e as perguntas discriminantes da revisão adversarial R4. Este pacote não é uma aprovação e não substitui o parecer do revisor.

## 1. Alvo imutável da revisão

- **Repositório:** `leonardo201800478/SUN`
- **Branch de referência:** `main`
- **Commit exato a revisar:** `d0281a1368b87ea3b603db1049908b7ad3355206`
- **Estado do gate:** R4 IN PROGRESS — NOT APPROVED
- **R3:** READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED
- **R5:** BLOCKED
- **Auditoria preliminar:** [R4_ADVERSARIAL_REVIEW.md](R4_ADVERSARIAL_REVIEW.md)
- **Backlog:** [R3_FOLLOWUP_BACKLOG.md](R3_FOLLOWUP_BACKLOG.md)
- **Contratos normativos:** [R1_TEMPORAL_CONTRACTS.md](R1_TEMPORAL_CONTRACTS.md)
- **Modelo independente:** [R2_REFERENCE_MODEL.md](R2_REFERENCE_MODEL.md), testes e closeout R2
- **Fechamento R3:** [R3_CLOSEOUT.md](R3_CLOSEOUT.md), matrizes W05/W03-W04/W08/W09, protótipos e CI #46217265563

O revisor deve trabalhar sobre o commit exato acima. Esse alvo inclui a correção candidate-local R4-011 integrada pela PR #1303 e a sincronização documental pela PR #1304. Se `main` avançar antes do início, registrar o novo SHA e confirmar que o diff posterior é documental e não altera os objetos técnicos revisados. Não emitir aprovação para SHA diferente do efetivamente inspecionado.

## 2. Independência e método

A revisão preliminar foi feita pelo mesmo agente que preparou parte do pacote R3. Ela é auto-revisão e **não** satisfaz FUP-06/R4-001.

O revisor independente deve:
1. Ler R1, R2 e R3 diretamente, sem aceitar este pacote como substituto das fontes.
2. Tentar falsificar as conclusões e reproduzir os casos discriminantes.
3. Distinguir requisito normativo, propriedade do modelo, comportamento do protótipo e evidência física.
4. Não alterar R2 para fazer o candidato passar; divergências devem ser registradas e submetidas a decisão normativa.
5. Preservar W06 UNKNOWN, W07 UNKNOWN/BLOCKED e todos os limites PARTIAL/NOT COMPARABLE.
6. Registrar findings com severidade, arquivo/linha, reprodução, impacto, recomendação e SHA exato.
7. Emitir review formal no GitHub para o SHA revisado: APPROVED, COMMENTED ou REQUEST_CHANGES. Comentário sem review formal não fecha R4-001.

## 3. Findings prioritários para refutação

### R4-010 — semântica de COMMIT e irreversibilidade (P1)

**Arquivos:**
- `SUN-V2/benchmarks/r3/r3_transaction_core.py`
- `SUN-V2/verification/r2_reference/transaction_reference.py`
- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`, §7.3

**Evidência executada na baseline e mantida no alvo:**
- `TxMarker` possui o campo `irreversible`; `_validate_spec()` aceita `MarkerKind.COMMIT` com `irreversible=False`.
- O teste discriminante confirma que COMMIT false é aceito, mas `commit_effect()` seguido de `cancel()` retorna `LateInput` e preserva o livro sem mutação.
- COMMIT true também bloqueia cancelamento. SAMPLE false permite cancelamento após a amostragem; SAMPLE true retorna `LateInput`.
- R2 e P-A também bloqueiam cancelamento após qualquer commit registrado; a flag é consultada para amostras, não para o ledger de commits. O diferencial R2/R3 não revela essa semântica compartilhada.
- CI #11490 executou os testes em Linux e Windows (410/410 por plataforma); CI #11491 repetiu a suíte no HEAD final do pacote, também SUCCESS.

**Perguntas ao revisor:**
1. O tipo `COMMIT` é, por definição, sempre irreversível no contrato R1 §7.3?
2. Se sim, `COMMIT + irreversible=false` deve ser rejeitado como descritor inválido?
3. Se não, qual semântica permite essa combinação sem representar rollback fictício e como o cancelamento deve tratá-la?
4. O atributo `irreversible` deve ser restrito a SAMPLE, generalizado a efeitos, ou removido/renomeado do modelo?
5. Quais casos de teste distinguem COMMIT irreversível, SAMPLE irreversível, SAMPLE observacional e cancelamento antes/depois do primeiro efeito irreversível?

**Limite:** R1 §7.3 não define nominalmente o campo Python `TxMarker.irreversible` nem esclarece se todo COMMIT é implicitamente irreversível. A semântica permanece UNKNOWN; não alterar R2 nem promover o comportamento candidato por inferência.

### R4-011 — invariantes semânticas do TransactionBook no snapshot/restore (P1)

**Arquivos:**
- `SUN-V2/benchmarks/r3/r3_transaction_core.py`, `_validate_book()`
- `SUN-V2/benchmarks/r3/r3_candidate_snapshots.py`, `_validate_candidate()`, `capture()`, `_decode_artifact()`, `restore()`
- `SUN-V2/benchmarks/r3/test_r3_candidate_snapshots.py`
- `SUN-V2/benchmarks/r3/test_r4_adversarial_characterization.py`
- R1 §§7.2–7.4, 16.7, 16.8 e 16.10

**Finding da baseline, corrigido no protótipo R3 pela PR #1303:** `_validate_book()` agora valida as relações cruzadas de WAITING, READY, FAILED, COMPLETED, CREATED e CANCELLED antes de capture/restore. A suíte negativa verifica:
- WAITING sem `wait_source` é rejeitado;
- READY sem `ready_marker` ou apontando para marcador já concluído é rejeitado;
- FAILED sem diagnóstico é rejeitado;
- COMPLETED com marcadores/duração/TW pendentes é rejeitado;
- CANCELLED com efeito irreversível e CREATED com progresso/efeitos prematuros são rejeitados.

**Perguntas ao revisor:**
1. Quais invariantes cruzadas são exigidas diretamente por R1 e quais são decisões internas do protótipo?
2. O restore deve rejeitar atomicamente cada combinação impossível de estado/ledger?
3. Como representar falha seguida de recuperação explícita, preservando o erro histórico sem confundir o estado atual?
4. Como validar que READY aponta para o próximo marcador ainda não realizado?
5. Quais testes negativos cobrem estados forjados com checksum SHA-256 recalculado?
6. O conjunto de validações é suficiente para capture e restore, sem confundir integridade de bytes com validade semântica?

**Evidência:** CI #11490 e #11491 SUCCESS; R3 410/410 Linux e 410/410 Windows; R2 independente e R2 Python Windows SUCCESS; corpora canônico/replayável/W05 byte-idênticos. Para cada estado inválido, `capture()` retorna `INVALID_INPUT`; um envelope canônico forjado com SHA-256 recalculado é rejeitado por `restore()` como incompatível, preservando o estado ativo e deixando `restored_state` ausente. A correção permanece candidate-local; não prova snapshot integral SMS nem equivalência completa com R2.

**Limite:** snapshot W09 é candidate-local, não snapshot de máquina SMS. Não exigir que este protótipo serialize CPU/IRQ/VDP/PSG que não fazem parte dos estados P-D/P-E.

## 4. Matriz de revisão restante

| Área | Pergunta adversarial mínima | Limite que deve ser preservado |
|---|---|---|
| W05 | Cancelamento, admissão, watermark, microsteps, gerações e operações sem contraparte estão cobertos? | Benchmark mede somente basic `close_watermark`; não declarar equivalência W05 integral |
| W03/W04 | P-E preserva dependências, participantes, horizontes e relações comutativas sem depender da ordem de inserção? | Comparação apenas para cenários efetivamente pareados |
| W08 | Retry, WAIT, sample/commit, falha parcial, recovery e bridge preservam identidade e exactly-once? | `IncomparableRecovery`; orçamento abstrato; bridge não é barramento SMS end-to-end |
| W09 | Capture/restore/replay preservam cortes, cursor, ledgers e falhas atomicamente? | Candidate-local; `cross_candidate_comparable=false`; não é snapshot completo de máquina |
| W06/W07 | Alguma conclusão tenta preencher lacunas físicas sem evidência? | W06 UNKNOWN; W07 UNKNOWN/BLOCKED |
| Performance | Os benchmarks comparam apenas saídas equivalentes e cargas idênticas? | Python sintético; Windows CPU-time SKIPPED; não prova Rust ou 60 FPS |
| R2 | O oráculo continua independente, imutável e protegido contra alterações oportunistas? | Não modificar R2 silenciosamente |

## 5. Critério de parecer

O parecer independente deve declarar explicitamente:
- SHA exato revisado e identidade do revisor;
- arquivos, contratos e testes inspecionados;
- findings confirmados, rejeitados ou reformulados com justificativa;
- casos reproduzidos e resultados;
- limitações que permanecem UNKNOWN/PARTIAL/NOT COMPARABLE;
- recomendação final: APPROVE R4, REQUEST CHANGES ou BLOCKED, com razões.

R4 só pode ser fechado após a revisão independente formal, tratamento dos blockers e registro de decisão para cada finding P1. R5 continua bloqueado até closeout R4 aprovado. Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.


## 6. Vetores de reprodução adversarial e resultados observados

Os casos T1–T5 e S1–S4/S5–S7 foram executados nos protótipos descartáveis R3 pela CI #11490/#11491 em Linux e Windows; S5–S7 são cobertos por um único teste COMPLETED combinado. S8/S9 receberam testes adicionais pela PR #1306: CI #46233738063 SUCCESS no SHA `325e12833d3575bb53746557e97de24a22942a92`, R3 413/413 Linux e Windows, com os três casos S8/S9 aprovados nas duas plataformas. Esses resultados são observações candidate-local, não decisão normativa nem evidência física. O código R2 permaneceu imutável.

### 6.1 R4-010 — COMMIT, flag `irreversible` e cancelamento

Use os módulos `r3_transaction_core.py` e `verification/r2_reference/transaction_reference.py`.

| Caso | Descritor/estado | Pergunta discriminante |
|---|---|---|
| T1 | `COMMIT + irreversible=False`, antes do marco | O descritor é aceito? Se sim, qual semântica foi atribuída à flag? |
| T2 | T1; alcançar o marco, executar `commit_effect` e depois `cancel` | O cancelamento é bloqueado apesar da flag falsa? O efeito é considerado irreversível pelo contrato ou apenas pelo nome da operação? |
| T3 | `SAMPLE + irreversible=False`; amostrar e cancelar | A amostragem é observacional ou constitui efeito irreversível neste perfil? |
| T4 | `SAMPLE + irreversible=True`; amostrar e cancelar | O cancelamento é bloqueado após o primeiro SAMPLE marcado irreversível? |
| T5 | `COMMIT + irreversible=True`; commit e cancelamento | Controle positivo para o caminho de commit irreversível. |

**Registro obrigatório:** resultado de validação, estado antes/depois, código de retorno do cancelamento, efeito/ledger preservado e diferença R2/R3. Não basta o diferencial passar: R2 e R3 podem compartilhar a mesma interpretação. O parecer deve decidir explicitamente se COMMIT aplicado é sempre irreversível para fins de cancelamento ou se existe COMMIT reversível com semântica normativa própria. A nota [R4_010_COMMIT_SEMANTICS_DECISION.md](R4_010_COMMIT_SEMANTICS_DECISION.md) apresenta opções A/B/C; a Opção A é recomendada como INFERENCE, não como decisão já aprovada.

### 6.2 R4-011 — coerência cruzada de estado e ledgers

Construa um `TransactionBook` válido e derive variantes imutáveis com `dataclasses.replace`. S1–S9 têm execução de CI em caminhos públicos de `capture()` e `restore()`; o revisor deve reproduzir independentemente e classificar quais invariantes são normativas e quais são candidate-local. Faça também validação direta para separar rejeição na captura de rejeição no restore.

| Caso | Mutação isolada | Invariante a verificar |
|---|---|---|
| S1 | `state=WAITING, wait_source=None` | WAITING exige fonte identificada e preservada. |
| S2 | `state=READY, ready_marker=None` | READY exige fronteira atual identificada. |
| S3 | `state=READY, ready_marker` apontando para marcador já concluído ou não sendo o próximo pendente | READY deve apontar para o próximo marco ainda não realizado. |
| S4 | `state=FAILED, failure=None` | FAILED preserva diagnóstico de falha. |
| S5 | `state=COMPLETED` com marcador pendente | COMPLETED exige todos os marcadores realizados. |
| S6 | **COBERTO JUNTO COM S5** — `base_consumed < duration_base` | COMPLETED exige duração base integral. |
| S7 | **COBERTO JUNTO COM S5** — TW automático/externo abaixo do orçamento | COMPLETED exige ambos os orçamentos satisfeitos. |
| S8 | **CI PASS #46233738063** — `state=CANCELLED` com `ready_marker` ou `wait_source` residual | Capture/restore rejeitam atomicamente no P-D candidate-local. R1 não prescreve nominalmente a limpeza desses campos; classificar como invariante de representação/UNKNOWN até revisão. |
| S9 | **CI PASS #46233738063** — estado não terminal com `failure` residual após recovery explícito | Recovery FAILED→IN_PROGRESS preserva failure histórico, committed prefix e contador; capture/restore preservam o estado. Não apagar diagnóstico histórico. |

**Atomicidade do restore:** para cada artefato inválido, confirme que o estado ativo permanece byte/valor-equivalente, `restored_state` permanece ausente e nenhum replay parcial é aplicado. Um digest recalculado não deve transformar um estado semanticamente inválido em válido.

**Classificação:** separar invariantes diretamente exigidos por R1 §§7.2–7.4 dos invariantes adicionais de representação do protótipo. Se R1 não determinar uma condição, registrar como decisão de modelo/UNKNOWN, não como violação normativa.

### 6.3 Resultados observados e classificação

**R4-010 — CI #11490/#11491:**
- T1: COMMIT false é aceito pelo descritor — FACT.
- T2: após `commit_effect`, `cancel` retorna `LateInput`; o livro/ledger não é mutado — FACT.
- T3: SAMPLE false é amostrado e o cancelamento retorna OK — FACT.
- T4: SAMPLE true é amostrado e o cancelamento retorna `LateInput`, sem mutação — FACT.
- T5: COMMIT true é comprometido e o cancelamento retorna `LateInput`, sem mutação — FACT.
- R2 e P-A também bloqueiam cancelamento após qualquer commit registrado. A flag é consultada para amostras, mas não para commits — FACT de implementação compartilhada.
- Interpretação normativa sobre COMMIT false e alcance da flag — UNKNOWN; permanece R4-010/P1 OPEN.

**R4-011 — CI #11490/#11491 e CI adicional #46233738063:**
- S1–S4 e S5–S7 (um único caso COMPLETED combinado) foram executados como testes negativos. Capture rejeita os estados incoerentes; restore rejeita payload canônico com SHA-256 recalculado e preserva o estado ativo — FACT de implementação/teste.
- S8a/S8b: CANCELLED com ready frontier residual ou WAIT source residual é rejeitado em capture e restore sem mutação parcial — FACT candidate-local no P-D.
- S9: recovery explícito de FAILED para IN_PROGRESS preserva o diagnóstico histórico, o commit já aplicado e o contador de recovery; capture/restore preserva esse estado — FACT candidate-local.
- CI #46233738063 executou R3 413/413 em Linux e Windows; os três testes adicionais passaram em ambas as plataformas. R2 independente 256/256 e R2 Python Windows 256/256; os demais resultados estão no run.
- A correspondência normativa de S8 e a ausência de falsos positivos permanecem sujeitas à revisão independente. S9 tem suporte direto em R1 §7.2 para recuperação explícita e preservação do ledger parcial.

**Reprodutibilidade:** CI #11490 SUCCESS no SHA `74773e797dc066c6eaaca11d78800aca7930c5d5`; CI #11491 SUCCESS no SHA `191581e1fd2d217112d509134d7a69bb7ea948bd`. PR #1303 integrou a correção no merge `a637c0b6c7fb7af3be14b8155f845abdbb52421f`; PR #1304 sincronizou a documentação no merge `d0281a1368b87ea3b603db1049908b7ad3355206`.

O parecer independente ainda deve registrar SHA efetivamente revisado, comandos/testes reproduzidos, resultados, mutações, limitações e classificação FACT/OBSERVATION/INFERENCE/UNKNOWN.


## 7. Suplemento adversarial — R4-012 / W09 canonicalização racional

Este suplemento amplia a revisão sem alterar o alvo técnico imutável da seção 1. O revisor deve tratar R4-012 como artefato candidate-local suplementar e registrar separadamente o SHA revisado de cada objeto.

**Artefato técnico suplementar:**
- PR: https://github.com/leonardo201800478/SUN/pull/1309
- Branch: `research/r4-012-canonical-snapshot-encoding`
- SHA exato testado: `a6e8a30bce666c132b74c14226cafc861e1e7faa`
- Teste: `SUN-V2/benchmarks/r3/test_r4_012_canonical_snapshot_encoding.py`
- Nota: `SUN-V2/docs/temporal-core/R4_012_CANONICAL_SNAPSHOT_ENCODING.md`
- CI #46235656852: SUCCESS no SHA acima; R3 isolado Linux/Windows, P-A/P-D/P-E benchmark emitters, equivalência de corpora, R2 independente, R2 Python Windows, documentação e Rust quality/unit regression passaram. Hardware/runtime e workspace foram SKIPPED, não PASS.

**Finding candidato:** o encoder produz `Fraction` reduzida, mas o decoder aceita pares equivalentes não reduzidos, por exemplo `[2,4]`, desde que o JSON permaneça canônico e o SHA-256 seja recalculado. A caracterização observa aceitação por P-D e P-E, em `restore()` e `replay_from_snapshot()`, e bytes diferentes entre o payload aceito e a reserialização canônica do estado restaurado.

**Perguntas discriminantes ao revisor:**
1. O formato W09 candidate-local promete canonicalização única do estado tipado, ou apenas canonicalização sintática do JSON?
2. A aceitação de `[2,4]` quando o encoder emite `[1,2]` viola alguma garantia documentada do formato? Identificar a fonte exata; não inferir requisito de R1.
3. O comportamento pode produzir divergência observável de estado, cursor, replay ou determinismo, ou limita-se a múltiplas codificações do mesmo valor racional?
4. A severidade P2 é adequada? Justificar impacto, pré-condições e mitigação.
5. A correção mais robusta é rejeitar pares não reduzidos ou reserializar o estado tipado e exigir igualdade byte a byte? Considerar todos os tipos compostos e atomicidade.
6. O finding continua válido em P-D/P-E e nos dois pontos de entrada no SHA informado? Reproduzir sem modificar R1/R2 ou o protótipo durante a revisão.

**Classificação e limites atuais:**
- FACT: decoder aceita numerador/denominador inteiros e denominador positivo, construindo `Fraction` normalizada.
- OBSERVATION: teste reproduz aceitação do payload alternativo com digest recalculado e igualdade semântica do estado.
- INFERENCE: se W09 exigir uma única representação por estado, a aceitação viola a canonicalização do artefato.
- UNKNOWN: R1 não prescreve o formato JSON candidate-local; não declarar violação normativa, física, de autenticação ou de integridade SHA-256.
- Disposição: R4-012 P2/OPEN, aguardando refutação/revisão independente.

**Registro exigido:** SHA do artefato R3 efetivamente reproduzido, candidato, método de mutação, caminho de entrada, digest, comparação de bytes, estado/cursor antes e depois, resultado e classificação FACT/OBSERVATION/INFERENCE/UNKNOWN. Não alterar R1/R2 para resolver a ambiguidade.


## 8. Suplemento adversarial — R4-011 / S10 ordem do ledger e progresso

Este suplemento adiciona um caso técnico posterior ao alvo de revisão base. Não substitui nem altera os SHAs anteriores; o revisor deve registrar o alvo suplementar separadamente.

**Artefato técnico suplementar:**
- PR: https://github.com/leonardo201800478/SUN/pull/1306
- Branch: `research/r4-010-011-s8-s9-discriminants`
- SHA exato testado: `b26484f5ac613d6789c5209b384f61ad3c11af48`
- Teste: `SUN-V2/benchmarks/r3/test_r4_s8_s9_discriminants.py::test_s10_characterizes_out_of_order_commit_ledger_regressing_progress_after_restore`
- CI #46279648294: SUCCESS; R3 415/415 Linux e 415/415 Windows; R2 independente e R2 Python Windows SUCCESS; Rust quality/unit regression SUCCESS. Hardware/runtime/workspace SKIPPED.

**Comportamento reproduzido:**
1. O descritor declara SAMPLE@1 seguido de COMMIT@2.
2. O artefato FAILED contém COMMIT@2 no ledger committed e SAMPLE@1 pendente.
3. Capture e restore P-D aceitam o estado.
4. Recovery explícito retorna a transação a IN_PROGRESS.
5. `reach_next_marker()` aceita alcançar SAMPLE@1 com progresso anterior em 2 e reduz `progress_common` para 1.

**Contrato normativo aplicável — FACT:** R1 §16.7.4 determina que retomada começa no primeiro marco ainda não realizado e não pode repetir nem omitir marcos/efeitos; §16.7.7 exige preservar exatamente os efeitos comprometidos e pendentes. O estado restaurado S10 viola a sequência ordenada declarada.

**Classificação atual:**
- FACT: o validador candidate-local não exige que o conjunto aplicado seja um prefixo da sequência ordenada de marcadores.
- OBSERVATION: CI #46279648294 reproduz aceitação do artefato, recovery e regressão de progresso 2→1 em Linux/Windows.
- INFERENCE: a ausência de validação do prefixo e de guarda `pending_marker.at_common >= progress_common` permite que um snapshot inválido viole R1 §16.7.4.
- Severidade: extensão P1 de R4-011.
- Disposição: OPEN; nenhuma correção foi aplicada ao protótipo durante R4.

**Perguntas ao revisor:**
1. A validação do ledger deve exigir que SAMPLE/COMMIT aplicados formem prefixo da sequência declarada, considerando que a retomada normativa começa no primeiro marco pendente?
2. A restauração deve rejeitar estado em que o primeiro marco pendente tenha instante anterior ao progresso salvo?
3. Há algum estado válido de operação que permita SAMPLE@1 permanecer pendente depois de COMMIT@2 ter sido aplicado? Se sim, identificar o trecho de R1 que o autoriza.
4. A correção deve ser validada em capture, restore e transição de recovery, preservando atomicidade e ledger?
5. A mesma validação deve ser exercitada no caminho P-E, dado que TransactionBook é compartilhado?

Não modificar R1/R2 nem aplicar correção ao protótipo antes da disposição do gate. Não promover a evidência candidate-local para alegação física SMS.


## 9. Suplemento de evidência — R4-010 COMMIT flag

**Artefato:** PR [#1313](https://github.com/leonardo201800478/SUN/pull/1313)  
**SHA:** `ca08ae3cec538a87d3a90d3fcdebaf20783e5106`  
**Teste:** `test_commit_irreversible_flag_does_not_change_cancel_after_commit`  
**CI #46281476530:** SUCCESS; R3 411/411 Linux e Windows; R2 independente 256/256 Linux; R2 Python Windows 256/256; corpus replayável/W05 Linux/Windows equivalence SUCCESS; Rust quality/unit regression SUCCESS. Hardware/runtime SKIPPED.

O teste compara COMMIT com `irreversible=False` e `True`. Depois de aplicar o COMMIT, ambos os modelos retornam `LateInput` no cancelamento, preservam o livro e mantêm o ledger committed. A flag não altera a cancelabilidade do COMMIT aplicado.

**Classificação:** OBSERVATION do comportamento R2/P-A; Opção A permanece INFERENCE candidata. R1 §16.7.5 trata do primeiro efeito irreversível, mas não define o campo Python nem declara literalmente que todo COMMIT é intrinsecamente irreversível. O revisor deve decidir se a Opção A é a interpretação normativa correta ou se R1 precisa de outra formulação. Nenhuma alteração foi feita em R1/R2/protótipos.

## 10. Suplemento de evidência — subclasses numéricas P-A/R2

**Artefato:** PR [#1312](https://github.com/leonardo201800478/SUN/pull/1312)  
**SHA:** `3b370f8dd7dcf33ad7f67d1160916e5d5381eaa2`  
**Teste:** `test_r4_pa_numeric_subclass_discriminants.py`  
**CI #46281206904:** SUCCESS; R3 414/414 Linux/Windows; R2 independente 256/256 Linux; R2 Python Windows 256/256; corpus replayável/W05 Linux/Windows equivalence SUCCESS; Rust quality/unit regression SUCCESS. Hardware/runtime SKIPPED.

P-A microsteps exige tipo exato `int`/`Fraction`; R2 microstep aceita subclasses via `isinstance` (com exclusão de bool). Os dois lados aceitam os tipos builtin e divergem somente para subclasses de int/Fraction.

**Classificação:** OBSERVATION de divergência de representação Python, P2/triagem. R1 não especifica subclasses Python como parte do domínio de entrada; não há violação normativa demonstrada. A revisão deve decidir se o limite de entrada dos modelos Python é estrito ou polimórfico. R2 permanece imutável.
