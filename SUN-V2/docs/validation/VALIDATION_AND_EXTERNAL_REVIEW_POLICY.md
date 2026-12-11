# SUN V2 — política de validação e revisão externa

**Estado:** diretriz permanente do projeto
**Escopo:** SUN V2, gates CHRONOS, subsistemas de emulação e compatibilidade de jogos
**Revisor externo padrão:** Gemini
**Restrição de validação:** não há orçamento ou infraestrutura para testes comparativos em consoles físicos

## 1. Objetivo

Definir como o SUN V2 obtém revisão técnica externa e evidência de compatibilidade sem depender de revisores humanos, consoles físicos ou equipamentos especializados de coleta.

A ausência de hardware físico é uma restrição operacional assumida, não uma alegação de que testes de software provam fidelidade elétrica. Toda conclusão deve declarar a classe e os limites da evidência.

## 2. Revisão externa por IA

### 2.1 Gemini como revisor padrão

- Não haverá requisito de revisor humano para PRs, mudanças arquiteturais ou gates.
- Quando for solicitada revisão externa, o **Gemini será o revisor técnico padrão**.
- Outras IAs poderão ser acionadas quando houver disponibilidade de créditos/tokens e benefício técnico claro.
- A revisão externa não precisa ocorrer em toda alteração documental ou correção trivial; será usada conforme risco, complexidade e exigência do gate.

### 2.2 Publicação integral, preflight e congelamento do SHA

**Regra mandatória:** a revisão externa só pode ser solicitada depois que todo o material necessário à avaliação estiver publicado na branch `main`. Não basta que o README ou o relatório-resumo esteja disponível.

1. Elaborar uma lista de escopo antes de pedir a auditoria: código, testes, fixtures, corpora, runners/scripts, benchmarks, workflows, documentação normativa, matrizes, relatórios, logs e manifestos que o auditor precisa examinar.
2. Concluir cada alteração em branch e PR para `main`; executar auto-revisão, `git diff --check` e os checks proporcionais. Não fazer merge com checks obrigatórios pendentes, falhos ou SKIPPED. Para mudanças somente documentais, revisar conteúdo, links, consistência e higiene do diff; testes Rust não são exigidos sem justificativa.
3. Fazer merge de todas as PRs que compõem o pacote. Nenhum artefato obrigatório pode permanecer apenas em branch, PR aberta, commit local, anexo da conversa ou link temporário.
4. Depois do último merge, congelar e registrar o SHA completo de `main`. Todos os caminhos e referências do brief devem resolver nesse mesmo SHA; não combinar documentos, código ou resultados de SHAs diferentes.
5. Executar preflight de existência e acessibilidade: abrir os arquivos completos, verificar links e caminhos, confirmar acesso aos testes/fixtures/corpora/runners e conferir a geração de um ZIP integral a partir do SHA congelado. Se o auditor não puder navegar no GitHub, entregar esse ZIP e o brief juntos.
6. Excluir do pacote apenas itens que não podem ser distribuídos (ROMs, BIOS, segredos, credenciais e artefatos privados), registrar as exclusões e declarar o impacto delas no escopo. Não chamar o pacote de completo em relação ao que foi excluído.
7. Entregar URL do repositório, branch `main`, SHA completo, lista de caminhos, escopo, perguntas, critérios de aceite, comandos de reprodução e limitações conhecidas.
8. O auditor deve separar arquivos solicitados de arquivos efetivamente inspecionados e declarar SHA examinado, itens inacessíveis/não encontrados, testes e workflows verificados e limites de acesso.
9. Se material obrigatório estiver ausente, truncado ou inacessível, não iniciar a auditoria dependente dele: corrigir/publicar primeiro. Se a limitação surgir durante a avaliação, classificar o resultado como `BLOCKED` ou `INCONCLUSIVE — INSUFFICIENT ACCESS/EVIDENCE`; ausência de acesso não é defeito técnico nem prova de aprovação/reprovação.
10. Manter o SHA congelado durante a rodada. Correções posteriores entram por branch/PR; se afetarem o escopo, publicar novo SHA e repetir a avaliação sobre o estado atualizado.
11. Parecer externo não substitui CI/testes e não aprova gate. A decisão permanece explícita e pertence ao responsável pelo projeto.

**Gate de prontidão:** somente solicitar/iniciar a revisão quando o preflight terminar como `READY FOR EXTERNAL AUDIT`. Caso contrário, registrar `NOT READY / BLOCKED` e as pendências exatas. Preparar um prompt internamente não constitui início da auditoria.

### 2.3 Autoridade e tratamento dos pareceres

- Gemini é o revisor externo técnico principal, não uma autoridade infalível.
- Um parecer favorável não substitui CI, testes, benchmarks, contratos aprovados ou critérios de saída do gate.
- Achados do Gemini não são automaticamente verdadeiros: devem ser classificados, analisados e reproduzidos quando possível.
- A disposição final de cada finding deve ser registrada: corrigido, confirmado sem correção, não reproduzido, falso positivo ou aceito como limitação, com justificativa e evidência.
- A aprovação de gate permanece uma decisão explícita do responsável pelo projeto, baseada no conjunto de evidências; não é concedida automaticamente pela IA.
- Revisões humanas não são requisito de passagem. Outras IAs são complementares e condicionadas a disponibilidade.

## 3. Validação sem consoles físicos

O projeto não dispõe, no momento, de orçamento para consoles reais, placas de captura, analisadores lógicos ou equipamentos de coleta. Portanto:

- Testes em hardware físico não são pré-requisito, critério obrigatório de gate ou bloqueador geral do SUN V2.
- Não planejar aquisições de consoles ou instrumentação como dependência para fechar R4/R5 ou validar a primeira fatia.
- Não declarar medição física, precisão elétrica, fase entre chips ou microtiming como comprovados sem evidência correspondente.
- Usar documentação técnica primária, esquemas e manuais disponíveis, testes automatizados, modelos de referência independentes, ROMs de diagnóstico e observações reproduzíveis em software.
- Imagens, vídeos e gravações de áudio de consoles reais encontrados publicamente podem complementar a análise. Registrar URL/origem, título, sistema/região, contexto, método de comparação e limitações. A captura pode evidenciar pixels ou som apresentados, mas normalmente não comprova estados internos, fase elétrica ou timing de barramento.
- Ausência de medição física deve permanecer explícita como limitação/UNKNOWN quando relevante; não deve ser disfarçada como FACT.

## 4. Emuladores de referência: uso seletivo, não rotina

Emuladores de terceiros são **oráculos comparativos sob demanda**, não autoridade absoluta e não substitutos de fontes primárias.

Acioná-los principalmente quando ocorrer uma destas situações:

1. impasse semântico ou técnico em comportamento de hardware;
2. divergência entre contratos, documentação, testes ou modelos;
3. bug difícil de localizar ou regressão;
4. incompatibilidade reproduzível em um jogo específico;
5. necessidade de caracterizar um port, homebrew, conversão ou hack.

Não é necessário executar todos os emuladores em toda campanha ou em cada commit. Selecionar a referência que efetivamente suporte o sistema, perfil, subsistema e comportamento investigado. Quando a questão for crítica ou houver divergência entre implementações, triangular com uma segunda referência independente.

Para cada uso, registrar:

- nome do emulador, versão e commit/revisão;
- sistema, revisão/perfil regional e configuração;
- ROM/título e SHA-256;
- estado inicial, cenário e sequência de inputs;
- ponto de observação (registradores, memória, trace, frame, áudio, timing observável);
- resultado, primeira divergência e método de comparação;
- limitações conhecidas do emulador e classificação FACT/OBSERVATION/HYPOTHESIS/UNKNOWN.

**Regra epistemológica:** comportamento coincidente entre emuladores é evidência de compatibilidade entre implementações, não prova física independente. Não decidir por votação/maioria e não promover automaticamente uma observação de emulador a FACT de hardware.

## 5. Compatibilidade de jogos atuais e futuros

A prioridade de desenvolvimento permanece:

1. Sega Master System (SMS);
2. SG-1000 após estabilização do SMS;
3. Game Gear e sistemas Sega de 16 bits conforme fases futuras aprovadas.

A estratégia de longo prazo, porém, não se limita aos catálogos comerciais originais. O SUN pretende oferecer suporte apurado a jogos contemporâneos da comunidade, incluindo homebrew, ports, conversões e hacks.

- O Mega Drive continua recebendo novos jogos, ports e hacks; sua comunidade ativa deve ser considerada na futura matriz de compatibilidade.
- O Sega CD tem atividade menor, mas permanece relevante especialmente para títulos que exploram áudio digital e recursos de CD.
- O 32X tem recebido conversões e ports tecnicamente ambiciosos. Sua compatibilidade futura é um objetivo explícito, não uma expansão imediata do escopo atual.
- Alguns desses títulos podem ter o PicoDrive como principal ou único emulador prático de referência disponível. Quando isso ocorrer, usar o PicoDrive para investigar compatibilidade e bugs daquele jogo, registrando sua versão e limitações. Não descartá-lo por não ser a referência escolhida para outro sistema ou subsistema.
- A seleção de jogos-alvo deverá considerar títulos comerciais, homebrew, ports e hacks; prioridade por jogo deve ser justificada por relevância, cobertura de hardware e impacto técnico.

Essa estratégia não altera a sequência de gates nem autoriza antecipar Mega Drive, Sega CD ou 32X antes da estabilização e aprovação das fases anteriores.

## 6. Classes de evidência

| Classe | Significado | Exemplo |
|---|---|---|
| FACT | Fonte primária ou resultado formalmente demonstrado e reproduzível | Definição em manual oficial; propriedade matemática testada no modelo independente |
| OBSERVATION — emulator | Comportamento observado em versão identificada de emulador | BlastEm/PicoDrive apresenta um frame ou resultado de registrador |
| OBSERVATION — public capture | Conteúdo visível/audível em gravação pública de hardware real | Captura de vídeo/áudio com origem e contexto registrados |
| HYPOTHESIS / INFERENCE | Explicação ainda não demonstrada | Hipótese para divergência de timing observada |
| UNKNOWN | Evidência insuficiente ou contraditória | Fase física entre chips sem medição disponível |

Uma observação de emulador pode sustentar um teste diferencial ou uma hipótese de compatibilidade. Não comprova por si só que o hardware real se comporta da mesma forma.

## 7. Critérios de desempenho

A ausência de consoles físicos não reduz os critérios de desempenho do SUN:

- manter meta de 60 FPS estáveis (16,67 ms/frame);
- medir headless e frame pacing apresentado separadamente;
- registrar p50/p95/p99, pior caso, ambiente e SHA;
- medir input-to-photon e continuidade/underruns de áudio quando houver host integrado;
- não usar throughput headless como prova de experiência a 60 FPS;
- interromper novas features se a meta cair até localizar e corrigir o gargalo.

## 8. Relação com gates e documentos de autoridade

Esta política não altera retroativamente gates aprovados nem relaxa seus critérios técnicos. Ela define o método viável de revisão externa e obtenção de evidências:

- R0/R1/R2 preservam seus registros e resultados originais.
- R3/R4 podem usar revisão Gemini vinculada ao SHA completo publicado em `main`; não há requisito de revisor humano.
- R5 continua exigindo aprovação arquitetural explícita do responsável, com relatório Gemini, CI, testes, evidências e findings devidamente dispostos.
- Nenhum código de produção CHRONOS/V2 antes da aprovação R5.
- Testes de console físico não são exigidos para R4, R5 ou para os gates posteriores; UNKNOWNs físicos permanecem documentados e são tratados conforme impacto em jogos.

Documentos relacionados:
- `SUN-V2/PROJECT_INSTRUCTIONS.md`
- `SUN-V2/README.md`
- `SUN-V2/ROADMAP.md`
- `SUN-V2/docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`
