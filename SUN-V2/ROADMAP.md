# SUN V2 — roadmap de execução

**Sistema inicial:** Sega Master System (SMS)

**Arquitetura temporal:** CHRONOS — híbrido mínimo, sujeito aos gates técnicos
**Status:** R0 APROVADO; R1 APROVADO (v0.3.18, PR #1281); R2 APROVADO E MERGED (PR #1283); R3 FECHADO — NO CANDIDATE SELECTED; **R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS**; **R5 CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS, por decisão do responsável em 30/11/2026**. ADR-0004 e ADR-0005 aceitos. P-F não foi prototipado/medido; ausência aceita como risco residual para validação da composição na primeira fatia vertical integrada. Codificação temporal concreta e estrutura da agenda permanecem sujeitas a prova/benchmark. R4-001 = WAIVED BY OWNER (não PASS); W05 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 P-D/P-E candidate-local. Consulte [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md), [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md) e [R5_ARCHITECTURE_DECISION_DOSSIER.md](docs/temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md). A primeira fatia vertical integrada SMS está autorizada após o closeout R5; prova da representação temporal e benchmark da agenda permanecem gates de implementação.
**Estratégia:** componentes mínimos com contratos sólidos; integração vertical de produção autorizada após R5, com validação incremental por subsistema

**Snapshot histórico de 25/11/2026 (anterior ao fechamento R3):** R0 APROVADO; R1 APROVADO em 24/11/2026 (v0.3.18, PR #1281); R2 APROVADO E MERGED em 25/11/2026 (256/256 Linux/Windows, mutation PASS, CI #10798, merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`); R3 EM ANDAMENTO — CI #11116 no HEAD `3955ddd9ed15d35dbd5bc4c6fabec7c1da0fa667`: 206/206 testes R3 e 256/256 R2 por OS; 351 pontos por OS; corpus canônico 119/1.483 e replayável 25/134, equivalência byte a byte Linux/Windows. W06 físico UNKNOWN; W07 relação B/C UNKNOWN. Este registro é histórico; o estado vigente está em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md).

**Branch de trabalho:** `architecture/sun-v2-foundation`

**R0:** [parecer de fechamento](docs/temporal-core/R0_CLOSEOUT.md) · [Issue #1267](https://github.com/leonardo201800478/SUN/issues/1267)

---

## 1. Decisão de execução

O SUN V2 será construído por **fatias verticais pequenas e mensuráveis**, não por uma longa sequência de componentes isolados e tampouco por uma implementação monolítica de toda a máquina.

A proposta do usuário — CPU, VDP e áudio mínimos com base sólida, refinados progressivamente — é adotada com um ajuste importante:

> Os componentes serão mínimos em escopo funcional, mas nascerão integrados aos contratos temporais, de barramento, snapshot e observabilidade. Não serão protótipos atômicos que precisem ser reescritos quando a sincronização real começar.

Com o closeout formal R5 concluído, a primeira fatia executável de produção deve conter CPU Z80 mínima, barramento/memória/cartucho mínimos, VDP SMS mínimo e PSG SN76489 mínimo, todos sob CHRONOS. A composição será validada nessa fatia; P-F descartável prévio não é exigido. A codificação temporal concreta exige prova/testes diferenciais e a estrutura de agenda exige benchmark antes de serem congeladas. A primeira publicação CHRONOS/Z80 (#1368) é uma fatia técnica parcial e não equivale à máquina SMS integrada nem ao Gate F2.

O YM2413 entra depois que o caminho PSG, os contratos de áudio multi-fonte e as evidências específicas do perfil Japanese SMS estiverem definidos. Não será usado para atrasar a primeira fatia, mas sua integração futura será prevista desde o desenho do contrato de áudio.

## 2. O que muda em relação à V1

A V1 já contém muito conhecimento funcional aproveitável: semântica Z80, memória/cartucho, I/O, VDP SMS, PSG, mixer, resampler, runtime e testes. Isso reduz o risco de pesquisa e fornece referências comparativas. Não significa que seus componentes possam ser copiados como blocos prontos para o V2.

A diferença fundamental é a ordem de construção e o contrato de integração:

| Dimensão | V1 — conhecimento existente | V2 — direção |
|---|---|---|
| CPU | `Z80::step` continua atômico; a V1 também possui `Z80MicroSequencer` retomável, ativo em `SmsTemporalMachine`, mas com cobertura delimitada e não equivalente a precisão elétrica universal | Estado arquitetural e semântica correta desde o início; microsequência apenas nas operações temporalmente observáveis |
| Barramento | Handshake com request ID, WAIT acumulado e conclusão agendada; WAIT adicional é fixture, I/O/INT têm TW automáticos e WAIT físico não é amostrado pela máquina SMS V1 | Contrato explícito de transação, timestamp, observação, WAIT quando exigido por evidência e efeito exactly-once |
| VDP | SMS1 integrado ao Scheduler em scanline/span; 228 T-states/342 HPos, boundaries T13–T17 e HBlank seletivo; sem fetch por dot universal; SMS2 HBlank/raster-write não caracterizado | Núcleo funcional mínimo conectado a limites causais desde o primeiro protótipo; granularidade adicional só por evidência |
| PSG | Core digital integrado; divisor /16, fase e LFSR; período de tom <=1 tratado como nível alto; perfil PAL-M V1 usa clock NTSC em conflito com modelo MAME | Core isolável, avanço por tempo explícito, fase preservada e saída temporizada que permita comparar blocos |
| FM | Caminho opcional Japanese SMS, core/serviço serial e PCM de compatibilidade já existem; qualidade sonora não aprovada e C-Sync/DAC/placa ainda pendentes | Core separado e integração posterior, condicionada ao perfil físico, clock/fase, $F0–$F2, MO/RO e mixer |
| Scheduler | MachineTime u128, razões racionais, ordenação e snapshot do Scheduler existem; snapshot isolado não é save state completo da máquina; stress histórico precisa ser vinculado ao SHA executado | CHRONOS especificado/testado antes de virar dependência de todos os componentes |
| Validação | Testes por subsistema e integração acumulados em diferentes etapas | Modelo de referência independente, testes por componente e testes cruzados em cada fatia vertical |
| Performance | Otimizações sobre runtime integrado | Baseline desde a primeira fatia, atribuição de custo por componente e orçamento antes de adicionar mecanismos |

**O que não muda:** o conhecimento da V1 continua valioso. Testes, vetores, ROMs de diagnóstico, resultados reproduzíveis e documentação podem orientar o V2, desde que origem, licença, SHA e limitações sejam registrados. O código legado não será dependência nem será copiado sem análise e reimplementação independente.

## 3. Regras de construção

1. **Mínimo não significa improvisado.** Cada componente começa com um contrato estável e uma lista explícita de funcionalidades incluídas/excluídas.
2. **Integração na primeira fatia pós-R5.** Não deixar CPU, VDP e áudio isolados por meses depois da autorização de produção; conectá-los conforme os contratos e ADRs aprovados.
3. **Uma autoridade temporal.** Nenhum componente avança seu próprio relógio de máquina de forma independente.
4. **Precisão proporcional.** Modelar detalhe temporal quando ele altera gameplay, interação observável ou resultado de teste; manter o restante atômico quando seguro.
5. **Sem falsa completude.** “Compila”, “renderiza uma tela” e “emite áudio” não significam fidelidade temporal.
6. **Oráculos de emulação sob demanda.** BlastEm, ares, Gearsystem, Genesis Plus GX, PicoDrive e outras referências especializadas não serão executados como bateria rotineira nem tratados como verdade absoluta. Acioná-los quando houver impasse semântico/técnico, divergência difícil, bug ou incompatibilidade reproduzível em jogo; selecionar a implementação pertinente ao sistema/subsistema e registrar versão/commit e cenário. Divergências devem ser confrontadas com documentação, testes independentes e outras implementações quando necessário. Não há exigência de comparação com console físico.
7. **Sem hardware físico como pré-requisito.** O projeto não dispõe de consoles, instrumentos de captura ou orçamento para medições físicas. A validação usará documentação, testes reproduzíveis, emuladores de referência acionados seletivamente e capturas públicas de áudio/vídeo/imagem quando disponíveis. Essa limitação deve ser explícita; não alegar precisão elétrica ou física que não foi medida.
8. **Sem duplicação permanente.** Protótipos são descartáveis; cada componente terá uma única implementação ativa no V2 após aprovação.
9. **Medição desde cedo.** Cada fatia terá custo de CPU, memória, eventos, sincronizações, alocações, áudio e frame time medidos.
10. **Sem host no caminho causal.** Slint, WGPU, CPAL, VSync e o SO não comandam o tempo virtual.
11. **Sem expansão prematura.** SMS fecha primeiro; SG-1000 será o segundo piloto de generalização.

## 4. Roadmap por fases

### Fase 0 — inventário V1 e fechamento de evidências (R0)

**Status: concluída — 24/11/2026**

O gate R0 foi aprovado no escopo documental. O parecer completo está em [R0_CLOSEOUT.md](docs/temporal-core/R0_CLOSEOUT.md); a issue [#1267](https://github.com/leonardo201800478/SUN/issues/1267) foi encerrada.

Entregas:
- baseline V1 congelada em 207ccc4cebbc4f8c0aed45c68262eae963491689;
- inventário V1→V2 e matriz de evidências revisados;
- fontes primárias Z80, clocks, áudio e limites observáveis VDP documentados;
- comparação arquitetural com snapshots de MAME, Ares, Gearsystem, BlastEm e Genesis Plus GX;
- incertezas PAL-M, WAIT externo, fases elétricas, microtiming VDP e pipeline analógico classificadas como UNKNOWN/adiáveis por perfil;
- testes discriminantes definidos para R2 e para protótipos dependentes.

**Limites da aprovação:** R0 não certifica fidelidade física universal, não escolhe representação temporal nem estrutura de agenda e não autoriza código de produção.

**S0 da V1:** encerrado como não executado e fora dos gates. Não procurar ROM OutRun, executar/corrigir script, repetir medições ou criar benchmark substituto.

### Fase 1 — contratos temporais (R1)

**Status: CONCLUÍDA — APROVADA em 24/11/2026.**

Conteúdo normativo v0.3.18 aprovado no SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76` e publicado na `main` pela PR #1281 (merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`). Issue #1270 encerrada. A aprovação cobre o contrato documental; não autoriza R2 além de seu próprio gate, protótipos R3 ou código de produção.

Entregas:
- contratos verificáveis de monotonicidade, conversões, progresso local, H_d, watermark e avanço limitado;
- sincronização sob demanda e dependências causais;
- deadlines, simultaneidade, microsteps e UNKNOWN sem precedência inventada;
- transações retomáveis, amostragem/commit exactly-once e WAIT;
- IRQ/NMI/acknowledge, snapshot/restore, replay, erros e independência do host;
- classificação FACT/OBSERVATION/HYPOTHESIS/INFERENCE/UNKNOWN e rastreabilidade;
- revisão adversarial e critérios formais de saída.

**Gate R1:** APROVADO. Critérios da seção 14 atendidos no conteúdo v0.3.18; revisão externa registrada para o SHA exato, sem major issues, conforme o processo vigente à época; aprovação explícita do responsável registrada na issue #1270. Nenhuma alteração posterior deste registro modifica a semântica normativa aprovada.

### Fase 2 — modelo de referência independente (R2)

**Status: GATE APROVADO E MERGED — PR #1283, merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`; CI #10798 validou 256/256 Linux e Windows, mutation PASS, documentação e Actionlint.** Consulte [R2_CLOSEOUT.md](docs/temporal-core/R2_CLOSEOUT.md), [R2_REFERENCE_MODEL.md](docs/temporal-core/R2_REFERENCE_MODEL.md) e [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md).

Entregas:
- oráculo simples e independente do algoritmo/representação candidata;
- propriedades executáveis de monotonicidade, conversão, chunk invariance, avanço seguro, causalidade, deadlines, transações, WAIT, IRQ/NMI, snapshot/restore e replay;
- cenários adversariais com seeds, perfil, entradas, primeira divergência e estado mínimo reproduzível;
- UNKNOWN físico preservado como indeterminação/restrição, nunca promovido a FACT.

**Gate R2:** APROVADO e merged em `main` pelo commit `18b4352e16cf6ab275c4923a30acc3124754a1b0`, após CI #10798 verde e fechamento dos findings documentais. A aprovação autoriza somente a fase R3 de protótipos descartáveis; produção continua proibida antes de R5.

### Fase 3 — protótipos temporais descartáveis (R3)

**Status:** pacote R3 concluído e registrado em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md). **READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.** W05/W03-W04/W08/W09 têm comparação funcional e custo para os subconjuntos suportados; diferenças, ausências e não comparabilidades permanecem explícitas. W06 UNKNOWN; W07 UNKNOWN/BLOCKED. Benchmarks são Python sintético, não validam Rust nativo, hardware SMS ou frame pacing.

Entregas:
- comparar P-A, P-D e P-E sob semântica, cenários e cargas equivalentes;
- implementar P-F apenas se os modelos simples demonstrarem lacuna real;
- comparar custo de avanço, sincronização, deadlines, cancelamento, dispatch, microsteps, snapshot/restore, alocações e memória;
- medir p50/p95/p99 e pior caso em cargas esparsas/densas;
- descartar alternativas sem ganho demonstrável e registrar hipóteses falsificadas/sustentadas.

Protótipos R3 são descartáveis: não são a primeira fatia integrada, não viram código de produção e não autorizam integração permanente de CPU/VDP/PSG.

**Gate R3:** pacote de comparação reproduzível, com lacunas classificadas e custo/limitações documentados. Fechado como READY FOR R4 ADVERSARIAL REVIEW; decisão NO CANDIDATE SELECTED. R4 ainda deve tentar refutar as evidências e classificações.

### Fase 4 — revisão adversarial e aprovação arquitetural (R4/R5)

- **R4 — CLOSED / APPROVED WITH ACCEPTED LIMITATIONS:** decisão formal do responsável registrada em `docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`. R4-001 foi dispensado pelo responsável (WAIVED BY OWNER; não PASS); R4-003/W05 foi encerrado como PARTIAL — ACCEPTED LIMITATION; R4-010/C, R4-011 e R4-012 foram aceitos com limites. W09 continua candidate-local, W06 UNKNOWN e W07 UNKNOWN/BLOCKED. Não solicitar nova revisão Gemini para repetir findings já conhecidos; reabrir somente por evidência nova/material.
- **R5 — CLOSED / APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS:** ADR-0004 e ADR-0005 foram aceitos em 30/11/2026 e publicados pela PR #1364 (merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`). P-F não foi prototipado/medido; a ausência foi aceita como risco residual para validação na primeira máquina SMS integrada. Codificação numérica e agenda continuam sujeitas a prova/benchmark.

**Gate R5:** APROVADO e publicado pela PR #1364. A aprovação autoriza a implementação da primeira fatia vertical SMS, respeitando os gates técnicos de cada subsistema; não aprova automaticamente precisão elétrica, codificação temporal concreta, performance ou compatibilidade de jogos.

### Fase 5 — primeira fatia vertical mínima de produção (pós-R5)

**Status em 01/12/2026:** a PR #1368 publicou a fatia técnica inicial CHRONOS/Z80 (merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`); a PR #1371 publicou a fundação `sun-chronos-coordinator` (main SHA `f523b8ece9ec3e94f5fcedbe5b935b77de5cd0b5`); a PR #1372 adicionou o cross-check independente de 12 vetores R2 (squash SHA `8d5546f3215376378f587d7be835b1f710e63e6c`). O coordenador ainda não orquestra participantes nem executa dispositivos. Esta fatia também endurece `validate_outcome`: um deadline, boundary externo ou limite causal pendente no endpoint impede `Reached(T)`, mesmo quando o limite selecionado é igual ao alvo. Ainda não existe máquina SMS integrada: faltam integração do coordenador com Z80/adapter, mapa/decode de memória/cartucho, snapshot composto, VDP SMS e PSG. F2 permanece NOT RUN/BLOCKED.

A primeira fatia completa será pequena, mas conterá os quatro elementos conectados:

| Elemento | Escopo mínimo inicial | O que fica fora inicialmente |
|---|---|---|
| CPU Z80 | Registradores essenciais, fetch/decode/execute de um subconjunto documentado, flags e duração nominal correta; bus requests explícitos nas operações que precisam ser observadas | Cobertura ampla de opcodes/prefixos não necessários ao cenário inicial; fases internas sem consumidor |
| Barramento/memória | ROM de teste, RAM mínima, mapa de memória e I/O essencial; transações com timestamp e conclusão exactly-once | Catálogo amplo de mappers, periféricos e wait states sem evidência |
| VDP SMS | Perfil SMS1 inicial, VRAM/CRAM, registradores/portas essenciais, raster mínimo, frame determinístico e IRQs requeridas pelo cenário | Todos os modos legados, revisões de ASIC, fetch por dot e quirks sem teste discriminante |
| PSG SN76489 | Tone/noise, latch/data writes, divisores, atenuação, clock/fase e saída digital determinística | Modelagem analógica de placa, filtros complexos e FM |
| Máquina SMS mínima | Integra CPU, barramento, VDP, PSG e CHRONOS; ROM sintética/homebrew de teste; input reproduzível | Launcher completo, biblioteca e recursos de produto |

A seleção de instruções Z80 deve ser dirigida pelos cenários de teste da fatia. O subconjunto é uma etapa de desenvolvimento, não uma promessa de compatibilidade de jogos. A semântica adicionada deve ser correta; não criar instruções falsas ou placeholders silenciosos.

**Gate F2:** a máquina executa uma sequência reproduzível; CPU lê/escreve memória e portas; VDP produz frame esperado; IRQ/entrada seguem o contrato; PSG produz sequência digital determinística; trace e snapshot identificam o estado de cada componente.

### Fase 6 — expansão funcional orientada por compatibilidade (F3, após F2)

**Prioridade: alta, após a primeira fatia passar.**

Ordem:
1. expandir cobertura Z80 e prefixos conforme matriz semântica e ROMs alvo;
2. expandir mapa de memória, cartucho e mappers exigidos pelos jogos selecionados;
3. completar registradores, modos e comportamentos funcionais do VDP;
4. expandir portas, controles e periféricos com impacto em jogos;
5. fechar regressões de cada ampliação antes de iniciar a próxima.

A expansão será guiada por uma matriz de compatibilidade e não por contagem de features. A cobertura CPU e a fidelidade temporal serão acompanhadas como eixos diferentes.

**Gate F3:** jogos de referência executam sem falhas funcionais conhecidas atribuíveis às funcionalidades implementadas; cada lacuna restante está documentada e priorizada.

### Fase 7 — refinamento temporal seletivo (F4)

**Prioridade: máxima para fidelidade, após base funcional estável.**

- transformar operações de barramento que exigirem em microsequências retomáveis;
- manter WAIT no contrato genérico, mas ativar apenas fontes comprovadas; não inventar WAIT interno de VDP/PSG SMS. Investigar WAIT externo do cartridge port e manter PSG discreta SG-1000/SC-3000 em perfil separado;
- refinar H/V counter, raster, IRQ, latches, acesso a VRAM/CRAM e efeitos mid-scanline onde jogos/testes observarem;
- revisar alinhamento de CPU, VDP e PSG em NTSC/PAL;
- introduzir deadlines seletivos somente para eventos autônomos necessários;
- comparar execução em blocos com traces de referência e cenários discriminantes.

**Gate F4:** cada refinamento tem evidência, teste antes/depois e custo atribuído; nenhuma precisão adicional entra apenas por simetria ou estética arquitetural.

### Fase 8 — áudio completo e YM2413 (F5)

**Prioridade: alta, mas posterior ao caminho PSG estável.**

1. validar SN76489 por vetores, clocks, fase, chunking e comparação PCM/eventos;
2. definir o contrato de áudio multi-fonte e o alinhamento comum de timestamps;
3. implementar o core YM2413 puro em Rust como componente isolado;
4. validar registradores, latch, temporização de escrita, slots, operadores, envelopes, modulação, feedback, presets e rhythm;
5. integrar apenas no perfil Japanese SMS com evidência de placa e clock;
6. fechar $F0/$F1/$F2, C-Sync, mute/roteamento e saídas MO/RO;
7. testar mixer, headroom, conversão de taxa, snapshot/restore e replay.

**Gate F5:** PSG e FM não alteram o clock da máquina; mute não pausa síntese sem evidência; mistura e restore são determinísticos; regressões de vídeo/CPU permanecem PASS.

### Fase 9 — hardening, performance e experiência de jogo (F6)

**Prioridade: obrigatória antes de declarar SMS estável.**

- testes longos, overflow e estado pendente;
- save state/restore e replay diferencial;
- catálogo de ROMs de diagnóstico e jogos reais;
- benchmark headless com e sem YM2413;
- profiling de alocações e hot paths;
- 60 FPS estáveis na apresentação, medidos separadamente de throughput headless;
- input-to-photon ponta a ponta;
- áudio sem underruns recorrentes e sem filas excessivas;
- validação Windows x64 com Slint 1.18, WGPU 30/Vulkan e CPAL 0.18.2;
- revisão adversarial e documentação de suporte/limites.

**Gate F6:** fidelidade, desempenho, restore/replay, host e experiência real aprovados no mesmo SHA candidato.

### Fase 10 — generalização e segunda máquina (F7)

Somente após SMS estável:
- testar primitivas temporais com SG-1000;
- separar requisitos genéricos dos específicos do SMS;
- medir o custo de adaptação e alterações no CHRONOS;
- rejeitar abstrações que só existam para antecipar um console ainda não validado.

## 5. Ordem prática de implementação após R5

A política de revisão externa, validação sem hardware físico e uso seletivo de emuladores de referência está em [VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md). O objetivo futuro de compatibilidade inclui homebrew, ports, conversões e hacks recentes, com atenção especial à atividade atual de Mega Drive e 32X. Isso não altera a sequência de gates nem antecipa o desenvolvimento desses sistemas: SMS continua primeiro, seguido do SG-1000 após estabilização.

Antes de R5, o trabalho fica limitado aos gates R1 (contratos), R2 (modelo independente), R3 (protótipos descartáveis), R4 (revisão) e R5 (aprovação arquitetural). Não criar crates, componentes integrados ou fatia de produção durante esses gates.

Após R5, a ordem da primeira fatia vertical será:

1. implementar o CHRONOS mínimo conforme arquitetura/ADRs aprovados;
2. construir barramento/memória mínimos com transações retomáveis;
3. conectar CPU Z80 mínima ao barramento;
4. conectar VDP SMS mínimo e somente os deadlines/boundaries exigidos;
5. conectar PSG SN76489 ao mesmo tempo virtual;
6. integrar a máquina SMS vertical e executar testes cruzados;
7. expandir compatibilidade e refinar temporalmente em ciclos curtos, conforme fases F3/F4.

As etapas 2–5 podem ter desenvolvimento em paralelo somente quando interfaces e contratos estiverem congelados pela arquitetura R5, mas cada incremento deve integrar e validar a fatia completa. Não haverá implementações isoladas permanentes nem antecipação de produção antes de R5.

## 6. Política de uso da V1

### Pode ser reutilizado como conhecimento e evidência auxiliar
- documentação de hardware e auditorias;
- listas de casos de teste e ROMs de diagnóstico;
- vetores de referência com proveniência e licença verificadas;
- comportamento funcional observado em jogos;
- benchmarks e metodologias, se revalidados;
- resultados de comparação, sempre vinculados ao SHA original.

### Não será reutilizado automaticamente
- implementação de CPU, VDP, PSG, Scheduler ou barramento;
- estruturas de dados ou APIs;
- decisões temporais sem nova análise;
- testes que apenas confirmem a própria implementação V1;
- resultados de CI antigos como evidência do V2.

Cada componente V2 terá implementação independente e testes próprios. Quando a V1 divergir de documentação, teste independente ou evidência física, a divergência será investigada, não copiada.

## 7. Métricas obrigatórias desde a primeira fatia

| Métrica | Uso |
|---|---|
| Tempo de CPU por frame/instrução | Custo por componente |
| Custo do CHRONOS por avanço e evento | Overhead temporal |
| Eventos e sincronizações por frame | Complexidade operacional |
| Alocações no hot path | Estabilidade de performance |
| Memória de estado e agenda | Custo de snapshot e execução |
| p50/p95/p99 e pior caso | Jitter e cauda de latência |
| Hash de frame e estado | Determinismo/regressão |
| Hash ou comparação de sequência PCM/eventos | Continuidade de áudio |
| Frames/s headless | Throughput sem host |
| Frame pacing de apresentação | Experiência real a 60 FPS |
| Input-to-photon | Latência ponta a ponta |
| Divergências por ROM/caso | Progresso de compatibilidade |

Não estabelecer limites numéricos de overhead sem baseline. Uma regressão abaixo da meta interrompe novas features até o gargalo ser medido e corrigido.

## 8. Gates e governança

Nenhuma etapa é concluída somente por compilação.

- Mudança de CPU: testes semânticos, barramento e integração CPU/máquina.
- Mudança de VDP: testes de vídeo/raster e integração CPU/VDP.
- Mudança de áudio: testes de chip/DSP e integração de áudio.
- Mudança temporal: invariantes, simultaneidade, determinismo e restore/replay.
- Mudança de host: validação da integração exposta sem contaminar o core.
- Mudança documental: revisão de links, consistência e escopo; não executar testes de código sem motivo.

Toda decisão estrutural deve ter ADR. Protótipos de pesquisa podem ser descartados. Código de produção só é autorizado após R1, R2, R3, R4 e R5 concluídos na ordem obrigatória; a aprovação R5 é a autorização explícita para começar a implementação de produção.

## 9. Estado inicial e próxima ação

Estado atual:
- SUN V2 permanece isolado em `SUN-V2/`.
- **Registro histórico supersedido:** CHRONOS híbrido mínimo foi aprovado em R5; ver closeout R5 e registro pós-merge ao final deste documento.
- R0/R1/R2 aprovados; R3 fechado como READY FOR R4, sem candidato selecionado.
- R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; decisão do responsável de 30/11/2026 dispensa nova revisão Gemini e aceita limitações registradas.
- R4-001: WAIVED BY OWNER; o parecer Gemini CONDITIONAL existente e a proveniência GitHub/CI registrada foram aceitos sem exigir nova rodada.
- R4-010/P1: CLOSED — alternativa C aceita com limites; aplicação exactly-once de SAMPLE/COMMIT separada de fronteira explícita de irreversibilidade, candidate-local.
- R4-011/P1: CLOSED — S10, S8/S9 e política de preflight aceitos como evidência candidate-local; sem alegação de validação de hardware/runtime.
- R4-012/P2: CLOSED — canonicalização W09 e restore/replay aceitos com limites; P-D/P-E permanecem candidate-local, não snapshot integral SMS.
- R4-003/W05 PARTIAL — ACCEPTED LIMITATION; R4-006 candidate-local aceito; W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
- **Registro histórico supersedido:** R5 foi aprovado e a fatia técnica CHRONOS/Z80 foi publicada pela PR #1368; ver registro pós-R5 ao final deste documento.
- A V1 oferece evidência auxiliar, mas não será dependência do V2.

**Próxima ação histórica (concluída/supersedida):** as disposições R4 foram aceitas e o closeout R4/R5 foi emitido. O estado vigente e a publicação pós-R5 estão registrados no início e no final deste roadmap.


## Addendum de status — PR #1353 publicada em main (30/11/2026)

A PR #1353 foi mesclada com autorização explícita do responsável. O merge commit é `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`; o HEAD de conteúdo revisado e validado pela CI pré-merge é `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`. CI #46420151895: SUCCESS nos gates R2/R3, corpora, hygiene, change-impact e quality aplicáveis. Jobs de runtime/hardware SKIPPED/NOT RUN não contam como PASS.

A revisão Gemini disponível avaliou o HEAD da PR `d2425744`, com veredito CONDITIONAL. Ela não foi executada contra o merge commit publicado e não substitui a revisão obrigatória do ZIP completo do SHA exato em `main`. O relatório identificou W05/FUP-01 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED e ADV-R4-03 parcialmente mitigado. O relatório também não continha diff bruto integral nem logs JSON completos de CI.

**Próxima ação:** obter/revisar o ZIP completo do merge SHA `b4a3659a98cfd7efdae27e0f68591fca34f2fc40` com Gemini; triagem e registro dos findings; aceitação explícita das disposições R4; somente então emitir closeout R4 e iniciar R5. Até lá: R4 NOT APPROVED; R5 BLOCKED; nenhuma implementação de produção CHRONOS/V2.


### Addendum — aceite formal do parecer Gemini (30/11/2026)

O responsável aceitou formalmente, com limites, as disposições R4-010/C, R4-011 e R4-012. O aceite e o manifesto de proveniência de CI/diff estão registrados em [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md).

O parecer Gemini é CONDITIONAL; não aprova R4/R5 nem seleciona candidato. W05/FUP-01 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; snapshots P-D/P-E permanecem candidate-local e não satisfazem R1 C11 isoladamente. Hardware, runtime Rust e frame pacing permanecem NOT VALIDATED.

**Estado histórico supersedido:** R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS; R5 foi posteriormente CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS pela decisão de 30/11/2026 e publicado pela PR #1364.


---

## Decisão de closeout R4 — 30/11/2026

O responsável encerrou R4 como **APPROVED WITH ACCEPTED LIMITATIONS** e R5 como **APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS**. Os addenda históricos abaixo permanecem como trilha de auditoria; os estados vigentes são os registrados no cabeçalho deste roadmap e no closeout R5.

**R5:** CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS. ADR-0004/0005 aceitos; PR #1364 merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.


---

## R5 — proposta de decisão (registro histórico supersedido pelo closeout R5 abaixo)

A deliberação R5 foi iniciada após o closeout formal de R4. O dossiê e os ADRs propostos estão em:

- [R5_ARCHITECTURE_DECISION_DOSSIER.md](docs/temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md)
- [ADR-0004 — CHRONOS híbrido mínimo](docs/decisions/ADR-0004-chronos-minimal-hybrid.md)
- [ADR-0005 — política de tempo exato](docs/decisions/ADR-0005-exact-time-representation.md)

**Recomendação em deliberação:** híbrido mínimo como arquitetura-alvo conceitual: avanço limitado, sincronização sob demanda e deadlines seletivos; caminho causal serial inicialmente; ownership de estado nos dispositivos.

**Limitações não ocultadas:** P-F não foi prototipado/medido; representação numérica concreta e estrutura da agenda continuam abertas; W05 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; snapshots P-D/P-E candidate-local; nenhum candidato de implementação selecionado.

**Estado histórico supersedido:** R5 foi aprovado em 30/11/2026 e publicado pela PR #1364. Ver registro vigente no início deste documento e seção de execução pós-R5.

## Registro de implementação pós-R5 — 01/12/2026

- **R5:** aprovado e publicado pela PR #1364; merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.
- **Primeira fatia técnica CHRONOS/Z80:** publicada pela PR #1368; merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`.
- **CI da PR #1368:** run #46552335496 no HEAD `97a87c2c67935b7c12fca75fc104720013c060fc`; Rust workspace regression, Rust quality, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental PASS. VDP/PSG/YM2413, R3, frame pacing, desktop e Z80 focused legado SKIPPED.
- **Não concluído:** máquina SMS integrada, F2, compatibilidade de ROMs, precisão elétrica, frame pacing e benchmark de produção.
- **Próximo marco:** coordenador temporal e integração SMS com mapa/memória/cartucho, snapshot composto, VDP SMS1 e PSG SN76489. Não iniciar SG-1000, YM2413 ou otimizações sem gates próprios.

## Registro de consolidação GitHub — estado final

- #1364 MERGED (R5); #1368 MERGED (CHRONOS/Z80); #1369 MERGED (documentação).
- #1366 e #1367 CLOSED por consolidação em #1368, com histórico preservado.
- #1334 CLOSED por consolidação; os casos específicos S8 CANCELLED são cobertos pela política S8 atual na main.
- #1362 e #1363 CLOSED como DEFERRED; branches e conteúdos de GUI/assets e CLI foram preservados para avaliação futura.
- Todas as PRs auditadas foram fechadas ou merged; nenhuma PR permanece aberta. Não foram apagadas branches nem reescrito histórico.


## Implementação CHRONOS — fundação do coordenador

A primeira fatia do coordenador foi iniciada no crate independente `sun-chronos-coordinator`. Ela seleciona o menor limite entre alvo, horizonte seguro, deadline, fronteira externa e limite causal, preservando empates sem atribuir precedência. Também valida monotonicidade, limite concedido e a distinção normativa entre `Reached(T)` e `StoppedAt(T)`.

**Limite desta fatia:** não há agenda física, dispatch, cancelamento/substituição, microsteps, coordenação efetiva de participantes, avanço da CPU, snapshot composto ou integração da máquina SMS. A escolha da agenda continua aberta e exige benchmark Rust direcionado. F2 permanece NOT RUN/BLOCKED.

A conformidade da fundação do coordenador com a interseção R2-A/R2-T04 foi validada pela PR #1372; ela não cobre lifecycle de deadlines, clock conversion, WAIT, IRQ/NMI, snapshots, replay ou performance. A validação de `Reached(T)` também precisa rejeitar qualquer obrigação pendente que empate o endpoint, sem confundir isso com o horizonte seguro inclusivo isolado. Após esta correção, a próxima fatia é integrar a concessão de avanço CHRONOS às transações retomáveis do Z80/adapter; em seguida, implementar mapa/memória/cartucho e snapshot composto. VDP SMS1 e PSG devem entrar na mesma primeira máquina vertical; F2 só poderá ser avaliado após todos os quatro elementos estarem conectados e testados.


## Z80-IO-001 — validated candidate (2026-12-03)

- **Branch:** `feat/sun-v2-z80-io-001`; PR #1504 MERGED.
- **Validated HEAD:** `abf6a3a608d9a41b13dec0fef648d65e58f03eb0`.
- **CI:** [#47154789440](https://github.com/leonardo201800478/SUN/actions/runs/47154789440) SUCCESS — Windows x64 Rust format, Clippy, workspace tests and Release build; V1 isolation, PowerShell tooling, documentation hygiene and quality/unit regression PASS.
- **Scope:** only `IN A,(n)` and `OUT (n),A`; no SMS I/O decoder, VDP/PSG connection, full Z80 claim or composite machine snapshot. R2/R3 jobs SKIPPED because this change does not modify those reference/prototype suites.
- **Evidence boundary:** IN data sample uses the R1-bounded `IoReadT3Inference`; OUT accepts only a peripheral-owned `DeviceSpecific` plan at the supported T3 grant boundary. SMS VDP commit edge remains UNKNOWN and blocked.
- **Merge SHA:** `2b7c348975796e1054ee56ba64f7befe57550a39`.
- **Next:** investigate the SMS I/O decoder and device-specific commit edges without enabling VDP writes by assumption.


## SMS-IO-001 — I/O decode evidence (2026-12-03)

- **Issue:** [#1506](https://github.com/leonardo201800478/SUN/issues/1506).
- **Current baseline:** Z80-IO-001 merged; `sun-sms-vdp` remains device-state-only, not connected to Z80 I/O.
- **Canonical ports (FACT, Sega Mark III Software Reference Manual Rev. 1):** `$3E` memory enables, `$3F` joystick control, `$7E/$7F` gun/counter inputs and PSG output at `$7F`, `$BE` VDP data, `$BF` VDP command/status, `$DC/$DD` controller inputs.
- **Mirror model (OBSERVATION):** A7/A6/A0 decode and high-byte-insensitive I/O are reported by Charles MacDonald notes and SMS Power's 315-5216 thread. The 2000 mirror post transposes the A0 even/odd function labels, while its parenthetical `$BD/$BE` examples align with the canonical even=data/odd=control mapping. The model is regression-tested, not physically measured.
- **Electrical status:** `known_mask=0xE0` describes semantic flags, not a drive mask. D4-D0 electrical ownership, pull-ups/keepers and bus resolution remain UNKNOWN.
- **Timing:** 16/29 T-state access intervals are throughput constraints, not proof of the 315-5124 write-acceptance edge. VDP OUT remains BLOCKED until device-specific evidence exists.
- **Next:** resolve 315-5216 profile/board differences, `$3E/$3F` and FM overlap; specify bus drive/hold evidence; measure or establish the VDP write edge. No production decoder, VDP write integration, PSG/FM work or snapshot composition is authorized by this research note.


### Publication record — PR #1507

- **Status:** MERGED.
- **Merge SHA:** `4fb9e4ae70dc3625f7fe8a9955b131e095bf3ca4`.
- **Validated HEAD:** `31dec2e075eed3f9c573d4ad9c58168c4aee6542`.
- **CI:** [#47170367467](https://github.com/leonardo201800478/SUN/actions/runs/47170367467) SUCCESS — Windows x64 fmt, Clippy, workspace tests, Release build, V1 isolation, PowerShell tooling, documentation hygiene and quality/unit regression PASS. R2/R3/workflow validation SKIPPED.
- **Scope:** evidence ledger, exhaustive VDP port-mirror regression, and semantic rename to `STATUS_KNOWN_MASK`; no runtime decoder behavior change or physical bus claim.



## SMS-PSG-001 — SMS1 PSG digital-core contract

Issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509) tracks the evidence and contract required before a V2 PSG implementation. The provisional ledger is [PSG_SMS1_001.md](docs/sms/PSG_SMS1_001.md). The documentation milestone was published by [PR #1510](https://github.com/leonardo201800478/SUN/pull/1510), merge SHA `634a39559fc6620a7825f874e7c618fb608d8dd3`; validated PR HEAD `1679cdc9968cfb722d65f64b16c26c5a4f26e716`; CI [#47189834634](https://github.com/leonardo201800478/SUN/actions/runs/47189834634) SUCCESS.

The first V2 PSG increment must be a pure digital state core with fixed-size state, integer clock/divider phase, deterministic chunk-invariant advancement, and no host clock, CPAL, PCM queue, floating-point DSP or analog filter in its hot path. The chip core must not decide I/O write timing; the device owner supplies an evidenced commit boundary.

The attached audio proposal is not treated as a hardware authority. In particular, its period-0 ultrasonic-toggle interpretation conflicts with SMS Power's documented constant-high behavior for period 0/1 and the V1 comparison implementation. Its unipolar output, amplitude constants, 35 Hz/12 kHz/7.5 kHz filters and tanh clipping remain unverified hypotheses. Tone-2-derived noise phase, reset phase, PSG write acceptance edge, PAL/PAL-M clocks and board-specific analog response remain open.

V1's `native/sn76489` is a comparison source only; do not copy it or introduce a path dependency. The SG-1000 discrete PSG remains a distinct profile. No production PSG core, analog stage, CPAL integration or gameplay validation is claimed by this research increment.



## SMS-PSG-002 — evidence vectors and noise-clock discrepancy

The follow-up evidence update is tracked by issue [#1509](https://github.com/leonardo201800478/SUN/issues/1509). [PSG_SMS1_REFERENCE_VECTORS.md](docs/sms/PSG_SMS1_REFERENCE_VECTORS.md) records model-derived LFSR state/output vectors and the clock-source discrepancy between the Mark III manual's Clock/2, Clock/4, Clock/8 labels and the SMS Power counter model's derived input-clock/512, /1024, /2048 rates.

The vectors are generated from the published SMS Power transition convention (seed 0x8000, right shift, taps 0x0009, post-transition bit-0 output). They are test fixtures for that convention, not independent hardware golden vectors. SMS Power's history reports an SMS1 noise sample by Charles MacDonald matching SMS2/GG/Genesis, but the raw capture, acquisition method and phase alignment are not supplied.

SMS Power also states that tone register writes update immediately per byte, so the intermediate 10-bit value after a latch byte is observable in its documented model. This still does not identify the integrated PSG's physical write-acceptance edge.

No runtime implementation is authorized by this research. Tone-2-derived noise phase, reset/divider phase, clock-node reconciliation and I/O write acceptance remain open; issue #1509 remains OPEN.



## SMS-PSG-002 publication closeout

The evidence-vector follow-up was merged by [PR #1512](https://github.com/leonardo201800478/SUN/pull/1512), merge SHA `f43af38213499c1890b0b35806cef579a573cb45`, validated PR HEAD `35f6a9a9f3b09193baee96b061f93152ecb43840`. CI [#47198953793](https://github.com/leonardo201800478/SUN/actions/runs/47198953793) completed successfully: Windows x64 format, Clippy, workspace tests, Release build, PowerShell tooling, V1 isolation, documentation hygiene, change-impact classification and aggregate quality/unit regression PASS. R2/R3/workflow validation were SKIPPED, not PASS.

The published [PSG_SMS1_REFERENCE_VECTORS.md](docs/sms/PSG_SMS1_REFERENCE_VECTORS.md) contains model-derived LFSR vectors, the SMS Power report of SMS1 noise sampling, immediate per-byte tone-register update semantics, and the unresolved clock naming discrepancy between the Mark III software manual and the reverse-engineering counter model. The vectors are not hardware captures.

Issue #1509 remains OPEN. Tone-2 phase, reset/divider phase, physical clock-node/rate reconciliation and PSG write acceptance remain unresolved. No production PSG core or I/O integration is authorized by this documentation milestone.



### SMS-PSG-002 publication record

PR #1512 published the SMS1 PSG derived reference vectors and clock-source discrepancy ledger (merge SHA `f43af38213499c1890b0b35806cef579a573cb45`, CI #47198953793 SUCCESS). PR #1513 recorded that closeout (merge SHA `dbc1c10f84e04b84984dbb676d3e263a7b78aef5`, CI #47199254267 SUCCESS). Both CI runs passed the applicable Windows x64, PowerShell, V1-isolation, documentation and quality checks; R2/R3/workflow validation were skipped.

Issue #1509 remains OPEN. The reference vectors are algorithm-derived, not hardware captures. Tone-2 noise phase, reset/divider phase, clock-node reconciliation and the PSG write-acceptance edge remain UNKNOWN. No production PSG implementation or port integration is implied.



## SMS-PSG-003 — primeira fatia do núcleo digital SMS1 PSG

O primeiro crate de PSG V2 está em desenvolvimento na branch `feat/sun-v2-sms1-psg-digital-core`, baseado na main após PR #1514 (`97662c75ba44fd741488cc8a737ee4c202ec64a2`). O package `sun-sms-psg` foi adicionado ao workspace e sua fronteira está descrita em [PSG_SMS1_CORE_001.md](docs/sms/PSG_SMS1_CORE_001.md).

A fatia implementa o estado digital SMS1: latch/data, três tone periods, quatro attenuation registers, divisor /16 com fase inteira, counters, fixed-noise counter model SMS Power, LFSR e snapshot explícito. Não há clock independente; o chamador fornece ciclos inteiros de entrada.

As incertezas são políticas explícitas no snapshot: reload/preserve de tone counter em escrita, reload/preserve do noise divider em escrita e Tone-2 noise bloqueado por padrão. O modelo Tone-2 independente é opt-in e não afirma phase-lock. A discrepância do clock de ruído e o commit edge do port $7F permanecem UNKNOWN.

Esta etapa não inclui integração CHRONOS, decoder I/O, mixer, PCM, DSP, CPAL ou gameplay. Issue #1509 permanece OPEN; a próxima etapa depende de revisão adversarial e CI do crate.



## SMS-PSG-003 — closeout do núcleo digital SMS1 PSG

A primeira fatia do núcleo digital foi integrada pela [PR #1515](https://github.com/leonardo201800478/SUN/pull/1515), merge SHA `7353c09012d7e0a16498fa718a0a337628418bff`, validada no HEAD `c16f30041f257463d49d74a2c4482a9819eee215`. CI [#47201032543](https://github.com/leonardo201800478/SUN/actions/runs/47201032543) passou: Rustfmt, Clippy, testes do workspace, Release build, PowerShell tooling, isolamento V1, documentação, change-impact e quality/unit regression. O temporal microbench [#47201032765](https://github.com/leonardo201800478/SUN/actions/runs/47201032765) também concluiu com sucesso, mas não é benchmark de PSG. R2/R3/workflow validation foram SKIPPED.

O crate `sun-sms-psg` oferece estado digital SMS1, protocolo latch/data, counters, /16 phase, fixed-noise observation model, LFSR e snapshot/restore explícito. Não possui clock independente e ainda não está integrado ao CHRONOS/máquina.

Issue #1509 permanece OPEN. Tone-2 noise é bloqueado por padrão; políticas de escrita de counters continuam explícitas; a discrepância de clock e o commit edge de $7F continuam UNKNOWN. Sem mixer/PCM/DSP/CPAL, I/O decoder, hardware ou gameplay validation. Próxima etapa: revisão adversarial do core e planejamento de integração temporal.



## SMS-PSG-004 — revisão adversarial da API

A revisão [PSG_SMS1_CORE_REVIEW_001.md](docs/sms/PSG_SMS1_CORE_REVIEW_001.md) avalia o núcleo contra R1 v0.3.18 e R5. Resultado: **PASS WITH LIMITATIONS**, exclusivamente para o estado digital local do dispositivo. Não autoriza integração CHRONOS/máquina, decoder I/O, snapshot integral ou áudio.

Foram adicionados testes de round-trip de snapshot com continuação determinística, overflow aritmético atômico e bloqueio de Tone-2 period 0/1. O crate passa a ter 18 testes. O avanço continua dependendo de ciclos fornecidos pelo owner temporal e deve respeitar o horizonte seguro R1.

A integração ainda depende da seleção baseada em evidência das políticas de escrita, do clock ratio/phase do perfil, do commit edge do port $7F e do fechamento/isolamento das incertezas de Tone-2 noise e clock de ruído.



## SMS-PSG-004 publication closeout

A revisão adversarial foi publicada e integrada pela [PR #1517](https://github.com/leonardo201800478/SUN/pull/1517), merge SHA `acff39859deba7b3028bac2ea7c3bf543df08460`, validated HEAD `5cafdc4b55117d7be49493f96cde5b034f86be86`. CI [#47201990340](https://github.com/leonardo201800478/SUN/actions/runs/47201990340) passou: Rustfmt, Clippy, testes do workspace, Release build, PowerShell, isolamento V1, documentação e quality/unit regression PASS. R2/R3/workflow validation foram SKIPPED.

O resultado é PASS WITH LIMITATIONS para o estado digital local. O crate possui 19 testes unitários, incluindo continuação determinística após snapshot, overflow aritmético atômico, bloqueio de Tone-2 period 0/1 e preservação do countdown após tone write.

Próxima etapa: selecionar a frequência regional e fase racional do perfil, e definir o commit edge do port $7F antes da integração CHRONOS/máquina. Issue #1509 permanece OPEN.



## SMS-PSG-005 — domínio de clock e semântica de tone write

A pesquisa atualiza [AUDIO_CLOCK_RESEARCH.md](docs/temporal-core/AUDIO_CLOCK_RESEARCH.md) e o contrato do core PSG. SMS Power [Clock Rate](https://www.smspower.org/Development/ClockRate) afirma que o clock de sistema é compartilhado por CPU, PSG e demais dispositivos. Isso sustenta a OBSERVATION de que o Z80 e o PSG integrado usam o mesmo domínio de entrada; o PSG aplica internamente /16. A frequência regional exata continua dependente do perfil NTSC/PAL/PAL-M e das incertezas já registradas.

O tópico SMS Power [SN76489 timing](https://www.smspower.org/forums/13337-SN76489Timing) contém resposta de Maxim (qualificada “from memory”) de que o contador de tom continua até zero e então recarrega do último valor escrito. Isso torna `PreserveCurrentCounter` a escolha de modelo mais bem sustentada para SMS1, sem promovê-la a medição física.

Foi adicionado teste para o countdown preservado após escrita; o crate possui 19 testes. O write-acceptance edge do port $7F, reset/phase do noise divider e Tone-2 noise continuam abertos. Sem integração CHRONOS/I/O nesta etapa.


## SMS-PSG-006 — write-select e latch edge do PSG

A nova evidência está em [PSG_SMS1_WRITE_ACCEPTANCE_001.md](docs/sms/PSG_SMS1_WRITE_ACCEPTANCE_001.md). SMS Power [Bus Signals](https://www.smspower.org/Development/BusSignals) publica uma equação ativa-baixa de PSG write baseada em /IORQ, /WR e A7/A6/A0; pela convenção declarada, assumindo bits A7/A6/A0 brutos do Z80, a equação seleciona A7=1/A6=0/A0=0, classe $BE (VDP data), não $7E. A versão anterior omitiu A7/A6; a interpretação foi corrigida pela PR #1521. Isso conflita ainda mais com o port PSG $7F dos manuais e com a documentação SN76489 que reporta aliases em $40-$7F.

A documentação TI SN76489AN de chip discreto (CE/WE/READY, ~32 clocks) não é transferida para o PSG integrado Sega. A nota “immediate latch/no wait” do manual Game Gear é apenas comparação de outro perfil. O edge interno de aceitação, pulse width, setup/hold e espelhamento efetivo do SMS1 permanecem UNKNOWN.

Sem alteração runtime ou decoder. Port $7F permanece desconectado até a discrepância ser resolvida com evidência de board/trace.


### Correction — Bus Signals equation interpretation

The literal active-low interpretation of `#(psg write) = #IOREQ + !A7 + A6 + A0 + #WR`, assuming raw Z80 address bits, selects A7=1/A6=0/A0=0, i.e. the `$BE` VDP-data class. An earlier draft called it `$7E` by considering only A0; that was incorrect. The source's A7/A6/A0 polarity remains ambiguous and the equation still conflicts with the documented PSG $7F/$40-$7F write descriptions. No production decode is inferred.


O closeout de SMS-PSG-006 foi publicado por [PR #1520](https://github.com/leonardo201800478/SUN/pull/1520), merge SHA `e13b3b040171aacc115b7fb811a4a0068835e6bf`, CI #47203701127 SUCCESS. A correção da interpretação literal da equação foi publicada por [PR #1521](https://github.com/leonardo201800478/SUN/pull/1521), merge SHA `d4ea09fa6a7b790f55eb82196997d474239a0975`, CI #47204318797 SUCCESS. O resultado permanece UNKNOWN para o latch edge interno; nenhuma integração de I/O foi feita.
