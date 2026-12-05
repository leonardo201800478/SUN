# R1 — auditoria de lacunas de snapshot, replay e admissão

**Data:** 2026-12-05
**Estado:** AUDITORIA DE LACUNAS ATUALIZADA — candidata R1 v0.3.20 em revisão / NÃO APROVADA
**Baseline histórica:** R1 v0.3.18, SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`
**Governança:** R0 APROVADO; R1 EM ELABORAÇÃO — NÃO APROVADO; R2–R5 NÃO APROVADOS.

## 1. Emendas incorporadas à candidata v0.3.20

### R1-AUD-006 — publicação de deadline no progresso do proprietário

- **Origem:** issue #1409 e PR #1408 (fechada sem merge; branch histórica).
- **Problema:** a exceção D=P_owner com microstep não definia claramente o progresso dos participantes não proprietários nem separava conjuntos de participantes por classe.
- **Correção no draft:** §3.4, §16.1 item 15, §16.5.14 e C06 distinguem `deadline_publish` de `deadline_cancel`. D deve ser estritamente maior que P_d de todo participante não proprietário; somente D=P_owner admite microstep explícito se W ausente ou W<D. D<=W permanece LateInput. Cancelamento continua usando A(E) completo da classe `deadline_cancel`.
- **Limite:** a regra é uma decisão lógica de contrato, não fase física. O código/testes R2 da PR #1408 não foram transplantados.
- **FACT — divergência adicional no oracle R2 histórico:** `publish_deadline()` valida que o conjunto de participantes esteja completo, mas compara D somente com o progresso convertido do proprietário e com W; não compara D com P_d dos participantes não proprietários. Assim, um estado com D=P_owner, microstep explícito e algum P_d não proprietário >=D pode ser aceito pelo oracle, embora R1 v0.3.19 §3.4/C06 exija D>P_d para todos os não proprietários.
- **FACT — limite dos testes R2:** o helper `machine()` em `test_deadlines.py` atribui o mesmo progresso a todos os participantes. Os testes de publicação não criam o caso discriminante em que o proprietário está em D e um não proprietário já avançou até/além de D.
- **Consequência:** a evidência histórica de R2 não demonstra conformidade com a nova regra de publicação. Após aprovação vigente de R1, R2-T06 deve incluir D<=P_d de não proprietário, inclusive D=P_owner com microstep, e exigir LateInput sem mutação. Não transplantar nem alterar o oracle antes de R1 aprovado.
- **Estado:** INCORPORADO AO RASCUNHO; requer revisão independente e aprovação R1.

### R1-AUD-007 — composição snapshot/replay e cursor

- **Origem:** issue #1439.
- **Problema:** snapshot model preserva `input_cursor`, enquanto replay model preserva accepted inputs/ordem/applied IDs; os testes históricos não demonstram composição atômica entre ambos.
- **Correção no draft:** §16.10 item 11 exige snapshot/replay como composição causal única, com ROM/hash, perfil, estado inicial, versão de contrato/modelo, sequência ordenada de inputs, digest, cursor e identidade de linha causal; o artefato pode conter ou referenciar log imutável/versionado, mas capture/restore são atômicos.
- **Estado:** REQUISITO NORMATIVO PROPOSTO; R2-T11/T12 ainda precisam de teste composto real. Issue permanece aberta.

### R1-AUD-008 — retry idempotente versus fork de restore

- **Origem:** issue #1435.
- **Problema:** duas restaurações idênticas do mesmo snapshot/ciclo podem produzir tokens indistinguíveis; o contrato não distinguia retry de fork independente.
- **Correção no draft:** §16.11.9 define `restore_operation_id`: mesma identidade + mesmo snapshot/linha pai é retry idempotente e retorna a mesma linha; identidade diferente cria `causal_line_id` distinto. Tokens, deadlines, transações, eventos e entradas são escopados à linha. Snapshot imutável pode ser reutilizado em forks.
- **Limite:** representação concreta do identificador permanece em aberto; não escolher UUID, contador global ou codec.
- **Estado:** REQUISITO NORMATIVO PROPOSTO; requer revisão e teste independente em R2.

### R1-AUD-009 — snapshot do ciclo WAIT/TW

- **Origem:** issue #1456.
- **Problema:** R2-T09 modela WAIT/TW, mas R2-T11 não preserva `WaitCycle` completo; `wait_source` textual é insuficiente.
- **Correção no draft:** §16.10 item 10 exige fonte separada (`automatic_tw`, `external_wait`, `fixture_wait`), orçamentos TW requeridos/consumidos, amostragens, estado, próximo ponto e token/progresso.
- **Estado:** REQUISITO R1 EXPLÍCITO; R2 snapshot model permanece incompleto e deve ser revalidado depois de R1.

### R1-AUD-010 — payloads de CPU/VDP/PSG e consistência de INT acknowledge

- **Origem:** issues #1460 e #1463.
- **Problema:** R2-T11 não cobre CPU/microsequência, VDP, PSG, estado integral de IRQ/EI delay/transições; combinações inalcançáveis de acknowledge INT podiam ser aceitas no snapshot model.
- **Correção no draft:** §16.10 item 9 exige payload tipado/versionado de cada componente no mesmo corte; item 12 exige preservar IFF/EI delay/transições/acknowledge e rejeitar combinações impossíveis. `UnsupportedSnapshot` permanece obrigatório quando presença/fronteira física é UNKNOWN.
- **Limite:** payloads R2 devem ser abstratos/versionados, sem importar código V1/V2 ou inventar estado físico.
- **Estado:** REQUISITO R1 PROPOSTO; R2-T11 permanece NÃO APROVADO até cobrir a composição e os estados negativos/positivos.

## 2. Decisões normativas fechadas na candidata v0.3.20 e gaps de validação R2

### R1-AUD-011 — atomicidade de `accept_batch()`

- **Origem:** issue #1451.
- **Observação:** o modelo R2 histórico admite prefixo do lote e pode retornar estado parcial se item posterior falhar.
- **Decisão do responsável (05/12/2026):** **LOTE ATÔMICO**. `accept_batch()` é uma única transação lógica; pré-valida o lote completo e publica tudo em uma transição. Qualquer falha rejeita o lote integral e preserva exatamente o `ReplayState` pré-lote. Prefixo durável foi descartado. Duplicidade intra-lote, sobreposição parcial de retry e descritor divergente são `InvalidInput` pré-mutação; retry idêntico integral é idempotente.
- **Registro normativo:** R1 v0.3.20 candidata, §16.11.10; R2-T12/T15 e C13 atualizados na PR #1567.
- **Estado:** DECISÃO NORMATIVA FECHADA; CI #47505680649 SUCCESS no SHA `518c3e7be8b91d63785c9fd2cd3bea1772a9c4b9`; revisão independente ainda pendente. A validação executável do oracle continua pendente em R2; não alterar o oracle antes da aprovação vigente de R1.


### R1-AUD-012 — semântica de `input_cursor` definida; composição ainda não validada no R2

- **Origem:** issue #1439; inspeção direta de `verification/r2_reference/snapshot_reference.py`, `replay_reference.py` e testes correspondentes.
- **FACT — R1 v0.3.19 §16.10.11:** exige que `input_cursor`, identidade do replay, digest e estado apontem para a mesma sequência e corte causal, mas não define se o cursor é quantidade de entradas aplicadas, índice zero-based da próxima entrada, sequência one-based da próxima entrada ou posição de leitura do log.
- **FACT — R2 snapshot:** `MachineState.input_cursor` é validado somente como inteiro não negativo. `test_replay_cursor_and_domain_residual_are_preserved` round-tripa o valor arbitrário 123 sem um log de replay associado nem verificação de correspondência.
- **FACT — R2 replay:** `ReplayState` mantém `accepted` com sequência one-based contígua e `applied_ids` como prefixo do log aceito; `advance_to` atualiza `applied_ids`, mas não mantém nem atualiza `input_cursor`.
- **OBSERVATION:** o teste de snapshot valida a persistência isolada do inteiro; os testes de replay validam separadamente aceitação/aplicação. Nenhum teste vincula cursor, accepted log, applied ledger, snapshot e restore.
- **Decisão normativa (R1 v0.3.20, §16.10.13):** `input_cursor` é a quantidade zero-based de entradas do log aceito já consumidas pelo replay e incorporadas ao estado no corte; as sequências do log são one-based e contíguas; `0 <= cursor <= accepted_count`; as entradas consumidas são exatamente o prefixo `1..cursor`; a próxima não consumida é `cursor+1`. A entrega causal é considerada consumida quando seu efeito está representado no estado composto, inclusive eventual transação pendente iniciada; aceitação/agendamento isolados não avançam o cursor. Cursor, ledger, identidade e digest devem corresponder ao mesmo corte.
- **Estado:** LACUNA NORMATIVA FECHADA NA CANDIDATA v0.3.20; R2-T11/T12/T15 ainda precisam validar intervalo, prefixo, log/digest, entradas pendentes e restore sem mutação.

### R1-AUD-013 — identidade de replay e linhagem de restore ausentes no artefato R2

- **Origem:** issue #1435 e issue #1439; inspeção direta de `SnapshotArtifact`, `capture()` e `restore()` no oracle R2.
- **FACT — R1 v0.3.19 §§16.10.11 e 16.11.9–10:** exige identidade de replay, `causal_line_id`, `restore_operation_id`, retry idempotente para mesma operação/snapshot/linha pai e fork distinto para nova operação.
- **FACT — R2 snapshot:** `SnapshotArtifact` contém somente perfil, versão do modelo e `MachineState`; não contém identidade/digest do replay, ROM/hash, estado inicial, `causal_line_id` nem `restore_operation_id`. A função `restore()` valida compatibilidade de perfil/versão e restaura o estado, mas não recebe identidade de operação nem linha causal pai.
- **FACT — R2 replay:** `ReplayState` não possui identidade de replay ou linha causal. O vínculo entre `accepted` e o snapshot inexiste.
- **OBSERVATION:** o oracle não consegue distinguir retry da mesma restauração de um fork independente, nem provar fencing de tokens entre linhas irmãs.
- **Lacuna:** R2-T11/T12 precisa modelar o envelope composto e as transições de identidade sem importar a implementação de produção.
- **Estado:** GAP DE VALIDAÇÃO R2-T11/T12. O contrato normativo de identidade do replay, `restore_operation_id` e `causal_line_id` está descrito em R1 §§16.10.11 e 16.11.9; o oracle R2 ainda precisa representar e testar esse envelope abstrato. Não escolher UUID, contador global, codec ou algoritmo de geração nesta auditoria.

### R1-AUD-014 — WORK_STATE contém status executivos contraditórios com o reset vigente

- **Origem:** comparação entre o início de `SUN-V2/WORK_STATE.md`, suas atualizações finais de 04/12/2026, `README.md` e `PROJECT_INSTRUCTIONS.md`.
- **FACT:** o resumo executivo inicial ainda declara R1 v0.3.18/R2 aprovados, R3/R4/R5 fechados e fatia vertical SMS autorizada sob R5.
- **FACT:** as seções mais recentes do próprio WORK_STATE, o README e PROJECT_INSTRUCTIONS declaram o reset vigente de 04/12/2026: somente R0 aprovado; R1 v0.3.19 em elaboração/não aprovado; R2–R5 não aprovados; produção bloqueada até novo R5.
- **OBSERVATION:** o documento operacional pode induzir continuidade sob uma autorização revogada, apesar de conter a informação correta em seções posteriores.
- **Correção documental proposta:** marcar explicitamente o cabeçalho/resumo inicial como snapshot histórico supersedido e apontar o estado vigente para README/PROJECT_INSTRUCTIONS/ROADMAP e a atualização final deste WORK_STATE; preservar o histórico sem apagá-lo.
- **Estado:** CORRIGIDO NESTA PR DOCUMENTAL; nenhuma decisão normativa ou código de produção alterado.

### R1-AUD-015 — falha parcial de lote sem teste discriminante dedicado

- **Origem:** issue #1451; inspeção de `verification/r2_reference/replay_reference.py::accept_batch()` e `verification/r2_reference/test_replay.py`.
- **FACT — implementação R2:** depois de ordenar o lote, `accept_batch()` chama `accept_input()` sequencialmente sobre um estado acumulado. Se um item posterior retornar código diferente de `OK`, a função retorna diretamente essa avaliação; portanto, o estado retornado pode conter o prefixo admitido antes da falha. Isso ocorre, por exemplo, quando um primeiro evento é válido e um evento posterior reutiliza sua identidade com descritor divergente, ou falha na admissão temporal.
- **FACT — testes R2:** `test_replay.py` cobre retry idêntico/divergente em chamadas individuais a `accept_input()` e cobre rejeições de lote por empate ambíguo antes do loop. Não contém teste que admita um primeiro item e force uma falha posterior dentro de `accept_batch()`, verificando o estado retornado, a sequência e a possibilidade de continuação.
- **OBSERVATION:** a cobertura atual confirma os casos de rejeição prévia e retry individual, mas não discrimina o comportamento observável do lote quando a falha acontece depois de uma admissão válida.
- **Lacuna de verificação:** após decisão normativa, R2-T12/T15 precisa de casos que provoquem falha após prefixo potencialmente admitido: identidade divergente intra-lote, entrada posterior LateInput e participante/conversão indisponível. Os asserts devem verificar estado exato, sequência, ledger e metadados de continuação quando aplicáveis. O teste deve também fixar o tratamento de descritor idêntico repetido no mesmo lote, distinguindo-o de retry em chamada posterior.
- **Estado:** GAP DE VALIDAÇÃO R2-T12/T15. A política normativa foi definida como lote atômico em R1 v0.3.20 §16.11.10; o oracle ainda precisa demonstrar os casos discriminantes. Não é mais uma decisão pendente de R1-EXIT-02.

### R1-AUD-016 — snapshot R2 perde a decomposição causal de WAIT/TW

- **Origem:** R1 v0.3.19 §§16.8 e 16.10.10; inspeção de `verification/r2_reference/wait_reference.py`, `snapshot_reference.py` e `test_snapshot.py`.
- **FACT — contrato R1 §16.10.10:** o snapshot MUST preservar separadamente a fonte (`automatic_tw`, `external_wait` ou `fixture_wait`), TWs automáticos requeridos/consumidos, TWs externos consumidos, amostragens observadas, estado WAITING/RUNNING, próximo ponto de amostragem e token/progresso da transação.
- **FACT — modelo auxiliar R2-T09:** `WaitCycle` contém `source`, orçamento e consumo de TW automático, TW externo consumido, amostras, estado, próximo ponto e `progress_token`. As 11 regressões exercitam as três origens, UNKNOWN, amostragem T2/TW e orçamento automático.
- **FACT — snapshot R2-T11:** `TransactionRecord` serializa apenas `wait_source: str | None`, `sampled` genérico, `progress_common` e `next_marker`. Não contém os contadores de TW, a fonte tipada, WAITING/RUNNING específico, o próximo ponto T2/TW nem o token do ciclo. `test_snapshot.py` não compõe um `WaitCycle` em `TransactionRecord` nem testa round-trip/restore entre T2, TWs repetidos e liberação.
- **OBSERVATION:** R2-T09 demonstra o ciclo WAIT isoladamente, mas R2-T11 não prova sua preservação no snapshot composto. Um restore não consegue reconstruir o próximo ponto de amostragem ou distinguir TW automático já consumido de TW externo consumido a partir do payload atual.
- **Consequência:** R2-T11/T15 precisa de payload tipado de WAIT/TW e casos de snapshot/restore em T2 pendente, WAIT ativo entre TWs, liberação com orçamento automático ainda pendente e UNKNOWN. Verificar que nenhum TW/amostragem seja repetido ou inventado.
- **Estado:** BLOQUEADOR DE R2-T11; lacuna de composição a resolver após aprovação de R1. Não alterar o oracle histórico antes disso.

### R1-AUD-017 — snapshot IRQ/NMI não preserva o estado normativo completo

- **Origem:** R1 v0.3.19 §§9, 16.9 e 16.10.12; inspeção de `verification/r2_reference/irq_reference.py`, `snapshot_reference.py` e `test_snapshot.py`.
- **FACT — contrato R1 §16.10.12:** o registro de IRQ/INT/NMI MUST preservar `IFF1/IFF2`, EI delay, transições futuras e já aplicadas com identidade, última fronteira de amostragem, borda NMI pendente, interrupção aceita, estado de acknowledge, vetor amostrado e ledger/commit de efeito por dispositivo.
- **FACT — modelo auxiliar R2-T10:** `IrqState` inclui `iff1` e `ei_delay`, transições e identidades aplicadas, `last_sample_common`, linha INT/NMI, borda pendente, aceitação, acknowledge, vetor e flag de commit. Não possui `iff2`.
- **FACT — snapshot R2-T11:** `InterruptRecord` contém níveis INT/NMI, borda NMI pendente, interrupção aceita, acknowledge ativo, vetor e metadados de efeito do dispositivo. Não contém `iff1`, `iff2`, EI delay, transições futuras/aplicadas ou suas identidades, nem última fronteira de amostragem. O payload de snapshot também não referencia/compoõe o `IrqState` de T10.
- **FACT — testes:** `test_irq.py` valida EI delay e algumas transições no modelo isolado; `test_snapshot.py` valida consistência de acknowledge/vetor/commit, mas não round-tripa os campos ausentes porque eles não existem no registro de snapshot.
- **OBSERVATION:** T10 e T11 são evidências separadas. O snapshot histórico não pode reconstruir o estado de interrupção completo exigido por R1, mesmo quando o modelo auxiliar T10 o conhece parcialmente.
- **Consequência:** R2-T11 precisa de um payload IRQ tipado que componha o estado completo, incluindo IFF1/IFF2 e EI delay, transições com identidade/ledger e fronteira observada. R2-T10 precisa definir/cobrir IFF2 e os efeitos de aceitação NMI no escopo do modelo; não inferir transições físicas ou microtiming além da evidência.
- **Estado:** BLOQUEADOR DE R2-T10/T11; lacuna de composição a resolver após aprovação de R1. Não alterar o oracle histórico antes disso.

## 3. Estado do modelo de referência R2

As issues #1435, #1439, #1451, #1456, #1460 e #1463 identificam lacunas reais no pacote R2 histórico:
- falta composição de snapshot + replay log/cursor/identidade;
- falta identidade de linha causal para retry/fork;
- falta snapshot completo de WAIT/TW;
- falta cobertura de payloads CPU/microsequência, VDP e PSG;
- falta consistência entre INT aceita, acknowledge ativo e vetor amostrado;
- a decisão normativa de `accept_batch()` foi fechada como lote atômico; falta revalidar o oracle R2 contra essa regra.

Essas lacunas não promovem R2. O pacote R2 existente permanece evidência histórica contra v0.3.18; deve ser revalidado contra R1 v0.3.20 somente após aprovação atual de R1. Não portar o código/testes de PRs históricas sem revisão do SHA e dos contratos.

## 4. Próximas ações

1. Executar revisão adversarial independente da candidata R1 v0.3.20 no SHA exato, cobrindo R1-EXIT-01/02/03, §§3–18 e matrizes C01–C16/R2.
2. Confirmar que a decisão atômica de `accept_batch()` (§16.11.10) e a semântica de `input_cursor` (§16.10.13) não deixam ambiguidades ou contradições com replay, restore e atomicidade de falha.
3. Revalidar no R2, somente após aprovação vigente de R1, a identidade do replay, retry/fork de restore e fencing de tokens entre linhas.
4. Revalidar adversarialmente a exceção de deadline publication e a separação `deadline_publish`/`deadline_cancel`, além dos payloads WAIT/TW/IRQ e gerações/metadados de deadlines em snapshot.
5. Confirmar rastreabilidade C06/C08/C09/C10/C11/C13 e R2-T06/T08/T09/T10/T11/T12/T15.
6. Aprovar R1 somente após revisão independente sem blockers e aprovação explícita do responsável; manter R2–R5 bloqueados até suas próprias passagens.

## 5. Limites

- Nenhum código de produção CHRONOS/V2, CPU, VDP, PSG, mixer, CPAL ou host.
- Nenhuma alteração de implementação R2 antes de R1 vigente aprovado.
- Nenhum comportamento físico inferido de Ares/MAME/Gearsystem ou do próprio modelo R2.
- CI PASS de documentação não aprova R1/R2; SKIPPED não é PASS.


### R1-AUD-018 — snapshot R2 não representa histórico de gerações de deadline

- **Origem:** R1 v0.3.19 §§5, 16.10.2 e 16.10.6; comparação de `snapshot_reference.py` com `deadline_reference.py` e respectivos testes.
- **FACT — modelo de deadlines R2:** `DeadlineBook` admite múltiplas gerações para a mesma identidade, desde que o par (identity, generation) seja único e gerações antigas não permaneçam em estados ativos. O teste `test_identity_generation_must_increase_after_terminal_generation` cria a geração 1 cancelada e depois publica a geração 2.
- **FACT — modelo de snapshot R2:** `_validate_state()` em `snapshot_reference.py` mantém `deadline_ids` e rejeita qualquer segunda entrada com a mesma `identity`, independentemente da geração ou do estado terminal. Portanto, um estado válido no modelo de deadlines (geração antiga terminal + geração nova ativa) não pode ser capturado pelo modelo de snapshot.
- **FACT — cobertura:** `test_every_deadline_lifecycle_state_round_trips` round-tripa cada estado isoladamente com uma única geração; não cobre substituição/cancelamento de uma geração seguido da publicação de outra e snapshot do conjunto combinado.
- **OBSERVATION:** há divergência de capacidade representacional entre os modelos T06 e T11. O snapshot pode preservar a geração atualmente ativa, mas o oráculo não demonstra como o histórico terminal/tombstone e o fencing da geração anterior sobrevivem ao corte e ao restore.
- **Lacuna a resolver:** esclarecer se o snapshot deve preservar todas as gerações terminais ainda relevantes ou se a geração vigente, por si só, é suficiente para rejeitar tokens antigos. Se a segunda alternativa for normativa, R2-T11 precisa demonstrar explicitamente que restore da geração 2 rejeita claim/cancel/dispatch da geração 1 sem reativá-la; se a primeira for necessária, o modelo deve permitir múltiplos registros por identidade e validar unicidade por (identity, generation), mantendo a regra de que gerações antigas não podem permanecer ativas.
- **Consequência:** R2-T11/T06 não demonstra composição de substituição de deadline com snapshot/restore e fencing de geração obsoleta. Revalidar somente após aprovação de R1; não alterar o oracle histórico antes disso.
- **Estado:** GAP DE COMPOSIÇÃO / DECISÃO DE REPRESENTAÇÃO DO ORÁCULO PENDENTE; não é afirmação de defeito físico nem autorização para implementação.


### R1-AUD-019 — snapshot de deadline omite proprietário e metadados de causalidade

- **Origem:** R1 v0.3.19 §§5, 6, 16.10.2 e 16.10.6; comparação entre `deadline_reference.py::Deadline` e `snapshot_reference.py::DeadlineRecord`.
- **FACT — registro de deadline R2:** `Deadline` contém `owner`, `identity`, `generation`, `at_common`, `effect_id`, `commutative`, `phase_order`, `phase_evidence`, `microstep` e `status`.
- **FACT — registro de snapshot R2:** `DeadlineRecord` contém somente `identity`, `generation`, `at_common`, `state`, ledger de efeitos comprometidos/pendentes e erro. Não preserva proprietário, classe/identidade do efeito pendente como descritor completo, comutatividade, evidência/ordem de fase nem microstep.
- **FACT — teste:** `test_every_deadline_lifecycle_state_round_trips` verifica round-trip do `DeadlineRecord` isolado, mas não compõe um `Deadline` real com seus metadados de propriedade/ordenação e não demonstra que o dispatcher após restore preserva o mesmo proprietário e a mesma relação causal.
- **OBSERVATION:** T06 e T11 usam modelos com capacidade representacional diferente. Mesmo que o instante, geração e ledger sejam restaurados, o snapshot não contém dados suficientes para reconstruir integralmente o deadline que o modelo T06 arbitra. A perda de `microstep`/fase pode alterar a ordem lógica; a perda de `owner` rompe a propriedade semântica do evento.
- **Consequência:** R2-T11 não demonstra restauração de deadlines com semântica de propriedade e causalidade intacta. Após aprovação de R1, adicionar composição e round-trip do registro T06 completo em estados Scheduled/Claimed/Dispatched/Failed, incluindo metadados de fase/microstep e fencing da geração; ou documentar formalmente quais metadados são derivados sem ambiguidade de outro payload versionado. Não alterar o oracle histórico antes da aprovação de R1.
- **Estado:** GAP DE COMPOSIÇÃO DO SNAPSHOT; nenhuma escolha de codec/representação ou implementação de produção é autorizada.
