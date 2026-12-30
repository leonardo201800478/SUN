> **SNAPSHOT HISTÓRICO — 29/12/2026.** O conteúdo abaixo registra o fechamento F1 e decisões vigentes naquele corte. Foi supersedido pelas integrações #2240, #2243 e #2244 e pelo checkpoint documental de 30/12. Use [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md) para o estado consolidado; não interpretar os estados PENDING antigos como atuais.

---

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

## Histórico do checkpoint anterior à integração das PRs #2212–#2213

O checkpoint que segue foi supersedido pelas integrações #2212 e #2213. O estado atual está registrado no checkpoint operacional no início deste arquivo.


# OPERATIONAL_STATE — 28/12/2026

## Main e evidência confirmada

- Main atual: `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`.
- PR #2199 MERGED em `ed8beb0e0900265663c3ddf2c7a06b402217dce6`; CI PR #52371119220 e pós-merge #52372057433 SUCCESS.
- PR #2200 MERGED em `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; CI PR #52375570342 e pós-merge #52376311951 SUCCESS; R4 adversarial #52375570373 SUCCESS.
- Main contém 512 workload probes DDCB/FDCB PASS e 92/92 prefix sequences VALIDATED.

## Estado Z80

- F1 — primeira fatia PASS; migração IN PROGRESS. O lote seguro de T-states internos com preview/commit CHRONOS e integração PSG foi integrado por PR #2199. Não substitui o sequenciador por executor direto completo.
- F2 — IN PROGRESS na validação do Z80 atual; migração do executor direto ainda NOT STARTED. DDCB/FDCB tem 512 probes de workload PASS no sequenciador atual; isso não equivale à migração das famílias para o executor novo.
- E7 CLOSED somente para `SMS1_NTSC_JAPAN`; E8/ZEXDOC/ZEXALL NOT RUN até pré-requisitos e ROMs locais verificadas por hash. Nenhuma ROM/BIOS foi usada nesta fatia.
- BASE 253 probes PASS, 2 PREFIX_PENDING (DD/FD), 1 ED prefix EXPECTED_UNSUPPORTED; CB 256; ED 78 implementados e 178 reserved/undefined fail-closed; DD/FD 253 cada; DDCB/FDCB 256 cada.

## Próxima unidade de produção

Branch ativa: `feat/z80-cb-dispatch-module-02`.

A unidade extrai o dispatch estático CB para `crates/z80-core/src/execute/cb.rs`, mantendo M1 SAMPLE como pré-condição, transações tipadas de memória, identidade dos transaction IDs, flags, PC/R e fronteira de instrução. O módulo não acessa CHRONOS, bus ou dispositivos diretamente; continua dentro do único `z80-core`.

## Aceites ainda ausentes

- Executor direto completo e cursor retomável para as sete famílias.
- Equivalência diferencial integral de instruções, bus, WAIT, IRQ/NMI, snapshots e replay no novo caminho.
- Integração real de CPU/memória/mapper/VDP/PSG em sessão SMS.
- Frame efetivamente apresentado, PCM renderizado e áudio físico audível.
- GUI WGPU/Vulkan validada em runtime de produção e gameplay reproduzível.

Jobs ROM/runtime e ferramentas condicionais dos workflows recentes foram SKIPPED; não são PASS. O benchmark #2197/#2199 permanece descartável e não prova desempenho do runtime integrado.


---

## Addendum — 2026-12-29: PR #2220 and operational telemetry candidate

- **PR #2220:** merged. Validated PR HEAD `c930f381dae35fb3786543c7e8a040e36ade9c5b`; CI run `52528177498` SUCCESS; post-merge CI `52528906243` SUCCESS.
- **New main SHA:** `6ee4ba22715082a571b620d2d5994557ece12536`.
- **F1:** the ED real-I/O cursor integration is preserved. Do not restart Z80 BASE/CB/ED or create a second cursor.
- **Telemetry candidate:** branch `feat/runtime-telemetry-observability-01`; implementation and docs are being assembled. It is not merged and no validation gate is PASS until run on its exact HEAD.
- **Architecture:** `sun-performance` is reused and connected to machine/runtime/audio/presenter paths. `sun-observability` remains the RAM-only diagnostic ring. Host operational summaries use a bounded writer thread; machine/CHRONOS/hardware paths do no file I/O (ADR-0013).
- **Performance evidence:** no gameplay baseline or 10x claim is made. Synthetic profiling benchmarks are excluded from this telemetry PR; performance measurement is deferred to local commercial-ROM gameplay.
- **Next:** finish the telemetry candidate, run all applicable workspace gates on its exact SHA, merge only after PASS, then continue F1 from the existing state using measured bottlenecks.
