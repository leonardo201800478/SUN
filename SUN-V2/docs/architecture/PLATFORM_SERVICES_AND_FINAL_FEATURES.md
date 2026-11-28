# SUN V2 — arquitetura transversal das funcionalidades finais

**Status:** proposta de arquitetura de produto e plano de integração
**Escopo:** todos os sistemas Sega que vierem a ser suportados pelo SUN V2
**Prioridade de implementação:** SMS primeiro; SG-1000 após estabilização do SMS; demais sistemas conforme roadmap e evidência
**Validação:** exclusivamente diferencial e automatizada, sem testes em hardware real
**Oráculo comparativo primário:** BlastEm, com versão/commit e configuração registrados por campanha

> Este documento define a arquitetura-alvo de produto. Não altera por si só os gates CHRONOS R0–R5, não aprova código de produção antes de R5 e não promove sistemas futuros para implementação antecipada.

## 1. Objetivo e princípios

O SUN V2 deve nascer com contratos comuns que permitam oferecer um conjunto coerente de funcionalidades em todas as máquinas emuladas, sem reimplementar cada recurso por console e sem forçar equivalência onde o hardware é diferente.

Princípios:

1. **Implementar uma vez, adaptar por máquina:** serviços comuns operam sobre contratos explícitos; cada core fornece capacidades e semântica específicas.
2. **Core determinístico:** a mesma ROM, perfil, estado inicial e sequência de entradas devem reproduzir os mesmos estados e saídas digitais.
3. **Tempo único:** serviços de produto, host, áudio, vídeo, shaders e sincronização não avançam nem corrigem o tempo virtual.
4. **Estado completo:** captura/restauração inclui todos os estados que possam afetar o futuro da execução, não apenas CPU e RAM.
5. **Capacidade declarada:** uma máquina pode declarar recurso não suportado, parcial ou condicionado; não se deve simular suporte inexistente.
6. **Compatibilidade comprovada:** comparação diferencial reproduzível com BlastEm é a autoridade comparativa primária. O resultado não será apresentado como prova física de hardware.
7. **Sem hardware real:** nenhuma campanha dependerá de console, placa, periférico ou medição física. Limitações de evidência serão registradas como UNKNOWN.
8. **Gameplay primeiro:** hacks, precisão, compatibilidade e otimizações serão priorizados por impacto demonstrável nos jogos e nos contratos.
9. **Sem contaminação:** hacks, shaders, filtros de áudio, UI e serviços online não alteram silenciosamente a ROM original ou o estado canônico do hardware.
10. **Evolução versionada:** formatos persistidos, protocolos e contratos terão versões, migrações explícitas e testes de compatibilidade.

## 2. Camadas e limites

### 2.1 Backend de emulação (Rust)

Responsável por CPU, registradores, memória, barramentos, cartucho/mapper, VDP, chips de áudio, interrupções, periféricos emulados, estado da máquina e autoridade temporal CHRONOS.

O backend expõe operações coarse-grained e interfaces de capacidade. Não expõe callbacks por instrução à GUI e não delega à GUI a execução de hardware.

### 2.2 Serviços comuns do SUN

Serviços independentes da máquina:

- State Service: snapshots, save states, rewind e restauração.
- Persistent Memory Service: SRAM e demais memórias não voláteis.
- Execution Policy Service: fast-forward, frame pacing lógico, run-ahead e estratégias de latência.
- Input Device Service: teclado, gamepads, mouse e dispositivos lógicos de mira.
- Patch Service: hacks, cheats e patches versionados.
- Achievement Service: integração RetroAchievements e políticas de integridade.
- Firmware Service: catálogo, scan, identificação e seleção de BIOS.
- Debug Service: breakpoints, watchpoints, inspeção e tracing.
- Presentation Service: shaders, filtros, color management, VRR e HDR.
- Audio Post-processing Service: Audio Enhanced como estágio pós-core.

Os serviços não devem depender de tipos internos de um console específico. Adaptadores de máquina implementam os contratos necessários.

### 2.3 Host e apresentação

Slint cuida da interface; WGPU/Vulkan cuida da renderização; CPAL cuida da saída física de áudio; SDL3 permanece sujeito à auditoria de input. O host controla apresentação, dispositivos do SO, janelas, configurações, telemetria e integração externa.

VSync, VRR, HDR, CPAL, WGPU, Slint e temporizadores do SO nunca são autoridade do tempo virtual.

## 3. Contratos transversais obrigatórios

### 3.1 MachineCapabilities

Cada perfil de máquina publica uma descrição versionada de capacidades:

- sistemas de memória volátil e não volátil;
- dispositivos e portas de entrada;
- fontes de vídeo, geometria, aspect ratio e características de saída;
- fontes de áudio e formatos digitais;
- firmware requerido/opcional e variantes regionais;
- suporte a captura/restauração completa;
- suporte a execução especulativa e rewind;
- regiões de memória observáveis pelo debugger e RetroAchievements;
- pontos de aplicação de patches;
- recursos de periféricos, incluindo light gun lógica.

A ausência de uma capacidade deve ser explícita. O frontend não infere suporte pelo nome do sistema.

### 3.2 StateParticipant

Cada componente que influencia o futuro da máquina registra estado em um contrato comum:

- identidade estável do participante;
- versão de schema;
- bytes/estrutura de estado determinístico;
- validação antes da restauração;
- restauração atômica;
- compatibilidade de versão;
- dependências e ordem de restauração quando necessárias.

Participantes típicos: CPU, bus, RAM, mapper, VDP, PSG/FM, controladores, periféricos, IRQs, CHRONOS e transações pendentes.

### 3.3 MachineState

Um estado completo contém, no mínimo:

- identidade da máquina e perfil (região/revisão quando conhecido);
- identidade e hash da ROM e conteúdo de patches aplicados;
- estado de todos os participantes;
- estado temporal CHRONOS, incluindo eventos/deadlines, gerações, transações suspensas e fronteiras;
- estado de entrada lógico relevante;
- estado de memória persistente no instante capturado;
- versão do formato e metadados de integridade.

Dados derivados ou caches podem ser reconstruídos apenas quando a reconstrução for determinística e validada. Estado que influencia comportamento futuro não pode ser omitido.

### 3.4 Restore transaction

Restauração é transacional:

1. validar cabeçalho, máquina, ROM, perfil, versões e checksums;
2. decodificar todos os participantes sem mutar a máquina ativa;
3. validar referências cruzadas e invariantes;
4. preparar os novos estados;
5. aplicar a restauração atomicamente;
6. confirmar estado e invalidar caches derivados;
7. se qualquer etapa falhar, manter integralmente o estado anterior.

Snapshot/restore/replay preservam causalidade, eventos e transações pendentes. Nenhum serviço pode fabricar uma fronteira temporal para facilitar a captura.

## 4. Catálogo funcional

### 4.1 Snapshot

**Objetivo:** mecanismo técnico comum de captura e restauração determinística.

Requisitos:
- captura de estado completo;
- snapshots imutáveis e identificados;
- restauração atômica;
- validação de máquina, perfil, ROM e schema;
- testes de round-trip e replay;
- opção de snapshot em memória e serializado;
- captura em pontos seguros definidos pelo core/CHRONOS.

Snapshot é a primitiva, não uma funcionalidade de usuário isolada. Save State, Rewind e Run-ahead dependem dela.

### 4.2 Save State

**Objetivo:** persistir snapshots em arquivos portáveis e versionados.

Requisitos:
- formato binário versionado, com cabeçalho, manifest, checksums e payloads por participante;
- metadados de jogo, sistema, perfil, região, ROM hash, patches e data;
- slots manuais e autosaves configuráveis;
- gravação atômica (arquivo temporário + rename/commit);
- rejeição segura de arquivos truncados, corrompidos ou incompatíveis;
- migração explícita entre versões de schema;
- política clara para ROM diferente, BIOS diferente, patches diferentes ou versão incompatível;
- exportação/importação sem depender de caminho absoluto local.

Save State não deve incluir estado de saída do host, como swapchain, janela ou buffers de áudio físicos. Esses recursos são recriados.

### 4.3 SRAM e memória persistente

**Objetivo:** persistir memória não volátil do jogo sem confundi-la com save state.

Requisitos:
- cada mapper/dispositivo declara regiões persistentes e semântica de escrita;
- salvar somente regiões não voláteis realmente existentes no perfil;
- chave por sistema, ROM hash, região e identidade de mapper quando aplicável;
- flush seguro, detecção de alteração e recuperação após interrupção;
- importação/exportação de formatos comuns quando tecnicamente compatíveis;
- suporte futuro a EEPROM/flash/FRAM somente quando um jogo/hardware exigir;
- SRAM e save state têm ciclos de vida separados.

Não criar SRAM fictícia para jogos que não a possuem. A persistência não pode mudar o instante em que a máquina emulada confirma uma escrita.

### 4.4 Rewind

**Objetivo:** voltar a execução para estados anteriores.

Requisitos:
- usar a mesma infraestrutura de snapshot;
- snapshots completos periódicos e deltas entre eles;
- buffer circular com limite configurável por memória e/ou duração;
- política determinística de descarte;
- restauração e replay de entradas entre pontos de captura;
- incluir estado de áudio e dispositivos emulados;
- não incluir buffers físicos de saída;
- preservar o estado persistente com política explícita para não gravar SRAM em cada passo de rewind;
- desabilitar ou reduzir automaticamente quando a máquina não oferecer snapshot completo.

O algoritmo de delta só será escolhido após medir custo de CPU, memória, latência de restauração e taxa de compressão em estados reais. Compressão nunca pode ser requisito para a correção.

### 4.5 Avanço rápido

**Objetivo:** executar a emulação mais rapidamente que a apresentação normal.

Requisitos:
- modos hold-to-fast-forward e toggle;
- multiplicadores configuráveis e limite máximo;
- opção de remover limitação de apresentação sem mudar clocks virtuais;
- política de áudio explícita (mute, pitch-preserving ou saída reduzida);
- evitar filas de frames atrasados;
- retorno imediato ao pacing normal;
- compatibilidade com pausa, save state, rewind e input.

Fast-forward altera o orçamento de execução/apresentação do host, não a frequência nominal de CPU/VDP/PSG nem a causalidade da máquina.

### 4.6 Run-ahead e estratégias de baixa latência

**Objetivo:** reduzir a latência percebida entre input e imagem/áudio.

Implementar um Latency Manager capaz de escolher, por máquina e configuração:

1. redução de frames em voo e fila de apresentação;
2. frame delay quando suportado pelo host;
3. run-ahead com execução especulativa e restauração completa;
4. rollback/predição futura somente se houver modelo determinístico, benefício medido e critérios de correção.

Run-ahead:
- parte de um snapshot completo do estado canônico confirmado (S_n), incluindo a fronteira dos efeitos externos já confirmados;
- amostra a entrada real disponível para o frame corrente; para os frames futuros especulativos, usa uma política de predição explícita e determinística (por padrão, manter o último estado conhecido dos controles);
- executa primeiro um frame com a entrada real amostrada e, em seguida, N >= 1 frames adicionais de look-ahead na ramificação especulativa descartável; os frames adicionais usam a política de predição definida acima. Portanto, a ramificação executa N+1 frames no total e produz F_spec, situada N frames à frente do próximo estado confirmado; essa saída, e não a saída da execução confirmada, é a que pode ser apresentada enquanto run-ahead estiver ativo;
- descarta integralmente o estado final da ramificação especulativa e restaura (S_n) sem efeitos externos;
- a partir de (S_n), executa uma única iteração canônica com a entrada real amostrada e confirma somente o estado resultante (S_{n+1}); a execução canônica não é avançada (N) frames só para acompanhar a imagem prevista;
- apresenta (F_{spec}) como saída especulativa, identificada como substituível; a saída da execução canônica serve para fallback/diagnóstico e não deve substituir silenciosamente (F_{spec}) no caminho run-ahead normal;
- se captura, restauração, predição ou execução canônica falhar, descarta (F_{spec}) e apresenta apenas a saída confirmada disponível; não deixa estado parcialmente restaurado;
- nunca confirma side effects externos da ramificação especulativa: SRAM/flash, achievements, rede, arquivos, notificações, telemetria de gameplay ou eventos de periféricos externos;
- áudio e periféricos só acompanham (F_{spec}) se seus buffers/estados também forem isoláveis, descartáveis e substituíveis sem duplicar efeitos; caso contrário, usa saída confirmada separada ou desabilita run-ahead para aquele recurso/perfil;
- a política de predição, o número (N), o estado de entrada e a saída apresentada devem ser registrados no trace/replay para reprodução determinística;
- só é habilitado se o custo, a equivalência do estado canônico e o benefício input-to-photon forem aprovados.

Uma estratégia "superior" só substitui run-ahead após A/B, equivalência funcional e métricas input-to-photon p50/p95/p99.

### 4.7 RetroAchievements

**Objetivo:** integrar conquistas, leaderboards e identificação de jogos via serviço comum.

Direção:
- avaliar e integrar a biblioteca upstream rcheevos através de uma fronteira Rust segura (FFI isolada ou binding auditado);
- manter comunicação HTTP, autenticação, cache, UI e configuração fora do core;
- adaptador de memória por máquina, com mapeamento documentado das regiões legíveis;
- identificação por hashes e metadados oficiais;
- suporte a modo hardcore conforme as regras oficiais;
- detectar estados incompatíveis: cheats, patches, speed control, rewind, run-ahead não permitido, save states e debugger;
- nunca simular sucesso de conquista nem enviar estado especulativo;
- respeitar licenças, termos, autenticação e política do serviço.

A integração deve ter testes offline com fixtures; testes online devem ser separados e não bloquear a validação determinística do core.

### 4.8 Hacks, cheats e patches

**Objetivo:** oferecer modificações controladas sem alterar a ROM original.

Categorias:
- patches de ROM (ex.: IPS/BPS/UPS ou formatos avaliados);
- cheats de leitura/escrita em memória;
- patches de runtime em endereços/instruções;
- opções de compatibilidade por jogo;
- correções de apresentação ou áudio que não alterem o hardware emulado.

Requisitos:
- formato, origem, versão e hash do patch;
- escopo por ROM hash, região e perfil;
- aplicação determinística em pontos definidos;
- possibilidade de ativar/desativar e inspecionar;
- trilha de auditoria na sessão;
- isolamento entre ROM original, ROM transformada e estado da máquina;
- marcação de sessão modificada para achievements e netplay futuro;
- não introduzir hacks globais sem caso reproduzível e justificativa.

### 4.9 Light gun lógica via mouse e controle

**Objetivo:** permitir jogos de pistola sem exigir pistola física antiga.

Dispositivo lógico comum:
- coordenadas normalizadas de mira;
- gatilho;
- recarga/off-screen;
- estado de conexão;
- calibração, dead zone e sensibilidade;
- transformação correta entre viewport, letterbox/crop, resolução interna e coordenadas do jogo.

Adaptadores:
- mouse: posição absoluta e botão;
- controle: analógico direito ou esquema configurável, com botão de disparo;
- mapeamentos por jogo e por perfil.

O core recebe eventos de dispositivo lógico e os converte para a interface de periférico que a máquina realmente emula. Não fingir que todo console usa o mesmo protocolo de pistola. A semântica de timing, detecção de feixe e off-screen é específica do hardware e só será implementada com evidência documental/comparativa.

### 4.10 Shaders de terceiros — Vulkan

**Objetivo:** compatibilidade com ecossistema de shaders de terceiros em Vulkan.

Direção:
- avaliar Slang e presets do ecossistema RetroArch como formato prioritário;
- carregar cadeias de passes, parâmetros, escalas e filtros suportados;
- compilar para SPIR-V quando aplicável;
- validar limites de recursos e extensões;
- cache de shader/pipeline por GPU, driver, versão e configuração;
- fallback limpo quando shader não compilar;
- sandbox lógico: shader não acessa memória do core nem controla tempo;
- presets podem ser por jogo, sistema ou global.

Compatibilidade não será anunciada como total sem suíte de presets de referência. Formatos proprietários ou recursos não traduzíveis devem ser identificados explicitamente.

### 4.11 Shaders próprios SUN

**Objetivo:** oferecer filtros nativos de alta qualidade com baixo consumo e latência.

Requisitos:
- shaders escritos e mantidos pelo projeto;
- compilação offline/CI e validação SPIR-V;
- variantes de qualidade e performance;
- minimizar passes, bandwidth, sincronizações e cópias;
- evitar compute quando fragment pass simples for suficiente;
- parâmetros ajustáveis sem recompilar quando possível;
- cache de pipeline e fallback;
- medição GPU p50/p95/p99, uso de memória, tempo de frame e latência;
- comparação visual determinística com imagens de referência.

Os shaders SUN não devem ser uma coleção de efeitos sem orçamento: cada shader precisa de custo máximo alvo e benefício visual demonstrado.

### 4.12 VRR

**Objetivo:** apresentação adaptativa em monitores compatíveis.

Requisitos:
- detectar suporte do SO, driver, GPU, monitor e modo de apresentação;
- separar VRR do relógio virtual e do scheduler do emulador;
- integrar com WGPU/surface present mode e recursos específicos do host;
- evitar tearing quando o modo configurado exigir;
- medir frame pacing e input-to-photon;
- fallback para VSync/FIFO ou modo compatível;
- informar quando VRR está solicitado, disponível e efetivamente ativo.

VRR não é promessa de FPS maior nem corrige jitter causado pelo core.

### 4.13 HDR10+, Dolby Vision e SDR/HDR

**Objetivo:** pipeline de cor e saída de vídeo que respeite capacidades reais da cadeia de apresentação.

Requisitos:
- pipeline interno em espaço de cor e precisão apropriados, com conversões explícitas;
- SDR como caminho obrigatório de referência;
- HDR10 como caminho HDR de base;
- HDR10+ e Dolby Vision como caminhos condicionados por suporte de hardware, SO, driver, display, APIs e requisitos de licenciamento/certificação;
- metadados estáticos/dinâmicos somente quando suportados pela cadeia;
- tone mapping configurável, sem modificar a imagem digital de referência do core;
- detecção de gamut, luminância máxima/mínima e formato de saída;
- captura de screenshot com política de cor definida;
- fallback e mensagens transparentes quando HDR avançado não estiver disponível.

Não prometer Dolby Vision apenas por conseguir gerar pixels HDR. A viabilidade exige investigação técnica e legal separada, incluindo SDK, certificação, royalties/licença e restrições de distribuição.

### 4.14 Audio Enhanced

**Objetivo:** aprimorar a saída audível sem adulterar a emulação do chip original.

Pipeline:
1. chips emulados produzem áudio digital determinístico;
2. mixer/resampler do SUN combina as fontes segundo o perfil;
3. Audio Enhanced processa uma cópia/stage de saída;
4. CPAL apresenta o áudio ao dispositivo.

Recursos possíveis, sempre opcionais:
- equalização;
- filtros de ruído/anti-aliasing;
- expansão estéreo/espacialização quando fizer sentido;
- limiter e proteção contra clipping;
- ganho e loudness;
- oversampling ou processamento de qualidade;
- perfis por sistema/jogo.

Requisitos:
- bypass bit-transparent quando desativado;
- latência de grupo medida e reportada;
- evitar underrun e alocação no callback de áudio;
- não alterar estado ou clock dos chips;
- salvar configurações fora do snapshot canônico, exceto estado de DSP se necessário para continuidade exata do áudio apresentado.

### 4.15 Debugger

**Objetivo:** depuração consistente entre máquinas.

API comum:
- pause/resume/step frame;
- step instruction apenas quando o core oferecer sem violar a integração coarse-grained;
- breakpoints por endereço/condição;
- watchpoints de leitura/escrita;
- inspeção de CPU, registradores, flags e disassembly;
- visualização de memória e regiões mapeadas;
- inspeção de VDP, áudio, IRQs e periféricos quando expostos;
- trace temporal e causal;
- exportação de trace e estado mínimo reproduzível.

Cada arquitetura fornece um DebugAdapter. A UI não interpreta nem executa instruções. Debugger deve indicar quando a inspeção ou pausa altera timing de apresentação, sem alterar o tempo virtual.

### 4.16 Scan de BIOS e firmware opcional

**Objetivo:** identificar e gerenciar firmware local sem redistribuir conteúdo protegido.

Requisitos:
- catálogo por máquina, região, revisão e função;
- scan de diretórios configurados;
- identificação por hash (SHA-256) e tamanho;
- correspondência com dumps conhecidos e status de integridade;
- distinguir FACT, OBSERVATION, UNKNOWN e arquivo não reconhecido;
- informar se BIOS é obrigatória, opcional, substituível por HLE ou não usada;
- selecionar firmware por perfil e jogo quando necessário;
- não baixar nem distribuir BIOS protegida;
- manter paths locais fora do estado persistido portável;
- salvar apenas identidade/hash e referência lógica no save state;
- ao restaurar, validar se o firmware correspondente está disponível.

BIOS opcional significa que o usuário pode executar sem firmware externo quando o hardware/perfil permitir. Não significa ignorar firmware obrigatório ou inventar uma implementação HLE sem evidência.

## 5. Matriz de serviços e dependências

| Serviço | Contratos necessários | Dependências fortes |
|---|---|---|
| Snapshot | StateParticipant, MachineState, Restore transaction | CHRONOS e todos os dispositivos |
| Save State | Snapshot, schema versioning, ROM/profile identity | Snapshot |
| SRAM | PersistentMemoryRegion, flush atomic | Mapper/cartucho/dispositivo |
| Rewind | Snapshot, input log, delta codec | Snapshot + determinismo |
| Fast-forward | Execution policy, host pacing, audio policy | Core frame API + host |
| Run-ahead | Snapshot, input injection, side-effect isolation | Snapshot + determinismo + áudio/input |
| RetroAchievements | Memory map adapter, game identity, integrity policy | Core memory map + patch/cheat state |
| Hacks | ROM identity, patch manifest, memory/bus hooks | Cartucho/memória |
| Light gun | Logical pointing device, input timing, display transform | Input + VDP/peripheral adapter |
| Third-party shaders | Frame source, shader compiler, pipeline cache | WGPU/Vulkan |
| SUN shaders | Same as above + visual reference suite | WGPU/Vulkan |
| VRR | Presentation capabilities and frame pacing | Host + WGPU |
| HDR | Color pipeline + display capabilities | WGPU + OS/driver |
| Audio Enhanced | Post-mix stream, latency budget | Mixer + CPAL |
| Debugger | DebugAdapter, trace, pause/step | Cada core |
| BIOS Scan | Firmware catalog, hash, machine profile | Library/config service |

## 6. Ordem de planejamento e implementação proposta

Esta seção é subordinada ao `SUN-V2/ROADMAP.md`. Os serviços transversais não podem antecipar nem substituir as fases de construção e estabilização da máquina SMS. Antes de R5, somente pesquisa, contratos e protótipos descartáveis permitidos pelos gates estão autorizados. Depois de R5, a implementação segue os gates funcionais do SMS.

### P0 — fechar fundação temporal e gates

- concluir R3, incluindo diferenciais, equivalência e análise de custo;
- realizar R4 adversarial;
- aprovar R5 e ADRs;
- não selecionar CHRONOS apenas por microbenchmark isolado.

### P1 — desenho dos contratos transversais (planejamento, não implementação)

Pode ocorrer em paralelo aos gates quando não altera os contratos R1/R2 nem antecipa produção:
- MachineCapabilities e adaptadores por máquina;
- StateParticipant, MachineState e restore transacional;
- fronteira de memória persistente;
- input lógico e mapa de memória observável;
- contratos de áudio/vídeo que não contaminem o tempo virtual;
- contratos de patch, firmware, debugger e apresentação.

Os contratos ficam como propostas até a decisão arquitetural R5. Nenhum serviço, crate ou integração de produção será criado nesta fase.

### P2 — primeira fatia vertical SMS (pós-R5, conforme F2)

A prioridade é construir a máquina, não os serviços de produto:
1. CHRONOS mínimo conforme arquitetura aprovada;
2. barramento, memória e cartucho mínimos;
3. CPU Z80 conectada ao barramento;
4. VDP SMS e PSG SN76489 conectados à mesma autoridade temporal;
5. máquina SMS integrada, input reproduzível, trace técnico e testes cruzados.

Snapshot interno de teste pode ser implementado somente na extensão exigida pelos contratos aprovados e pela validação da fatia. Não equivale ainda a Save State de usuário, Rewind ou snapshot completo de produto.

### P3 — compatibilidade SMS e refinamento temporal (F3/F4)

1. ampliar Z80, mapa de memória, mappers, VDP, portas e periféricos por necessidade de jogos;
2. refinar operações de barramento, raster, IRQs, latches e fronteiras observáveis com evidência;
3. manter UNKNOWNs sem inventar comportamento;
4. validar regressões diferenciais e custo por subsistema.

Não generalizar serviços para outros consoles antes de estabilizar os contratos exigidos pelo SMS.

### P4 — áudio completo e YM2413 (F5)

1. fechar SN76489/PSG e seu alinhamento temporal;
2. estabilizar mixer e contrato de áudio multi-fonte;
3. implementar e validar YM2413;
4. integrar FM somente no perfil Japanese SMS com evidência;
5. validar saída digital, mixer, snapshot/replay e ausência de regressão.

Audio Enhanced permanece um estágio posterior de saída, separado da síntese original dos chips.

### P5 — hardening SMS e estado/persistência (F6)

Apenas depois de a máquina SMS integrada e sua semântica estarem suficientemente estáveis:
1. completar snapshot/restore/replay de todos os participantes;
2. implementar Save State versionado e restauração transacional;
3. implementar SRAM e outras regiões persistentes conforme mapper/dispositivo;
4. executar testes de corrupção, incompatibilidade, atomicidade e continuidade;
5. validar campanhas longas, frame pacing, input-to-photon e underruns.

Rewind depende do snapshot completo, log de input e política de persistência. Sua implementação de produto fica depois da validação de Save State/restore, não antes da máquina SMS.

### P6 — serviços de execução, depuração e compatibilidade

Depois de os contratos correspondentes existirem na máquina SMS:
1. fast-forward e políticas de apresentação/áudio;
2. debugger de usuário e ferramentas de trace, aproveitando ferramentas internas já validadas;
3. rewind;
4. hacks/patches e cheats, com identidade e trilha de auditoria;
5. RetroAchievements, após adapter de memória e política de integridade;
6. run-ahead, somente depois de snapshot completo, isolamento de side effects e medição de latência.

A ordem interna pode ser ajustada por dependência demonstrada, mas nenhum serviço pode contornar o gate de fidelidade do core.

### P7 — apresentação e experiência de host

1. pipeline de shaders Vulkan de terceiros;
2. shaders próprios SUN;
3. VRR e frame pacing;
4. SDR e HDR10;
5. investigação de HDR10+ e Dolby Vision, condicionada a APIs, suporte, licenciamento e certificação;
6. Audio Enhanced, com latência medida e bypass determinístico.

Essas funcionalidades melhoram a apresentação; não participam da autoridade temporal nem podem atrasar o fechamento funcional do SMS.

### P8 — generalização após SMS estável (F7)

- validar SG-1000 como segundo piloto;
- separar contratos comuns de particularidades SMS/SG-1000;
- generalizar serviços somente quando o segundo perfil demonstrar necessidade e semântica compartilhada;
- Game Gear e sistemas de 16 bits permanecem em fases futuras aprovadas.

Nenhum serviço transversal será declarado universal só porque sua API é comum. Cada máquina declara e valida suas capacidades.

## 7. Validação exclusivamente diferencial — sem hardware real

### 7.1 BlastEm como oráculo primário

Toda campanha comparativa deve registrar:
- versão/tag e commit SHA do BlastEm;
- versão/commit SHA do SUN;
- hash SHA-256 da ROM e origem/licença;
- sistema, região, revisão e perfil;
- BIOS/firmware usado e hash, quando aplicável;
- estado inicial e sequência determinística de inputs;
- frame/ciclo/instante de comparação;
- estado de CPU, memória, registradores, eventos e saídas relevantes;
- primeiro ponto de divergência, tolerância quando justificável e artefatos;
- limitações do BlastEm para o recurso/perfil comparado.

BlastEm é o oráculo comparativo primário definido pelo projeto, não prova absoluta do hardware. Se BlastEm não implementar uma função, periférico ou revisão, classificar como NOT COMPARABLE/UNKNOWN; não preencher a lacuna por suposição.

### 7.2 Classes de teste

- **Golden differential:** mesmo cenário em SUN e BlastEm, comparação de estados/saídas observáveis.
- **Replay determinístico:** mesma entrada e estado inicial produzem digest idêntico no SUN.
- **Save/restore:** capturar, restaurar e continuar deve equivaler à execução contínua.
- **Rewind:** voltar e reproduzir entradas deve convergir ao mesmo estado.
- **Speculation:** run-ahead não pode confirmar side effects; resultado final deve equivaler à execução não especulativa no ponto confirmado.
- **Memory persistence:** SRAM salva/recarrega sem alterar regiões voláteis.
- **Input mapping:** eventos lógicos reproduzem estados esperados do periférico emulado.
- **Patch determinism:** mesma ROM + patch manifest produz imagem/estado transformado idêntico.
- **Shader regression:** imagens de referência, tolerâncias explicitadas e métricas de GPU.
- **Audio regression:** PCM digital de referência antes do processamento e testes separados depois do DSP.
- **Host presentation:** frame pacing, VRR, HDR, input-to-photon e underruns medidos no ambiente-alvo, sem usar host como autoridade temporal.

### 7.3 Classificação de resultados

Usar PASS, FAIL, BLOCKED e NOT RUN. SKIPPED nunca é PASS. Classificar afirmações de hardware como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.

### 7.4 Limite epistemológico

Sem testes em hardware real, o SUN poderá demonstrar compatibilidade diferencial com BlastEm e consistência interna. Não poderá declarar que uma divergência resolvida apenas por BlastEm representa necessariamente a verdade elétrica do console. Esse limite deve constar nos relatórios e release notes.

## 8. Segurança, integridade e direitos

- Não distribuir ROMs, BIOS, firmware protegido ou conteúdo de terceiros sem autorização/licença.
- Não baixar BIOS automaticamente.
- Validar arquivos importados antes de parsear; limitar tamanhos, evitar path traversal e escrita fora dos diretórios autorizados.
- Shaders são conteúdo não confiável: compilar/validar, impor limites e tratar falhas sem travar o core.
- Achievements usam credenciais e políticas do serviço; nunca registrar tokens em logs.
- Patches e cheats precisam de proveniência e hash.
- Save states importados são dados não confiáveis: limites de tamanho, checksums, schema validation e restore transacional.
- A integração Dolby Vision depende de avaliação de SDK/licença/certificação antes de qualquer promessa de distribuição.

## 9. Critérios de aceite do produto

Uma funcionalidade só pode ser declarada pronta quando:
1. seu contrato comum estiver documentado;
2. os adaptadores por máquina estiverem explícitos;
3. testes unitários e diferenciais estiverem vinculados ao SHA;
4. falhas/corrupção/incompatibilidade forem tratadas;
5. não houver alteração indevida do tempo virtual;
6. custo e latência estiverem medidos no caminho relevante;
7. UI e telemetria reportarem corretamente disponibilidade e limitações;
8. a matriz de capacidade for atualizada;
9. regressões nos sistemas já validados forem inexistentes ou justificadas;
10. a validação não depender de hardware real.

## 10. Questões técnicas abertas que exigem pesquisa antes da implementação

- Compatibilidade real e manutenção upstream da versão escolhida de rcheevos e estratégia de binding Rust.
- Escopo de compatibilidade Slang/presets e limites de recursos na WGPU 30.
- Estratégia de snapshot eficiente sem perder estado temporal/causal.
- Codec de delta e política de memória para rewind.
- Run-ahead para periféricos e áudio: side effects, buffers e condições de desabilitação.
- Regras oficiais de RetroAchievements para modos modificados e estados carregados.
- Mecanismos de VRR no Windows e interação com WGPU/Vulkan e drivers.
- Caminhos de HDR10+ e Dolby Vision, metadados dinâmicos, APIs, licenças e certificação.
- Política de DSP de baixa latência e comportamento do callback CPAL.
- Mapeamento de regiões de memória para achievements/debugger por cada sistema.
- Inventário de BIOS por perfil e distinção entre firmware obrigatório, opcional e HLE permitido.

Nenhuma questão aberta deve ser preenchida com uma suposição silenciosa. Cada decisão será registrada em ADR, com fonte, versão, evidência, limitações e gate de aprovação.

## 11. Fora do escopo desta proposta

- Implementar simultaneamente todos os consoles antes de estabilizar SMS.
- Declarar compatibilidade universal apenas porque o serviço comum compila.
- Exigir hardware real para validação.
- Usar BlastEm como autoridade física absoluta.
- Misturar hacks, cheats ou processamento de áudio com o estado canônico do hardware.
- Permitir que GUI, GPU, áudio físico, VSync ou relógio do SO comandem CHRONOS.
- Implementar recursos avançados antes de seus contratos e critérios de validação.
- Distribuir BIOS/ROM protegidas.
- Reabrir ou substituir gates CHRONOS por decisão implícita deste documento.

## 12. Referências de projeto

- `SUN-V2/README.md`
- `SUN-V2/PROJECT_INSTRUCTIONS.md`
- `SUN-V2/ROADMAP.md`
- `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
- `SUN-V2/docs/temporal-core/R2_CLOSEOUT.md`
- `SUN-V2/docs/temporal-core/R2_TRACEABILITY.md`
- `SUN-V2/docs/temporal-core/R3_PD_PE_PROGRESS.md`
- BlastEm: BlastEm upstream oficial: https://www.retrodev.com/blastem/ (repositório Mercurial; registrar changeset SHA por campanha; mirrors GitHub não são a origem canônica)
- RetroAchievements rcheevos: https://github.com/RetroAchievements/rcheevos
- Libretro Slang shaders: https://docs.libretro.com/shader/slang-shaders/
- WGPU: https://wgpu.rs/
- Slint: https://slint.dev/
- CPAL: https://github.com/RustAudio/cpal

**Nota:** links de bibliotecas e SDKs são pontos de pesquisa, não decisões finais de versão. Antes de implementar, verificar versão estável, manutenção, licença e compatibilidade com a stack fixada pelo projeto.
