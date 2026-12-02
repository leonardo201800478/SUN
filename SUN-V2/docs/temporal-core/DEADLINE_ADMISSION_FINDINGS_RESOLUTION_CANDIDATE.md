# CHRONOS — resolução candidata dos findings de admissão de deadlines

**Status:** R1/R2-B DESIGN CANDIDATE — NÃO NORMATIVO / NÃO APROVADO
**Data:** 2026-12-01
**Acompanhamento:** [Issue #1409](https://github.com/leonardo201800478/SUN/issues/1409)
**Referências históricas preservadas:** texto R1 v0.3.18, SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, e merge histórico do oracle R2, SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. Na governança ativa de 02/12/2026, R1 está em elaboração e R2–R5 permanecem pendentes.

Este documento registra a proposta de resolução para os blockers identificados na revisão adversarial de R1 v0.3.19 / R2-B. A branch associada contém a emenda R1 candidata e um protótipo independente R2-B em `verification/r2_reference`; não altera artefatos históricos e não autoriza implementação de produção CHRONOS/V2.

## 1. Princípios de resolução

1. Nenhum número de fase é comparável por si só. Comparabilidade precisa ser declarada pelo perfil.
2. Uma string de evidência identifica proveniência; sua igualdade ou diferença, isoladamente, não define uma relação de ordenação.
3. Ausência de relação comprovada entre efeitos não comutativos resulta em `IndeterminateCausalOrder`; nunca em desempate por inserção, identidade ou ordenação lexical.
4. Substituição é uma única entrada causal externa `deadline_replace`, com conjunto de participantes próprio; cancelamento predecessor e criação sucessora são efeitos internos da mesma transição atômica, não duas admissões externas independentes.
5. A metadata causal do cancelamento predecessor é independente da evidência de fase do evento sucessor; a fase sucessora não prova precedência em C=D.
6. Qualquer falha de validação/admissão mantém o `DeadlineBook` original integralmente inalterado.

## 2. BLOCKER 1 — comparabilidade de fase profile-owned

### 2.1 Problema

O modelo atual aceita um grupo simultâneo não comutativo quando os eventos têm `phase_order` distintos e `phase_evidence` não vazios. Isso não demonstra que os valores pertencem à mesma relação de ordenação. O caminho de cancelamento, por sua vez, só compara fases quando as strings de evidência são iguais. Os dois caminhos não compartilham um contrato explícito de comparabilidade.

### 2.2 Proposta

Introduzir no modelo de referência uma declaração explícita de relação de fase pertencente ao perfil, independente dos identificadores de evidência individual. Sua identidade deve ser estável e vinculada ao identificador **e à revisão** do perfil. A declaração deve identificar, no mínimo:

- identidade estável da relação e revisão do descritor;
- escopo de aplicação: classes de evento/operação e fontes/domínios de fase para os quais a relação é válida;
- domínio tipado dos valores de fase e sua unidade/normalização;
- semântica matemática da relação (irreflexividade, transitividade e assimetria; se parcial, quais pares podem ser incomparáveis);
- regra que exige comparabilidade estrita para todo par não comutativo que precise ser ordenado;
- registro verificável que vincule cada referência de evidência à relação, revisão do perfil, fonte, domínio e escopo que ela sustenta.

Cada deadline/cancelamento que use fase deve referenciar a relação declarada e preservar sua própria referência de evidência. Evidência individual continua sendo proveniência, não chave de comparação. O modelo deve validar a associação registrada; duas strings não se tornam comparáveis apenas por serem iguais, diferentes ou não vazias. Relações de perfil/revisão, escopo ou domínio incompatíveis não podem ser combinadas. Descritor malformado, ID inexistente/estrangeiro, revisão divergente ou fase fora do domínio é `InvalidInput`; relação válida mas ausente para o par, evidência sem sustentação causal suficiente ou par não comparável é `IndeterminateCausalOrder`.

### 2.3 Regra de comparação

Para um conjunto de eventos simultâneos no mesmo microstep:

- se todos forem comutativos, a ordem interna pode ser estável e determinística, sem alegação de precedência física;
- se houver efeitos não comutativos, todos os membros relevantes devem referenciar uma relação profile-owned válida e comparável;
- a relação deve definir uma ordem estrita para todos os pares não comutativos do conjunto;
- valores iguais, relação ausente, referências incompatíveis ou ordem parcial insuficiente deixam o grupo indeterminado;
- não se deve exigir igualdade arbitrária das strings de evidência; deve-se exigir que as evidências sejam reconhecidas pela mesma relação profile-owned.

A mesma função de comparação deve ser usada pelo fechamento de watermark e pela arbitragem C=D de cancelamento contra claim. Isso evita que caminhos distintos atribuam semânticas diferentes à mesma evidência.

### 2.4 Testes discriminantes obrigatórios

1. Evidências diferentes, relações diferentes, `phase_order` distintos: `IndeterminateCausalOrder`, sem claim e sem mutação.
2. Evidências diferentes, mesma relação profile-owned, fases distintas e cobertas pelo contrato: ordem admitida.
3. Mesma relação, fases iguais para efeitos não comutativos: indeterminado.
4. Relação inexistente, referência de evidência não registrada ou fase fora do domínio: entrada inválida/indeterminada conforme a taxonomia R1, sempre sem mutação.
5. Permutação de inserção do mesmo conjunto: resultado idêntico.
6. Eventos comutativos sem relação de fase: continuam admissíveis sem inferir ordem física.

## 3. BLOCKER 2 — semântica de substituição

### 2.5 Precedência da fronteira global já fechada

A revisão complementar identificou uma lacuna de precedência no protótipo: a publicação validava primeiro a evidência de fase, o conjunto específico de participantes e o limite de microsteps, e só depois verificava D<=W. Isso podia devolver InvalidInput, Blocked ou ResourceExhausted para uma publicação que, pelo corte global já fechado, obrigatoriamente deveria ser LateInput.

Regra candidata esclarecida em R1 §16.1(15): depois de validar que os valores de W são exatos e que o watermark do book e do estado concordam, D<=W é rejeitado como LateInput antes da resolução do conjunto específico `deadline_publish`, da validação de evidência de fase e da avaliação/limite de microstep. A decisão usa apenas o W global já confirmado; não calcula nem utiliza máximo parcial A(E). Quando W está ausente ou D>W, continuam obrigatórios o conjunto completo e todas as conversões de participantes para aplicar as demais regras de publicação.

O protótipo R2-B foi alinhado a essa precedência, e o teste `test_closed_watermark_precedes_publication_participants_phase_and_microstep` combina W fechado, conjunto de publicação vazio, evidência não registrada e microstep acima do limite; o resultado exigido é LateInput sem mutação. Essa precedência é específica do corte W conhecido e não permite inferir A(E) parcial para cancelamento, substituição ou outras classes.

### 3.1 Decisão candidata — replacement como classe própria

A substituição é uma única entrada causal externa e atômica, não duas entradas externas independentes. Portanto, a proposta passa a declarar a classe profile-owned `deadline_replace`, com conjunto completo de participantes próprio.

Essa decisão é necessária para manter compatibilidade com a regra candidata de R1 v0.3.19 §16.1(15), que exclui explicitamente a substituição da exceção de igualdade reservada a `deadline_publish`. Compor chamadas internas a `deadline_cancel` e `deadline_publish` como se fossem duas admissões externas permitiria que a publicação sucessora herdasse incidentalmente a exceção owner-equality, contrariando essa exclusão.

A admissão externa de `deadline_replace` ocorre no instante causal C da operação e usa estritamente:

`C > A(E_replace) = max(W, P_d convertido para todos os participantes de deadline_replace)`

W é omitido somente quando sua ausência estiver confirmada. A(E_replace) exige o conjunto completo, não vazio e declarado pelo perfil, incluindo o proprietário, e conversões exatas válidas para todos os participantes. Não há exceção de igualdade: `C <= A(E_replace)` é `LateInput`, antes de avaliar C=D ou qualquer fase/microstep.

O conjunto `deadline_replace` deve cobrir todos os domínios cujo estado ou decisão causal possa ser afetado pela substituição. O perfil pode documentar sua relação com os conjuntos `deadline_cancel` e `deadline_publish`, mas o conjunto não pode ser inferido como união automática, interseção ou cópia de outros conjuntos. A declaração precisa ser explícita e completa para a semântica da operação.

Depois da admissão única, a operação executa internamente e sem exposição intermediária:
1. invalidação da geração predecessor, sujeita à regra causal C/D;
2. criação da geração sucessora em instante estritamente posterior a C.

A criação da geração sucessora é efeito interno da entrada `deadline_replace`, não uma segunda entrada externa `deadline_publish`; portanto, não recebe a exceção owner-equality de publicação. Isso não impede que o evento sucessor carregue evidência de fase própria para a futura arbitragem de simultaneidade em seu instante D_new.

Não introduzir uma classe de substituição com exceção própria. A classe `deadline_replace` existe para identificar corretamente a admissão e seus participantes, não para relaxar a fronteira A(E).

### 3.2 Admissão, causalidade C=D e fronteiras

- A admissão de `deadline_replace` usa exclusivamente o conjunto completo de participantes declarado pelo perfil para essa classe.
- A admissão é calculada uma única vez no instante C; nenhum cancelamento ou publicação parcial é registrado antes de sua conclusão.
- Depois da admissão, se C<D, a geração predecessor pode ser suprimida, respeitada a arbitragem antes de fechar W através de D.
- Se C=D, a substituição só pode suprimir o claim quando uma relação estrita profile-owned provar que o cancelamento precede o claim. Neste protótipo, somente a relação de fase registrada é aceita; nível numérico de microstep isolado permanece insuficiente e resulta em `IndeterminateCausalOrder`.
- Se C=D e a relação for UNKNOWN, incompatível ou insuficiente, retornar `IndeterminateCausalOrder`; se W>=D, ou a relação provar que o cancelamento vem depois do claim, retornar `LateInput`.
- Se C>D, retornar `LateInput`; atraso operacional do dispatcher não reabre a janela de cancelamento.
- A nova geração deve ter instante estritamente posterior a C. `new_at_common < C` é `LateInput`; igualdade é `IndeterminateCausalOrder` e não recebe exceção de microstep nesta proposta.
- A exceção owner-equality de `deadline_publish` não se aplica à entrada `deadline_replace`, nem ao efeito interno de publicação da geração sucessora.

### 3.3 Separação dos metadados

A API candidata de substituição deve separar nominalmente:

- admissão da entrada: classe `deadline_replace`, identidade/revisão da declaração de participantes e relatórios completos usados para A(E);
- cancelamento predecessor: `cancel_microstep_level` (metadado lógico que, isoladamente, não prova precedência), `cancel_phase_relation_id`, `cancel_phase_order`, `cancel_phase_evidence` e perfil/revisão capturados pelo modelo;
- evento sucessor: `new_phase_relation_id`, `new_phase_order`, `new_phase_evidence`, quando houver evidência aplicável à futura ordenação de eventos em D_new.

A metadata de fase do evento sucessor não pode ser reutilizada como prova de que o cancelamento predecessor precede o claim em C=D. O protótipo atual não implementa uma relação profile-owned separada para microsteps: `cancel_microstep_level` não é usado como desempate. Até que uma relação de dependência lógica própria seja especificada e testada, C=D sem relação de fase válida permanece indeterminado.

### 3.4 Atomicidade

A substituição deve validar e preparar, sem expor estado intermediário:

1. identidade, proprietário e geração predecessor;
2. monotonicidade da geração sucessora;
3. classe `deadline_replace` e declaração profile-owned de participantes;
4. completude, unicidade e validade de todos os relatórios/ conversões usados em A(E);
5. admissão estrita C>A(E), incluindo precedência de `LateInput` sobre qualquer desempate C=D;
6. relação causal C/D quando C=D;
7. validade dos metadados do evento sucessor;
8. relação estrita `new_at_common > C`;
9. invariantes de geração, lifecycle e watermark.

Somente após todas as verificações terem sucesso a transição composta pode ser aplicada ao livro. Se qualquer etapa falhar, o resultado deve conter exatamente o livro original, sem geração cancelada, nova geração publicada, claim, watermark ou registro parcial. A implementação do modelo pode preparar um valor candidato local e descartá-lo em qualquer erro; nenhum estado intermediário pode escapar pela API.

## 4. Matriz mínima de regressão

| Caso | Resultado esperado | Mutação |
|---|---|---|
| Evidências distintas ligadas a relações profile-owned incompatíveis | `IndeterminateCausalOrder` | Nenhuma |
| Evidências distintas reconhecidas pela mesma relação profile-owned e domínio, com ordem estrita válida | Ordem causal definida | Claim permitido |
| Relação/ID malformado, inexistente, de outra revisão ou fase fora do domínio | `InvalidInput` | Nenhuma |
| Relação válida, mas sem relação estrita para o par não comutativo ou evidência sem sustentação suficiente | `IndeterminateCausalOrder` | Nenhuma |
| Mesma relação, fases iguais para efeitos não comutativos | `IndeterminateCausalOrder` | Nenhuma |
| Relação parcial que não compara algum par não comutativo do grupo | `IndeterminateCausalOrder` | Nenhuma |
| Permutação de inserção do mesmo grupo | Resultado idêntico | Igual |
| Eventos comutativos sem relação de fase | Admissíveis sem inferir precedência física | Claim determinístico, sem alegação de ordem física |
| C=D, admissão `deadline_replace` válida e relação de fase profile-owned anterior ao claim | Cancelamento aceito | Geração antiga suprimida; sucessora criada se todas as validações passarem |
| C=D, relação UNKNOWN/incomparável ou microstep sem dependência lógica declarada | `IndeterminateCausalOrder` | Nenhuma |
| C=D, relação prova cancelamento posterior ao claim | `LateInput` | Nenhuma |
| C<=A(E_replace), mesmo com evidência C=D que alegaria precedência | `LateInput` antes da comparação de fase | Nenhuma |
| W>=D em C=D | `LateInput` | Nenhuma |
| Participantes `deadline_replace` incompletos, vazios ou com conversão inválida | `Blocked` ou `IndeterminateCausalOrder` | Nenhuma |
| Nova geração em instante anterior a C | `LateInput` | Nenhuma |
| Nova geração em instante igual a C | `IndeterminateCausalOrder` | Nenhuma |
| Falha após preparar cancelamento predecessor, antes de criar sucessor | Erro correspondente | Livro original integralmente preservado |
| Falha de qualquer validação final/invariante | Erro correspondente | Livro original integralmente preservado |
| Permutação da ordem de inserção de entradas independentes | Mesmo resultado | Igual |

## 5. Limites e próximos passos

- Este documento e a implementação R2-B desta branch são candidatos de verificação, não normativos.
- Os artefatos R1 v0.3.18 e o merge histórico do oracle R2 permanecem preservados em `main`; são registros históricos e não autoridade de gate ativa. Nenhum código de produção foi alterado.
- O protótipo R2-B implementa relações de fase profile-owned e `deadline_replace` em `verification/r2_reference`, com transição imutável e testes de ausência de mutação nos caminhos de rejeição.
- A emenda R1 v0.3.19 candidata descreve a relação profile-owned, a semântica da substituição, os conjuntos de participantes e a atomicidade; permanece não aprovada.
- O protótipo atual não resolve microstep por uma relação lógica separada; sem fase profile-owned válida, C=D permanece `IndeterminateCausalOrder`.
- A validação R2-B no Windows x64 foi concluída no HEAD `f5f15837933baebbbab7cbe631eb866186af05d7`, CI [#46780147769](https://github.com/leonardo201800478/SUN/actions/runs/46780147769): 283 testes, zero falhas/erros, mutation checks PASS e worktree CLEAN. Os demais jobs aplicáveis de Rust, PowerShell, isolamento V1, workflow validation, classificação de impacto e higiene documental também passaram; R3 permaneceu SKIPPED.
- R3 não foi reaberto para esta proposta. Os registros de aprovação/fechamento anteriores de R3–R5 são históricos e não representam aprovação dos gates ativos na governança de 02/12/2026. A revisão adversarial independente específica da emenda v0.3.19 e sua aceitação formal continuam pendentes. CI verde, isoladamente, não aprova a emenda.
- Na governança ativa de 02/12/2026, R1 está em elaboração e R2–R5 permanecem pendentes; os textos/merges anteriores são referências históricas, não baselines normativas ativas.

## 6. BLOCKER 3 — proveniência causal de microsteps (finding histórico anterior à emenda A/B)

**Estado atualizado:** a lacuna descrita nesta seção foi tratada na emenda candidata da seção 8. O texto abaixo preserva o diagnóstico histórico anterior à implementação; a revisão adversarial independente e a aceitação formal continuam pendentes. O finding histórico abaixo permanece como registro da falha original.

A revisão cruzada do contrato e do protótipo no HEAD `5f4f47ec0abc0690b565692b5cd7bebfabb8ba9b` identificou uma lacuna entre R1 §16.6(2) e o modelo de deadline:

1. R1 §16.6(2) limita a ordenação por microsteps a dependências causais **já estabelecidas** ou efeitos comutativos. Microstep não pode resolver conflito físico não comutativo cuja fase seja UNKNOWN.
2. Em `deadline_reference.py`, `_causal_order_error` aceita automaticamente pares não comutativos quando seus níveis de microstep diferem; `_order_deadline_group` converte a diferença numérica em precedência. Esses caminhos não verificam uma dependência causal que justifique a diferença.
3. `schedule_microstep` recebe apenas `current_microstep`; não recebe identidade/generation do evento pai nem prova de que a emissão ocorreu durante o despacho desse pai. Portanto, o modelo não distingue uma criança causalmente emitida de um evento independente com nível numérico maior.
4. `test_distinct_microsteps_order_noncommutative_same_instant_events` valida root→child criados antes do fechamento de W. Não demonstra o ciclo de §16.6(3), no qual um evento é criado durante o despacho no mesmo instante. `close_watermark` combina claim e fechamento de W, enquanto `schedule_microstep` rejeita publicação em D<=W; o ciclo completo não está representado de ponta a ponta.

**Impacto:** o protótipo pode tratar um número de microstep como prova causal sem dependência estabelecida. Isso conflita com §16.6(2). O resultado CI/R2 PASS no SHA acima não cobre essa lacuna semântica.

**Resolução exigida antes de aceitar R1 v0.3.19/R2-B:**
- definir no contrato como uma dependência lógica é estabelecida, identificada e preservada no mesmo instante;
- representar no R2 a proveniência pai→filho (identidade/generation e contexto/corte de despacho ou token causal equivalente), não apenas `current_microstep`;
- permitir que microsteps distintos ordenem eventos somente quando a dependência estiver validada; eventos não relacionados e não comutativos permanecem `IndeterminateCausalOrder` sem relação profile-owned comparável;
- modelar o ciclo claim/dispatch do pai → emissão do filho → processamento do próximo microstep → fechamento de W, incluindo snapshot/restore;
- adicionar testes negativos para pai ausente/obsoleto, emissão fora do despacho, microstep maior sem dependência, duas raízes não relacionadas e permutações de inserção.

A revisão foi registrada nos comentários da PR #1421 e issue #1409. Até revisão adversarial e aprovação formal aplicável, a emenda permanece não aprovada. O texto v0.3.18 e o merge R2 citado são referências históricas do repositório, não baselines normativas na governança ativa; R1 está em elaboração e R2–R5 permanecem pendentes.


## 7. Refinamento do BLOCKER 3 — distinção entre ciclo abstrato e proveniência pai→filho

A inspeção do HEAD `79e65a9342fef739cf0a79972942ea451d02ce3a` e do baseline R2 identificou que a descrição anterior precisava distinguir dois modelos:

- `deadline_reference.py` modela deadlines, claim, dispatch e watermark, mas seu caminho `schedule_microstep` continua sem identidade/generation do pai e `_order_deadline_group` usa o nível numérico para ordenar eventos não comutativos.
- `microstep_reference.py` / T14 já modela uma obrigação pendente sendo resolvida e emitindo outra obrigação no próximo microstep. Portanto, existe um ciclo abstrato de emissão durante processamento; não é correto afirmar que todo esse ciclo esteja ausente do R2.
- Entretanto, `MicrostepObligation` preserva apenas `obligation_id`, `owner`, `microstep` e `commutative`. Não preserva `parent_id`/generation, identidade do contexto de dispatch, nem uma cadeia de proveniência verificável. O estado pode conter níveis sem demonstrar a relação pai→filho que os justifica.
- T14 não está integrado ao lifecycle de `DeadlineStatus.CLAIMED/DISPATCHED`, nem à fronteira de watermark de `DeadlineBook`. Assim, seus testes positivos não fecham a trajetória combinada claim → dispatch ativo → emissão → processamento → finalização do watermark.
- O modelo T14 não possui snapshot/restore próprio para preservar contexto de dispatch, cursor, proveniência e filhos pendentes. A existência de testes de snapshot em outros subsistemas R2 não prova essa propriedade para o ciclo T14/deadline.

### 7.1 Requisitos refinados para fechamento

1. Estender a obrigação/evento com identidade estável e generation, além de parent identity/generation para todo filho emitido. Raízes devem ser explicitamente marcadas como raízes, não inferidas por ausência casual de campo.
2. O ato de processar deve receber um contexto/token de dispatch emitido pelo modelo para uma obrigação efetivamente claimada e em estado dispatching. O token deve vincular instante comum, identidade/generation do pai, microstep do pai e geração/corte de dispatch; token forjado, reutilizado ou obsoleto deve ser rejeitado sem mutação.
3. A emissão do filho deve ser uma transição atômica que valida o token e grava parent identity/generation. Não basta aceitar `current_microstep`, um ID fornecido pelo chamador ou um número maior.
4. A ordenação entre dois eventos não comutativos em microsteps distintos só pode derivar de uma cadeia de ancestrais validada. Raízes independentes em níveis distintos, filhos sem pai válido e relações entre ramos sem dependência demonstrada continuam indeterminados, salvo relação profile-owned independente.
5. Separar claim, início de dispatch, emissão/processamento de filhos e finalização do corte. O watermark não pode fechar através de D enquanto existir contexto de dispatch aberto ou obrigação causal pendente em D. A finalização deve fechar o corte somente após a resolução integral do conjunto causal.
6. Snapshot/restore deve preservar atomicamente contexto/token, estado e generation do pai, proveniência dos filhos, microstep corrente, obrigações pendentes/resolvidas e estado de finalização do watermark. Restore deve invalidar tokens de uma geração/corte anterior quando aplicável e nunca duplicar emissão ou dispatch.
7. Testes discriminantes obrigatórios: filho válido emitido durante dispatch; pai inexistente; geração de pai obsoleta; token fora do dispatch; token reutilizado; nível maior sem ancestry; duas raízes não relacionadas em níveis diferentes; ramos independentes não comutativos; permutação de inserção; snapshot/restore antes e depois da emissão; rejeições sem mutação.

### 7.2 Consequência para a revisão

A execução CI `#46786998843` terminou SUCCESS no SHA `79e65a9342fef739cf0a79972942ea451d02ce3a`: 283 testes, zero falhas/erros, mutation checks PASS e worktree CLEAN; R3 permaneceu SKIPPED. Esse resultado é válido para o conjunto de testes executado, mas não fecha o BLOCKER 3 refinado, porque T14 não valida proveniência pai→filho persistida nem integração com o lifecycle de deadlines/watermark.

Registro histórico da revisão pré-emenda: naquele ponto, a resolução candidata ainda exigia revisão adversarial independente. A implementação atual da seção 8 acrescenta declaração protocolar, recibos e diagnósticos; não promover R1 v0.3.19/R2-B, não iniciar produção CHRONOS e não tratar R3 SKIPPED como PASS.


## 8. Resolução candidata implementada — proveniência pai→filho e corte de dispatch

**Estado:** IMPLEMENTADO E VALIDADO NO CANDIDATO R2-B; aceitação formal pendente.

### 8.1 Modelo

Foi criado `verification/r2_reference/dispatch_cycle_reference.py` como modelo de referência de verificação, sem dependência de produção CHRONOS.

- `DeadlineBook` continua sendo o ledger de publicação e mantém os deadlines em `SCHEDULED` enquanto W permanece aberto.
- `DispatchCycle.event_states` é um ledger lógico separado para `PENDING → CLAIMED → DISPATCHING → COMPLETED`; não força o estado `CLAIMED` do DeadlineBook antes do fechamento de W, pois o invariante atual do livro exige W fechado para deadlines claimados.
- As raízes do corte são enumeradas explicitamente em `root_events`. Cada filho possui `parent_identity` e `parent_generation` persistidos em `parent_links`.
- `ReferenceState` declara `DispatchParentChildRelation` profile-owned, separada de `PhaseRelation`, com perfil/revisão, escopo e owners pai/filho. `emit_child` exige exatamente uma declaração aplicável.
- `begin_dispatch` cria um token vinculado à geração do corte, identidade/generation do pai, instante comum e microstep do pai; o token também entra no ledger imutável `issued_tokens`. `emit_child` exige token ativo e registra um `ParentChildReceipt` vinculado ao token emitido, declaração, pai/filho, instante e microsteps. `finish_dispatch` consome o token ativo sem apagar sua proveniência histórica; emissão posterior com token antigo é rejeitada.
- A validação da ancestry percorre todas as arestas da cadeia e exige recibo + declaração compatível em cada elo, inclusive em relações transitivas root→child→grandchild.
- O fechamento de W é bloqueado enquanto houver token ativo ou obrigação não terminal. A reconciliação final do DeadlineBook é atômica e não usa a ordenação numérica do microstep como critério causal.
- Snapshot/restore preserva livro, raízes, ledger de estados, ancestry, recibos e ledger de tokens emitidos. Restore incrementa a geração e reemite os contextos ainda ativos com nova geração; os tokens anteriores permanecem apenas como proveniência histórica e tornam-se obsoletos para novas emissões.

### 8.2 Restrição do caminho legado

O caminho genérico `deadline_reference.py` foi endurecido para não confundir nível numérico com proveniência:

- `_causal_order_error` exige relação profile-owned comparável para pares não comutativos sem ancestry explícita no DeadlineBook, mesmo quando os níveis de microstep diferem.
- `_order_deadline_group` não cria arestas de precedência a partir de `microstep < other.microstep`; usa somente a relação profile-owned validada. Identidade é apenas desempate determinístico para efeitos comutativos.
- `schedule_microstep` não pode fabricar filho não comutativo a partir de `current_microstep`: retorna `IndeterminateCausalOrder` quando não comutativo. O caminho continua disponível para eventos comutativos; níveis numéricos diferentes não alegam causalidade.
- A emissão não comutativa pai→filho ocorre pelo novo ciclo de dispatch, que registra ancestry antes de permitir a ordenação.

### 8.3 Cobertura discriminante

`test_dispatch_cycle.py::R2T14DispatchProvenanceTests` cobre ciclo completo claim → dispatch ativo → emissão de filho → conclusão do pai → processamento do filho → fechamento de W, além de:
- pai ausente/geração obsoleta e token forjado, reutilizado ou fora do dispatch;
- raízes não relacionadas e não comutativas em microsteps diferentes ou iguais;
- efeitos comutativos independentes;
- ordenação por relação profile-owned sem ancestry;
- snapshot/restore antes e depois da emissão, preservação de ancestry, recibos e ledger de tokens emitidos;
- rejeição de recibo sem token emitido correspondente e de ancestry transitiva com elo sem recibo;
- declaração profile-owned ausente/incompatível, perfil inválido e ancestry com efeitos comutativos sem recibo;
- diagnósticos tipados para alvo ausente, token obsoleto, geração divergente, descriptor inválido e watermark bloqueado;
- bloqueio do watermark com dispatch ativo ou filho pendente;
- rejeição sem mutação.

Os testes de `test_deadlines.py` também verificam que o caminho genérico rejeita microsteps numéricos não relacionados, aceita relações profile-owned e preserva a permutação de inserção para eventos comutativos.

### 8.4 Validação exata

CI [#46974279942](https://github.com/leonardo201800478/SUN/actions/runs/46974279942) — **SUCCESS** no HEAD `0c914e1c6facc2d6be37a0e83b522a5b852095e5`:
- CHRONOS R2 Windows: **307/307 PASS**, zero falhas e erros (runner pinned executado duas vezes);
- mutation checks: **PASS** (ambos os mutantes deliberados foram KILLED);
- worktree: **CLEAN**;
- Rust workspace Windows, PowerShell, isolamento V1, workflow validation, documentação e quality/unit regression: **PASS**;
- R3: **SKIPPED**, não PASS.

### 8.5 Limites de aceitação

Este resultado valida apenas o conjunto de testes executado no SHA citado e não aprova automaticamente R1 v0.3.19, R2 ou qualquer gate. O modelo é abstrato, não prova fase física de hardware e não autoriza código de produção. A revisão adversarial independente deve verificar o contrato §16.6(17–22), a separação dos ledgers, a proveniência token-backed e a rastreabilidade de cada recibo ao ledger de tokens emitidos, o fechamento atômico e os testes antes de qualquer aceitação formal. Na governança ativa, R1 está em elaboração e R2–R5 permanecem pendentes; R3 SKIPPED não é PASS.


## 9. Refinamento empilhado — PR #1422 (replay do dispatch_log)

**Estado:** IMPLEMENTADO E VALIDADO COMO CANDIDATO no SHA `b5addf5e21d68f7f4a410f1643acf84acccab8c5`; aceitação formal e revisão adversarial independente continuam pendentes.

A PR #1422 preserva o modelo de lifecycle/proveniência mais rigoroso e incorpora A/B sem substituir o replay por um ledger paralelo:

- `DispatchLogEntry` passa a ter oito campos; o oitavo é `relation_id`, vazio para claim/begin/finish/renew/restore e preenchido somente no evento `emit`.
- O replay de `dispatch_log` continua reconstruindo claim, token ativo, emissão, ancestry, finish e restore. O evento `emit` funciona como recibo token-backed porque o replay valida token id/generation, parent identity/generation e a ordem das transições.
- `emit_child` exige exatamente uma `DispatchParentChildRelation` profile-owned aplicável e grava seu `relation_id` no registro de emissão.
- A verificação de ancestry percorre cada aresta da cadeia transitiva e exige, para cada filho, um registro `emit` com token válido e relação declarada que cubra escopo e owners. Ausência de recibo/relação ou incompatibilidade de escopo/owner produz `IndeterminateCausalOrder`; descriptor de perfil/revisão inválido produz `InvalidInput`.
- A validação de ancestry precede o bypass por comutatividade; ancestry fabricada não ganha precedência pelo vínculo isolado.
- `DispatchEvaluation` expõe `DispatchDiagnostic` tipado com instante, operação/código, owner e estado, identidade/generation do evento, cadeia causal e token/cycle generation. O texto de apresentação deriva dos campos.

**Cobertura e CI:** [#46976578919 — SUCCESS](https://github.com/leonardo201800478/SUN/actions/runs/46976578919), SHA exato acima: **331/331 testes, 0 falhas/erros**, pinned runner duas vezes; mutation PASS; worktree CLEAN; Rust workspace, PowerShell, isolamento V1, classificação V2 e quality/unit regression PASS. R3, docs hygiene e workflow validation: SKIPPED.

**Limite:** o resultado valida o candidato de referência e não prova comportamento físico, não aprova R1/R2 e não promove gates. Na governança ativa, R1 está em elaboração e R2–R5 permanecem pendentes. Nenhum código de produção CHRONOS/V2 está autorizado antes de R5.
