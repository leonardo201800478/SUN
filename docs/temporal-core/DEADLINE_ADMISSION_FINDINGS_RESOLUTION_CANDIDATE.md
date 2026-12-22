# CHRONOS — resolução candidata dos findings de admissão de deadlines

**Status:** DESIGN CANDIDATE — NÃO NORMATIVO / NÃO APROVADO
**Data:** 2026-12-01
**Acompanhamento:** [Issue #1409](https://github.com/leonardo201800478/SUN/issues/1409)
**Referências históricas preservadas:** texto R1 v0.3.18, conteúdo SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`; merge histórico do oracle R2, SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. Na governança vigente em 03/12/2026, R1 v0.3.18 e R2 estão aprovados; R3 está encerrado sem candidato selecionado; R4/R5 estão encerrados, com R5 aprovado e limitações aceitas. Estes SHAs identificam os artefatos de referência e a proveniência histórica.

Este documento registra uma proposta de resolução para os dois blockers identificados na revisão adversarial de R1 v0.3.19 / R2-B. Não altera R1/R2, não aprova a emenda e não autoriza implementação de produção CHRONOS/V2.

## 1. Princípios de resolução

1. Nenhum número de fase é comparável por si só. Comparabilidade precisa ser declarada pelo perfil.
2. Uma string de evidência identifica proveniência; sua igualdade ou diferença, isoladamente, não define uma relação de ordenação.
3. Ausência de relação comprovada entre efeitos não comutativos resulta em `IndeterminateCausalOrder`; nunca em desempate por inserção, identidade ou ordenação lexical.
4. Substituição é uma operação lógica atômica, mas não elimina nem funde as admissões causais de cancelamento e publicação.
5. A metadata causal do cancelamento da geração antiga é independente da metadata de microstep/fase da publicação da nova geração.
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
- Se C=D, a substituição só pode suprimir o claim quando uma relação causal/microstep explicitamente definida pelo perfil provar que o cancelamento precede o claim.
- Se C=D e a relação for UNKNOWN, incompatível ou insuficiente, retornar `IndeterminateCausalOrder`; se W>=D, ou a relação provar que o cancelamento vem depois do claim, retornar `LateInput`.
- Se C>D, retornar `LateInput`; atraso operacional do dispatcher não reabre a janela de cancelamento.
- A nova geração deve ter instante estritamente posterior a C. `new_at_common < C` é `LateInput`; igualdade é `IndeterminateCausalOrder` e não recebe exceção de microstep nesta proposta.
- A exceção owner-equality de `deadline_publish` não se aplica à entrada `deadline_replace`, nem ao efeito interno de publicação da geração sucessora.

### 3.3 Separação dos metadados

A API candidata de substituição deve separar nominalmente:

- admissão da entrada: classe `deadline_replace`, identidade/revisão da declaração de participantes e relatórios completos usados para A(E);
- cancelamento predecessor: `cancel_microstep_causality` (referência explícita à relação/dependência lógica), `cancel_phase_relation_id`, `cancel_phase_order`, `cancel_phase_evidence`;
- evento sucessor: `new_phase_relation_id`, `new_phase_order`, `new_phase_evidence`, quando houver evidência aplicável à futura ordenação de eventos em D_new.

A metadata de fase do evento sucessor não pode ser reutilizada como prova de que o cancelamento predecessor precede o claim em C=D. Tampouco um booleano genérico `microstep` pode provar causalidade: microstep só ordena dependências lógicas já estabelecidas dentro do escopo declarado, não conflitos físicos não comutativos com fase UNKNOWN.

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
| C=D, admissão `deadline_replace` válida e relação causal/microstep explícita anterior ao claim | Cancelamento aceito | Geração antiga suprimida; sucessora criada se todas as validações passarem |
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

- Esta proposta é documental e não normativa.
- Não altera os documentos de referência existentes nem código de produção; não confere aprovação normativa a R1 ou R2.
- A implementação no modelo de referência só deve ocorrer em branch candidata isolada, com testes discriminantes e CI vinculado ao SHA exato.
- A emenda R1 v0.3.19 deve descrever a relação profile-owned, a semântica composta da substituição, as classes de participantes e a atomicidade antes de qualquer aprovação.
- R2-B deve implementar literalmente o contrato candidato e demonstrar ausência de mutação em todos os caminhos rejeitados.
- Após a correção, exigir revisão adversarial independente e validação R2/R3 aplicável. CI verde, isoladamente, não aprova a emenda.
- Até eventual aprovação formal da emenda, este documento permanece apenas proposta. R1 v0.3.18 e R2 continuam aprovados; R3 permanece CLOSED — NO CANDIDATE SELECTED; R4/R5 permanecem encerrados, com R5 aprovado e limitações aceitas. O texto v0.3.18 e o oracle R2 aprovado não podem ser substituídos por esta proposta.
