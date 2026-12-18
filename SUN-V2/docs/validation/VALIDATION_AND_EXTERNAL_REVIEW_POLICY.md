# SUN V2 — política de validação e auto-revisão (modelo SOLO)

**Estado:** diretriz permanente do projeto
**Escopo:** SUN V2, gates CHRONOS, subsistemas de emulação e compatibilidade de jogos
**Modelo de execução e revisão:** SOLO — único implementador, auto-revisão técnica interna
**Revisões de terceiros:** não solicitar, não exigir e não incorporar como etapa de PR ou gate
**Restrição de validação:** não há orçamento ou infraestrutura para testes comparativos em consoles físicos

## 1. Objetivo

Definir como o SUN V2 valida mudanças por contratos, testes reproduzíveis, CI vinculada ao SHA exato, rastreabilidade e auto-revisão adversarial pelo único implementador.

O modelo SOLO é uma decisão explícita de governança. PRs são usadas para isolamento, histórico, CI e rastreabilidade; não representam solicitação de revisão externa. Não atribuir reviewers, solicitar aprovações, importar pareceres de terceiros nem bloquear integração aguardando revisão externa.

A ausência de hardware físico é uma restrição operacional assumida, não uma alegação de que testes de software provam fidelidade elétrica. Toda conclusão deve declarar a classe e os limites da evidência.

## 2. Auto-revisão técnica obrigatória

### 2.1 Responsabilidade única

- O mesmo implementador executa a implementação, a revisão adversarial do diff e a disposição dos findings.
- Não há requisito de aprovação humana ou de IA de terceiros.
- Não solicitar Gemini, Claude, Codex Review, consultores ou outros terceiros como revisores do projeto.
- Ferramentas automatizadas de lint, análise estática, compilação, testes e CI são validações técnicas, não revisores.
- Emuladores de referência são fontes de observação comparativa sob demanda; não são revisores, aprovadores nem autoridade absoluta.

### 2.2 Procedimento de auto-revisão

Antes de considerar uma PR pronta:

1. Ler o diff completo contra a base da PR e verificar todos os arquivos alterados, inclusive workflows, documentação, fixtures e scripts.
2. Conferir contratos, invariantes, ownership, causalidade, determinismo, tratamento de erros, compatibilidade e superfícies públicas.
3. Buscar efeitos colaterais, caminhos de bypass, estados não cobertos, ordenação não determinística, overflow, falhas parciais e divergências entre documentação e implementação.
4. Executar `git diff --check`, formatador, Clippy com `-D warnings`, testes pertinentes por subsistema, testes do workspace e Release conforme a classificação de impacto.
5. Conferir os resultados de CI no SHA exato da PR. Um run de outro SHA não valida o HEAD atual; ausência de check e `SKIPPED` nunca são `PASS`.
6. Confirmar que o `quality-gate` agrega todos os jobs obrigatórios para a classificação de impacto da PR, incluindo testes multiplataforma quando aplicáveis.
7. Registrar findings como corrigidos, não reproduzidos, falso positivo ou limitação aceita, sempre com justificativa e evidência.
8. Registrar explicitamente o SHA revisado, os checks PASS, os SKIPPED não aplicáveis e os limites que permanecem.
9. Se uma correção alterar o HEAD, repetir os checks aplicáveis no novo SHA; não transportar aprovação de um SHA anterior.
10. Não fazer merge enquanto houver check aplicável falho, ausente ou SKIPPED.

### 2.3 Critério de encerramento

A auto-revisão é concluída quando o diff integral foi examinado pelo implementador, os findings foram dispostos, os checks aplicáveis estão PASS no HEAD exato e a documentação normativa corresponde ao estado real. Nenhuma aprovação de terceiro é necessária ou permitida como requisito do fluxo SOLO.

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

Esta política não altera retroativamente gates aprovados nem relaxa seus critérios técnicos. Ela define o método SOLO de auto-revisão e obtenção de evidências:

- R0/R1/R2 preservam seus registros e resultados originais.
- R3/R4 são avaliados por auto-revisão adversarial interna, testes e evidência reproduzível; revisão de terceiros não faz parte do processo SOLO.
- R5 exige decisão arquitetural explícita do responsável, com CI, testes, evidências e findings devidamente dispostos; não há revisão externa nem aprovação de terceiros.
- Nenhum código de produção CHRONOS/V2 antes da aprovação R5.
- Testes de console físico não são exigidos para R4, R5 ou para os gates posteriores; UNKNOWNs físicos permanecem documentados e são tratados conforme impacto em jogos.

Documentos relacionados:
- `SUN-V2/PROJECT_INSTRUCTIONS.md`
- `SUN-V2/README.md`
- `SUN-V2/ROADMAP.md`
- `SUN-V2/docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`
