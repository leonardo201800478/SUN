# SUN V2 — governança proporcional ao risco

**Status:** política normativa vigente para o desenvolvimento do SUN V2  
**Aprovada pelo responsável:** 09/12/2026  
**Aplicação:** imediata, a partir deste commit  
**Precedência:** complementa `PROJECT_INSTRUCTIONS.md` e `ROADMAP.md`; não altera contratos R1/R2, closeouts, ADRs ou estado formal dos gates.

## 1. Decisão

O SUN V2 adota **validação proporcional ao risco e evidência suficiente**. O projeto não exigirá exaustividade indiscriminada, repetição de campanhas sem hipótese nova, nem testes redundantes que não protejam uma propriedade relevante ou influenciem uma decisão.

O objetivo é reduzir o custo de governança e acelerar a entrega sem reduzir a correção temporal, o determinismo, a compatibilidade observável ou a capacidade de reproduzir resultados.

Esta política substitui interpretações que exijam cobertura exaustiva de todos os detalhes, combinações ou cenários como condição geral para avançar. Não dispensa critérios específicos de gate, testes discriminantes, validação de integração ou aprovação formal.

## 2. Invariantes que não podem ser flexibilizados

As seguintes propriedades permanecem obrigatórias, independentemente do nível de risco:

- Determinismo para a mesma ROM, perfil, estado inicial e sequência de entradas.
- Uma única autoridade para tempo virtual e causalidade.
- Monotonicidade, conversões exatas e preservação de resto/fase temporal.
- Semântica observável de CPU, barramento, VDP, PSG/FM e interrupções.
- Integridade de transações, amostragem/commit e efeitos exactly-once quando exigidos pelo hardware.
- Distinção entre TW automático do Z80, WAIT externo e WAIT de fixture.
- Tratamento correto de eventos simultâneos, deadlines, watermarks e limites seguros.
- Snapshot, restore e replay consistentes com eventos e transações pendentes.
- Isolamento do backend em relação à GUI, ao SO, ao áudio e ao vídeo apresentados.
- Ausência de regressão em comportamento já validado.
- Classificação honesta de evidências como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.

Nenhuma meta de prazo, benchmark ou simplificação documental pode justificar violação desses invariantes.

## 3. Classificação de risco

A classificação é feita por mudança e pelo impacto plausível de uma falha, não pelo tamanho do diff.

| Nível | Exemplos | Validação exigida |
|---|---|---|
| **A — crítico** | Contratos temporais; causalidade; barramento e transações; IRQ/NMI/WAIT; estado persistente; determinismo; semântica observável de CPU/VDP/áudio | Teste discriminante direto; propriedades/invariantes afetados; integração relevante; regressão focada; revisão técnica. Para mudança de contrato ou gate, evidência vinculada ao SHA e revisão adversarial do escopo alterado. |
| **B — material** | Instrução, registrador, modo de VDP/PSG, comportamento de jogo ou caminho de integração sem alteração da autoridade temporal | Testes direcionados ao comportamento alterado e ao subsistema consumidor; ao menos um teste de integração quando houver interação entre subsistemas; regressão pertinente. |
| **C — baixo** | Documentação, metadados, refatoração interna sem mudança semântica demonstrada, telemetria, ferramentas auxiliares e otimização exploratória | Revisão do diff, consistência, higiene e testes focados apenas quando aplicáveis. Mudança somente documental não exige testes Rust. |

Se a classificação for incerta, adotar provisoriamente o nível de maior risco até delimitar o impacto. Uma mudança pequena pode ser A; uma alteração extensa de documentação pode ser C.

## 4. Regras para dimensionar testes

1. **Testar propriedades, não volume.** Cada teste obrigatório deve proteger uma propriedade, reproduzir um defeito conhecido, distinguir hipóteses ou cobrir um comportamento observável necessário.
2. **Preferir testes discriminantes.** Um caso que separa resultados corretos de incorretos vale mais que dezenas de variações equivalentes.
3. **Não duplicar cobertura sem motivo.** Se uma propriedade já está coberta por teste confiável e a mudança não altera seu domínio, não criar outra bateria equivalente.
4. **Cobertura combinatória é seletiva.** Usar fronteiras, partições de equivalência, pares ou combinações de maior risco. Expandir para exaustividade somente quando houver contraexemplo, interação não linear, histórico de defeitos ou requisito explícito.
5. **Testes de mutação são direcionados.** Aplicar mutações às propriedades críticas e aos pontos alterados; não repetir campanhas integrais sem mudança de semântica, mutante sobrevivente relevante ou risco novo.
6. **Testes diferenciais exigem entradas equivalentes.** Não fabricar equivalência transitiva nem comparar operações com semânticas distintas. Ausência de contraparte deve ser classificada, não preenchida por inferência.
7. **Reutilizar evidência válida.** Não reexecutar campanhas completas apenas para aumentar contagens. Reexecutar o subconjunto afetado e as regressões necessárias; ampliar a campanha se houver mudança de contrato, regressão, contraexemplo ou dúvida material.
8. **SKIPPED não é PASS.** Registrar separadamente PASS, FAIL, BLOCKED, NOT RUN e SKIPPED, sempre com SHA, ambiente e escopo.

Uma pendência de teste só bloqueia avanço quando protege uma propriedade crítica/material ainda sem evidência suficiente ou quando o resultado pode alterar uma decisão arquitetural.

## 5. Benchmarks e performance

Benchmarks devem responder a uma pergunta concreta: selecionar entre alternativas, localizar gargalo, verificar regressão ou validar orçamento de produto.

- Não repetir microbenchmarks sem hipótese nova ou decisão que dependa do resultado.
- Priorizar cenários representativos e comparações A/B em build otimizado, com entradas e ambiente controlados.
- Medir p50/p95/p99 e máximo observado quando essas estatísticas forem relevantes para a decisão; registrar throughput, memória e alocações quando forem parte da hipótese.
- Não exigir zero allocation como dogma universal. Exigir ausência de alocação desnecessária em hot paths quando isso for demonstrado como risco ou custo material.
- Não extrapolar microbenchmark isolado para custo total de máquina.
- O limite de 16,667 ms é o deadline de apresentação a 60 Hz, não uma obrigação individual para cada função ou evento. Orçamento de núcleo e frame pacing devem ser medidos separadamente.
- Headless mede throughput/custo do core; não comprova frame pacing, input-to-photon nem continuidade de áudio.
- Timer do Windows, VSync, WGPU, CPAL e SO não podem comandar o tempo virtual.

Um benchmark exploratório pode ser encerrado quando não altera a escolha arquitetural, não revela regressão e não reduz incerteza material.

## 6. Tratamento de UNKNOWN e pendências

Toda incógnita deve ter impacto classificado:

- **Bloqueadora:** se resolvida de modo diferente, muda a arquitetura, viola um invariante ou impede validar comportamento necessário ao SMS inicial.
- **Isolável:** pode permanecer encapsulada por contrato, interface ou ponto de extensão sem contaminar a autoridade temporal.
- **Adiada:** não é necessária para a primeira fatia vertical SMS e pode ser retomada quando houver consumidor concreto.

Para UNKNOWN isolável ou adiada, registrar: pergunta em aberto, impacto, justificativa para não bloquear, hipótese que não pode ser assumida e gatilho para reabrir. Não transformar UNKNOWN em FACT por conveniência nem exigir pesquisa física sem um experimento capaz de discriminar hipóteses.

W06/W07 só bloqueiam seleção arquitetural se a relação física desconhecida for necessária para uma decisão que não possa ser isolada com segurança. A classificação deve ser sustentada por análise explícita; não é waiver automático.

## 7. Aplicação aos gates R0–R5

A ordem R0 → R1 → R2 → R3 → R4 → R5 permanece obrigatória. Esta política **não aprova, reabre, funde, pula ou altera retroativamente nenhum gate**.

- **R0:** preservar o closeout aprovado.
- **R1:** preservar integralmente o contrato v0.3.22 aprovado. Mudanças normativas exigem processo próprio; esta política não as autoriza.
- **R2:** preservar o oracle independente e suas propriedades aprovadas. Não enfraquecer invariantes nem converter o modelo derivado R2-B em segundo oracle.
- **R3:** fechar com o menor conjunto de correções e evidências que resolva lacunas materiais. Aceitar limites residuais explicitamente classificados, sem alegar equivalência onde não existe. Não repetir campanhas Python ou documentais sem hipótese nova.
- **R4:** concentrar a revisão adversarial em riscos que possam alterar a arquitetura ou a primeira fatia SMS. Protótipos Rust descartáveis podem ser usados para decisões relevantes; não são código de produção.
- **R5:** manter aprovação arquitetural explícita, ADRs, interfaces e plano de integração. Somente R5 vigente autoriza nova implementação de produção CHRONOS/V2.

Gate não muda de estado por CI verde, conclusão de sprint, ausência de achados ou publicação documental. A decisão formal continua registrada no closeout próprio, com SHA e evidências aplicáveis.

## 8. Critérios de parada para evitar loops

Uma investigação deve ser encerrada, adiada ou escalada quando:

- os resultados repetidos não mudam a hipótese nem a decisão;
- o cenário adicional é equivalente aos já cobertos e não amplia a propriedade protegida;
- a medição está limitada pelo ambiente e não pode responder à pergunta;
- a questão é UNKNOWN, mas isolável e sem consumidor na fatia atual;
- o custo de aprofundamento excede o risco residual documentado.

A investigação continua quando aparece contraexemplo, divergência reprodutível, defeito, regressão, risco de corrupção de estado, quebra de determinismo ou impacto material na compatibilidade.

Toda decisão de parar deve registrar brevemente o que foi demonstrado, o que permanece desconhecido, por que não bloqueia e qual evento reabre a questão.

## 9. Definição operacional de evidência suficiente

Uma mudança está pronta quando, proporcionalmente ao risco:

1. o comportamento pretendido está delimitado;
2. os invariantes afetados estão identificados;
3. testes discriminantes e integração pertinente passam;
4. regressões relevantes foram verificadas;
5. resultados estão ligados ao SHA exato e ao ambiente;
6. limitações e UNKNOWNs estão explícitos;
7. não há defeito crítico conhecido sem disposição formal.

Não se exige prova de todos os comportamentos imagináveis. Exige-se evidência suficiente para o risco real e para a decisão que será tomada.

## 10. Estado de aplicação

Na publicação desta política, o estado formal de referência permanece:

- R0: APROVADO.
- R1 v0.3.22: APROVADO.
- R2 v0.3.22: APROVADO no escopo do oracle independente, conforme closeout vigente.
- R3: NÃO APROVADO / HOLD até decisão formal.
- R4: NÃO INICIADO / NÃO APROVADO.
- R5: NÃO APROVADO.
- Seleção de candidato CHRONOS: NENHUM.
- Produção CHRONOS/V2: BLOQUEADA até R5 vigente.

A política acelera a execução e reduz validação redundante; não muda esses estados.

## 11. Revisão da política

Revisar esta política somente se surgir evidência de que a classificação de risco permitiu defeito relevante escapar, criou custo desproporcional ou conflitou com um requisito de hardware. Mudanças devem ser registradas neste documento e não podem reduzir retroativamente os critérios dos gates já aprovados.
