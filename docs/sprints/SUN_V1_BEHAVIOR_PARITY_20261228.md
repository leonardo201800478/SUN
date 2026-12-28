# SUN V2 — Sprint de recuperação por paridade comportamental com V1

**ID:** SUN-V1-PARITY-01  
**Data:** 28/12/2026  
**Status:** DRAFT — sprint autorizada, implementação ainda não iniciada  
**Base V2:** `main` = `13e300946f7bf11fec486923eada1ed2b133f637`  
**Baseline histórica V1:** `207ccc4cebbc4f8c0aed45c68262eae963491689` (2026-11-23)  
**Alvo funcional:** Sega Master System 1 NTSC Japão, ROM local legalmente obtida, PSG, primeiro frame e áudio audível  
**Autoridade temporal preservada:** CHRONOS (R5 / Modelo F), execução serial e determinística

---

## 1. Decisão de mudança de estratégia

A estratégia anterior de expansão incremental de subsistemas V2 fica **SUSPENSA**. A prioridade passa a ser recuperar comportamento de emulação comprovadamente funcional, usando a baseline V1 congelada como referência comportamental e os testes/documentos existentes como evidência.

Não se declara que a V1 seja perfeita ou fiel ao hardware em todos os casos. O objetivo é recuperar primeiro seu comportamento útil e observável — boot, execução de ROM, mapper, I/O, VDP, sprites, PSG, áudio e controles — sem transportar defeitos ou pressupostos não demonstrados.

### 1.1 O que permanece

- CHRONOS continua sendo a autoridade temporal única.
- Execução serial, determinística, sem floats no núcleo temporal.
- Toda CPU, memória, mapper, barramento, VDP, PSG, IRQ, snapshot e tempo virtual permanecem no backend Rust.
- GUI permanece apenas interface, entrada, apresentação e integração com o SO.
- SMS1 NTSC Japão + PSG é a primeira fatia funcional.
- ROMs e BIOS locais nunca serão versionadas.

### 1.2 O que fica congelado

Até a conclusão desta sprint, ficam suspensos novos trabalhos que não desbloqueiem diretamente a paridade funcional:
- expansão de cobertura de opcodes Z80 sem relação com um bloqueio real da ROM-alvo;
- expansão YM2413/FM e novas calibrações de áudio;
- SG-1000 e outros sistemas;
- novos snapshots, observabilidade ou governança sem necessidade concreta para o caminho de boot/gameplay;
- micro-otimizações e benchmarks sem gargalo real demonstrado.

PRs existentes que não estejam diretamente no caminho crítico ficam em Draft/HOLD e não devem ser integradas apenas por estarem verdes. PRs #2188, #2171, #2134 e #2054 ficam congeladas para reavaliação de escopo. Não fechar nem descartar histórico; não continuar a implementação paralela.

---

## 2. Evidência de partida e problema

### FACT — inventário V1 já existente

O documento `docs/architecture/V1_TO_V2_INVENTORY.md` registra, na baseline V1 congelada:
- `Z80MicroSequencer` retomável efetivamente usado por `SmsTemporalMachine`;
- requests de barramento com identidade estável, WAIT acumulado e efeitos aplicados no boundary de conclusão;
- composição temporal SMS com Z80, memória/mapper, VDP e PSG no Scheduler;
- VDP com renderização scanline e refinamentos subline seletivos;
- PSG com divisor, fase, tone/noise e estado digital;
- sessão de áudio e mixer multi-source separados do host;
- runtime SMS e testes opt-in de ROM real, incluindo smoke de gameplay e teste de áudio CPAL.

### FACT — lacunas atuais do V2 registradas

- A execução real da ROM foi bloqueada antes de completar o primeiro frame.
- A captura de tela mais recente mostrou `BlockUnresolved::IoWriteDecodeUnresolved` durante `OUT (n),A`, PC `$04A4`, porta `$01F2`.
- O diagnóstico de Kenseiden registrou `completed_frames=0` e bloqueio anterior à primeira fronteira raster.
- A documentação do áudio registra que o core digital, DSP, sessão e worker WASAPI existem, mas a GUI ainda não ativa uma sessão SMS admitida e executável.
- O CI #52195553567 terminou SUCCESS, mas format/Clippy, testes direcionados SMS e Release ficaram SKIPPED. Esse resultado não é gate funcional nem validação completa.

### HYPOTHESIS / INFERENCE

A estratégia atual fragmentou o caminho funcional entre muitos contratos e crates e não garantiu uma fatia vertical que atravesse a máquina inteira. A sprint deve verificar essa hipótese por traces end-to-end, não assumir que todo subsistema está errado nem reescrever tudo indiscriminadamente.

### UNKNOWN

- Quais diferenças específicas entre V1 e V2 causam o primeiro bloqueio de cada ROM.
- Quais comportamentos da V1 eram indispensáveis para o jogo-alvo e quais eram aproximações.
- Se, após remover o primeiro bloqueio, a cadeia VDP/frame/audio do V2 funciona corretamente.

---

## 3. Princípio de paridade

**Replicar o comportamento observável da V1, mantendo CHRONOS como motor temporal do V2.**

A V1 é fonte de referência para:
- semântica de instruções e sequência de operações;
- mapa de memória, mappers, SRAM e efeitos de escrita;
- decode/mirror de I/O e efeitos de portas;
- ordem de conclusão de transações e efeitos de dispositivos;
- comportamento de VDP, raster, status, IRQ, background e sprites;
- estado digital do PSG, divisores, fase, LFSR e writes;
- composição de PCM, mixer, resampler e entrega ao host;
- fluxo de boot, reset, input e lifecycle da sessão.

A V1 **não** será:
- dependência Cargo;
- código importado, copiado ou compilado no workspace V2;
- autoridade para inventar clocks/fases elétricas;
- motivo para remover `BlockUnresolved` em operações fora do perfil autorizado;
- desculpa para abandonar CHRONOS ou introduzir timing hacks.

Cada comportamento importado conceitualmente terá uma ficha de paridade: cenário, estado inicial, sequência de operações, resultado esperado, origem da evidência, teste V2 e classificação FACT/OBSERVATION/HYPOTHESIS/UNKNOWN.

---

## 4. Escopo da sprint e etapas

### S0 — Congelamento e baseline comportamental

**Objetivo:** parar a expansão paralela e produzir um mapa preciso do caminho funcional.

Entregas:
1. Confirmar o SHA exato da baseline V1 `207ccc4cebbc4f8c0aed45c68262eae963491689` e da main V2.
2. Extrair da documentação e do código-fonte histórico os contratos comportamentais de CPU/bus, mapper/memória, I/O, VDP, PSG, áudio, input e runtime.
3. Mapear cada contrato para os crates V2 correspondentes.
4. Registrar divergências conhecidas, pontos sem teste, gates e primeiro bloqueio de ROM.
5. Congelar as PRs fora do caminho crítico.

**Aceite:** matriz V1→V2 com cada item classificado como MATCH, DIVERGENT, MISSING, UNTESTED ou UNKNOWN; cada divergência ligada a evidência e teste planejado.

### S1 — Execução Z80 + barramento + CHRONOS

**Objetivo:** fazer a máquina progredir por operações reais da ROM sem perder a semântica temporal.

Entregas:
- validar fetch, memória, I/O, M-cycles/T-states e conclusão de transações;
- garantir exactly-once para efeitos de leitura/escrita;
- comparar traces V1 documentados com traces V2 equivalentes;
- corrigir a primeira divergência real no fluxo da ROM;
- manter CHRONOS como único responsável por avançar o tempo.

**Aceite:** sequência de boot progride além do bloqueio anterior; PC, bytes consumidos, requests, efeitos e tempo virtual são reproduzíveis em duas execuções e em partições equivalentes.

### S2 — Memória, mapper e I/O de compatibilidade

**Objetivo:** reproduzir as operações efetivamente usadas pela ROM-alvo.

Entregas:
- ROM fixa, slots, bancos, RAM, SRAM e controle de memória;
- mapper Sega e somente outros mappers exigidos por ROMs selecionadas;
- portas `$3E/$3F`, `$7E/$7F`, `$BE/$BF`, `$DC/$DD`, FM e mirrors conforme contrato do perfil;
- distinguir read, write, side effects, aliases e portas sem efeito;
- corrigir o bloqueio `IoWriteDecodeUnresolved` da porta observada `$01F2` somente após resolver seu decode e efeito no perfil.

**Aceite:** nenhuma operação necessária ao boot/gameplay do perfil autorizado é bloqueada artificialmente; operações não admitidas continuam fail-closed. Testes cobrem endereços canônicos, mirrors e high-byte behavior.

### S3 — VDP e renderização integrada

**Objetivo:** obter um frame real completo da ROM e apresentá-lo na GUI.

Entregas:
- portas VDP, command latch, VRAM/CRAM, read-ahead e registradores;
- modo de vídeo configurado pela ROM, raster e limites de frame;
- IRQ/VBlank/HBlank conforme evidência admitida;
- composição de background + sprites;
- frame assembly atômico: nunca publicar frame parcial como concluído;
- conversão RGB e transporte para presenter/Slint/WGPU;
- diagnóstico por frame: linhas processadas, modo, pixels, sprites, digest e descartes.

**Aceite:** 192 linhas ativas processadas, frame completo não vazio publicado e visível; sprites da própria ROM aparecem. O resultado deve vir do runtime real, não de fixture sintética.

### S4 — PSG e áudio audível

**Objetivo:** fechar a cadeia do write Z80 até o dispositivo de saída.

Entregas:
- writes PSG efetivamente autorizados e ordenados no boundary CHRONOS;
- divisores, fase, tone, noise e LFSR comparados à referência V1;
- captura digital com timestamp e continuidade;
- DSP/mixer/resampler com configuração explícita e buffers contínuos;
- sessão de áudio ativada no lifecycle da sessão SMS;
- sink host conectado, volume/mute, underrun/overflow e erros visíveis;
- CPAL/WASAPI: reconciliar a implementação realmente usada no desktop com o contrato-alvo, sem deixar duas rotas desconectadas.

**Aceite:** tom audível e ruído audível produzidos pela ROM; contadores demonstram captura PSG, PCM produzido, PCM entregue e frames renderizados no host. Teste headless e teste manual de dispositivo são gates separados.

### S5 — Input, reset e lifecycle

**Objetivo:** tornar a sessão jogável e estável.

Entregas:
- direcional e botões P1/P2 com polaridade e portas corretas;
- botão físico PAUSE do console tratado como entrada dedicada e sem confundir com pausa do emulador;
- reset, start/stop, foco/perda de foco e liberação de teclas;
- gamepad quando o backend de input estiver pronto;
- consistência entre GUI, worker e estado da máquina sem a GUI avançar ciclos.

**Aceite:** controles alteram o gameplay real; PAUSE gera o comportamento do console; reset reinicia sem estado residual de CPU/VDP/PSG.

### S6 — Validação de paridade e primeira sessão funcional

**Objetivo:** provar o conjunto integrado.

Entregas:
- testes discriminantes de unidade e integração;
- execução repetível da ROM local-alvo;
- trace comparativo de marcos com V1 documentada/referências independentes;
- frame captures e PCM/WAV de diagnóstico fora do repositório;
- métricas de frame pacing, underrun, bloqueios e progresso de CPU;
- atualização do estado operacional e critérios de aceite.

**Aceite final da sprint:**
1. ROM local inicia e permanece executando.
2. Frame real completo é publicado continuamente e apresentado.
3. Sprites reais são visíveis.
4. PSG produz tom e ruído audíveis.
5. Controles básicos e PAUSE do console funcionam.
6. Nenhum caminho de tempo é controlado pela GUI ou relógio de parede.
7. Execução é determinística sob a mesma entrada e partição temporal.
8. Gates aplicáveis passam no SHA exato; testes manuais são explicitamente registrados como PASS/FAIL/BLOCKED/NOT RUN.

---

## 5. Matriz de paridade inicial

| Área | Referência V1 | Correspondente V2 | Estado inicial |
|---|---|---|---|
| Z80 temporal | `native/sms_core/src/temporal_machine.rs`, `native/z80_cpu/src/sequencer.rs` | `z80-core`, `z80-bus-adapter`, `z80-chronos-bridge`, `sms-machine` | DIVERGENT / UNTESTED |
| Bus transactions | `native/sms_core/src/temporal_bus.rs` | `bus-core`, `sms-machine`, `chronos-coordinator` | DIVERGENT / UNTESTED |
| Memory/mapper | `native/sms_core/src/memory.rs` | `sms-memory`, `sms-machine` | DIVERGENT; SRAM/mapper admission incompleta |
| I/O/controllers | `native/sms_core/src/io.rs`, `temporal_bus.rs` | `sms-machine/src/io_decode.rs`, runtime input | DIVERGENT; primeiro bloqueio observado |
| VDP | `native/sms_core/src/vdp.rs`, `native/video_core/src/sms/vdp.rs` | `sms-vdp`, `sms-machine/raster_dispatch.rs`, `sms-runtime`, `sms-presenter` | IMPLEMENTAÇÕES EXISTEM; frame real NOT PROVEN |
| PSG | `native/sn76489/src/psg.rs`, integração temporal V1 | `sms-psg`, `sms-machine` | CORE EXISTE; execução/ruído integrado NOT PROVEN |
| Audio session | `native/audio_runtime/src/session.rs`, `rust/runtime/sms-runtime/src/audio.rs` | `sms-audio-dsp`, `sms-audio-session`, `sms-audio-host`, desktop | DESCONEXÃO DE LIFECYCLE documentada |
| Runtime/GUI | `rust/runtime/sms-runtime`, `native/sega_desktop` | `sms-runtime`, `apps/desktop` | INTEGRATION NOT PROVEN |
| Input/PAUSE | V1 input + machine NMI/TH | V2 input worker + NMI | PARCIAL / NOT PROVEN |

Os estados acima são inventário inicial, não conclusão de auditoria. Cada linha deve ser atualizada após teste discriminante.

---

## 6. Estratégia de diagnóstico: um bloqueio de cada vez, mas pela cadeia inteira

Para cada execução:
1. Fixar ROM local por nome, tamanho e hash; nunca copiar a ROM para Git.
2. Capturar PC, opcode/bytes, registros, request de barramento, endereço/porta, valor, motivo do bloqueio, CHRONOS time, frame/scanline, mapper e estado dos dispositivos.
3. Identificar a primeira divergência causal, não apenas o último erro exibido pela GUI.
4. Reproduzir em teste mínimo do V2.
5. Consultar evidência V1 congelada e referências independentes.
6. Implementar o menor contrato comportamental completo.
7. Testar sucesso, aliases relevantes, partição temporal e fail-closed fora do perfil.
8. Reexecutar a ROM e continuar até o próximo bloqueio.

Não adicionar um whitelist genérico de portas, não ignorar writes desconhecidos e não converter todo `BlockUnresolved` em NOP. A operação só é liberada quando sua semântica e efeito estão definidos para o perfil admitido.

---

## 7. Governança de PR e validação

- Uma unidade funcional coerente por PR; não abrir branches concorrentes alterando os mesmos contratos.
- Não commitar em `main`.
- Basear cada PR na ponta atual de `origin/main`; confirmar ausência de PR conflitante.
- Não fazer merge enquanto gates aplicáveis não forem PASS no HEAD exato.
- `SKIPPED`, `NOT RUN` e teste manual pendente nunca contam como PASS.
- Gates de código: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `cargo build --release --workspace --locked`, `git diff --check`.
- Testes manuais de ROM/dispositivo ficam para o marco local autorizado; não bloquear o desenvolvimento automatizável antes disso.
- Após merge, confirmar CI no SHA resultante e atualizar este tracker e o estado operacional.

---

## 8. Critério de sucesso e regra de parada

A sprint só estará concluída quando a mesma ROM executar com imagem real, sprites reais, tom e ruído audíveis e controles básicos funcionais. Uma janela aberta, runtime pronto, frame sintético, teste isolado de VDP/PSG ou CI verde não satisfaz o objetivo.

Se um teste falhar, corrigir o defeito na menor PR possível e continuar. Parar apenas diante de falha real de CI não resolvida após tentativa concreta, conflito técnico não resolvido ou etapa manual que dependa de ROM/BIOS/dispositivo local.

**Prioridade absoluta: primeira sessão SMS funcional.** Tudo que não contribui diretamente para esse resultado fica congelado.
