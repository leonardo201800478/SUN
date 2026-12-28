# Sprint SMS-FUNCTIONAL-01 — Recuperação funcional do SUN V2

**Data de abertura:** 2026-12-27
**Escopo:** Sega Master System 1, NTSC Japão, PSG
**Status geral:** IN PROGRESS — PR #2187 integrada; auditoria S1 de mapper/SRAM em andamento; gameplay ainda não demonstrado
**PR de acompanhamento:** #2188 — https://github.com/leonardo201800478/SUN/pull/2188 (testes S1; validação pendente)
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



## Atualização operacional — 28/12/2026

### S2 — VDP mirrors e VCounter

**PR #2187 MERGED** por squash na `main`.

- PR HEAD validado: `f9093f5b10625d904f4d05165ec7c3b2f1b5898e`.
- Merge SHA / `main`: `13e300946f7bf11fec486923eada1ed2b133f637`.
- CI pré-merge #52194264039: SUCCESS.
- CI pós-merge #52194728866: SUCCESS no merge SHA exato.
- PASS: change-impact, `git diff --check`, Windows workspace fmt/Clippy/testes, componentes SMS direcionados (Z80/VDP/PSG/DSP/FM/memória/firmware/bridge/integration), Linux A08-5 e Release Windows x64.
- SKIPPED: jobs condicionais de ROM diagnostic generators, PowerShell, documentação, R3/R4 e guard V1. Não contabilizados como PASS.
- VDP data/control mirrors são decodificados por A7/A6/A0; VCounter read em mirrors pares `$40-$7E` deriva da linha do raster CHRONOS-owned no perfil SMS1 NTSC 192.
- HCounter read e VDP status read/ack continuam fail-closed. A implementação é contrato de compatibilidade de software, não prova de decode elétrico ou identidade física.

### S1 — Mapper, SRAM e memória

**FACT — implementação V2 no merge SHA acima:**

- ROM Sega mapeada em três slots de 16 KiB, com os primeiros 1 KiB do slot 0 fixos.
- System RAM de 8 KiB espelhada em `$C000-$FFFF`, condicionada ao Memory Control.
- Mapper state (controle e três bancos) participa do snapshot `SmsMemorySnapshot`; os bytes imutáveis da ROM são vinculados por SHA-256/tamanho.
- O bit 3 de `$FFFC` seleciona SRAM no slot 2 no modelo do componente, mas não há backing SRAM autorizado/implementado: leitura retorna `Unmapped`; escrita integrada permanece bloqueada antes do grant/commit.
- O bit 7 é apenas um latch de compatibilidade; não habilita escrita na imagem ROM, que permanece imutável.
- SRAM, bank select, external RAM, ROM write effects e outras revisões continuam fora do contrato admitido de `SMS1_NTSC_JAPAN`. Não inferir chip físico pelo tamanho/hash/título da ROM.

**PR #2188 — regressão de fail-closed (em preparação nesta branch):**

- Cobertura integrada Z80 para leitura e escrita em slot 2 com SRAM selecionada.
- Cobertura para tentativa de escrever na janela ROM mesmo com latch bit 7 set.
- Matriz de valores não admitidos em `$FFFC`, incluindo seleção SRAM e external RAM.
- Snapshot/restore preserva o estado SRAM-selecionado como `Unmapped`.
- Nenhuma implementação de SRAM é introduzida; a alteração reforça evidência de bloqueio seletivo e ausência de avanço temporal.

**Estado S1:** AUDITORIA EM ANDAMENTO; não declarar Mapper/SRAM concluídos nem gameplay validado.

### Correção de reconciliação documental

A linha histórica da tabela de S1 sobre PR #2186 estava inconsistente: a PR #2186 foi MERGED no SHA `11722b870cd5c721c870297c59213e13783cdaed`; seu CI pós-merge #52188301759 passou. A PR #2187 avançou a `main` para `13e300946f7bf11fec486923eada1ed2b133f637`. Registros anteriores permanecem históricos e não substituem este checkpoint.


### Atualização de continuidade — PR #2189 e regressão S1

- PR #2189 foi squash-merged em `b0d98070c287cba4acbfe1e97ed6e0f00ce4fa47`; CI da PR #52198599252 e pós-merge #52200797797 SUCCESS.
- O caso de paridade V1 dos writes opcionais FM `$F0-$F2` sem YM2413 está implementado, validado e integrado como operação sem efeito, com commit CHRONOS exactly-once.
- PR #2188 adiciona testes discriminantes para SRAM selecionada no slot 2, valores não admitidos de `$FFFC`, ROM imutável e snapshot/restore. HEAD validado `d292fa70b1cf497ff5b6ae258357cc0dfc10cd7e`; CI #52201040472 SUCCESS nos gates aplicáveis.
- A implementação de SRAM permanece deliberadamente ausente; os testes provam somente o fail-closed antes do grant/avanço temporal.
- Próxima divergência de mapper a tratar na sprint de paridade V1: detecção Codemasters/Sega Extended presente na V1 e ausente na seleção explícita V2.


### S2 — VDP status-read software compatibility candidate (28/12/2026)

- **PR #2192 — Ready for review:** `feat/sms1-vdp-status-read-compat-20261228`. The prior statement that `$BF` must remain blocked until a physical drive mask is resolved is superseded for the exact `SMS1_NTSC_JAPAN` software profile only.
- The new `SoftwareCompatibilityByte` disposition is separate from `FullByteDriven`; it returns the explicit V1-compatible status byte without claiming electrical drive ownership. The physical read registry remains unchanged and rejects this disposition.
- Bits 7/6/5 remain the logical status flags with `STATUS_KNOWN_MASK=0xE0`; bits 4–0 carry the first additional SAT index while overflow is pending. V1's `latch_sprite_overflow_index` and `status_port_preserves_sprite_index_and_clears_status_flags` establish the compatibility reference (`0xEA`).
- The first additional sprite index is propagated through Mode 4 evaluation, composed scanline, RGB line metadata, runtime latch, VDP status and schema-3 snapshots. Status sampling is stateful/staged, clears the status/control latch and refreshes Z80 INT.
- HCounter `$7F`, non-profile reads, unsupported operations and physical electrical behavior remain UNKNOWN/BLOCKED.
- **Acceptance pending:** exact PR HEAD must pass fmt, Clippy, workspace tests, release build and targeted ROM/boot trace. The PR is not merged and S2 is not marked complete.


### Continuidade funcional — PR #2191 / 28-12-2026

- **Main reconciliada:** PR #2192 já está integrada; base `ca7edc0b6e6dc00adffe1ec8138e6e6af107f430`. O contrato `SoftwareCompatibilityByte` admite a leitura de status `$BF` apenas para `SMS1_NTSC_JAPAN`, sem declarar drive elétrico físico. HCounter `$7F` continua fail-closed.
- **Branch reconciliada:** HEAD `9f223162c399cb1261cd4fe41c53b71a1aa737c2` contém `main` como primeiro parent e o HEAD anterior da PR como segundo parent; comparação com `main` = 49 commits à frente, zero atrás.
- **CI histórico #52223326928:** executado em `bc6e04ece62f32764860ef228b2cf464cbbb236a`, portanto anterior às correções mais recentes de Z80 e à integração de #2192. O workspace teve 159 testes PASS e 1 FAIL: `static_rgb_frame_rendering_returns_pixels_without_advancing_machine_time` esperava pixel vermelho com `R1=0x40` (display blank). O fixture foi corrigido para `R1=0x00` na reconciliação da branch.
- **Rastro ROM no mesmo run:** ZEXDOC Quick PASS (`D=0`, 3.733 amostras PSG); SMS Test Suite Quick PASS; ZEXALL Quick FAIL no probe `BIT 3,A` (flags F3/F5); SMSVDPTest Quick parou em `PC=1F97`, `IN A,(BF)`, `IoReadAuthorizationMissing`. A falha `$BF` pertence ao HEAD antigo: o status-read compatível agora está integrado em main pela #2192. As alterações Z80 subsequentes passaram a selecionar F3/F5 de acordo com o tipo de operação, mas ainda aguardam execução no SHA atual.
- **Evidência visual limitada:** os PPMs do run antigo continham uma única cor uniforme. O marcador verde/vermelho comprova o caminho de marcador, não padrões reais de tiles, composição de sprites, pixels esperados ou gameplay. A ROM VDP ainda precisa de padrão quadriculado, tiles distintos, sprite em coordenada conhecida e faixa de resultado, com assertions sobre pixels do framebuffer.
- **Integração preservada:** ao reconciliar a branch com #2192, foram mantidas as mudanças de `R1.D6` nos renderers background/sprite e corrigidos os fixtures RGB/runtime/sprite para `D6=0` visível. A implementação completa do status read, snapshots schema 3 e autorização software-compatible vem da main integrada, não da implementação preliminar duplicada da branch.
- **Validação do HEAD `9f223162c399cb1261cd4fe41c53b71a1aa737c2`: NOT RUN/PENDING** no instante deste registro. Nenhum gate é promovido por resultados históricos.