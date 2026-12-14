# R5 — Dossiê de decisão arquitetural CHRONOS

**Atualização de autoridade — 14/12/2026:** o estado vigente de R5 é **IN PROGRESS — NOT APPROVED**, sem candidato selecionado e sem autorização de produção CHRONOS/V2. A autoridade atual é [R4_R5_PRECONDITIONS_MATRIX_20261214.md](R4_R5_PRECONDITIONS_MATRIX_20261214.md). As marcações “ACCEPTED”, “todos os critérios satisfeitos”, “R5 CLOSED” e a recomendação híbrida nas seções históricas abaixo registram a decisão de 30/11/2026, posteriormente supersedida pelo reset de governança de 04/12 e pela matriz de 14/12. Para a R5 vigente, o híbrido mínimo F é apenas uma proposta a reavaliar contra R1 v0.3.22, R2 v0.3.22 e as limitações R3/R4 atuais; não é candidato aprovado. Nenhuma largura temporal, tipo, agenda, dispatcher ou política de concorrência está selecionada por este dossiê.


> **Nota de governança — 04/12/2026:** este documento preserva o registro técnico/histórico de dossiê de decisão arquitetural e aceite anterior de ADR-0004/0005. Após reset de governança determinado pelo responsável, o estado vigente de R5 é **NÃO APROVADO**. Este closeout/decisão anterior não conta como aprovação atual nem autoriza transição para o próximo gate ou código de produção. Não apagar nem reinterpretar os resultados históricos; revalidá-los contra R1 atual quando aplicável.

**Estado histórico do dossiê:** R5 CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS em 30/11/2026. **Estado vigente do gate R5: NÃO APROVADO** após reset de governança de 04/12/2026.
**Data:** 2026-11-30
**Base:** `main` após PR #1361, merge SHA `285488ee8a234c4df69ce54b5a0a2d5151c31a7d`
**Gate anterior:** R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS
**Decisão de implementação:** PRODUCTION IMPLEMENTATION AUTHORIZED FOR THE SMS VERTICAL SLICE, SUBJECT TO THE IMPLEMENTATION GATES IN THIS CLOSEOUT

> Registro atualizado após decisão explícita do responsável em 30/11/2026. A arquitetura híbrida mínima e a política semântica de tempo exato foram aceitas. P-F continua não prototipado/não medido; nenhuma implementação R3 foi promovida. Este documento consolida a decisão e os limites para o closeout formal R5.

---

## 1. Objetivo de R5

R5 deve converter os contratos R1, o oráculo independente R2, as observações dos protótipos descartáveis R3 e as limitações aceitas em R4 em uma arquitetura de produção coerente e num plano de integração executável.

R5 precisa aprovar explicitamente:

1. modelo de coordenação temporal e ownership;
2. política de representação do tempo e conversão entre domínios, ou limites explícitos para a decisão de baixo nível;
3. política de avanço, sincronização, deadlines e eventos simultâneos;
4. fronteira CPU/barramento e transações suspensíveis;
5. concorrência e isolamento do host;
6. snapshot/restore/replay e limites de suporte;
7. arquitetura da primeira fatia vertical SMS;
8. estratégia de validação, performance, riscos residuais e critérios de saída;
9. ADRs correspondentes.

A aprovação R5 é a autorização para iniciar a implementação de produção. Até lá, o trabalho permanece documental e de decisão.

## 2. Baseline normativa e evidências

| Fonte | Estado | O que permite afirmar | Limite |
|---|---|---|---|
| R1 v0.3.18 | APROVADO | Contratos de monotonicidade, exatidão, avanço limitado, sincronização, deadlines, causalidade, transações, WAIT, IRQ/NMI, snapshot/replay e erros | Não escolhe representação numérica nem estrutura de agenda |
| R2 | APROVADO | Oráculo independente e 256 propriedades/testes determinísticos; modelo de referência usa aritmética exata | Não é runtime, não escolhe algoritmo de produção e não prova hardware |
| R3 P-A | READY FOR R4 | Baseline descartável de avanço por instrução/orçamento | Python sintético; não demonstra desempenho Rust nem compatibilidade de máquina |
| R3 P-D | READY FOR R4 | Evidência candidate-local para agenda/deadlines e ordenação | W05/FUP-01 parcial; snapshots candidate-local |
| R3 P-E | READY FOR R4 | Evidência candidate-local para sincronização sob demanda | Não demonstra sozinho cobertura completa de dependências de máquina |
| R4 | CLOSED WITH ACCEPTED LIMITATIONS | R4-010/C, R4-011 e R4-012 aceitos com limites; W05 parcial, W06 unknown, W07 unknown/blocked e W09 candidate-local preservados | R4-001 foi waived pelo responsável, não PASS; hardware/runtime Rust/frame pacing não foram validados |

### 2.1 Observações quantitativas R3 que não podem ser extrapoladas

- Em um fixture sintético específico de TransactionBook, o caminho compartilhado P-D/P-E ficou aproximadamente 2,1–2,4x acima de P-A. É um sinal de custo daquele fixture, não uma comparação global de arquitetura.
- Os benchmarks W05/W08 medem subconjuntos comparáveis, não todos os caminhos e estados.
- P-D/P-E W09 usam fixtures próprias; `cross_candidate_comparable=false`.
- Os benchmarks foram executados em Python 3.14; não representam runtime Rust, hardware SMS, 60 FPS apresentados, frame pacing, input-to-photon ou underruns.
- CPU-time Windows foi `SKIPPED_COARSE_RESOLUTION`; não inferir comparação cross-platform de CPU-time.

**Conclusão de evidência:** R3 não selecionou P-A, P-D ou P-E e não demonstrou um P-F integrado. Nenhum candidato pode ser declarado vencedor por esses resultados.

## 3. Proposta arquitetural para deliberação

### 3.1 Modelo-alvo recomendado: híbrido mínimo F

Recomenda-se deliberar o híbrido mínimo como **modelo de arquitetura**, não como promoção do protótipo P-F (que não foi implementado/medido).

O modelo contém exatamente três mecanismos temporais, com responsabilidades não sobrepostas:

1. **Avanço limitado até horizonte seguro:** um dispositivo avança em lote somente até o menor limite imposto pelo alvo, horizonte seguro convertido, deadline autônomo, fronteira externa observável ou dependência causal.
2. **Sincronização sob demanda:** antes de uma observação/efeito, sincronizar somente os dispositivos dos quais a operação depende, até o instante causal definido.
3. **Agenda seletiva de deadlines:** agendar apenas transições autônomas que precisem acordar ou limitar o avanço sem observador externo. Não inserir cada T-state, dot ou transição interna de áudio por padrão.

A proposta segue a separação da especificação CHRONOS: representação do tempo, política de avanço/agendamento, granularidade de observação e ordenação causal são dimensões distintas.

### 3.2 Ownership

- **CHRONOS:** tempo virtual comum confirmado, limites seguros, admissão/fechamento causal, arbitragem de deadlines e coordenação de avanço.
- **Z80:** estado arquitetural, semântica de instruções, M-cycles/T-states e microsequência suspensível quando uma fronteira observável exigir.
- **Barramento:** transações pendentes, WAIT, amostragem, commit, ledger de efeitos e conclusão exactly-once.
- **VDP/PSG/YM2413:** estado interno, contadores, fase, registradores e evolução própria.
- **Host:** input físico, GUI, apresentação, áudio físico, filesystem e telemetria; sem autoridade temporal sobre a máquina.

CHRONOS não se torna proprietário dos registradores/estado interno dos dispositivos.

### 3.3 Barramento e CPU

Transações suspensíveis/retomáveis são contrato entre CPU e barramento, não um quarto scheduler. A granularidade de suspensão deve ser a menor exigida por evidência e cenários discriminantes; não fixar universalmente T-state/M-cycle/fase sem necessidade demonstrada.

Preservar separadamente:
- início da operação;
- pontos de amostragem;
- pontos de commit;
- WAIT externo, TW automático Z80 e WAIT de fixture;
- efeitos aplicados e pendentes;
- identidade/generation e recuperação explícita.

Não inventar WAIT interno de VDP/PSG SMS.

### 3.4 Causalidade e simultaneidade

- Ordem causal explícita prevalece sobre ordem incidental de inserção.
- Sequência estável de software desempata somente eventos já classificados como comutativos ou cuja semântica/fase esteja definida.
- Eventos não comutativos com fase física UNKNOWN não recebem prioridade inventada: bloquear/restringir o perfil/operação conforme R1.
- Microstep é ordem lógica de software, não fase física.
- Limite de microsteps é proteção determinística; excedê-lo resulta em erro, nunca descarte.

### 3.5 Representação temporal — política proposta, codificação ainda a provar

Política recomendada:
- aritmética autoritativa exata e determinística;
- contadores locais inteiros por domínio;
- conversões racionais por perfil, preservando resto/fase residual;
- coordenada comum para comparações causais;
- aritmética checked, sem wrap e sem float como verdade temporal;
- frequência, fase inicial, reset phase e incerteza permanecem campos separados.

**Não está aprovado ainda:** largura concreta (`u64`/`u128`), frequência-base, representação interna de razão/resíduo ou intervalo máximo de sessão. Esses itens exigem prova de limites e testes de conversão/overflow antes de congelar o contrato de runtime. Não presumir fase física entre chips a partir de frequências relacionadas.

### 3.6 Agenda — política aprovada conceitualmente, estrutura aberta

A agenda é seletiva. Heap, vetor ordenado, timing wheel, árvore ou agenda local permanecem escolhas de implementação. A escolha deverá ser baseada em workload medido, incluindo inserção, cancelamento/substituição, despacho, densidade, simultaneidade, snapshot, memória, alocações e pior caso. Não escolher estrutura por familiaridade.

### 3.7 Concorrência

- Caminho causal inicialmente serial e determinístico.
- Não criar uma thread por dispositivo.
- Paralelismo somente em tarefas demonstravelmente independentes, com entradas imutáveis/versionadas e resultados identificados por sequência/intervalo.
- Workers não alteram estado virtual confirmado retroativamente.
- Determinismo temporal e ausência de data race são validações separadas.

### 3.8 Snapshot/restore/replay

- Snapshot integral SMS será responsabilidade da integração de máquina posterior a R5; não é demonstrado pelos snapshots P-D/P-E.
- Formato persistente separado das estruturas internas de runtime, versionado e vinculado a perfil/modelo.
- Restore valida tudo antes de publicar estado; falha não deixa máquina parcialmente restaurada.
- Cortes não serializáveis sem ambiguidade retornam `UnsupportedSnapshot`, sem artefato e sem mutação.
- Replay preserva entradas admitidas, ordem lógica, eventos e transações pendentes; nenhuma repetição de efeito committed.

## 4. Matriz de decisão

| Decisão | Proposta | Evidência/justificativa | Estado |
|---|---|---|---|
| Autoridade temporal | CHRONOS único para tempo comum e causalidade | R1 + R2; separação de ownership | ACCEPTED |
| Estado dos dispositivos | Ownership local por subsistema | R1 e arquitetura CHRONOS | ACCEPTED |
| Modelo de coordenação | Híbrido mínimo: avanço limitado + sync sob demanda + deadlines seletivos | Aceite do responsável; composição será validada na fatia integrada; P-F não medido | ACCEPTED; P-F NOT BUILT/MEASURED |
| Caminho causal | Serial inicialmente | Evita ordem dependente do host; paralelismo não provado | ACCEPTED |
| Representação numérica | Inteiros por domínio + conversões racionais exatas/resíduo + coordenada comum | Aceite ADR-0005; largura/base ainda sem prova | POLICY ACCEPTED; CODING OPEN |
| Estrutura de agenda | Não fixada | R1 deixa aberta; benchmarks R3 não selecionam estrutura global | OPEN |
| Eventos simultâneos | Sem precedência inventada em UNKNOWN | R1/R2-T06/T07 | CONTRACT FIXED; PROFILE FACTS OPEN |
| Transações CPU/bus | Retomáveis, sample/commit exactly-once | R1; disposições R4-010/C e R4-011 | ACCEPTED CONTRACT; IMPLEMENTATION GATED |
| Snapshot | Máquina completa após R5, em cortes suportados | R1; R4 aceitou P-D/P-E apenas candidate-local | SCOPE FIXED; FORMAT OPEN |
| Host | Sem autoridade temporal | R1 C11 e especificação | ACCEPTED |
| SMS/SG-1000 | SMS primeiro; SG-1000 após SMS estável | Governança de projeto | FIXED |

## 5. Riscos e decisões adiadas para os gates de implementação

1. **P-F não foi prototipado nem medido — risco aceito pelo responsável.** A primeira fatia vertical integrada validará a composição. Não será exigido experimento P-F descartável antes dela. Essa decisão não equivale a benchmark nem valida desempenho Rust/hardware SMS.
2. **Representação numérica concreta ainda não foi selecionada.** A política exata está clara, mas largura/base/resíduo e limites de sessão precisam de prova.
3. **Estrutura da agenda permanece aberta.** Pode ser uma decisão de implementação pós-R5 somente se o ADR aprovar uma interface semântica independente da estrutura e exigir benchmark antes do congelamento.
4. **Fatos físicos W06/W07 permanecem UNKNOWN/BLOCKED.** Perfis/casos afetados devem ser explicitamente restritos; não podem ser resolvidos por prioridade de software.
5. **Snapshot integral SMS ainda não existe.** Deve ser gate de integração posterior, sem alegação de suporte antes de implementado e testado.

O responsável aceitou explicitamente os riscos e adiamentos acima como limitações de implementação. Eles não bloqueiam o início da primeira fatia integrada, mas bloqueiam o congelamento das decisões técnicas correspondentes e qualquer alegação de suporte/validação antes dos testes definidos. Nenhum desses limites pode ser convertido em PASS.

## 6. Plano de integração pós-R5

A sequência respeita ADR-0003: primeira fatia vertical integrada, não quatro engines independentes.

### Etapa 0 — baseline e harness
- Fixar perfis SMS1 NTSC/PAL cobertos inicialmente, ROM sintética/homebrew de teste e entradas determinísticas.
- Criar harness de trace/hash de estado e comparação com o modelo R2 onde semanticamente aplicável.
- Estabelecer baseline de custo antes de otimizações; separar headless de frame pacing.

### Etapa 1 — núcleo temporal mínimo
- Implementar tipos/aritmética exata, conversões, fase residual, overflow checked e resultados Reached/StoppedAt/Blocked/Failed.
- Implementar watermark/admissão e política de causalidade.
- Interface de deadlines com owner, ID, generation, cancelamento e snapshot.
- Não congelar heap/vector até benchmark direcionado.

### Etapa 2 — Z80 + barramento/memória
- Estado arquitetural e subset semântico explicitamente listado por cenários.
- Microsequência apenas nos ciclos com observação intermediária exigida.
- Transações de memória/I/O retomáveis, WAIT separado, amostragem/commit exactly-once.
- ROM/RAM e mapa mínimo SMS1.

### Etapa 3 — VDP SMS1 + PSG SN76489
- VDP mínimo com counters/registradores/IRQ e raster necessário aos cenários.
- PSG digital com divisores, fase e saída determinística.
- Ambos avançam sob a mesma autoridade temporal; sem relógio independente.

### Etapa 4 — máquina integrada e gate F2
- CPU lê/escreve memória e portas.
- Frame VDP reproduzível.
- IRQ/input seguem contrato.
- PSG produz sequência digital determinística.
- Trace e snapshot identificam estado temporal e dos dispositivos.
- Restore/replay comparado com execução contínua nos cortes suportados.

### Etapa 5 — compatibilidade e refinamento
- Expansão Z80/mappers/VDP dirigida por jogos e testes discriminantes.
- Refinamento temporal somente com evidência observável.
- YM2413 depois de PSG e contrato de áudio estáveis, com evidência Japanese SMS.
- SG-1000 somente após SMS estável.

## 7. Estratégia de validação e performance

- Testes unitários por propriedade R1, sem substituir R2 pelo código de produção.
- Testes cruzados CPU/bus/VDP/PSG e traces determinísticos.
- Restore/replay em transações e eventos pendentes.
- Perfis NTSC/PAL separados.
- Benchmarks A/B com SHA, ambiente, workload e configuração fixos; p50/p95/p99 e pior caso.
- Medir custo por avanço, sincronização, publicação, cancelamento, despacho, memória, alocações e snapshot.
- Métricas separadas: throughput headless, frame pacing real, input-to-photon, áudio físico e underruns.
- Meta de produto: 60 FPS estáveis; headless não prova pacing.
- Jobs SKIPPED/NOT RUN nunca contam como PASS.
- Emuladores de referência acionados seletivamente em impasses; nenhuma implementação isolada é prova de hardware.

## 8. Riscos residuais e veto

| Risco | Tratamento obrigatório |
|---|---|
| Complexidade híbrida exceder benefício | Cada mecanismo tem responsabilidade única; remover mecanismo redundante com evidência |
| P-F sem comparação integrada | Aceite explícito ou experimento descartável adicional; nunca alegar benchmark existente |
| W06/W07 desconhecidos | Restringir perfil/cenário e manter UNKNOWN |
| Representação temporal overflow/deriva | Checked arithmetic, testes de longa duração e conversão/fase |
| Agenda saturada | Capacidade explícita, ResourceExhausted, sem perda silenciosa |
| Snapshot parcial | UnsupportedSnapshot em cortes não suportados; não alegar snapshot integral |
| Host interferir no tempo | Clock virtual independente de CPAL/WGPU/VSync/SO |
| Regressão de desempenho | Pausar features e atribuir custo antes de expandir |

## 9. Registro histórico — critérios declarados satisfeitos em 30/11/2026

**Aviso de supersessão — 14/12/2026:** os checkboxes e o status final abaixo preservam a decisão histórica de 30/11/2026. Eles não representam aprovação de R5 vigente nem autorizam implementação. A autoridade atual é `PROJECT_INSTRUCTIONS.md` e a matriz `R4_R5_PRECONDITIONS_MATRIX_20261214.md`: R5 IN PROGRESS — NOT APPROVED, NONE SELECTED, produção CHRONOS/V2 NOT AUTHORIZED. Os critérios históricos não foram reavaliados nem promovidos automaticamente.

- [x] (Registro histórico) Responsável aceita formalmente a arquitetura híbrida mínima em 30/11/2026 (ADR-0004).
- [x] (Registro histórico) Responsável aceita a ausência de P-F medido como risco residual; a composição será validada na primeira fatia vertical integrada (ADR-0004).
- [x] (Registro histórico) Política semântica de tempo exato aprovada (ADR-0005); prova da codificação concreta permanece gate obrigatório antes de congelar tipos.
- [x] (Registro histórico) Interface semântica/política seletiva de deadlines aceita; estrutura de dados permanece aberta e será escolhida por benchmark.
- [x] (Registro histórico) Ownership CPU/bus/dispositivos/CHRONOS aprovado.
- [x] (Registro histórico) Caminho causal serial inicial e política restritiva de workers aprovados.
- [x] (Registro histórico) Limites W05/W06/W07/W09 e restrições de perfil aceitos sem promoção indevida.
- [x] (Registro histórico) Snapshot integral SMS atribuído à integração posterior, com critérios verificáveis.
- [x] (Registro histórico) ADR-0004 e ADR-0005 aceitos; plano de integração aprovado como sequência-alvo.
- [x] (Registro histórico) Riscos residuais e estratégia de validação aceitos.

**Status registrado em 30/11/2026 (histórico, supersedido):** R5 CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS, conforme decisão explícita daquele momento. A afirmação de aprovação da arquitetura/ADRs e a autorização da primeira fatia integrada SMS não descrevem a governança vigente. Desde o reset de 04/12/2026, prevalece o estado indicado no cabeçalho: R5 IN PROGRESS — NOT APPROVED; candidato NONE SELECTED; produção CHRONOS/V2 NOT AUTHORIZED.

## 10. Fontes internas de autoridade

- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` — R1 v0.3.18 aprovada.
- `SUN-V2/docs/temporal-core/R2_CLOSEOUT.md` e `R2_REFERENCE_MODEL.md` — modelo de referência independente.
- `SUN-V2/docs/temporal-core/R3_CLOSEOUT.md` — evidências e limites P-A/P-D/P-E.
- `SUN-V2/docs/temporal-core/R4_ADVERSARIAL_REVIEW.md` — closeout R4 e limitações aceitas.
- `SUN-V2/docs/temporal-core/CHRONOS_MINIMAL_HYBRID_SPEC.md` — três mecanismos e fronteiras de responsabilidade.
- `SUN-V2/docs/temporal-core/CHRONOS_ARCHITECTURE_EVALUATION.md` — modelos concorrentes e riscos.
- `SUN-V2/docs/decisions/ADR-0003-minimal-vertical-slice.md` — estratégia de primeira fatia vertical.


## 11. Registro formal do aceite do responsável — 30/11/2026

**Declaração recebida:** “Sim, aceito a arquitetura hibrida mínima”.

**Decisão registrada:**
- Arquitetura CHRONOS aceita como híbrido mínimo com três mecanismos ortogonais: avanço limitado por horizonte seguro, sincronização sob demanda e agenda seletiva de deadlines autônomos.
- Ausência de P-F descartável e medido aceita como risco residual; a composição será validada na primeira fatia vertical integrada.
- Política semântica de tempo exato aceita; codificação concreta permanece sujeita a prova e benchmark.
- Ownership, caminho causal serial inicial, restrições de host e estratégia de primeira fatia vertical aceitos.
- W05 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 candidate-local e R4-001 WAIVED BY OWNER permanecem inalterados.
- Snapshot integral SMS, validação de runtime Rust, hardware e frame pacing permanecem trabalho futuro; não há alegação de PASS.

**Autorização resultante:** iniciar a primeira fatia vertical integrada SMS conforme etapas deste dossiê. A implementação deverá provar a codificação temporal concreta e escolher a estrutura de agenda por benchmark antes de congelá-las. Nenhum escopo SG-1000 antecipado.

**Limite:** este aceite não autoriza marcar jobs SKIPPED/NOT RUN como PASS, não altera R1/R2/R4 e não afirma que a primeira fatia já foi implementada ou validada.
