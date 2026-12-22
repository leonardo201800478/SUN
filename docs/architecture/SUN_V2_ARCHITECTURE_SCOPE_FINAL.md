# SUN V2 — escopo arquitetural final e CHRONOS

**Estado:** proposta consolidada para revisão R1–R5; não é aprovação de gate e não autoriza código de produção.

**Baseline auditada:** `b5810cf0e9f7b43383b8636a4d60b0cf4b9875f4`.

**Sistema prioritário:** Sega Master System, com perfis explícitos por revisão de hardware e região.

**Princípio de implementação:** o núcleo Rust determina o estado virtual. Slint, WGPU, CPAL, VRR, HDR, VSync, SDL3 e o sistema operacional apenas transportam entradas e apresentam saídas.

## 1. Decisão de escopo

O SUN V2 será um emulador modular de consoles Sega com o SMS como primeiro produto validável. O primeiro marco de produto não é “suportar todos os jogos”; é executar uma máquina SMS determinística, observável e extensível, com uma matriz de compatibilidade que cresce somente quando uma ROM, teste ou efeito de gameplay exigir a nova capacidade.

A primeira máquina de produção será composta por CHRONOS, Z80, barramento e memória, cartucho, VDP SMS1, PSG SN76489, entrada determinística, saída de vídeo e saída de áudio. SG-1000 será o segundo perfil somente depois que o SMS passar os critérios de estabilidade. Game Gear, Mega Drive/Genesis, Sega CD e 32X ficam fora do produto inicial.

YM2413 não pertence à primeira fatia. O contrato de áudio será multi-fonte desde o início, mas a implementação FM somente será habilitada após o PSG, o mixer, o snapshot/replay e o perfil Japanese SMS terem evidência suficiente.

O escopo fecha as interfaces e os critérios de aceitação. Ele não promove os crates já existentes a produção enquanto R1 v0.3.22, R2, R3, R4 e R5 não tiverem aprovação vigente. Os documentos históricos de R2–R5 continuam como evidência, mas não como autorização.

## 2. Camadas e ownership

### 2.1 Core Rust determinístico

O core contém todo estado que altera a execução da ROM:

- CHRONOS e a coordenada temporal virtual;
- estado arquitetural e semântica do Z80;
- microsequências somente quando uma fronteira observável exige suspensão;
- transações de barramento, WAIT, amostragem, commit e conclusão;
- ROM, RAM, mappers e roteamento de memória/I/O;
- registradores, VRAM, CRAM, raster, IRQ e saída lógica do VDP;
- divisores, fase, LFSR e saída digital do PSG;
- estado de entrada admitido, snapshots e replay;
- traces, hashes e diagnósticos estruturados.

Nenhum componente do core consulta relógio de parede, thread do host, VSync, fila de áudio, fila de apresentação ou latência do sistema operacional.

### 2.2 Host e frontend

O host contém somente integração com o sistema:

- janela, menus, configuração e biblioteca em Slint;
- upload e apresentação em WGPU 30/Vulkan;
- entrada de teclado, gamepad e dispositivos futuros;
- drenagem de áudio para CPAL 0.18.2;
- telemetria, logs, captura e seleção de perfil;
- políticas de VRR, HDR, fullscreen e sincronização de apresentação.

A interface pública do host para a máquina é coarse-grained:

```text
start()
pause()
stop()
reset()
load_rom(rom, profile)
step_frame()
submit_input(event)
read_frame_packet()
read_audio_packet()
capture_snapshot()
restore_snapshot(snapshot)
start_replay(replay)
```

Essas operações não expõem callbacks por instrução, T-state, pixel ou transição de áudio. Debugger e telemetria consomem snapshots, traces e pontos de parada definidos pelo core.

### 2.3 Ownership único

Existe uma única instância ativa de cada autoridade:

- uma máquina SMS possui um CHRONOS;
- CHRONOS possui a coordenação temporal, mas não os registradores dos dispositivos;
- a máquina possui um Z80, um barramento, um VDP e um PSG;
- o worker do host possui a máquina, mas não altera seu estado diretamente;
- Slint recebe snapshots imutáveis e emite comandos coarse-grained;
- WGPU e CPAL nunca publicam avanço temporal.

Threads adicionais só podem executar tarefas com entradas imutáveis e resultados identificados. O caminho causal inicial será serial para tornar a ordem reprodutível. Paralelismo será uma otimização posterior, não uma premissa de arquitetura.

## 3. CHRONOS: modelo final de coordenação

CHRONOS é uma autoridade de tempo virtual e causalidade. Não é uma CPU, um barramento, um scheduler de cada T-state ou uma fila que recebe toda transição interna dos dispositivos.

O modelo operacional tem três mecanismos, com responsabilidades distintas:

1. **Avanço limitado:** cada participante declara progresso, horizonte seguro e próxima obrigação observável. CHRONOS solicita avanço até o menor limite válido.
2. **Sincronização sob demanda:** antes de uma leitura, escrita, IRQ ou efeito que dependa de outro componente, o participante é avançado até o instante causal da observação.
3. **Deadlines seletivos:** somente transições autônomas que possam alterar outro participante ou uma observação suportada entram na agenda global.

Contadores internos que não podem ser observados por outro componente avançam em bloco. Um T-state, dot ou ciclo de áudio só vira fronteira global quando houver consumidor causal ou evidência de gameplay.

### 3.1 Contrato de avanço

O avanço deve retornar uma classificação explícita:

- `Reached(T)`: T foi alcançado e todas as obrigações até T foram satisfeitas;
- `StoppedAt(B)`: uma fronteira foi alcançada, mas a coordenação ainda precisa resolver uma obrigação;
- `Blocked`: dependência, transação ou condição externa impede o avanço;
- `Failed`: estado inválido, overflow, conversão inválida ou violação de contrato.

`StoppedAt(T)` não equivale a `Reached(T)`. O estado pode estar na coordenada T com uma obrigação pendente exatamente naquele instante.

O avanço deve ser invariável à divisão em blocos. Para o mesmo estado inicial, perfil e entradas, `advance(A, C)` e `advance(A, B); advance(B, C)` devem produzir o mesmo estado observável quando B não introduzir observação ou entrada nova.

### 3.2 Representação temporal

A política normativa é exata, determinística e sem ponto flutuante como verdade. A implementação deve preservar:

- progresso local inteiro por domínio;
- razão de clock declarada pelo perfil;
- resto ou fase residual de conversões;
- instante comum comparável;
- overflow verificado;
- perfil, revisão de hardware, frequência nominal, tolerância e fase inicial como campos separados.

A largura final e a codificação interna só serão congeladas após os vetores de limite de R2 e o benchmark Rust de R3. A decisão arquitetural não presume fase elétrica comum apenas porque dois domínios têm frequências relacionadas. Uma relação UNKNOWN permanece UNKNOWN e restringe a alegação de compatibilidade do perfil afetado.

A representação de produção deve suportar, sem alocação em hot path, as seguintes propriedades:

- conversão exata entre os perfis SMS suportados;
- restauração do resto após qualquer partição de avanço;
- rejeição explícita de overflow e razão inválida;
- comparação de deadlines sem ordenação por float;
- serialização canônica do estado temporal;
- limites de sessão mensuráveis e documentados.

### 3.3 Deadlines e causalidade

Cada deadline possui proprietário, identidade estável, geração, instante, efeito e estado de cancelamento. Cancelar ou substituir uma geração não pode deixar a geração antiga produzir efeitos.

Eventos no mesmo instante seguem esta regra:

1. relação causal explícita;
2. fase física somente quando o perfil tem evidência comparável;
3. comutatividade declarada;
4. sequência estável de software apenas como desempate determinístico depois da semântica anterior estar definida.

A ordem de inserção nunca prova precedência física. Se dois efeitos não comutativos têm relação de fase UNKNOWN, o resultado é `IndeterminateCausalOrder` ou o perfil restringe o cenário. Não se escolhe uma ordem arbitrária para declarar precisão.

Eventos gerados no instante corrente usam um delta-cycle/microstep explicitamente limitado. Exceder o limite retorna erro determinístico; o core não descarta eventos silenciosamente nem avança o relógio para escapar de um ciclo.

## 4. Barramento, CPU e interrupções

O Z80 conserva a semântica de M-cycles e T-states, mas CHRONOS coordena somente as fronteiras que precisam ser observadas. A transação de barramento é suspensível e retomável.

Toda transação preserva:

- identidade e geração;
- origem, destino, classe, endereço e payload;
- perfil e instante de admissão;
- duração-base, TW automático e WAIT externo separado;
- marcadores de amostragem e commit;
- efeito aplicado e efeito pendente;
- próxima fronteira;
- erro, bloqueio ou recuperação explícita.

Amostragem captura um valor uma vez. Commit aplica um efeito uma vez. Restore retoma a partir do primeiro efeito pendente e nunca repete uma leitura, escrita, acknowledge ou publicação já aplicada.

O projeto mantém três categorias distintas:

- **TW automático Z80:** parte documentada do ciclo do processador;
- **WAIT externo:** sinal ou condição de um dispositivo/periférico, habilitado somente quando o perfil tiver evidência;
- **WAIT de fixture:** mecanismo de teste que não autoriza alegação física.

Não será inserido WAIT interno de VDP ou PSG SMS por conveniência. O efeito de INT acknowledge por dispositivo será declarado por perfil. Quando a presença ou a fronteira do efeito for UNKNOWN, o intervalo correspondente não poderá alegar snapshot/replay suportado.

IRQ, NMI e acknowledge terão pontos de observação explícitos. O core separará a amostragem do vetor e o commit do efeito sobre o dispositivo. EI delay, HALT, prioridade NMI/INT e o momento de amostragem serão testados por cenário, não inferidos de uma ordem de callbacks.

## 5. Primeira máquina SMS

### 5.1 Perfil e memória

O perfil inicial deve declarar explicitamente região, revisão de VDP, frequência nominal, razão entre domínios, fase conhecida ou UNKNOWN, formato de entrada, presença de BIOS e política de mapper.

A fatia inicial suporta:

- ROM linear;
- RAM SMS mínima;
- mapper Sega comprovado pelos jogos-alvo;
- mapa de memória e I/O essencial;
- entrada de dois controles em forma determinística;
- ausência de BIOS quando o cenário não exigir BIOS.

SRAM, expansões, periféricos especiais e mappers adicionais entram por evidência de um jogo ou teste. Um hack de ROM recebe o mesmo tratamento de qualquer software: seu SHA-256, região, mapper e primeiro comportamento divergente entram na matriz de compatibilidade.

### 5.2 Z80

A cobertura inicial será dirigida por ROMs sintéticas, diagnósticos e jogos selecionados. Cada família de instrução adicionada deve registrar bytes consumidos, flags, M-cycles, T-states, requests, interrupções, estado de barramento e pontos de snapshot.

ZEXDOC e ZEXALL permanecem fora da primeira validação. Eles só entram após a semântica e o contrato temporal necessários estarem fechados. A contagem de opcodes não é critério de progresso.

### 5.3 VDP SMS1

O VDP inicial modela somente fronteiras com efeito observável:

- portas de controle e dados;
- VRAM e CRAM;
- registradores essenciais;
- HCounter e VCounter nos cenários suportados;
- VINT e HINT;
- raster e frame determinísticos;
- overflow e colisão quando o jogo/teste os observa;
- scroll e writes durante display quando houver caso discriminante.

O primeiro perfil não promete pipeline universal de fetch por dot, CRAM dots, todos os quirks SMS2 ou microtiming elétrico sem evidência. A granularidade cresce por regressão reproduzível.

SMS1 e SMS2 são perfis separados. Um comportamento do SMS1 não será generalizado ao SMS2 por semelhança nominal.

### 5.4 PSG SN76489

O PSG avança sob o mesmo tempo virtual da máquina. O core preserva divisores, fase, contadores, latch, atenuação, canais de tom, ruído, LFSR e estado necessário ao snapshot.

A saída digital é independente da taxa do host. O mixer recebe fontes temporizadas com timestamp e fase. CPAL só consome pacotes já produzidos. A forma analógica da placa e filtros não medidos não entram como constantes físicas.

### 5.5 YM2413

O YM2413 terá um crate e um perfil próprios. A ativação exige evidência de placa Japanese SMS, clock, escrita serial, roteamento, mixer, MO/RO e comportamento de mute. O PCM de uma implementação de referência pode ser usado como comparação, mas não como prova de DAC ou resposta analógica.

## 6. Vídeo: Slint, WGPU, VRR e HDR

### 6.1 Pacote de frame

O core publica um `FramePacket` imutável com:

- índice e timestamp virtual do frame;
- dimensões lógicas do perfil;
- formato de pixels e paleta aplicada;
- região visível e overscan configurável;
- flags de VBlank e origem da publicação;
- hash do framebuffer lógico;
- metadados de cor do perfil.

O pacote não contém um comando de VSync e não espera o monitor. O frame lógico é validável antes do upload para WGPU.

### 6.2 VRR

VRR é uma política de apresentação, não um relógio do emulador. Quando disponível, o host deve:

- manter no máximo uma fila curta de frames prontos;
- publicar assim que o frame estiver completo, sem acumular frames para “casar” com uma cadência artificial;
- evitar duplicação ou descarte silencioso de frames sem registrar o motivo;
- separar tempo de emulação, tempo de composição e tempo de scanout;
- registrar modo VRR, intervalo configurado e timestamps de apresentação.

Quando VRR não estiver disponível, o host escolhe o modo de apresentação suportado pelo backend e preserva a mesma sequência de frames do core. VSync, taxa do monitor e jitter não alteram a timeline virtual nem o replay.

A métrica de VRR será `frame_ready → present → scanout` quando o sistema expuser essa informação. Caso contrário, o relatório deve separar tempo de apresentação solicitado de scanout observado.

### 6.3 HDR

O SMS produz uma imagem SDR lógica. HDR não será simulado elevando brilho de forma indiscriminada. O pipeline HDR terá três etapas separadas:

1. paleta e framebuffer no espaço lógico do perfil SMS;
2. transformação de cor e escala no compositor WGPU;
3. codificação no formato de superfície HDR do dispositivo, quando disponível.

A implementação deve suportar pelo menos uma saída SDR correta e um caminho HDR opt-in. HDR10, scRGB, profundidade de superfície, luminância e metadados dependem do adapter/backend e devem ser consultados no host. A ausência de HDR não bloqueia gameplay nem muda pixels lógicos.

A validação compara primeiro o framebuffer lógico e depois a saída convertida. Um erro de tone mapping, gamut ou superfície WGPU não pode ser corrigido alterando VDP, paleta ou tempo virtual.

## 7. Entrada e baixo input lag

A entrada física é capturada pelo host com timestamp monotônico do host e convertida em eventos determinísticos. O core admite eventos em fronteiras definidas pelo perfil, normalmente antes do próximo frame ou antes da leitura de porta que os observa.

A política inicial será:

- uma fila pequena e limitada de eventos;
- amostragem por frame e por porta nos pontos definidos pelo perfil;
- nenhuma previsão automática no caminho determinístico;
- evento atrasado classificado como `LateInput`, sem reabrir o passado;
- replay armazena eventos admitidos, não leituras ocasionais do dispositivo físico;
- modo de baixa latência pode reduzir buffering de apresentação, mas não muda a semântica do core.

O host medirá:

- `input_arrival → admission`;
- `admission → frame_ready`;
- `frame_ready → present`;
- `present → scanout`, quando disponível;
- soma `input-to-photon` com método e incerteza declarados.

A meta de produto é baixa latência com 60 FPS estáveis. Nenhum número será declarado antes da medição ponta a ponta no mesmo SHA. Headless não prova input-to-photon.

## 8. Áudio e CPAL

O core publica blocos de áudio digital identificados por instante, fonte, fase, taxa nominal e número de frames. O mixer e o resampler são componentes determinísticos do caminho digital. O callback CPAL é um consumidor com buffer próprio.

CPAL não pode:

- solicitar avanço da máquina;
- bloquear CHRONOS esperando espaço;
- alterar o número de clocks produzidos;
- reintroduzir amostras já consumidas após restore.

Underrun, overrun, tamanho de buffer e latência do dispositivo são métricas do host. A continuidade do PSG/YM2413 e do resampler pertencente ao contrato digital entra no snapshot; filas já entregues ao sistema operacional não entram.

## 9. Compatibilidade e hacks

A compatibilidade será medida por uma matriz com ROM, SHA-256, perfil, mapper, cenário, estado inicial, entradas, primeiro desvio, resultado e referência usada. As categorias serão `PASS`, `FAIL`, `BLOCKED` e `NOT RUN`; `SKIPPED` nunca será promovido a `PASS`.

A ordem de expansão será:

1. ROMs sintéticas e diagnósticos do subsistema;
2. jogos SMS de referência que exercitem CPU, VDP, PSG, mappers e IRQ;
3. hacks, homebrew, ports e conversões com SHA identificado;
4. regressões de compatibilidade agrupadas por causa demonstrada;
5. novos perfis e periféricos somente quando a matriz justificar.

Um jogo funcionar em Mesen 2, Genesis Plus GX, Emulicious ou ares é uma observação comparativa. Não é prova isolada de hardware. Divergências devem ser confrontadas com fonte primária, teste discriminante e, quando possível, mais de uma implementação.

## 10. Uso disciplinado das quatro referências

- **Mesen 2:** referência comparativa de integração multi-sistema, ferramentas de depuração e separação entre `Core` e frontends. O repositório público expõe `Core`, `UI`, `Sdl` e plataformas distintas, mas sua licença GPL-3.0 impede copiar código para o projeto MIT. [1]
- **Genesis Plus GX:** referência de cobertura Sega, portabilidade e organização de um núcleo que trata SMS, Game Gear e SG-1000. A licença e a origem do código devem ser respeitadas; o projeto é um comparador de comportamento, não um oráculo físico. [2]
- **Emulicious:** referência de fluxo de validação para ROM hacks e homebrew. Debugger, tracer, profiler, coverage analyzer, watchpoints e corpus de testes inspiram ferramentas externas do SUN, sem importar a implementação Java. [3]
- **ares:** referência de clareza de componentes e de sincronização explícita. O próprio projeto declara que troca velocidade por clareza e separa cores, UI, input, áudio e vídeo em componentes de alto nível. Isso apoia a separação do SUN, mas não determina a estrutura Rust nem a fase física do SMS. [4]

O SUN registrará para cada comparação o repositório, commit, perfil, ROM, cenário, resultado e limitação. Nenhum commit de referência será convertido automaticamente em requisito.

## 11. Sequência de gates e implementação

### R1 — contratos

Fechar a revisão da v0.3.22, incluindo C16, causalidade, deadlines, transações, WAIT, IRQ/NMI, snapshot/replay, erros e independência do host. A aprovação precisa estar ligada ao blob exato.

### R2 — oráculo independente

Revalidar propriedades contra R1 vigente. O oráculo não compartilha a representação nem o algoritmo de produção. R2-B permanece derivado e não pode ser apresentado como segundo oráculo independente.

### R3 — protótipos descartáveis

Comparar somente as lacunas necessárias para escolher representação, coordenação e agenda. Não selecionar por benchmark sintético isolado. Medir p50, p95, p99, pior caso, memória, alocações e capacidade.

### R4 — revisão adversarial

Tentar quebrar o contrato, o oráculo, as hipóteses de causalidade, a política de snapshots, os limites de VRR/HDR/input e as alegações de performance. Findings BLOCKER/P1 precisam ser corrigidos ou aceitos de forma rastreável.

### R5 — decisão arquitetural

Aprovar a arquitetura, os ADRs, as interfaces de produção, os limites UNKNOWN e o plano de integração. Só este gate libera alteração funcional em crates de produção V2.

### F2 — primeira fatia vertical

A primeira PR pós-R5 deve conectar uma ROM de teste, Z80, bus/memória, VDP SMS1, PSG, CHRONOS, frame packet, audio packet, input determinístico e trace. O resultado esperado é uma máquina reproduzível, não ainda um emulador compatível com todo o catálogo.

### F3–F6 — compatibilidade, refinamento e produto

Expandir CPU, mappers, VDP e periféricos por evidência. Depois fechar PSG, áudio, YM2413, snapshots compostos, regressões de jogos, performance, VRR, HDR, input-to-photon e CPAL. Cada etapa deve preservar o estado temporal e os hashes já validados.

## 12. Critérios de aceitação do produto SMS

O SUN só pode declarar o SMS estável quando o mesmo SHA demonstrar:

- determinismo de estado, frame, áudio digital e replay;
- execução dos cenários de CPU, barramento, VDP, PSG e mappers previstos;
- snapshot/restore composto em todos os cortes declarados suportados;
- ausência de dependência do host na timeline;
- 60 FPS estáveis medidos na apresentação, separados do throughput headless;
- input-to-photon medido com método reproduzível;
- VRR validado quando disponível e fallback validado quando ausente;
- SDR correto e HDR opt-in sem alterar o framebuffer lógico;
- CPAL sem underruns recorrentes na configuração suportada;
- compatibilidade documentada de jogos e hacks por SHA, perfil e cenário;
- nenhuma afirmação física para clocks, fases, WAIT ou fronteiras que permaneçam UNKNOWN.

## 13. Decisões que continuam proibidas antes do R5

Não iniciar produção com base em “compila”, em um crate isolado, em um benchmark Python, em uma captura de outro emulador, em uma tela renderizada ou em um resultado `SKIPPED`. Também não escolher heap, timing wheel, quantum, fase elétrica, WAIT interno, dot accuracy universal, HDR automático ou paralelismo por preferência de implementação.

A preparação permitida antes do R5 é documental: interfaces candidatas, matriz de testes, harnesses, perfis, revisão de dependências e plano de PRs. Alteração funcional de produção continua bloqueada.

## Referências

[1]: https://github.com/SourMesen/Mesen2 "SourMesen/Mesen2 — repositório e separação de componentes"

[2]: https://github.com/ekeeke/Genesis-Plus-GX "Genesis Plus GX — núcleo Sega com SMS, Game Gear e SG-1000"

[3]: https://emulicious.net/ "Emulicious — ferramentas de depuração e precisão para SMS/Game Gear"

[4]: https://github.com/ares-emulator/ares "ares — arquitetura de componentes e foco em precisão e preservação"

[5]: ../temporal-core/R1_TEMPORAL_CONTRACTS.md "SUN V2 — contratos temporais R1"

[6]: ../temporal-core/R0_CLOSEOUT.md "SUN V2 — fechamento de pesquisa R0"

[7]: ../temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md "SUN V2 — dossiê R5 histórico e limitações vigentes"
