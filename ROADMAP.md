## Bloqueio arquitetural pré-Mega Drive — ADR-0015

Antes de iniciar o Mega Drive, corrigir a hierarquia contaminada pela primeira implementação SMS. A prioridade imediata é extrair contratos universais de frame, input e áudio, separar componentes de hardware compartilhados por identidade de chip, remover dependências de runtime SMS em SG-1000/Game Gear e adicionar gates automáticos do grafo de dependências. Revalidar SMS, SG-1000 e Game Gear após cada extração. Não iniciar a implementação Mega Drive até os critérios de aceite do ADR-0015 estarem PASS.

Referências normativas: [ADR-0015](docs/decisions/ADR-0015-universal-system-model-host-hierarchy.md) e [SYSTEM_HIERARCHY.md](docs/architecture/SYSTEM_HIERARCHY.md).

## Estado documental vigente — 31/12/2026

**Fonte operacional canônica:** [OPERATIONAL_STATE_20261231.md](OPERATIONAL_STATE_20261231.md).
**Baseline:** `8e50c392ed78e49b7ceae006bdf6014259a6f0aa` — main após PR #2263; PRs #2257 (SG-1000), #2259 (Game Gear), #2260 (Observabilidade) e #2263 (Light Phaser/DualSense) integradas.
**Versão do produto:** `0.4.0` (versão declarada no pacote desktop; notas em [docs/releases/0.4.0.md](docs/releases/0.4.0.md)).

- **SG-1000:** máquina dedicada, TMS9918A, PSG, padrões NTSC/PAL, runtime desktop e ROM ZIP integrados.
- **SMS1/SMS2:** runtime e caminhos de perfil/região integrados; compatibilidade de software continua sendo avaliada por jogo, mapper e firmware.
- **Samsung Gam*Boy/Coreia:** variante regional SMS. O mapper coreano e 11 variantes de Korean multi-cartridge estão implementados; não se trata de Nintendo Game Boy.
- **Game Gear:** máquina dedicada integrada pela PR #2259; estabilizar LCD/VDP, CRAM, PSG estéreo, BIOS opcional, I/O, memória/cartucho, input, snapshots e compatibilidade por jogo/perfil.
- **Observabilidade/Diagnósticos:** validar em uso contínuo os três níveis, persistência, panic, retenção, limpeza e overhead; corrigir regressões demonstradas sem gerar logging por instrução.
- **Z80/CHRONOS:** manter gates existentes e não converter suporte de runtime em alegação de cobertura integral.
- **Estado detalhado:** ver [OPERATIONAL_STATE_20261231.md](OPERATIONAL_STATE_20261231.md).

---

# Prioridades vigentes após SUN 0.4.0

1. **Periféricos SMS — validação/calibração:** validar Light Phaser por jogo e dispositivo (mouse, teclado, analógico e giroscópio), incluindo centro, alcance, sensibilidade e acionamento óptico; validar SegaScope 3-D e efeitos adaptativos DualSense R2 sem presumir suporte idêntico em todos os gamepads.
2. **Game Gear — estabilização e compatibilidade:** a máquina dedicada e runtime foram integrados na PR #2259. Ampliar validação por jogo/perfil e investigar apenas gaps reproduzíveis; preservar contratos próprios de LCD/VDP, CRAM, áudio estéreo, I/O, memória/cartucho e snapshots.
3. **Observabilidade — validação operacional:** acompanhar overhead, integridade e encerramento do worker, comportamento dos níveis `full`/`basic`/`zero`, recuperação após panic e rotação/limpeza de arquivos.
4. **SMS regional e coreano:** manter regressões discriminantes para Korean mapper, MSX/Zemina, Nemesis, Janggun e as 11 variantes de multicart; ampliar catálogo de ROMs com hashes e cenários locais reproduzíveis. Não inferir identidade física por CRC.
5. **SG-1000:** estabilizar a máquina dedicada com testes e gameplay representativo, incluindo mappers/RAM especiais e padrões NTSC/PAL. Não confundir os testes sintéticos da máquina com compatibilidade de catálogo.
6. **SMS1/SMS2:** preservar diferenciais de VDP, I/O, firmware, região e mapper; reabrir gaps somente com hipótese ou regressão nova. Zoom horizontal e demais UNKNOWNs permanecem sob seus contratos específicos.
7. **Z80 F2 / E7:** continuar cobertura ampliada; manter E8/ZEXDOC/ZEXALL bloqueados até fechamento dos pré-requisitos de E7.
8. **YM2413 V2:** manter integração nos perfis SMS admitidos e aprofundar validação de áudio; não aplicar FM a SG-1000 ou GG sem evidência/contrato.
9. **Performance e estabilidade:** medir workloads reais por sistema, perfil e SHA; não usar probes sintéticos como FPS de gameplay.

## Arquivo de checkpoints históricos

Os checkpoints datados abaixo preservam decisões, SHAs, resultados e planos anteriores. Não são tarefas abertas nem estado atual. Em caso de divergência, prevalecem as prioridades acima, OPERATIONAL_STATE_20261231.md, ADRs e contratos normativos.

## Contrato global de processamento de áudio — ADR-0014 / PR #2222

- Todo sistema/runtime do SUN V2 deve consumir o contrato compartilhado `sun-audio-policy::AudioProcessingMode`; não criar controles de áudio específicos por console.
- `Enabled` é o padrão. `Disabled` omite clocks de síntese, captura, DSP/resampling, PCM e endpoint/worker, preservando CPU, CHRONOS, barramento, I/O observável e vídeo.
- O modo é escolhido ao construir a sessão e permanece imutável durante sua execução; uma preferência alterada aplica-se à próxima sessão.
- PR #2222 está MERGED na main (`2143e66c4b01facf01ce5554409aa6d5c0d0c23f`); CI pós-merge #52601827224 = SUCCESS. Ver `docs/decisions/ADR-0014-global-audio-processing-policy.md`.

## Checkpoint operacional — 29/12/2026 (PR #2218 integrada; BASE direct executor em implementação)

- `main` confirmado após PR #2218: `dbc73d9d94cbdc762a8aa2037ff090617740d133`; PR #2218 MERGED por squash a partir do HEAD validado `4df59886caa77227675d6760962f47c11c7a482a`.
- CI da PR #2218: SUCCESS no HEAD exato. Rustfmt, Clippy workspace/Z80, testes workspace/Z80, SMS targeted, Release, A08-5, R3 exact-source, R4 adversarial, change-impact e higiene documental = PASS. A primeira execução teve Rustfmt e unused-import FAIL; ambas corrigidas no mesmo branch e revalidadas. Jobs condicionais SKIPPED não são PASS.
- CI pós-merge #2218: workflow #52517671740 foi iniciado no SHA `dbc73d9d94cbdc762a8aa2037ff090617740d133`; conclusão ainda PENDING nesta atualização.
- PR #2218 transferiu ED `IN r,(C)`/`OUT (C),r` e aliases 0x70/0x71 para `execute/ed.rs`, preparando estados tipados reais `IoRead`/`IoWrite`; WAIT, SAMPLE/COMMIT, receipts, snapshots e bus adapter permanecem no caminho existente.
- Próxima unidade em `feat/z80-base-register-direct-dispatch-01`: introduzir `execute::base::dispatch_m1_t4` com propriedade de despacho para JR/JR cc, LD r,r', INC/DEC r e ALU A,r. O módulo executa efeitos CPU-local e prepara o displacement read tipado para branches; operações com memória continuam no sequenciador/bus existente.
- Testes novos cobrem LD B,C, INC B, ADD A,C, preparação de JR NZ, rejeição de operandos memory e rejeição atômica de contexto M1 inválido. O fluxo normal chama o executor BASE; os blocos inline correspondentes foram removidos.
- F1 permanece IN PROGRESS: a fatia agora inclui BASE, CB, ED aritmético/NEG e ED register I/O. Ainda falta consolidar cursor/horizonte, demonstrar composição causal real com CHRONOS/Bus e fechar os critérios de aceite da Fase 1. Sem alegação de gameplay ou ganho de desempenho.
- E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2217 integrada; ED register I/O em implementação)

- `main` confirmado após PR #2217: `2525e3554a8669d9142e6827d0051c1788ea771c`; PR #2217 MERGED por squash a partir do HEAD validado `f78b01b82c9714192ae0e422e641bafe8b8a24e0`.
- CI da PR #2217: SUCCESS no HEAD exato. Rustfmt, Clippy workspace, testes workspace, Z80 direcionado, SMS, Release, A08-5, R3 exact-source, change-impact e documentação = PASS; R4 bus adversarial probes = SUCCESS. Jobs condicionais SKIPPED não são PASS. CI pós-merge ainda não foi publicado na última consulta.
- PR #2217 transferiu os oito aliases ED NEG para `execute/ed.rs`; a ALU existente calcula A/F e o executor publica o estado na fronteira já existente após M1. Sem T-state, transação ou clock adicional.
- Próxima unidade em `feat/z80-ed-io-register-direct-dispatch-01`: transferir ED `IN r,(C)` e `OUT (C),r`, incluindo aliases `IN (C)`/`OUT (C),0`, para o dispatcher ED especializado.
- O novo dispatcher valida o subopcode amostrado, contexto M1, PC e transaction IDs; captura o endereço BC e o dado de saída; prepara os estados tipados reais `IoRead`/`IoWrite`. A execução física/temporal da operação permanece nos ciclos I/O existentes, com WAIT, SAMPLE/COMMIT, receipt, snapshot e replay inalterados.
- Testes novos verificam as sete codificações de IN, sete de OUT, aliases 0x70/0x71, contexto Q/WZ/flags, endereço/dados e rejeição atômica de opcode/contexto inválidos. Testes integrados preexistentes cobrem doze T-states, WAIT automático/externo, SAMPLE/COMMIT, snapshots e retomada.
- HEAD candidato desta branch: validação pendente; F1 permanece IN PROGRESS. A fatia direta já inclui BASE, CB, ED aritmético/NEG e agora a preparação tipada de I/O; ainda falta fechar a cobertura mínima de cursor/horizonte e provar a composição com o caminho real CHRONOS/Bus no aceite F1.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2216 integrada; ED NEG em implementação)

- `main` confirmado: `9b3e152216456a7c0066a700d765703252ca00f3`; PR #2216 MERGED por squash a partir do HEAD validado `5c31a771e3daeb0517eaf3892a769211cdcea806`.
- CI pós-merge #52513069993: SUCCESS no SHA `9b3e152216456a7c0066a700d765703252ca00f3`. Windows workspace regression, Windows Release build, Rust quality/unit regression, SMS targeted regression, A08-5, R3 exact-source, documentation hygiene e change-impact = PASS. Jobs condicionais SKIPPED permanecem distintos de PASS.
- PR #2216 transferiu ED `ADC HL,rr`/`SBC HL,rr` para `execute/ed.rs`: dispatcher validado após M1 SAMPLE, cursor `InternalTState` retomável, commit HL/flags/WZ no T11; sete T-states e transações existentes preservados.
- Próxima unidade em `feat/z80-ed-neg-direct-dispatch-01`: transferir os oito aliases ED NEG (`44,4C,54,5C,64,6C,74,7C`) do bloco inline de `complete_m1_t4` para o executor ED. A operação permanece CPU-local, sem introduzir novo T-state nem alterar os dois M1s já existentes.
- O executor ED valida prefixo/fase/opcode/PC/identidade transacional, aplica a operação ALU e publica A/flags/PC/R na fronteira já existente. Testes novos cobrem todos os oito aliases × 256 valores de A, flags independentes, IFF preservados, fronteira, opcode fora da família e rejeição atômica de contexto inválido. Testes integrados existentes cobrem WAIT M1, R, snapshots e execução particionada.
- HEAD candidato desta branch: `489f6dda0862f8e197cf237bdfc5cea01bde19ea`; CI ainda PENDING. F1 permanece IN PROGRESS: cursor geral e integração de famílias/fluxo normal ainda não concluídos.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

## Checkpoint operacional — 29/12/2026 (PR #2215 integrada; unidade ED em implementação)

- `main` confirmado após PR #2215: `7eda7b39dfa6124de3d0d9ac33325f0b30508eb3`; PR #2215 MERGED por squash a partir do HEAD validado `93b3ac27be64f9347974a56ccbfc31f89fd75279`.
- CI pós-merge #52510928305: SUCCESS no merge SHA `7eda7b39dfa6124de3d0d9ac33325f0b30508eb3`. Windows Rust workspace regression, Windows Release build, SMS Z80 package, Linux A08-5, R3 exact-source, Rust quality/unit regression, documentation patch hygiene e change-impact = PASS. Jobs condicionais reportados SKIPPED não são contabilizados como PASS.
- Próxima unidade em `feat/z80-ed-adc-sbc-direct-dispatch-01`: transferir a família ED `ADC HL,rr`/`SBC HL,rr` (oito encodings) do bloco inline de `complete_m1_t4` para `execute/ed.rs`.
- O dispatcher recebe somente o subopcode ED já amostrado em M1 T4, valida prefixo/fase/identidade da transação e prepara a continuação `InternalTState`. O módulo `execute/ed.rs` também avança a continuação específica e realiza o commit de HL/flags/WZ exatamente em T11; `complete_internal_tstate` permanece a interface de concessão/consumo de T-state e delega esta família ao executor ED. WAIT do M1 e identidade das transações permanecem preservados; não há mudança temporal ou de barramento.
- Testes novos no módulo cobrem os oito encodings/pairs, cursor retomável com snapshot/restore, opcode fora da família sem mutação e rejeição atômica de identidade transacional divergente. O teste integrado preexistente percorre os sete T-states, compara vetores independentes, verifica publicação somente em T11 e restaura snapshots em todas as fases. Validação desta branch ainda PENDING.
- F1 permanece IN PROGRESS: esta é uma transferência real de responsabilidade de dispatch de família, não a conclusão do executor direto, do cursor geral, nem da migração do fluxo normal.
- Sem alegação de gameplay ou ganho de desempenho. E8/ZEXDOC/ZEXALL permanecem bloqueados até fechamento de E7 e pré-requisitos de ROM local; PR #2050 continua HOLD.

---

# Checkpoint operacional — 29/12/2026 (após PR #2214)

- Main confirmado: `6c7f3297009cb8345e7af2401fd5031366219e5e`; PR #2214 integrada por squash.
- PR #2214: dispatch BASE para `LD HL,(nn)` (0x2A) e `LD (nn),HL` (0x22), com captura do valor HL para store. CI no HEAD `059451685f07838bda2fb1aa89cd7726735a068b`: Rustfmt, Clippy, workspace tests, Z80 tests, SMS regression, Release, A08-5, R3, R4, hygiene e benchmark PASS. CI pós-merge: NOT RUN.
- PR #2215 em preparação: dispatch BASE da decisão de fluxo relativo `JR e` (0x18) e `JR cc,e` (0x20/0x28/0x30/0x38). O dispatcher classifica condição a partir do opcode e flags amostrados, sem mutação.
- O sequenciador permanece responsável pelo fetch do displacement, transação, WAIT, SAMPLE/COMMIT, PC/R, cálculo e commit no ciclo interno, fronteira e snapshot. A PR não altera timing nem reivindica fase física não documentada.
- F1 segue IN PROGRESS: ainda faltam executor direto real, cursor geral retomável, integração de famílias e equivalência diferencial ampla. Extrações de dispatch não são critério suficiente para concluir F1.
- Nenhum benchmark de protótipo é evidência de throughput do executor de produção ou gameplay.

---

## Checkpoint operacional — 29/12/2026

- Main confirmado após PR #2213: `ef09fafafc0ad68b0c02c1a6bd2a9bce9ee65c43`.
- PRs #2210–#2213 integradas; #2213 moveu `LD A,(nn)`/`LD (nn),A` para dispatch BASE. CI da PR PASS no HEAD `5c4aa26b10385cc67367857012cbbb4bff502edb`; CI pós-merge: NOT RUN.
- F1 permanece IN PROGRESS: dispatch BASE incremental não é o executor direto completo; cursor geral retomável e migração do fluxo normal ainda pendentes.
- Próxima fatia em implementação: dispatch CPU-local de `LD HL,(nn)` e `LD (nn),HL`, preservando no sequenciador os fetches, transações reais, WAIT, SAMPLE/COMMIT, PC/R, timestamps e snapshot.
- CI da PR #2213: workspace Rust, componentes SMS, Release e A08-5 PASS; R4 PASS; R3 e higiene documental SKIPPED por não aplicabilidade. Pós-merge NOT RUN.
- Nenhum ganho de desempenho, equivalência integral ou gameplay é declarado.

# SUN V2 — roadmap operacional

## Histórico do checkpoint anterior à integração das PRs #2212–#2213

O checkpoint que segue foi supersedido pelas integrações #2212 e #2213. O estado atual está registrado no checkpoint operacional no início deste arquivo.


**Atualizado:** 28/12/2026
**Main de referência:** `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`

## Sprint ativa — SUN-Z80-DIRECT-01 (28/12/2026)

O plano `SMS-FUNCTIONAL-01` foi substituído por `docs/sprints/Z80_DIRECT_EXECUTION_01_20261228.md`. A migração segue com executor direto no crate existente `crates/z80-core`, preservando CHRONOS, bus transactions, WAIT, SAMPLE/COMMIT, interrupções, snapshots e replay. Não criar outro crate Z80 de produção.

Main atual: `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`. PR #2199 e #2200 MERGED; CI pós-merge #52372057433 e #52376311951 SUCCESS nos SHAs resultantes. 512 probes DDCB/FDCB PASS no sequenciador atual.

F1 — primeira fatia PASS: lote interno CHRONOS/SMS/PSG integrado por PR #2199. A branch `feat/z80-cb-dispatch-module-02` extrai o dispatch CB para módulo especializado; não declara executor direto completo ou gameplay. F2: 512 probes DDCB/FDCB PASS no sequenciador atual; migração direta das sete famílias pendente.
---

**Atualizado:** 27/12/2026
**Main de referência:** `c6ad9a8278167fe0df247804b9468a4cfa3046cb` (PR #2164 e CI pós-merge #52159910663 SUCCESS)

## Estado Z80

PRs #2157 e #2158 MERGED; CI pós-merge #52146266748 SUCCESS. A matriz de prefixos tem 92/92 sequências VALIDATED e o inventário exige zero PENDING. Os sete espaços têm 1.792 linhas de opcode; BASE 252, CB 256, ED 78, DD/FD 252 cada, DDCB/FDCB 256 cada. ED mantém 178 reservados EXPECTED_UNSUPPORTED. As probes de workload DDCB/FDCB permanecem PENDING; não confundir encodings implementados com validação diferencial completa. E8 harness MERGED, execução ZEXDOC/ZEXALL NOT RUN até ROMs locais verificadas.

## Histórico de prioridade anterior — primeira sessão SMS1 NTSC Japan com PSG

PR #2159 MERGED: escritas PSG autorizadas do perfil SMS1 em `$40-$7F`. PR #2161 corrigiu readiness; PR #2162 conectou PAUSE dedicado à NMI; PR #2163 integrou teclado às portas `$DC/$DD`; PR #2164 conectou firmware catalogado validado ao boot, mantendo bypass explícito. CI pós-merge #52159910663 SUCCESS. A sessão ainda não foi demonstrada com gameplay real.

Sequência de produção:
1. Input configurável: PR #2165 implementa mapeamento persistente das seis ações do teclado P1, validação de duplicatas, transições pressionar/soltar e liberação na perda de foco. Estado: candidate em revisão/CI.
2. Gamepad real: auditar e integrar SDL3 ou solução compatível com hotplug, desconexão, direcional, botões e PAUSE→NMI. Não assumir SDL3 integrado; exigir gate próprio.
3. Áudio host: substituir o host WASAPI específico por CPAL 0.18.2 através de um adapter PcmSink com ring SPSC sem alocação/lock no callback; preservar DSP/resampler e CHRONOS.
4. VDP/IRQ: manter raster por fronteiras CHRONOS e INT já propagado; completar validação end-to-end. `$BF` status read e H/V counters permanecem bloqueados até contrato/evidência específicos.
5. Apresentação: garantir frame completo/atômico, RGBA, presenter Slint/WGPU e encerramento coordenado de worker/áudio.
6. Teste manual local com firmware/ROM autorizados; não versionar ROMs/BIOS. Só declarar sessão jogável após Z80, VDP, mapper, input, PSG e áudio reais funcionando juntos.

YM2413/FM não bloqueia a primeira sessão PSG. SG-1000 e outros sistemas somente após estabilizar SMS.

## Contratos inegociáveis

- Backend Rust contém toda a emulação; GUI apenas interface, input e apresentação.
- CHRONOS é a autoridade temporal única; execução serial e determinística.
- Sem JIT, frame skipping, timing hacks, floats no núcleo temporal ou clocks independentes.
- Perfil de software separado da identidade física; UNKNOWNs e BlockUnresolved preservados seletivamente.
- Snapshot composto atual é process-local; G5 PARTIAL/OPEN até completar snapshot/replay global.

## Fluxo Git e validação

Uma PR de produção por vez: confirmar main e PRs abertas, branch, implementação/testes discriminantes/documentação, CI no SHA exato, squash merge e CI pós-merge. Gates aplicáveis: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --all-targets --locked`; `cargo build --release --workspace --locked`; `git diff --check`. SKIPPED nunca é PASS.

## Restrições

PR #2050 HOLD. Não versionar ROMs/BIOS. Não executar ROMs comerciais antes da etapa manual autorizada. Não importar nem compilar a arquitetura `legacy/v1/`.


## SMS runtime operational telemetry — in progress (2026-12-29)

- [ ] Connect the existing `sun-performance` recorder to real SMS machine, runtime, audio-session and presenter boundaries.
- [ ] Publish NORMAL/PROFILE/DEEP summaries to console and the host operational log without file I/O in the emulation worker.
- [ ] Validate deterministic equivalence, actual subsystem counters/spans, bounded logging and profiling overhead on the exact PR SHA.
- [ ] Resume F1 using the measured runtime bottleneck; do not restart existing BASE/CB/ED executors.

Evidence remains incomplete until CI passes. The paired profiling-overhead workload is synthetic and is not a gameplay baseline. See `docs/performance/SMS_RUNTIME_OPERATIONAL_TELEMETRY_001.md`.
