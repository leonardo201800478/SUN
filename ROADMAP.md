## Estado documental vigente — 30/12/2026

**Fonte operacional canônica:** [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md).

**Índice e hierarquia documental:** [docs/PROJECT_DOCUMENTATION_INDEX.md](docs/PROJECT_DOCUMENTATION_INDEX.md).

- **Baseline de código do estado abaixo:** `08183570a31a9e1313272566b73561b952dc3096` (PR #2244); a PR documental #2245 foi integrada por squash em `7dbaad7584cf7f7b3f2c8df62e5d44e37abc04f0`.
- **Integração de plataforma SMS:** PR #2243 MERGED — opções de perfil SMS1/SMS2/região, boot por BIOS/BIOS-only, mappers e caminhos VDP 192/224/240. Auditoria de 30/12 encontrou contexto/modelo SMS1 hardcoded para todos os perfis; isolamento de I/O SMS2/regional e clock por perfil não estão validados. Zoom horizontal permanece bloqueado.
- **Áudio/DSP:** PR #2244 MERGED — otimizações do caminho PSG/DSP e controles de DSP na GUI. O processamento permanece downstream dos snapshots PSG confirmados por CHRONOS; não altera o tempo virtual.
- **Compatibilidade de software:** PR #2240 MERGED — probe de gameplay 2048-SMS aceito em CI e correções de compatibilidade SMS1. Isso não equivale a compatibilidade ampla de catálogo.
- **Z80:** F1 é uma fatia executável limitada concluída, não cobertura integral das sete spaces nem conclusão de E7/gameplay geral. F2 e cobertura ampliada permanecem trabalho separado.
- **YM2413/FM:** a PR #2134 continua Draft e não integrada; o core isolado não constitui suporte FM no runtime. Não declarar FM funcional até existir integração autorizada com CHRONOS, I/O, mixer e GUI.
- **Evidência:** distinguir FACT, OBSERVATION, HYPOTHESIS/INFERENCE e UNKNOWN. Checkpoints antigos abaixo são histórico e não substituem o estado canônico acima.

---

# Prioridades vigentes após as integrações de 30/12/2026

1. **Isolamento de perfil e clock:** corrigir o hardcode de ProfileIdentity/DeviceModelIdentity SMS1 em todos os perfis; provar que SMS2/Export/Brazil/PAL não herdam o registry SMS1. Definir evidência para a razão CHRONOS por perfil antes de afirmar clock regional correto.
2. **Z80 F2 / E7:** concluir cobertura ampliada e fechar os critérios de E7 antes de liberar E8, ZEXDOC ou ZEXALL. F1 está concluída somente na fatia delimitada pela PR #2223.
3. **YM2413 V2:** desenvolver o core independente no workspace, com vetores e benchmarks determinísticos. A integração no runtime exige contrato por perfil para clock/timestamp, portas, causalidade CHRONOS, composição PSG/FM, snapshot/replay e validação de saída. PR #2134 não é integração funcional.
4. **SMS gameplay:** executar e registrar testes representativos com ROMs locais autorizadas, perfis e mappers explícitos. O probe 2048-SMS é evidência pontual, não compatibilidade geral; Kenseiden e Road Rash precisam de reexecução no estado atual.
5. **VDP:** manter 315-5124/315-5246 separados; concluir diferenciais de máscaras/flags/sprites. Zoom horizontal permanece bloqueado (SMS1 UNKNOWN; SMS2 documentado, ainda não implementado no renderer). H/V live, raster IRQ e mid-scanline timing exigem contrato/evidência próprios.
6. **Performance:** medir workloads reais e perfis de gargalo no SHA atual. Não usar NOP/probes sintéticos como FPS de gameplay; otimizar somente gargalos medidos.
7. **Estabilização do SMS:** consolidar BIOS/mapper/GUI/áudio, determinismo e replay antes de ampliar para SG-1000.

## Arquivo de checkpoints históricos

Os checkpoints datados abaixo preservam decisões, SHAs, resultados e planos das sprints anteriores. Foram mantidos por proveniência, mas não são tarefas abertas nem estado atual. Em caso de divergência, prevalecem as prioridades acima, OPERATIONAL_STATE_20261230.md, ADRs e contratos normativos.

## Checkpoint operacional — 29/12/2026 (F1 Z80 direct execution — FECHADA)

- Main após PR #2223: `fba4e0168314bc166c3906cbb8aa64c28692a502`; PR #2223 integrada por squash.
- HEAD validado da PR: `e4abd6fe3f2dc0069b8bf693178b798b36042941`; CI #52603240359 SUCCESS. Change-impact, SMS targeted, workspace fmt/Clippy/testes, Release e A08-5 = PASS. Gates condicionais SKIPPED permanecem SKIPPED.
- F1 bounded first real instruction slice COMPLETE: batching interno com horizonte CHRONOS (#2199), dispatch BASE register/relative (#2219), I/O SMS real com snapshots/receipts (#2220), e INC B + leitura/escrita de RAM na composição SmsMachine/CHRONOS/Bus, com equivalência contínua/particionada e snapshot durante transações pendentes (#2223).
- Limite: F1 não significa cobertura total das sete spaces, E7 fechado, gameplay, frame apresentado, áudio físico ou ganho de desempenho. F2 e aceitação do produto SMS continuam separados.
- CHRONOS permanece autoridade temporal única; WAIT, SAMPLE/COMMIT, identidades de transação, receipts, snapshot e replay preservados. E8/ZEXDOC/ZEXALL seguem bloqueados até E7; PR #2050 permanece HOLD.

---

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
