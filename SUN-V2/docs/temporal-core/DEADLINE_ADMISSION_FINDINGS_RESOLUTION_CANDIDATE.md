# CHRONOS — resolução candidata dos findings de admissão de deadlines

**Status:** DESIGN CANDIDATE — NÃO NORMATIVO / NÃO APROVADO  
**Data:** 2026-12-01  
**Acompanhamento:** [Issue #1409](https://github.com/leonardo201800478/SUN/issues/1409)  
**Baselines preservadas:** R1 v0.3.18, conteúdo SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`; R2 aprovado, merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`.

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

Introduzir no modelo de referência uma declaração explícita de relação de fase pertencente ao perfil, independente dos identificadores de evidência individual. A declaração deve identificar, no mínimo:

- perfil ao qual pertence;
- identidade estável da relação de ordenação;
- domínio de valores de fase admitidos;
- semântica da comparação (por exemplo, ordem estrita crescente dentro daquela relação);
- associação verificável entre cada referência de evidência e a relação/domínio que ela sustenta.

Cada deadline/cancelamento que use fase deve referenciar a relação declarada e preservar sua própria referência de evidência. A validação deve rejeitar referências ausentes, desconhecidas, incompatíveis com o perfil ou fora do domínio declarado.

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

### 3.1 Decisão candidata

Tratar `replace_deadline` como uma operação composta e atômica, com duas admissões independentes e obrigatórias:

1. cancelamento da geração anterior pela classe `deadline_cancel`;
2. publicação da nova geração pela classe `deadline_publish`.

Não introduzir uma exceção de igualdade própria para substituição. Não criar uma classe `deadline_replace` nesta proposta: a operação composta deve satisfazer integralmente os contratos já definidos para cancelamento e publicação, cada qual com seu conjunto profile-owned de participantes/A(E). Se revisão normativa posterior concluir que a composição não representa corretamente a classe de entrada real, uma classe própria deverá ser especificada formalmente antes de alterar o modelo.

### 3.2 Admissões e fronteiras

- A admissão do cancelamento usa somente os participantes completos declarados para `deadline_cancel`.
- A admissão da publicação usa somente os participantes completos declarados para `deadline_publish`.
- Nenhum conjunto pode ser inferido por ausência de domínio, por iteração ou pelo conjunto da outra classe.
- A exceção de igualdade de proprietário proposta para publicação não se aplica ao cancelamento.
- Para C=D, o cancelamento só pode suprimir o claim se a admissão temporal do cancelamento for válida e uma relação causal/microstep explícita do perfil provar que o cancelamento precede o claim.
- Se C=D e essa relação for UNKNOWN/incomparável, retornar `IndeterminateCausalOrder`; se W já fechou D ou a relação provar que o cancelamento vem depois, retornar `LateInput`.
- A nova geração deve ter instante estritamente posterior a C. `new_at_common < cancel_at` é retroativo (`LateInput`); igualdade permanece indeterminada até que exista contrato explícito que a autorize — esta proposta não cria tal exceção.

### 3.3 Separação dos metadados

A API candidata de substituição deve separar nominalmente os dados causais:

- cancelamento predecessor: `cancel_microstep_level`, `cancel_phase_relation_id`, `cancel_phase_order`, `cancel_phase_evidence`;
- publicação sucessora: `new_microstep_level`, `new_phase_relation_id`, `new_phase_order`, `new_phase_evidence`.

Um booleano `microstep` da publicação sucessora não pode ser reutilizado como prova de que o cancelamento predecessor precede o claim em C=D.

### 3.4 Atomicidade

A substituição deve validar, sem expor estado intermediário:

1. identidade, proprietário e geração antiga;
2. monotonicidade da geração sucessora;
3. descritores e metadados de fase de ambos os lados;
4. completude e validade dos conjuntos de participantes das duas classes;
5. admissão temporal do cancelamento e sua relação com o claim quando C=D;
6. admissão temporal da publicação sucessora;
7. relação estrita `new_at_common > cancel_at`.

Somente após todas as verificações terem sucesso a transição composta pode ser aplicada ao livro. Se qualquer etapa falhar, o resultado deve conter exatamente o livro original, sem geração cancelada, nova geração publicada, claim, watermark ou registro parcial.

## 4. Matriz mínima de regressão

| Caso | Resultado esperado | Mutação |
|---|---|---|
| Fase numérica distinta, mas relações de evidência incompatíveis | `IndeterminateCausalOrder` | Nenhuma |
| Fases distintas cobertas pela mesma relação profile-owned | Ordem causal definida | Claim permitido |
| C=D, cancelamento admitido e relação explícita anterior ao claim | Cancelamento aceito | Geração antiga suprimida; sucessora publicada se sua admissão passar |
| C=D, relação UNKNOWN/incomparável | `IndeterminateCausalOrder` | Nenhuma |
| C=D, relação prova cancelamento posterior ao claim | `LateInput` | Nenhuma |
| Cancelamento aceito, publicação sucessora rejeitada | Erro da publicação propagado | Livro original preservado |
| Participantes incompletos em qualquer uma das classes | `Blocked` | Livro original preservado |
| Nova geração em instante anterior a C | `LateInput` | Livro original preservado |
| Nova geração em instante igual a C, sem contrato explícito | `IndeterminateCausalOrder` | Livro original preservado |
| Permutação da ordem de inserção | Mesmo resultado | Igual |

## 5. Limites e próximos passos

- Esta proposta é documental e não normativa.
- Não altera o arquivo R1 aprovado, o modelo R2 aprovado ou código de produção.
- A implementação no modelo de referência só deve ocorrer em branch candidata isolada, com testes discriminantes e CI vinculado ao SHA exato.
- A emenda R1 v0.3.19 deve descrever a relação profile-owned, a semântica composta da substituição, as classes de participantes e a atomicidade antes de qualquer aprovação.
- R2-B deve implementar literalmente o contrato candidato e demonstrar ausência de mutação em todos os caminhos rejeitados.
- Após a correção, exigir revisão adversarial independente e validação R2/R3 aplicável. CI verde, isoladamente, não aprova a emenda.
- Até aprovação formal, R1 v0.3.18 e R2 aprovado permanecem as únicas baselines normativas.
