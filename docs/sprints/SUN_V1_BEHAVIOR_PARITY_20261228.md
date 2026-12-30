> **ARQUIVO DE SPRINT — histórico de recuperação de paridade (28/12/2026).** O status “IN PROGRESS” e a base V2 indicados abaixo são snapshots da época, não o estado corrente. Integrações posteriores #2240, #2243 e #2244 alteraram o estado de SMS1, SMS2, mappers, VDP e áudio. Não transportar as lacunas históricas para a main sem revalidar. V1 continua somente referência comportamental, nunca arquitetura importável/compilável. Estado atual: [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md).

---

# SUN V2 — Sprint de recuperação por paridade comportamental com V1

**ID:** SUN-V1-PARITY-01
**Data:** 28/12/2026
**Status:** IN PROGRESS — primeiro caso de paridade V1 implementado e integrado; mapper/memória em recuperação
**Base V2:** `main` = `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38`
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


---

## 9. Execução e estado incremental

### S0 — baseline

- **PASS (documental):** main V2 confirmado em `13e300946f7bf11fec486923eada1ed2b133f637`; baseline V1 congelada em `207ccc4cebbc4f8c0aed45c68262eae963491689`.
- **PASS (inventário consultado):** `README.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, `AGENTS.md`, `docs/architecture/V1_TO_V2_INVENTORY.md`, auditoria V2 e governança proporcional.
- **OBSERVATION:** V1 `SmsTemporalBus::write_port` encaminha `$F0-$F2` ao YM2413 apenas quando a instância opcional existe. Sem YM2413, a escrita cai no caminho genérico sem efeito de dispositivo.
- **MERGED / VALIDATED:** PR #2189, squash SHA `b0d98070c287cba4acbfe1e97ed6e0f00ce4fa47`; CI PR #52198599252 SUCCESS e pós-merge #52200797797 SUCCESS.
- V2 classifica `$F0-$F2` como operação software-compatibility sem efeito, apenas no perfil SMS1 PSG-only e sem YM2413 selecionado; autorização é explícita por porta e commit ocorre no boundary CHRONOS. `$E0-$EF` e `$F3-$FF` continuam fail-closed. A faixa antiga `$C0-$DF` mantém seu contrato separado.
- **Tests PASS:** decode boundaries, autorização por `$F0/$F1/$F2`, mirrors do byte alto, exclusão de `$EF/$F3`, commit exactly-once e ausência de mutação de VDP/PSG/memory-control.
- **Gates PASS:** Windows workspace fmt/Clippy/tests, Release, SMS components, A08-5, change-impact, R3 package e post-merge CI. Jobs condicionais SKIPPED não foram contabilizados como PASS.

### Evidência de proveniência do primeiro port

A implementação não importa nem referencia crate V1. A lógica foi reexpressa em V2 a partir do comportamento da função `SmsTemporalBus::write_port` na baseline congelada. O contrato novo está em `docs/compatibility/SMS1_FM_PORTS_WITHOUT_YM2413_20261228.md`; a identidade física do console continua UNKNOWN. Se o YM2413 for selecionado em uma etapa futura, essa autorização deve ser desativada e substituída pelo contrato de escrita FM.

---

## 10. Prompt de continuidade — execução autônoma da sprint

> Continue o SUN V2 na PR #2189 e na branch `sprint/v1-behavior-parity-chronos-20261228`, usando `main` como base e a baseline V1 congelada `207ccc4cebbc4f8c0aed45c68262eae963491689` como referência.
>
> **Objetivo:** recuperar o comportamento funcional da V1 para entregar a primeira sessão jogável de Sega Master System 1 NTSC Japão com PSG, mantendo CHRONOS (R5 / Modelo F) como autoridade temporal única.
>
> **Reutilização máxima da V1:** portar/adaptar o máximo de lógica comportamental útil possível — algoritmos, tabelas, decodificadores, sequências de transação, regras de mapper, lógica de VDP/sprites, PSG/LFSR, DSP/mixer, input e lifecycle — desde que cada parte seja reexpressa nos contratos V2, tenha proveniência e teste discriminante. Não copiar arquitetura, dependências, scheduler, runtime ou ownership V1; não compilar/importar `legacy/v1/`; não copiar cegamente hipóteses físicas.
>
> **Preservar sempre:** CHRONOS como único tempo virtual; execução serial/determinística; backend Rust dono de hardware; GUI sem ciclos; sem JIT, frame skipping, clocks paralelos, floats temporais ou timing hacks; fail-closed para operações realmente UNKNOWN/não autorizadas; não versionar ROMs/BIOS.
>
> **Ordem de execução:**
> 1. Fechar S0 com matriz V1→V2 ligada a símbolos, testes, evidências e estado MATCH/DIVERGENT/MISSING/UNTESTED/UNKNOWN.
> 2. Continuar S1/S2 a partir da primeira divergência observada em execução real, com foco no Z80, transações, mapper, RAM e I/O. Não assumir que o primeiro bloqueio é o único.
> 3. Desbloquear apenas as operações cuja semântica esteja demonstrada para `SMS1_NTSC_JAPAN`; cada operação precisa de autorização, boundary de commit, teste de sucesso, teste de exclusão e exatamente-uma aplicação de efeito quando aplicável.
> 4. Fechar o caminho VDP completo até frame real não vazio e publicação atômica na GUI.
> 5. Fechar PSG até PCM contínuo e sink host; validar tom e ruído.
> 6. Integrar input, PAUSE físico, reset e lifecycle.
> 7. Executar os gates no SHA exato, corrigir falhas e atualizar esta sprint continuamente.
>
> **Processo:** confirmar main e PRs abertas antes de cada branch/merge; não commitar em main; manter uma única PR de produção ativa por vez; não integrar mudanças só porque CI está verde; SKIPPED/NOT RUN não são PASS; fazer squash merge e confirmar CI pós-merge quando todos os gates aplicáveis passarem.
>
> **Regra de continuidade:** não parar após produzir planejamento, matriz ou testes isolados. Avançar até a primeira sessão real: ROM local executando, frame contínuo com sprites, tom e ruído audíveis, controles básicos e PAUSE do console. Parar somente diante de falha real não resolvida após tentativa concreta, conflito técnico não resolvido ou teste manual que exija ROM/BIOS/dispositivo local.


### Continuidade — regressão fail-closed do mapper/memória

- PR #2188 adiciona testes integrados Z80 para leitura/escrita com SRAM selecionada em `$8000-$BFFF`, bloqueio antes do grant, proteção de ROM mesmo com bit 7 e matriz de bits não admitidos de `$FFFC`.
- Snapshot/restore preserva o slot 2 SRAM-selecionado como `Unmapped`; não existe backing SRAM nesta etapa.
- HEAD validado da PR: `d292fa70b1cf497ff5b6ae258357cc0dfc10cd7e`; CI #52201040472 SUCCESS: workspace fmt/Clippy/tests, SMS component fmt/Clippy/tests, Release, A08-5, R3 package e documentação. SKIPPED condicional não é PASS.
- **Próxima divergência real:** V1 classifica automaticamente Sega, Sega Extended e Codemasters; a sessão V2 atual seleciona Sega Standard sem classificação automática. Separar mapper software detectado de identidade física e manter mappers não suportados fail-closed até port completo.


### Atualização — PR #2188 integrada e classificador V1 em recuperação

- PR #2188 squash-merged em `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38`; CI pré-merge #52201727169 e pós-merge #52202102786 SUCCESS.
- Os testes integrados confirmam fail-closed de SRAM selecionada, ROM imutável, bits não admitidos de `$FFFC` e snapshot/restore; não implementam backing SRAM.
- A divergência V1→V2 do mapper foi localizada: V1 detecta Codemasters por assinatura estrita, Sega Extended por capacidade + TMR SEGA e usa Sega Standard como fallback.
- A branch `feat/sms-mapper-detection-v1-parity-20261228` porta o classificador para `sms-memory`, retém o resultado em `SmsRuntimeMedia` e rejeita Codemasters/Sega Extended antes de criar a sessão. Sega Standard permanece o único mapper executável nesta etapa.
- A classificação é OBSERVATION de comportamento de software; não preenche nem infere identidade física. CI desta etapa ainda NOT RUN.
