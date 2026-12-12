# R4-N02 — matriz de fronteiras COMMIT/irreversibilidade

**Estado:** OPEN — HIGH; deve ser resolvido antes da aprovação de R5.
**Base:** R1 v0.3.22, R2 v0.3.22, R3 transaction core no snapshot main `1c87a6595d30a834fa50a9d0f086a66ec5ca0905`.
**Natureza:** revisão semântica de protótipos descartáveis; nenhuma decisão de produção.

## 1. Termos que não podem ser confundidos

- **COMMIT marker:** fronteira em que um efeito de write/acknowledge é aplicado exatamente uma vez e registrado no ledger.
- **Irreversibility boundary:** instante definido pelo contrato da operação a partir do qual o cancelamento não pode mais ser aceito sem violar o efeito já irreversível.
- **A(E):** fronteira global de admissão da entrada/cancelamento, calculada a partir de W (se existir) e do progresso convertido de todos os domínios participantes. Não é a fronteira de irreversibilidade da operação.
- **C:** timestamp da solicitação de cancelamento. A regra global de R1 exige C>A(E); C<=A(E) é LateInput antes de mutação. Separadamente, a operação só admite cancelamento antes do primeiro efeito que seu contrato marcou irreversível.

O cálculo global de A(E) exige conjunto completo e conversões válidas; conjunto incompleto resulta Blocked, conversão inválida resulta IndeterminateCausalOrder. Não usar máximo parcial.

## 2. Evidência atual

### R1 v0.3.22

- §7.3 separa SAMPLE, COMMIT e classificação de irreversibilidade pelo contrato da operação.
- §7.5 mapeia o commit de write ao limite WR de desativação e exige associar o aceite interno do destino ao perfil/dispositivo.
- §16.7 exige aplicação exatamente uma vez e preservação dos efeitos já aplicados.
- §16.12 define A(E) e a admissão global de entradas/cancelamentos.

R1 não estabelece que todo COMMIT seja automaticamente irreversível, nem que toda fronteira de irreversibilidade tenha de ser estritamente posterior ao COMMIT. Essa relação deve ser definida pelo contrato da operação e sustentada pela evidência do perfil.

### R2 e P-A

- R2 `transaction_reference.py::cancel()` rejeita quando existe qualquer COMMIT no ledger.
- P-A `p_a_transactions.py::cancel()` segue a mesma regra.
- O teste R2 `test_cancel_after_irreversible_commit_is_late_without_rollback` espera LateInput após COMMIT.

Essa é uma interpretação conservadora de COMMIT como irreversível; não representa o caso de COMMIT reversível até uma fronteira posterior.

### P-D/P-E compartilhado

- `r3_transaction_core.py::_validate_spec()` exige boundary.at_common > target_effect.at_common; igualdade é InvalidInput.
- Um COMMIT pode ser registrado sem boundary aplicada; cancelamento antes da fronteira posterior preserva o prefixo COMMIT e cancela apenas o sufixo.
- Uma boundary pendente no frontier atual faz `cancel()` retornar Blocked até a resolução; após aplicar a boundary, cancelamento retorna LateInput.
- `cancel()` é local ao TransactionBook e não calcula A(E) com todos os participantes; não usar o protótipo como validação da regra global de admissão.

Testes discriminantes existentes em `test_r4_010_explicit_boundaries.py`:
- `test_applied_effect_remains_cancellable_before_boundary`
- `test_boundary_is_separate_exact_ledger_and_blocks_cancel`
- `test_boundary_descriptor_must_be_strictly_after_target_effect`
- `test_cancel_at_unresolved_boundary_instant_is_blocked_until_resolution`
- `test_marker_at_boundary_instant_remains_reachable_before_boundary_apply`
- `test_snapshot_roundtrip_preserves_pending_boundary_at_exact_progress`

Execução local no snapshot R3: 20/20 testes passaram. Isso comprova o comportamento atual do candidato, não sua conformidade final com todo perfil SMS.

## 3. Matriz de casos discriminantes

| Caso | Contrato da operação | Resultado esperado | Situação do candidato atual |
|---|---|---|---|
| A. COMMIT reversível, sem boundary irreversível | Efeito aplicado, mas ainda cancelável pelo contrato | Cancelar depois do COMMIT preserva o efeito aplicado e cancela somente o sufixo | P-D/P-E suportam; R2/P-A não representam esse caso |
| B. COMMIT e irreversibilidade coincidentes | Efeito torna-se irreversível no próprio instante do COMMIT | COMMIT e boundary devem ser co-atômicos; não pode existir estado observável entre ambos; cancelamento após a fronteira é LateInput | **Não representável:** o validador rejeita boundary.at == effect.at |
| C. Boundary posterior | Efeito é reversível no COMMIT; torna-se irreversível em instante posterior declarado | Cancelamento antes da boundary preserva prefixo; após a boundary, LateInput | P-D/P-E suportam; boundary pendente no frontier atual exige resolução explícita |
| D. SAMPLE reversível | Amostragem não encerra a janela de cancelamento | Cancelamento pode prosseguir enquanto não houver outro efeito irreversível | Deve depender do contrato; R1 permite |
| E. SAMPLE irreversível | Contrato marca a amostragem como irreversível | Boundary coincide com o ponto de amostragem ou segue o instante declarado pelo dispositivo; cancelamento após o corte é LateInput | Exige mapping explícito; não presumir por ser SAMPLE |
| F. Cancelamento global em C<=A(E) | Conjunto completo de participantes e conversões conhecido | LateInput antes de mutação, independentemente de microstep ou ordem incidental | Fora do escopo do TransactionBook isolado; precisa ser validado no coordenador global |
| G. Participante/conversão desconhecida | A(E) não pode ser calculado integralmente | Blocked ou IndeterminateCausalOrder conforme a causa; nunca usar máximo parcial | Exige integração com o coordenador e R1 |

## 4. Perguntas que R4 precisa fechar antes de R5

1. Para cada operação SMS suportada, o COMMIT é por si só irreversível, reversível até outro evento ou depende do destino?
2. O contrato pode declarar boundary no mesmo instante do COMMIT? Se sim, a aplicação deve ser atômica e não expor estado intermediário.
3. Quais operações realmente têm uma fronteira posterior ao COMMIT? Identificar por perfil/dispositivo, sem generalizar.
4. A API de cancelamento deve receber C explicitamente ou o coordenador fornece a fronteira temporal completa? A implementação deve avaliar A(E) antes da mutação.
5. Como um cancelamento no mesmo instante da boundary é serializado sem depender da ordem de inserção/dispatch?
6. Como snapshot/restore/replay representa um efeito já aplicado com boundary coincidente ou posterior pendente, sem duplicação, rollback ou avanço parcial?

## 5. Critérios de resolução

R4-N02 só pode ser fechado quando:
- houver mapping por operação/dispositivo para COMMIT e irreversibilidade;
- boundary coincidente e posterior forem representáveis, ou houver prova de que nenhum perfil suportado exige boundary coincidente;
- a regra global C>A(E) estiver separada da regra local de irreversibilidade;
- cancelamento e boundary no mesmo instante não dependerem da ordem incidental de processamento;
- testes discriminantes cobrirem todos os casos aplicáveis, incluindo atomicidade e snapshot/restore;
- R2 permanecer imutável e a divergência candidate-local estiver explicitamente documentada.

**R5 precondition:** nenhuma decisão arquitetural final nem código de produção de transações/barramento pode ser aprovado enquanto R4-N02 estiver OPEN/HIGH. Não solicitar inspeção externa no meio de R4; resolver internamente e reavaliar somente no fechamento da fase se restar questão material.


## 6. Discriminante de representação — fronteira coincidente (12/12/2026)

**Status:** protótipo candidate-local ampliado; finding permanece OPEN — HIGH.

Na branch `r4/n02-coincident-boundary-20261212`, o protótipo descartável R3 foi estendido para representar uma boundary coincidente com o marker-alvo, sem publicar um estado intermediário entre a aplicação do efeito e a irreversibilidade:

- `_validate_spec()` aceita `boundary.at_common == target.at_common`, mas rejeita fronteira anterior.
- Para fronteira coincidente, o descritor rejeita outro marker da mesma transação no mesmo instante. Sem relação causal adicional, não se inventa ordem entre esse marker e o par efeito/boundary.
- `commit_effect()` registra COMMIT e boundary coincidente na mesma substituição imutável de `Transaction`.
- `sample_marker()` aplica a mesma regra para SAMPLE explicitamente classificado como irreversível.
- Retry idêntico é idempotente; cancelamento posterior retorna `LateInput`; falha/recovery preserva os dois ledgers.
- Snapshot candidate-local antes do marker e depois do par atômico foi exercitado. Não existe snapshot intermediário COMMIT-only para a operação coincidente.

### Classificação da evidência

- **FACT (software/protótipo):** a API imutável retorna um único novo estado com ambos os ledgers ou mantém o estado anterior; testes verificam retry, cancelamento, recuperação e round-trip W09 P-D.
- **OBSERVATION (candidate-local):** a restrição de marker concorrente no mesmo instante evita que a nova representação atribua precedência a eventos não ordenados.
- **UNKNOWN (hardware/perfil):** ainda não há mapping completo, por operação/dispositivo, que prove quais operações SMS exigem fronteira coincidente, posterior ou SAMPLE irreversível. Em particular, a aceitação interna de memória, a borda de captura de I/O e o efeito de INT acknowledge continuam dependentes de destino/perfil ou UNKNOWN conforme R1 §7.5.
- **LIMITATION:** a atomicidade testada é atomicidade de transição no modelo imutável Python, não atomicidade física, concorrência real, runtime Rust ou barramento SMS.

### Separação obrigatória de A(E)

O TransactionBook continua sem calcular a fronteira global. A admissão C>A(E) deve ocorrer antes da chamada local de cancelamento, com todos os participantes da classe `deadline_cancel` e conversões exatas válidas. A(E) incompleto não pode ser substituído por máximo parcial. Os testes R2/P-A de frontier permanecem a evidência aplicável para esse contrato global; os novos testes de boundary não os substituem nem importam R2 como dependência de runtime.

### Resultado provisório

A lacuna de representação para COMMIT/irreversibilidade coincidentes é **tecnicamente representável no protótipo** para um efeito indivisível sem marker concorrente no mesmo instante. Isso não fecha N02: falta mapear as operações SMS suportadas e integrar a admissão global com a regra local, inclusive cancelamento com C igual/antes/depois de A(E) e snapshot/restore de transações retomáveis. Nenhuma alteração em R1/R2 ou código de produção CHRONOS/V2 foi feita.
