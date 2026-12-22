# CHRONOS — desenho independente do protocolo P_d / H_d

**Projeto:** SUN V2
**Gate:** estudo de arquitetura complementar; não reabre nem altera os gates R0–R5
**Status:** PROPOSTA DE DESENHO — não normativa, não aprovada
**Referências históricas consultadas:** texto R1 v0.3.18, conteúdo SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`; merge histórico do oracle R2 pela PR #1283, SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. Na governança vigente em 03/12/2026, R1 v0.3.18 e R2 estão aprovados; R3 está encerrado sem candidato selecionado; R4/R5 estão encerrados, com R5 aprovado e limitações aceitas.
**Contexto candidato separado:** R1 v0.3.19 / R2-B, atualmente investigado na linhagem das PRs #1420–#1440, continua NÃO APROVADO. Este documento não depende de sua aprovação e não altera sua semântica.

> Este artefato organiza obrigações descritas no texto de referência R1 v0.3.18 e propõe uma decomposição verificável. Não escolhe tipos Rust, APIs públicas, unidade temporal, estrutura de agenda, algoritmo de W ou representação final de runtime. Não autoriza código de produção.

## 1. Objetivo e pergunta de projeto

Definir como o coordenador pode distinguir:

1. progresso real de um participante (`P_d`);
2. horizonte seguro publicado pelo participante (`H_d`);
3. validade temporal de cada declaração de horizonte;
4. entradas admitidas que invalidam previsões anteriores;
5. condições para voltar a conceder avanço depois da invalidação.

O problema central não é calcular um novo valor numérico para `H_d`. É provar que o horizonte publicado ainda foi calculado sob o mesmo conjunto de entradas e dependências que o coordenador considera admitido.

## 2. Texto de referência e limites

### 2.1 FACT — conteúdo do texto de referência R1 v0.3.18

O texto de referência define:

- `P_d` como progresso local efetivo do domínio, conversível ao instante comum somente por regra válida do perfil;
- `H_d` como limite seguro local, também convertido ao instante comum antes de comparações;
- `W` como corte global monotônico e causalmente fechado;
- `A(E)` como máximo de `W` (quando existir) e dos `P_d` convertidos de todos os participantes do conjunto completo da entrada;
- conjunto de participantes declarado por classe de entrada; conjunto incompleto não autoriza máximo parcial;
- uma entrada admitida invalida qualquer `H_d` anteriormente declarado pelos participantes que pressupunham a ausência daquela entrada; os participantes afetados devem recalcular/publicar seus limites antes de novo avanço;
- snapshot/restore preserva limite de admissão, progresso relevante, cursor e identidades de entradas aceitas.

Referência: R1 §§3.2–3.3, 16.1–16.4, 16.11 e C01/C04/C13 na matriz §17.1.

### 2.2 OBSERVATION — limites do oracle R2 histórico

O oracle R2 aprovado é independente e exato, mas não constitui implementação de produção. A investigação candidata de admissão identifica que a operação `close_watermark` do modelo de deadlines não recebe estado completo de participantes, horizontes, transações e dependências; portanto, não prova por si só o protocolo global de `W`. Qualquer extensão deve permanecer em modelo candidato separado, sem alterar o oracle aprovado.

### 2.3 UNKNOWN / decisão em aberto

O texto de referência não escolhe:
- representação de epochs/gerações;
- se relatórios de progresso e horizonte são um único registro ou dois registros coordenados;
- protocolo de transporte/concorrência dos relatórios;
- granularidade mínima de invalidação;
- algoritmo de coleta de evidência para fechar `W`;
- unidade inteira/racional final do runtime.

Este documento não converte nenhuma dessas escolhas em fato de hardware.

## 3. Modelo conceitual mínimo

Para cada domínio participante `d`, manter separadamente:

| Informação | Significado | Regra proposta para validade |
|---|---|---|
| Identidade de domínio | Identidade estável no perfil ativo | Deve corresponder ao registro de perfil |
| `P_d` | Progresso local efetivamente concluído | Monotônico; nunca inferido de `H_d` |
| Conversão de `P_d` | Mapeamento exato para instante comum | Perfil/revisão compatível; sem arredondamento |
| `H_d` | Maior limite local declarado seguro | Não pode ficar atrás de `P_d nem da fronteira global confirmada, após conversão |
| Revisão de progresso | Identifica a publicação de `P_d` | Estritamente crescente por domínio |
| Geração de validade de horizonte | Identifica a geração de dependências/entradas consideradas pelo cálculo de `H_d` | Deve coincidir com a geração atual exigida pelo coordenador |
| Revisão do perfil/conversor | Identifica a semântica usada na conversão | Deve coincidir com a revisão ativa |
| Dependências consideradas | Declara quais classes de entrada/estados podem invalidar o horizonte | Deve ser completa segundo o perfil; omissão não pode ser inferida do silêncio |

A coordenada comum derivada de `P_d` ou `H_d` deve permanecer exata. A conversão não pode perder resíduo/fase.

## 4. Proposta: validade por domínio, não um único epoch global cego

### 4.1 Por que um epoch global simples é insuficiente

Um contador global incrementado a cada entrada poderia invalidar todos os horizontes em toda a máquina. Isso é seguro, mas pode eliminar paralelismo mesmo quando uma entrada não tem relação causal com determinado domínio. O inverso — manter todos os horizontes — é incorreto quando algum deles pressupunha a ausência da entrada admitida.

A baseline exige invalidação dos participantes afetados, não autoriza inferir afetação pelo conjunto de relatórios que chegaram.

### 4.2 Proposta de geração de validade por domínio

Manter, para cada domínio, uma geração de validade `g_d`. O relatório `H_d` declara a geração sob a qual foi calculado.

- Na inicialização, o perfil estabelece `g_d` e o conjunto de dependências/classes de entrada relevantes para o domínio.
- Quando uma entrada da classe `k` é admitida, o perfil/coordenador resolve o conjunto completo `Affected(k)`.
- Para cada `d ∈ Affected(k)`, incrementar `g_d` de forma monotônica e marcar o horizonte publicado anteriormente como inválido.
- Domínios fora de `Affected(k)` conservam a validade somente se a declaração de independência do perfil cobrir a classe, os estados e o intervalo da entrada.
- Uma nova publicação de horizonte é válida apenas se carregar a geração atual de `d`, a revisão de perfil/conversor ativa e uma revisão de progresso não anterior à última observada.
- Geração ausente, atrasada, duplicada com conteúdo conflitante ou de perfil incompatível não pode autorizar avanço.

A geração é um mecanismo de validade lógica, não uma fase temporal nem uma coordenada de hardware.

### 4.3 Registro de invalidação

Cada admissão aceita deve produzir um registro determinístico contendo, no mínimo:

- identidade e classe da entrada;
- instante comum e ordem lógica já admitidos;
- identidade/revisão do perfil que resolveu participantes;
- conjunto completo de participantes da classe;
- conjunto `Affected(k)` derivado da regra de dependência;
- geração anterior e nova de cada domínio afetado;
- referência aos relatórios de horizonte que se tornaram obsoletos.

O registro não é uma agenda de eventos. É evidência de validade/replay.

## 5. Protocolo proposto de publicação

### 5.1 Relatório de progresso

Um relatório de progresso só atualiza `P_d` se:

1. domínio e perfil forem os ativos;
2. a conversão exata for válida;
3. a revisão do relatório for nova;
4. o progresso não regredir;
5. o avanço não ultrapassar o limite concedido nem violar `H_d` válido;
6. o domínio informar o progresso efetivamente concluído, não o alvo solicitado.

Relatório duplicado idêntico pode ser tratado idempotentemente. Mesmo ID com conteúdo diferente é erro de entrada. Progresso regressivo é violação de invariante.

### 5.2 Relatório de horizonte seguro

Um relatório `H_d` só pode se tornar válido quando:

1. o domínio e perfil forem conhecidos;
2. `H_d` for convertido exatamente ao instante comum;
3. `H_d ≥ P_d` após conversão;
4. `H_d` não estiver atrás de `W` confirmado, conforme as condições descritas no texto de referência;
5. a geração informada coincidir com `g_d` atual;
6. a revisão de progresso usada no cálculo não for anterior ao progresso atual do coordenador;
7. as dependências/entradas que podem afetar o domínio estiverem declaradas e completas;
8. não houver invalidação concorrente entre a validação do relatório e sua aceitação.

Um horizonte não é promessa de que o domínio já avançou até ali. É limite de avanço seguro condicionado às entradas/dependências declaradas.

### 5.3 Corrida entre publicação e admissão

A aceitação do relatório e a admissão de uma entrada precisam de um ponto de serialização lógico:

- Se a entrada for linearizada primeiro, o relatório calculado sob a geração anterior é rejeitado como obsoleto.
- Se o relatório for linearizado primeiro, ele pode ser aceito momentaneamente, mas a admissão subsequente incrementa a geração afetada e o invalida antes de qualquer novo grant de avanço.
- Nenhum grant pode usar uma geração diferente da atual no instante de sua emissão.
- Um grant deve carregar a geração de validade sob a qual foi emitido. A aceitação de uma entrada que invalide essa geração deve impedir que o grant antigo produza progresso adicional além do limite de segurança definido para a transição. Não basta impedir somente a emissão de novos grants.
- A serialização deve abranger admissão, publicação de progresso e consumo/commit de grants. Se um domínio já estiver executando um grant quando a entrada for admitida, a transição deve primeiro estabelecer uma fronteira de parada/fencing verificável; não pode permitir que o domínio ultrapasse a entrada usando um horizonte obsoleto.
- Se o domínio já tiver progredido além do instante da entrada antes da linearização da admissão, a entrada deve ser reavaliada contra o novo P_d e pode tornar-se LateInput. Não há rollback implícito.
- Ordem de chegada de threads ou conclusão de tarefas do host não decide a ordem causal. O ponto de ingestão registra a ordem lógica determinística.

### 5.4 Corrida entre admissão e grant já emitido

A invalidação de `H_d` não é suficiente se um grant antigo ainda puder ser consumido. O protocolo precisa definir dois pontos de linearização distintos, ambos serializados:

1. **Commit de progresso:** o participante confirma o progresso local efetivamente concluído e publica o novo `P_d`.
2. **Admissão:** o coordenador valida a entrada contra o `P_d` efetivo e, se aceita, incrementa as gerações afetadas e invalida os horizontes antigos.

A ordem permitida resolve a corrida:

- **Commit do avanço primeiro:** o novo `P_d` passa a ser autoridade. A admissão é então reavaliada contra esse progresso; se a entrada não for estritamente posterior à fronteira aplicável, retorna `LateInput`, sem rollback.
- **Admissão primeiro:** a geração de validade muda antes de qualquer novo commit de progresso. Grants associados à geração anterior deixam de autorizar commits e devem ser rejeitados/fenced.
- **Grant em execução sem ponto de commit/fencing observável:** a admissão não pode ser declarada concluída. Deve aguardar uma fronteira segura identificável e obter o `P_d` real; se não puder provar que o grant não cruzará a região afetada, o resultado permanece bloqueado/indeterminado conforme a causa.

Um grant não pode ser uma autorização ilimitada que permita ao participante avançar além de uma entrada concorrente antes de reportar progresso. O modelo de referência deve comparar granularidades de grant e pontos de commit, sem assumir antecipadamente que um T-state, instrução, transação ou frame seja a fronteira correta. A granularidade é decisão de arquitetura sujeita a prova e medição, não fato temporal.

**Invariante de segurança:** nenhum progresso pode ser confirmado usando uma geração de horizonte invalidada; nenhum input pode ser admitido usando um `P_d` anterior ao último progresso efetivamente comprometido. Não há rollback implícito nem correção baseada em relógio de parede.

## 6. Admissão de entrada e invalidação

A admissão e a invalidação devem constituir uma única transição lógica observável:

1. validar perfil, identidade, classe e descriptor da entrada;
2. resolver o conjunto completo de participantes da classe;
3. validar todos os `P_d` relevantes e suas conversões exatas;
4. calcular `A(E)` conforme o texto de referência aplicável;
5. rejeitar `LateInput`, `Blocked` ou `IndeterminateCausalOrder` sem mutação quando a prova não for suficiente;
6. se admitida, registrar identidade/ordem da entrada;
7. resolver o conjunto completo de domínios cujos `H_d` pressupunham a ausência dessa entrada;
8. incrementar as gerações desses domínios e invalidar os relatórios antigos;
9. publicar a nova versão do estado de admissão como uma única transição;
10. só então permitir que domínios afetados publiquem horizontes recalculados e recebam novos grants.

Não pode existir estado visível em que a entrada esteja admitida, mas um horizonte que pressupunha sua ausência ainda seja aceito para autorizar avanço.

A regra especial proposta para publicação de deadline na linhagem R1 v0.3.19/R2-B permanece condicional à revisão formal. Este desenho não a incorpora ao texto de referência R1 v0.3.18 nem usa sua igualdade como premissa.

## 7. Concessão de avanço

### 7.1 Validade do grant

O grant deve estar vinculado à geração de validade do domínio e à revisão de progresso usada na avaliação. A validação não ocorre somente na emissão: o consumo/commit do grant precisa confirmar que sua geração continua atual. Um grant invalidado não pode autorizar novo progresso.

A admissão de entrada e o avanço em execução precisam de fencing causal. A transição de admissão deve ser serializada com a confirmação de progresso efetivo. Se houver grant ativo, o protocolo precisa pará-lo em fronteira definida e publicar o P_d real antes de concluir a admissão; alternativamente, deve provar que o grant não pode cruzar a região afetada. Se o novo P_d tornar a entrada tardia, rejeitá-la sem rollback. O detalhe operacional dessa parada permanece aberto e deve ser provado no modelo de referência antes de R3.

### 7.2 Condições para emissão

Um grant para avançar o domínio `d` até um alvo comum `T` exige:

- relatório `P_d` válido e atual;
- relatório `H_d` válido na geração atual;
- conversão exata de `P_d`, `H_d` e `T`;
- `T` não anterior aos limites de admissão/progresso descritos no texto de referência;
- `T ≤ H_d` convertido;
- ausência de obrigação/dependência anterior ou no endpoint que exija parada;
- validade do perfil e da revisão de conversão;
- nenhum grant conflitante ainda ativo que permita progresso incompatível.

Se `H_d estiver inválido/ausente, o resultado é `Blocked` com dependência identificada; não se substitui o horizonte por `P_d`, zero, infinito ou último valor conhecido. O domínio não recebe novo grant até publicar horizonte válido.

Um domínio independente pode continuar recebendo grants apenas quando o perfil provar que a entrada admitida não afeta seu estado, horizonte ou dependências no intervalo solicitado. A independência não pode ser inferida da ausência de mensagens.

## 8. Relação com o watermark global W

`W` não é `min(P_d)`, `min(H_d)`, nem a soma/maioria dos relatórios. É um corte global causalmente fechado.

Para propor fechamento até `T`, o coordenador deve reunir evidência de todos os participantes relevantes ao corte e demonstrar:

1. progresso e horizontes válidos na geração atual;
2. ausência de horizonte obsoleto entre os participantes relevantes;
3. deadlines devidos e claims lógicos resolvidos;
4. cancelamentos admitidos arbitrados segundo a ordem causal;
5. dependências cross-device resolvidas ou demonstradas irrelevantes;
6. transações de barramento e seus marcos de amostragem/commit/efeitos resolvidos;
7. efeitos parciais/Failed preservados, sem tratá-los como concluídos por conveniência;
8. nenhuma obrigação causal não resolvida em `≤ T`;
9. conversões exatas e compatibilidade de perfil;
10. monotonicidade de `W`.

Se algum participante obrigatório não publicar evidência, o fechamento é `Blocked`. Se houver conversão inválida ou ordem causal não determinada, o fechamento é `IndeterminateCausalOrder`. Se a evidência contradisser progresso/corte já confirmado, é `InvariantViolation`.

Este desenho não escolhe algoritmo de coleta nem afirma que os dados existentes no R2 já são suficientes para fechar W.

## 9. Snapshot, restore e replay

O snapshot composto precisa preservar:

- identidade/revisão do perfil e conversores;
- conjunto de participantes por classe e dependências;
- `P_d` e revisão de cada relatório;
- `H_d`, sua geração e estado válido/inválido;
- geração atual `g_d` por domínio;
- registro ordenado de admissões e invalidações;
- grants emitidos, geração de validade, limite autorizado, estado de consumo/execução e eventual fencing, se ainda puderem produzir efeitos;
- `W` e a evidência que sustentou seu fechamento;
- deadlines, cancelamentos, claims, transações e ledger de efeitos;
- cursor e identidade das entradas externas.

Restore deve validar o conjunto inteiro antes de publicar o estado restaurado. Não pode revalidar horizonte obsoleto, perder uma invalidação ou repetir efeito já comprometido. Replay reproduz a ordem de admissão registrada; não recalcula uma ordem diferente pela ordem de chegada do host.

## 10. Máquina de estados abstrata do horizonte

```mermaid
stateDiagram-v2
    [*] --> Unpublished
    Unpublished --> Valid: publish at current generation
    Valid --> Invalidated: admitted affecting input
    Invalidated --> Valid: recomputed report at current generation
    Valid --> Rejected: malformed or incompatible report
    Invalidated --> Rejected: stale report
    Rejected --> Valid: corrected report at current generation
```

Interpretação:
- `Valid` é a única condição que pode autorizar grant, sujeita aos demais contratos.
- `Invalidated` não é horizonte igual a zero; é ausência de autorização até recomputação.
- `Rejected` não substitui o último relatório válido se esse relatório já foi invalidado.
- Uma nova admissão pode invalidar imediatamente um relatório recém-publicado.

## 11. Propriedades discriminantes necessárias antes de qualquer produção

| ID | Cenário | Resultado esperado |
|---|---|---|
| PH-01 | Relatório H com geração atual | Aceito se todas as demais pré-condições forem válidas |
| PH-02 | Relatório H de geração anterior | Rejeitado como stale; não autoriza grant |
| PH-03 | Entrada admitida afeta domínio d | Geração de d incrementa e H_d invalida na mesma transição lógica |
| PH-04 | Entrada admitida não afeta d, com independência declarada pelo perfil | H_d permanece válido |
| PH-05 | Classe/participantes incompletos | Blocked; sem máximo parcial e sem admissão |
| PH-06 | Perfil omite participante que pode ser afetado | Perfil inválido/Blocked; silêncio não prova independência |
| PH-07 | H_d convertido menor que P_d | InvariantViolation |
| PH-08 | H_d menor que W confirmado | InvariantViolation |
| PH-09 | Conversão exata ausente/inválida | IndeterminateCausalOrder; sem grant |
| PH-10 | Relatório antigo concorre com admissão | Serialização determina stale ou aceito-antes-e-invalidado; nunca grant obsoleto |
| PH-11 | Dois relatórios idênticos com mesmo ID | Idempotência, sem mutação adicional |
| PH-12 | Mesmo ID com conteúdo diferente | InvalidInput |
| PH-13 | Progresso P_d regressivo | InvariantViolation |
| PH-14 | H_d inválido e grant solicitado | Blocked com domínio/geração pendente |
| PH-15 | Domínio independente continua avançando | Permitido somente com independência explícita no perfil |
| PH-16 | Snapshot após admissão/invalidação | Restore preserva geração e invalidação |
| PH-17 | Replay com ordem de publicação concorrente | Mesma ordem lógica registrada e mesmo resultado |
| PH-18 | W solicitado com obrigação pendente em T | Não fecha W através de T |
| PH-19 | W solicitado sem relatório atual de participante relevante | Blocked |
| PH-20 | W solicitado com relatórios válidos, mas dependência causal UNKNOWN | IndeterminateCausalOrder |
| PH-21 | Grant G emitido na geração g; entrada admitida incrementa domínio para g+1 antes do consumo/commit de G | G é rejeitado/fenced; nenhum progresso adicional autorizado |
| PH-22 | Grant G já está em execução quando entrada concorrente é linearizada | Coordenador estabelece fronteira de parada verificável, publica P_d efetivo e só então conclui admissão/invalidação |
| PH-23 | Após fencing, P_d efetivo já ultrapassou o timestamp da entrada | Entrada é reavaliada contra o P_d atualizado e rejeitada como LateInput; sem rollback |
| PH-24 | Commit do grant e admissão disputam o ponto de serialização | Uma ordem lógica única determina o resultado; nunca há commit sob geração obsoleta |
| PH-25 | Snapshot contém grants emitidos ainda não consumidos ou parcialmente consumidos | Restore preserva identidade, geração, limite e estado de fencing; grant obsoleto não é reativado |
| PH-26 | Domínio não consegue parar em fronteira segura ou comprovar que grant não cruza região afetada | Admissão permanece Blocked/Indeterminate; não invalidar de modo incompleto nem aceitar risco de avanço causal |

## 12. Modelo de referência independente — próxima atividade permitida

Antes de qualquer protótipo R3, este protocolo deve ser transformado em propriedades executáveis no modelo de referência, sem importar estruturas de runtime:

1. adicionar geração de validade por domínio e relatórios identificados;
2. modelar admissão e invalidação como transição imutável atômica;
3. modelar grants como resultados de avaliação, sem executar dispositivos;
   modelar seu ciclo de vida (emitido, consumido, concluído, fenced/rejeitado) e a geração de validade associada;
4. testar concorrência por permutações explícitas de ordens lógicas, não por threads reais;
5. provar que nenhum grant é consumido/commitado sob H obsoleto, não apenas que nenhum grant novo é emitido;
6. modelar fechamento de W somente depois que as evidências de participante/dependência estiverem representadas;
7. comparar o resultado com os requisitos descritos no texto de referência R1 e manter a emenda R1 v0.3.19 em trilha separada até sua aprovação.

Não alterar retroativamente o artefato histórico do oracle R2. Qualquer evolução deve ser versionada como candidato e submetida a revisão própria, com rastreabilidade entre contrato, propriedade e teste.

## 13. Riscos e decisões ainda abertas

| Questão | Estado | Critério para resolver |
|---|---|---|
| Granularidade de `Affected(k)` | UNKNOWN | Matriz de dependências do perfil, apoiada em semântica de dispositivos e testes discriminantes |
| Geração por domínio ou por classe/domínio | Proposta: por domínio | Comparar precisão de invalidação, custo e simplicidade no modelo |
| Publicação atômica P/H ou separada | UNKNOWN | Definir corrida e consistência observável no modelo de referência |
| Revogação/fencing de grants já emitidos | Obrigatório para segurança; mecanismo ainda UNKNOWN | O modelo deve provar que um grant antigo não progride após invalidação; escolher entre cancelamento, fencing por geração ou parada em fronteira segura |
| Relatório de horizonte e progresso com revisões diferentes | Proposta: H referencia revisão P | Demonstrar ausência de corrida entre atualização P e H |
| Fechamento global W | Fora deste desenho de algoritmo | Exige evidência composta de todos os contratos causais |
| Conversão racional para coordenada de produção | UNKNOWN | Decisão posterior baseada em R2/R3 e limites de performance |

## 14. Conclusão e gate

Este desenho propõe uma solução verificável para a validade de `H_d`: relatórios versionados, geração de validade por domínio, invalidação atômica na admissão e bloqueio de novos grants até recomputação.

**Não é implementação nem aprovação arquitetural.** O texto R1 v0.3.18 e o merge histórico do oracle R2 são referências preservadas. Na governança vigente em 03/12/2026, R1 v0.3.18 e R2 estão aprovados; R3 está encerrado sem candidato selecionado; R4/R5 estão encerrados, com R5 aprovado e limitações aceitas. R1 v0.3.19/R2-B permanece candidato e não aprovado. Não há autorização para código de produção CHRONOS/V2, fechamento global W ou integração do coordenador.

Próximos passos: revisão independente deste desenho e construção de um modelo candidato isolado, sem alterar o oracle R2 aprovado. R3 permanece CLOSED — NO CANDIDATE SELECTED; qualquer proposta de novo protótipo R3 exige decisão formal explícita de reabertura e critérios próprios. A autorização geral de produção do R5 não aprova automaticamente este protocolo nem a emenda R1 v0.3.19/R2-B. A integração de produção deve continuar estritamente dentro dos contratos aprovados e das limitações aceitas no R5.
