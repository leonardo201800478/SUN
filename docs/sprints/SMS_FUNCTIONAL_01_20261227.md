# Sprint SMS-FUNCTIONAL-01 — Recuperação funcional do SUN V2

**Data de abertura:** 2026-12-27  
**Escopo:** Sega Master System 1, NTSC Japão, PSG  
**Status geral:** IN PROGRESS — mapper mergeado; CI guard corrigido em PR; gameplay ainda não demonstrado  
**PR de acompanhamento:** #2171 — https://github.com/leonardo201800478/SUN/pull/2171 (Draft)  
**Regra de atualização:** atualizar este documento no mesmo incremento que concluir cada etapa, registrando PRs, SHAs, CI e evidências.

## Objetivo e critério final

Entregar uma sessão real de SMS1 capaz de executar software de jogo, produzir frames completos, apresentar imagem na GUI, gerar áudio PSG audível e contínuo, receber controles e sustentar execução determinística. Compilar, iniciar a GUI ou declarar runtime integrado não equivale a gameplay.

Não usar JIT, frame skipping, timing hacks, avanço de clocks independente, defaults fail-open ou ROM/BIOS versionadas. CHRONOS permanece a única autoridade temporal; toda emulação fica no backend Rust; GUI Slint/WGPU apenas apresenta, recebe input e interage com o SO. V1 em `legacy/v1/` é somente referência comportamental, nunca dependência ou arquitetura compilada.

## Estado inicial confirmado

**Atualização de execução — 27/12/2026:** `main` atual `a01c075d206aca853bb3def112cfb07c49d132b2`. PR #2184 (R9 latch) e PR #2185 (sprite collision/overflow) estão MERGED; seus workflows pós-merge #52185575701 e #52186056301 concluíram SUCCESS, assim como os respectivos gates de PR. PR #2186 (`$3E/$3F`) está aberta em Draft, HEAD `cc97becc20334065352a519d80cf7fb8d2cd32ba`, CI #52187961632 QUEUED. HEAD anterior `de8959624afebec24185927f2d9adea216affc85` passou SMS component, workspace, Release Windows x64 e Linux A08-5. Commit atual reconcilia comentário da WAIT policy com as autorizações de `$DC/$DD`, `$3E` e `$3F`. S1 ainda não está concluída até CI no SHA exato.

- PR #2170 — admissão delimitada de `$FFFC=0x80` — **MERGED** por squash em `ae6573eb762ef0dc8988f68a3644a88fc35d2762`.
- HEAD validado da PR #2170: `1457b5710556dac6e6fc5b84de6f838bbaf13a60`; CI #52182080484: PASS nos gates aplicáveis (workspace, targeted SMS, Release, Clippy/unit quality, A08-5, docs hygiene, change impact e R3 package). Jobs opcionais SKIPPED.
- CI pós-merge #52182593747 no SHA `ae6573eb762ef0dc8988f68a3644a88fc35d2762`: **PASS** nos gates aplicáveis, incluindo Release, workspace, SMS targeted e Rust quality/unit. Jobs opcionais SKIPPED.
- O runtime e a composição de áudio/vídeo foram integrados em etapas anteriores, mas não há evidência de gameplay real contínuo.
- Leituras de VDP `$BF` e contadores H/V ainda não estão admitidos no caminho de produção; PSG Noise Rate 3 permanece unresolved; gamepad físico e reconciliação CPAL/WASAPI continuam pendentes.
- O README/PROJECT_INSTRUCTIONS no main contém checkpoints históricos que não estão totalmente sincronizados com as PRs mais recentes. Reconciliar os documentos operacionais durante S0, sem tratar checkpoint antigo como estado atual.

## Plano de etapas e checklist

### S0 — Baseline, auditoria de governança e primeiro bloqueio
- [x] PR #2170 — mapper `$FFFC=0x80` — MERGED; CI pós-merge #52182593747 SUCCESS no SHA `ae6573eb762ef0dc8988f68a3644a88fc35d2762`.
- [ ] Confirmar SHA de `origin/main`, PRs abertas/conflitantes e CI pós-merge.
- [ ] Ler README, PROJECT_INSTRUCTIONS, ROADMAP, OPERATIONAL_STATE vigente, AGENTS (se existir), ADRs e gates relevantes.
- [ ] Reconciliar os documentos de estado para que diferenciem IMPLEMENTED, VALIDATED, MERGED, BLOCKED e NOT RUN.
- [ ] Estabelecer uma matriz de evidências por defeito: reprodução, causa-raiz, camada, efeito, teste e classificação FACT/OBSERVATION/HYPOTHESIS/UNKNOWN.
- **Aceite:** baseline de código e documentação inequívoca; primeiro bloqueio do mapper corrigido e validado.

### S1 — Bus, mapper, RAM e portas de I/O
- [ ] Auditar caminho Z80 → request → WAIT sample → autorização → CHRONOS → conclusão → efeito → receipt.
- [x] Corrigir autorização WAIT de leituras dos controles `$DC/$DD`, preservando decodificação, espelhamentos e semântica active-low. PR #2182 merged em `7fd23104ae1e89c19ff9304f3278428dcea1e8f6`; CI PR #52184342466 PASS (workspace, targeted SMS, Release, A08-5 e Rust quality). Push workflow pós-merge não foi acionado pelo merge automatizado; registrar NOT RUN.
- [ ] Concluir PR #2186: `$3E` e `$3F` (Draft; CI #52186479356 QUEUED). Decode/mirrors, autorizações, RAM/I/O enable e TR/TH estão implementados como candidato; falta validar no CI e fechar revisão.
- [ ] Auditar janelas de leitura/escrita assimétricas e espelhamentos de todas as portas.
- [ ] Auditar mapper: seleção de slot, bancos, controle, mirror, reset e snapshots.
- [ ] Determinar e implementar SRAM/cart RAM somente após fechar o contrato dos bits e slots; manter bits/revisões não comprovados fail-closed.
- [ ] Auditar RAM de sistema, RAM de cartucho, espelhamento, limites, reset e snapshot.
- [ ] Testar transações positivas/negativas, owner/generation, atomicidade e ausência de avanço CHRONOS em operações bloqueadas.
- **Aceite:** operações reais de CPU chegam ao dispositivo correto e produzem exatamente um efeito no ponto temporal autorizado.

### S2 — VDP: portas, registradores, contadores, raster e IRQ
- [ ] Auditar decoder A7/A6/A0, mirrors e assimetria read/write em `$40-$7F` e `$80-$BF`.
- [ ] Integrar leitura de status `$BF` com semântica destrutiva e resolução do data bus; não inventar máscara de bits dirigidos.
- [ ] Integrar VCounter `$7E` e HCounter `$7F` com fase/valores fundamentados e testes discriminantes.
- [ ] Validar latch de controle, escrita de um byte, endereço de leitura/escrita, read-ahead e wrap de 14 bits.
- [ ] Auditar R0–R10, valores iniciais, mirrors, scroll horizontal/vertical e latch por scanline.
- [x] Corrigir passagem constante de zero para o scroll vertical na sessão desktop; PR #2184 MERGED e CI pós-merge #52185575701 SUCCESS. Latch de R9 retida em interrupções/retomadas e atualizada após FrameComplete.
- [x] Propagar collision/overflow sticky do avaliador Mode 4 ao estado do VDP; PR #2185 MERGED e CI pós-merge #52186056301 SUCCESS. Timing horizontal exato, sprites offscreen e demais casos de diagnóstico continuam pendentes.
- [ ] Validar VINT/HINT e comportamento em testes de hardware; a propagação lógica VDP IRQ → Z80 já ocorre em `raster_dispatch::refresh_vdp_interrupt_line()` após boundary CHRONOS. `$BF` read/ack segue bloqueado até resolver drive mask.
- [ ] Validar NTSC 192 linhas do perfil admitido; não inferir PAL/240 linhas ou outros modelos sem contrato.
- [ ] Validar framebuffer RGB/RGBA, dimensões, stride, crop, publicação atômica e ausência de frame parcial.
- **Aceite:** suíte SMS VDP discriminante e caminho integrado CPU → VDP → frame completo aprovado.

### Auditoria adicional — memória e cartridge RAM (27/12/2026)

- System RAM: 8 KiB espelhada em `$C000-$FFFF` por `address & 0x1FFF`, condicionada ao bit 4 do Memory Control. Escritas em `$FFFC-$FFFF` podem atualizar o Sega Mapper e o espelho de System RAM quando habilitado.
- Sega Mapper: slots ROM e bancos implementados; ROM permanece imutável. O bit 3 do controle do mapper seleciona cartridge RAM no Slot 2, mas não existe backing SRAM no `sms-memory`: leituras retornam `Unmapped` e a política WAIT da máquina não concede amostra para writes fora das operações admitidas. O caminho integrado permanece fail-closed; não há suporte declarado a battery saves.
- A API de baixo nível `SmsMemory::write()` retorna `WriteOutcome` sem mutação para targets não implementados. A integração Z80 deve continuar bloqueando antes do commit qualquer write não admitido. Falta um teste de regressão específico para SRAM selecionada + write-cycle.
- Isso é uma limitação conhecida para jogos que dependem de cartridge RAM; não se presume que Kenseiden a utilize. Phantasy Star/save support não está aceito por esta auditoria.

### S3 — Z80 e integração de gameplay
- [ ] Auditar os sete espaços de opcode e a matriz de prefixos, sem confundir IMPLEMENTED com VALIDATED.
- [ ] Investigar workload probes DDCB/FDCB e lacunas de instruções realmente necessárias ao boot/jogo.
- [ ] Auditar flags, M-cycles, T-states, WAIT, ciclos de memória/I/O, IRQ, NMI, HALT, reset e snapshot.
- [ ] Validar PAUSE físico do console como entrada dedicada NMI, não como pause de GUI.
- [ ] Validar instruções reais contra mapper, RAM, VDP, PSG e portas de controles.
- [ ] Preservar gate E7 e restrições E8/ZEXDOC/ZEXALL até seus pré-requisitos serem fechados.
- **Aceite:** execução Z80 integrada determinística e sem operações necessárias artificialmente bloqueadas no perfil admitido.

### S4 — PSG e pipeline de áudio
- [ ] Auditar SN76489: latch, canais Tone, Noise, divisores, atenuação, reset e sequência de escritas.
- [ ] Resolver Noise Rate 3 (clock Tone 2) com evidência; não substituir por frequência aproximada.
- [ ] Validar avanço digital do PSG exclusivamente por CHRONOS e partições equivalentes.
- [ ] Auditar captura de amostras, buffers, mixer, DSP, resampler e PCM.
- [ ] Reconciliar host WASAPI com CPAL 0.18.2 conforme a arquitetura efetivamente usada.
- [ ] Medir continuidade, latência, underruns/overruns e comportamento em mute sem interromper clocks.
- **Aceite:** áudio PSG audível, contínuo e determinístico no runtime real.

### S5 — Runtime, apresentação gráfica e GUI
- [ ] Rastrear a cadeia SmsMachine → raster/VDP → framebuffer → frame assembler → presenter → Slint/WGPU.
- [ ] Provar que frames são produzidos, publicados, consumidos e apresentados; localizar qualquer estágio sem consumidor.
- [ ] Corrigir inicialização/erro do WGPU 30 Vulkan no Windows x64; não aceitar fallback silencioso OpenGL.
- [ ] Validar formatos, stride, tamanho, sincronização, textura, upload, resize e apresentação.
- [ ] Rastrear sessão/worker, lifecycle, pause/resume/reset/stop, encerramento e erros.
- [ ] Validar input teclado, remapeamento, gamepad/hotplug e liberação de teclas.
- [ ] Validar botão físico PAUSE SMS separado de pausa de interface.
- [ ] Confirmar que GUI não executa nem avança clocks de hardware.
- **Aceite:** imagem real visível e controles funcionais durante uma sessão; áudio é avaliado em S4.

### PR #2187 Draft — VDP port mirrors e VCounter (27/12/2026)

- PR #2187 aberta em Draft, branch `feat/sms-vdp-mirrors-vcounter-20261227`, HEAD `eda3dac4e53e197489aa2a67127d2b6ced3c8bf9`; CI #52191106521 QUEUED. CI #52190843176 ran 151 machine tests; two stale assertions expected newly admitted `$80/$81` VDP mirrors to remain blocked. Corrected to `$E0/$E1` unknown ports.
- Reusa `sms-vdp::decode_vdp_port()` para A7/A6/A0: VDP Data read/write em mirrors pares `$80-$BE`; VDP Control write em mirrors ímpares `$81-$BF`. Status read nesses mirrors é reconhecido, mas continua `BlockUnresolved` pela drive mask elétrica desconhecida.
- Implementa VCounter read em mirrors pares `$40-$7E`, derivado da linha atual do raster CHRONOS-owned para NTSC 192 do perfil. Inclui teste Z80 `IN A,(n)`, linhas 0/218/219/261, mirrors e snapshot/restore.
- HCounter read em mirrors ímpares `$41-$7F` é reconhecido, mas permanece `BlockUnresolved` até contrato de TH edge/latch. PSG write continua cobrindo `$40-$7F`.
- Não marcar os itens S2 como concluídos até PR #2187 passar os gates no SHA exato e o CI pós-merge. `$BF` Status read/ack permanece bloqueado.

### Findings de S5 — apresentação e descarte de frames (27/12/2026)

- `SmsDesktopWorker` usa canal síncrono de capacidade 1 e `try_send`; quando cheio, descarta o frame completo e incrementa `dropped_frames`. Isso é frame drop real e contraria a diretriz do projeto de não pular frames. Próxima correção: backpressure/pending-frame sem avançar CHRONOS enquanto aguarda, mantendo tratamento de comandos.
- `main.rs` contabiliza falha de `present_sms_frame()` como `presenter_dropped` e continua; a falha de upload WGPU não interrompe nem expõe erro fatal claro. Deve ser tratada como erro de sessão visível, não como descarte silencioso.
- `frame: None` em `SmsRuntimeCompletedFrame::Unconfigured` não é imagem válida. `Runtime Ready` precede o primeiro frame e não prova apresentação.
- Host pacing de 60 Hz é separado do throughput CHRONOS/headless; não deve ser confundido com frame skipping de emulação.

### S6 — Auditoria transversal contínua e defeitos adicionais
- [ ] Auditar CHRONOS, transações, barramento, memória, VDP, PSG, snapshots e GUI em conjunto.
- [ ] Encontrar decoders conectados sem autorização, dispositivos implementados sem ligação runtime, produtores sem consumidores e estados sem propagação.
- [ ] Auditar reset/power-on, snapshots/restores, determinismo, replay/partição, overflow, wraparound e estados parciais.
- [ ] Conferir todas as saídas de erro e readiness para não anunciar sessão ativa sem evidência.
- [ ] Criar testes de regressão para cada novo defeito encontrado.
- [ ] Atualizar este documento a cada etapa concluída e a cada descoberta de alto impacto.
- **Aceite:** zero defeitos críticos conhecidos sem classificação, reprodução ou plano de correção; UNKNOWNs explicitamente preservados.

### S7 — Aceitação com software real e Release
- [ ] Executar campanha sintética longa sem ROM proprietária versionada.
- [ ] Com autorização de teste manual/local, executar Kenseiden Japan e Phantasy Star Japan Rev 1 com hashes registrados.
- [ ] Executar pelo menos 1.800 frames contínuos de gameplay em ROM local adequada.
- [ ] Validar imagem, áudio, input, mapper, IRQ, reset e estabilidade.
- [ ] Validar build Release no Windows x64 e runtime real.
- [ ] Registrar SHA do código, SHA-256 das ROMs locais, configuração, logs e evidências.
- [ ] Confirmar CI pós-merge no SHA resultante.
- **Aceite final:** jogo real inicia, apresenta frames reais, reproduz áudio PSG, responde a controles e sustenta gameplay; mínimo de 60 FPS sem hacks temporais.

## Governança e validação por PR

- Cada PR deve ser pequena, rastreável e ter teste que falha antes da correção.
- PRs podem coexistir em draft para planejamento, documentação ou trabalho independente; alterações de produção devem evitar conflitos de arquivos/contratos e devem ser integradas em ordem causal.
- Nunca commitar diretamente em `main`.
- Validar o SHA exato da PR com:
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`
  - `cargo test --workspace --all-targets --locked`
  - `cargo build --release --workspace --locked`
  - `git diff --check`
- Registrar cada gate como PASS, FAIL, BLOCKED ou NOT RUN. SKIPPED não é PASS.
- Fazer squash merge após checks aplicáveis PASS e confirmar CI pós-merge no SHA final.
- Não versionar ROMs/BIOS. V1 em `legacy/v1/` nunca será dependência/arquitetura V2.
- Manter CHRONOS como autoridade temporal única; sem floats no núcleo temporal, JIT, frame skipping ou timing hacks.
- Para dúvidas de hardware: usar evidência documental/diferencial, separar software compatibility contract de identidade física e preservar UNKNOWN/BlockUnresolved seletivamente.

## Registro de progresso

| Data | Etapa | Estado | PR / SHA / CI | Evidência / observação |
|---|---|---|---|---|
| 2026-12-27 | S0 — mapper | COMPLETE | PR #2170; validated HEAD `1457b5710556dac6e6fc5b84de6f838bbaf13a60`; squash `ae6573eb762ef0dc8988f68a3644a88fc35d2762`; post-merge CI #52182593747 PASS | Mapper bit 7 admitted under bounded software profile; post-merge Release/workspace/SMS/quality PASS. |
| 2026-12-27 | S0 — CI isolation guard | COMPLETE | PR #2180; validated HEAD `33943c1202efee2b46b0d95381088f8afbc91fb9`; squash `4bbcc5a636a42b42ac79a716b0f9d58cef880c1f`; CI #52183610649 PASS | PowerShell `-Include` false-positive corrected; exact active Cargo manifests remain forbidden under `legacy/v1`. Full post-merge workflow not run; combined Rust quality status PASS. |
| 2026-12-27 | Sprint tracking | OPEN DRAFT | PR #2171; tracker HEAD atualizado por commit subsequente | Draft aberto; checklist será atualizado em cada avanço. |
| 2026-12-27 | S2 — R9 vertical-scroll latch | COMPLETE | PR #2184; validated HEAD `2567a80d516a110d219a3c6bafbbd6104d8bd8f7`; squash `ea1bc1b89de8e94922b3f1bcb86a57ce1e6cffe4`; PR CI #52184795910 SUCCESS; post-merge #52185575701 SUCCESS | Captura R9 uma vez por frame, retém durante paradas retomáveis e troca somente após FrameComplete; worker desktop deixou de passar zero constante. Não afirma fase física exata de VBlank. |
| 2026-12-27 | S2 — sprite status latch | COMPLETE | PR #2185; validated HEAD `66e4b70a8b3f78231b894ba3f6483f41b610d901`; squash `a01c075d206aca853bb3def112cfb07c49d132b2`; PR CI #52185704652 SUCCESS; post-merge #52186056301 SUCCESS | Propaga collision/overflow sticky do avaliador Mode 4 ao estado do VDP. Não libera `$BF` nem afirma timing horizontal físico. |
| 2026-12-27 | S1 — `$3E/$3F` controller/memory control | OPEN DRAFT / CI QUEUED | PR #2186; MERGED `11722b870cd5c721c870297c59213e13783cdaed`; PR CI #52187961632 PASS em SMS component/workspace/Release/A08-5; post-merge #52188301759 PASS | Corrige decode e mirrors; bits 4/2 de `$3E`; TR/TH corrigidos e testados via Z80; Japão TH readback modelado como compatibilidade. Ainda não validado/merged. |
| 2026-12-27 | S1 — controller WAIT sample | IMPLEMENTED CANDIDATE / CI PENDING | PR #2172; HEAD `932db1e2ebbd0c9319bb6ea4dcaeb78da2d1b569` | Corrige divergência entre decode/autorização de `$DC/$DD` e `software_modeled_wait_sample`; testes cobrem A/B e mirrors. Não altera registry nem libera operações não autorizadas.

### Auditoria adicional — `$3F` TR/TH (27/12/2026)

A revisão da implementação candidata encontrou mapeamento incorreto dos quatro sinais TR/TH: direção e output estavam associados a bits adjacentes incorretos, e os testes reproduziam a mesma inversão. O contrato foi corrigido na branch `feat-sms-controller-3f-memorycontrol-io-20261227`, HEAD `27c6a0127a7db2e5b3767a6de0ee8644caeac257`, com testes Z80 que distinguem P1/P2 TR e a leitura TH específica do perfil SMS1 NTSC Japão. Estado: IMPLEMENTED CANDIDATE / NOT VALIDATED / NOT MERGED. Referência: SMS Power Peripheral Ports. A correção não prova identidade física de revisão de placa.

## Inventário inicial de defeitos confirmados/relatados

| Área | Defeito ou risco | Estado inicial |
|---|---|---|
| Mapper | `$FFFC <- 0x80` bloqueava primeiro probe observado | PR #2170 merged; post-merge CI PASS |
| I/O controllers | WAIT sample não admitia `$DC/$DD` embora decoder/authorization conhecesse os controles | PR #2182 merged; faltam `$3F` TR/TH direction/output e `$3E` I/O enable bit |
| I/O control | `$3F` e espelhamentos incompletos; primeira implementação tinha TR/TH bit mapping incorreto | CANDIDATE corrigido na branch `feat-sms-controller-3f-memorycontrol-io-20261227`; CI/PR pendentes |
| Memory control | `$3E` apenas parcialmente modelado | PENDENTE |
| VDP status | `$BF` core destrutivo existe, mas produção bloqueia; bus mask unresolved | PENDENTE / UNKNOWN elétrico |
| VDP counters | `$7E/$7F` não integrados; `$7F` depende de TH latch e `$7E` muda em HCounter F4 | PENDENTE; investigação de contrato em curso |
| VDP render | desktop passava zero constante em vez de R9; flags de sprite não eram propagados ao VDP | PR #2184 R9 MERGED; PR #2185 sprite flags MERGED; CI pós-merge SUCCESS |
| PSG | Noise Rate 3 permanece unresolved | BLOCKED por evidência/contrato |
| GUI/video | publicação sustentada de frames e apresentação Vulkan precisam de prova de execução | NOT VALIDATED |
| Audio host | CPAL 0.18.2 e host WASAPI precisam de reconciliação | PENDENTE |
| Input | gamepad físico/hotplug pendente; teclado integrado | PENDENTE |
| Gameplay | nenhuma evidência suficiente de gameplay contínuo | NOT RUN |



## Auditoria de execução real — evidência do teste local (28/12/2026)

**Captura enviada pelo responsável:** ROM selecionada `Kenseiden (Japan).sms`; PC `$003B`; operação `IN $BF` (porta reportada `$C0BF`); CHRONOS reportado `t=20,941,635`, frame 116, linha 225. O runtime reteve estado parcial e parou com `BlockUnresolved::IoReadAuthorizationMissing`.

### Evidência direta da captura

- Frames gerados: 116; frames Mode 4: 0; frames Unconfigured: 116.
- Frames apresentados: 0; descartados: 0.
- Linhas Mode 4: 0; linhas Unconfigured: 116 (frame de 262 linhas).
- Tempo reportado por frame: 34,86 ms (se wall-clock, ~28,7 frames/s; abaixo de 60).
- PSG staged no frame parcial: 3.213 amostras.
- Contadores cumulativos visíveis: PSG 433.071/433.071; PCM 92.917/92.917; underruns WASAPI 80.684.
- O contador `staged_frame_psg_samples` representa amostras ainda não convertidas pelo DSP nem entregues ao sink. `pcm_frames_delivered` mede aceitação na fila, não prova de renderização física pelo endpoint; o painel não expõe `rendered_frames`.

### Causa-raiz confirmada — leitura do status VDP

1. `decode_sms_io_read()` reconhece a porta ímpar VDP como `SmsIoReadTarget::VdpStatus`.
2. `SmsMachine` bloqueia explicitamente `VdpStatus` durante o preflight e durante a amostragem T3; a função `SmsVdp::read_status_port()` existe, mas não está conectada ao ciclo Z80 de produção.
3. `SOFTWARE_COMPATIBILITY_READ_REGISTRY` não contém `sms1.vdp.status-read`.
4. `IoReadDriveDisposition` admite somente byte integralmente dirigido; `PartialDriveUnresolved` é bloqueado pelo bus-core e pelo CHRONOS bridge. `STATUS_KNOWN_MASK=0xE0` é semântica lógica, não drive mask elétrica.
5. A captura é compatível com esse bloqueio: CPU chega a `IN $BF`, não conclui o sample, e o frame é retido antes de o software configurar o VDP. Isso explica os 116 frames Unconfigured e zero apresentações; não demonstra defeito no upload WGPU.

**Paridade adicional identificada:** V1 mantém o índice do sprite que causou overflow nos bits inferiores do status (ex.: teste V1 `status_port_preserves_sprite_index_and_clears_status_flags` espera `0xEA`). V2 atualmente armazena apenas overflow booleano e colisão; ainda não preserva esse índice. A documentação oficial SMS/Mark III define bits 7/6/5 e marca 4–0 como X/sem significado; isso não prova high-impedance nem valor elétrico. O caminho de compatibilidade deverá modelar o byte software V1 explicitamente, sem declará-lo identidade/drive físico.

### Vídeo: cadeia e limites

- `SmsWgpuPresenter::present_sms_frame()` existe: empacota o frame RGB em RGBA8 e chama `WgpuVideoOutput::upload_rgba8()`, usando o device/queue compartilhado da GUI.
- A captura informa WGPU 30 / Vulkan inicializado. Contudo, com zero frames Mode 4, o presenter não recebe frame apresentável; portanto o caminho de upload real ainda não foi exercitado no teste local.
- Frames `Unconfigured` são contabilizados como produzidos, mas não constituem imagem e não são enviados ao presenter.
- O VDP atual contém renderização estável por scanline de background + sprites e composição Mode 4. Isso não equivale a um fetcher dot-accurate completo. Zoom horizontal SMS1 permanece bloqueado (#898); status read e HCounter não estão integrados; modos/alturas fora do perfil permanecem bloqueados.
- O teste discriminante necessário é upload + readback WGPU de frame sintético e, depois, frame Mode 4 completo vindo do runtime, com contadores de generated → queued → uploaded → presented separados.

### Áudio: decisão real e estado

- A saída ativa é **WASAPI**, não CPAL: `apps/desktop/src/audio_output.rs` cria `WasapiPcmSink`; `crates/sms-audio-host` submete PCM à fila SPSC do `sun-host-wasapi`.
- CPAL não está na closure de dependências do desktop atual.
- O caminho ativo é PSG → captura timestamped → DSP/FIR → PCM → fila WASAPI. A existência dos contadores de captura/PCM não prova som audível.
- 80.684 underruns são uma falha grave do caminho de consumo/produção; a métrica deve ser correlacionada com `rendered_frames`, duração da janela e queued frames. O painel atual não dá dados suficientes para medir a proporção de silêncio.
- YM2413/FM **não está integrado na main**. A PR #2134 continua Draft; os writes F0/F1/F2 no perfil PSG-only são no-effect. Nenhum contador FM deve ser apresentado como áudio FM real.

### Diagnóstico de terminal

- A política em `OBSERVABILITY_AND_FAILURE_DIAGNOSTICS.md` escolhe trace RAM-only e proíbe I/O contínuo de diagnóstico durante emulação. O pacote desktop não depende atualmente de `sun-observability` nem instala subscriber de console.
- Essa escolha evita I/O no hot path, mas deixou a depuração local insuficiente: falhas críticas aparecem no HUD sem trace de terminal reproduzível.
- Próxima correção de observabilidade: eventos estruturados e rate-limited no host (startup/profile/ROM+hash, endpoint WASAPI, primeiro frame Mode4, bloqueio com PC/operação/porta/CHRONOS, erro presenter e resumo de underruns/rendered frames), sem log por T-state e sem I/O no backend crítico.

### Estado da main após últimas integrações

- Main auditada: `f622015222e5a5f38b255c35c75465731328674a`.
- PR #2188 SRAM/ROM fail-closed: MERGED em `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38`; CI pré-merge #52201727169 e pós-merge #52202102786 SUCCESS.
- PR #2190 classificador de mapper V1: MERGED em `f622015222e5a5f38b255c35c75465731328674a`; CI #52203416450 SUCCESS. Isso só classifica Sega Standard/Extended/Codemasters; não prova gameplay nem corrige o bloqueio VDP.

### Próxima ordem de execução — prioridade funcional alterada

1. **S2-A — status read:** fechar paridade do byte de status (incluindo sprite overflow index V1) como valor de software compatibility separado da identidade física; adicionar autorização exata, staged sample destrutivo e regressões Z80/CHRONOS/snapshot. Não converter `known_mask` em drive mask.
2. **S2-B — boot até Mode 4:** executar o fluxo local sem bloqueios em operações admitidas; confirmar que registros/VRAM/CRAM são escritos e 192 linhas Mode 4 são produzidas.
3. **S5-A — presenter:** teste WGPU 30/Vulkan com frame sintético, upload e readback; depois validar frame runtime e contadores de apresentação. Erro de upload deve ser fatal/visível, nunca descarte silencioso.
4. **S4-A — WASAPI:** instrumentar queued/rendered/underrun por janela; investigar backpressure e taxa de produção. Só depois medir latência e desempenho.
5. **S6-A — I/O/bus/memory:** seguir a próxima operação real bloqueada após `IN $BF`; fechar uma por vez, com decode → autorização → sample/commit → efeito → snapshot.
6. **Observabilidade:** emitir logs de eventos e falhas no host/terminal com taxa limitada, preservando CHRONOS e o hot path.
7. **FM/YM2413:** permanece fora do caminho crítico até PSG e runtime de áudio serem audíveis/estáveis.

**Estado de aceitação:** gameplay NOT VALIDATED; vídeo apresentado NOT VALIDATED; áudio audível NOT VALIDATED; WASAPI underrun regression OBSERVED; status-port read BLOCKED; WGPU upload path NOT EXERCISED pela captura. Não promover nenhuma dessas condições a PASS por CI de unit tests.
