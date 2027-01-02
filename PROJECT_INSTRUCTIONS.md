## Regra arquitetural normativa — ADR-0015 (02/01/2027)

A hierarquia do SUN é: (1) Universal Core, (2) componentes de hardware reutilizáveis por identidade de chip, (3) implementações de sistemas, (4) modelos/revisões/perfis e (5) Host/Presentation. O SMS não é camada-base dos outros sistemas.

- Universal Core não depende de crates de console.
- SG-1000, Game Gear e futuros sistemas não podem depender de runtime/machine SMS.
- Contratos universais de frame, input, áudio, lifecycle, snapshots, replay, transporte, buffer recycling, rewind, fast-forward e run-ahead não podem usar tipos com prefixo SMS.
- Componentes de hardware compartilhados são nomeados pela identidade do chip (ex.: SN76489), não pelo primeiro console integrado.
- VDP SMS e TMS9918A permanecem dispositivos distintos.
- Modelos/revisões físicas, região/configuração e perfis de compatibilidade de software são identidades separadas.
- O início do Mega Drive fica bloqueado até os critérios de aceite do ADR-0015 estarem PASS.
- Consulte [ADR-0015](docs/decisions/ADR-0015-universal-system-model-host-hierarchy.md) e [SYSTEM_HIERARCHY.md](docs/architecture/SYSTEM_HIERARCHY.md).

## Estado documental vigente — 31/12/2026

**Fonte operacional canônica:** [OPERATIONAL_STATE_20261231.md](OPERATIONAL_STATE_20261231.md).
**Índice documental:** [docs/PROJECT_DOCUMENTATION_INDEX.md](docs/PROJECT_DOCUMENTATION_INDEX.md).
**Baseline:** `8e50c392ed78e49b7ceae006bdf6014259a6f0aa` (main após PR #2263; inclui #2257 SG-1000, #2259 Game Gear, #2260 Observabilidade e #2263 Light Phaser/DualSense).

- **Plataformas integradas:** SG-1000 com máquina dedicada; SMS1/SMS2 e perfis regionais; Samsung Gam*Boy documentado como variante coreana da família SMS.
- **Mappers coreanos:** Korean mapper convencional, famílias MSX/Zemina/Nemesis/Janggun e 11 variantes de Korean multi-cartridge. Não confundir classificação CRC32 de software com identidade física da placa.
- **Game Gear:** máquina dedicada `sun-gg-machine` integrada pela PR #2259; contratos próprios de LCD/VDP 160×144, CRAM 12-bit, I/O, BIOS opcional, áudio PSG estéreo, PAR, runtime e snapshots. Compatibilidade continua dependente de jogo/perfil.
- **Periféricos SMS:** SegaScope 3-D e Light Phaser com leitura óptica sincronizada ao raster; PR #2263 refinou pulso TH por scanline, calibração X/Y, alcance do giroscópio, mira e acionamento do gatilho. DualSense R2 oferece modos adaptativos Weapon/Continuous/Vibration/Bow e resistência configurável de 1 a 8.
- **Áudio:** opções de som e DSP variam por máquina; PSG SN76489 nas plataformas compatíveis; YM2413 somente nos perfis SMS que o admitem, conforme contrato.
- **Observabilidade:** crate `sun-observability` integrada pela PR #2260; níveis `full`, `basic` (padrão) e `zero` (somente panic), retenção RAM-first, worker assíncrono, persistência ao encerrar e painel Diagnósticos.
- **Desktop:** menus/configurações adaptados a cada máquina; shaders e backends OpenGL/Vulkan/Direct3D 12, com verificação de disponibilidade da API antes da inicialização.
- **HUD:** FPS e informações de conquistas RetroAchievements. O SUN bloqueia Save State, avanço rápido e rewind em Hardcore; bloquear fast-forward é uma política local mais restritiva que a regra oficial. O User-Agent ainda precisa ser reconhecido por RAdmin, e a aprovação Hardcore é uma etapa separada.
- **Z80/CHRONOS:** manter os gates e limitações de cobertura documentados; F1 limitada não equivale à cobertura total do Z80.
- **Compatibilidade:** distinguir runtime integrado, testes automatizados, observação manual e validação de gameplay por ROM/perfil.
- **Histórico:** os checkpoints abaixo preservam proveniência; não os utilizar como status atual quando divergirem do estado operacional de 31/12.

---

## Arquivo de checkpoints históricos

As seções operacionais datadas abaixo são registros imutáveis de estados anteriores, SHAs e validações. Não substituem as instruções permanentes nem o checkpoint corrente OPERATIONAL_STATE_20261231.md.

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

## Sprint ativa — SUN-Z80-DIRECT-01 (28/12/2026)

# Checkpoint de execução — 29/12/2026

Main após PR #2213: `ef09fafafc0ad68b0c02c1a6bd2a9bce9ee65c43`. PRs #2210–#2213 MERGED; F1 permanece IN PROGRESS e não há executor direto completo. CI pós-merge #2213: NOT RUN. O checkpoint operacional mais recente e a evidência detalhada estão em `README.md`, `ROADMAP.md`, `OPERATIONAL_STATE_20261228.md` e `docs/sprints/Z80_DIRECT_EXECUTION_01_20261228.md`.


O plano `SMS-FUNCTIONAL-01` foi substituído por `docs/sprints/Z80_DIRECT_EXECUTION_01_20261228.md`. A migração segue com executor direto no crate existente `crates/z80-core`, preservando CHRONOS, bus transactions, WAIT, SAMPLE/COMMIT, interrupções, snapshots e replay. Não criar outro crate Z80 de produção.

Main confirmado em 29/12/2026: `9cad212c46c792363849ab022062d470ec936131`. PR #2210 e #2211 MERGED. CI pós-merge de #2211: NOT RUN; não promover como PASS. F1 continua em migração incremental; F2 tem 512 probes DDCB/FDCB PASS no sequenciador atual.

F1 — primeira fatia PASS: lote interno CHRONOS/SMS/PSG integrado por PR #2199. A branch `feat/z80-cb-dispatch-module-02` inicia a extração estática da família CB; não é executor direto completo nem gameplay. F2: 512 probes DDCB/FDCB PASS no sequenciador atual; port das sete famílias ao executor direto ainda pendente.
> **Checkpoint histórico anterior à sprint SUN-Z80-DIRECT-01 — 28/12/2026:** `main` = `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38`; PR #2189 e #2188 MERGED; CI pós-merge #52200797797 e #52202102786 SUCCESS nos SHAs exatos. Paridade V1 PSG-only `$F0-$F2` sem YM2413 integrada; SRAM e ROM-write continuam fail-closed. Sprint anterior: recuperação V1→V2 (substituída pela SUN-Z80-DIRECT-01). Classificador de mapper software V1 em implementação: Sega Standard admitido; Codemasters e Sega Extended detectados, mas rejeitados antes da composição da sessão. A classificação da ROM não infere identidade física.
>
> **Limites atuais:** gameplay ainda NÃO VALIDATED; G1 DEFERRED, G2 PARTIAL/OPEN, G3 IN PROGRESS, G4–G7 NOT RUN. CHRONOS é autoridade temporal única; execução serial; GUI não avança ciclos. Preservar UNKNOWNs/BlockUnresolved; sem JIT, frame skipping, timing hacks, ROM/BIOS versionadas ou arquitetura V1 compilada. Validar sempre no SHA exato; SKIPPED nunca é PASS.
>
> **Estado operacional anterior — 27/12/2026 (histórico):** `main` = `c6ad9a8278167fe0df247804b9468a4cfa3046cb`; PR #2164 MERGED; CI pós-merge #52159910663 SUCCESS no SHA exato. PR #2163 conectou teclado ao Z80 por `$DC/$DD`; PR #2164 conectou firmware catalogado validado ao boot SMS1 NTSC Japão, com bypass somente explícito. A matriz de prefixos tem 92/92 sequências VALIDATED; sete espaços Z80 × 256 encodings: BASE 252, CB 256, ED 78, DD/FD 252 cada, DDCB/FDCB 256 cada. ED: 178 undefined/reserved EXPECTED_UNSUPPORTED. DDCB/FDCB ainda têm 512 workload probes PENDING; E8 harness ZEXDOC/ZEXALL IMPLEMENTED/MERGED, execução NOT RUN até ROMs locais v0.21 e SHA-1 confirmado. E7 CLOSED somente para `SMS1_NTSC_JAPAN`; isso não declara conformance integral nem gameplay.
>
> **Runtime SMS:** firmware selecionado é revalidado por tamanho/SHA-256 no worker e no Reset; identidade física permanece UNKNOWN e boot evidence não verificada não é promovida. PR #2165 implementa remapeamento persistente das seis ações de teclado P1, com prevenção de duplicatas e liberação de teclas. Gamepad/hotplug e CPAL 0.18.2 ainda pendentes. VDP INT é propagado no despacho de scanline; status `$BF` e H/V counters permanecem fail-closed. G5 permanece PARTIAL/OPEN.
>
> **Limites e processo:** `IMPLEMENTED != VALIDATED != MERGED`. CHRONOS é a autoridade temporal única, execução serial; backend Rust contém toda a emulação. GUI não avança ciclos. Preservar UNKNOWNs/BlockUnresolved; sem JIT, frame skipping, timing hacks, ROM/BIOS versionadas ou arquitetura V1 compilada. Uma PR de produção por vez, CI no SHA exato, SKIPPED nunca é PASS. Registros abaixo são histórico arquivado e não substituem o estado operacional acima.
>
> ---
>

> **Operational checkpoint — 27/12/2026:** main = 371e07648a7888c4db63013f4f315a9b6adb33a4; PR #2152 merged; post-merge CI #52064238127 SUCCESS.
> **Active candidate:** feat/sms-machine-composite-snapshot-v1-20261227 implements SmsMachineSnapshotV1 and SmsRuntimeSnapshotV1. Status: IMPLEMENTED candidate; VALIDATED PENDING; MERGED PENDING. Candidate CI has not run yet.
> **Snapshot boundaries:** process-local/in-memory only; no disk codec, global CHRONOS deadline/watermark ledger, external replay/input queues, CPAL/audio queues, WGPU/Slint or OS state. The candidate has 10 machine and 5 runtime snapshot tests, including pending WAIT sample/cursor, I/O read/write authorization, mapper reauthorization and atomic rejection. CI #52093576114 passed on code/test HEAD `085e44e103294d860b9a589883d382731c0bc34a`. PR #2153 is now ready for review; full fmt/Clippy/release gates must run on the updated HEAD. This is not a complete R1/G5 replay snapshot.
> **Contracts:** [SMS Machine Snapshot v1](docs/sms/SMS_MACHINE_SNAPSHOT_V1.md), [SMS Runtime Snapshot v1](docs/sms/SMS_RUNTIME_SNAPSHOT_V1.md), [Operational State 28/12](OPERATIONAL_STATE_20261228.md).
>
---

> **Checkpoint operacional — 27/12/2026:** `main` = `afc763499af639ee0b6d4b0f4bf9fad7e996f6d3`; PR #2151 (DD/FD index classifiers) MERGED; CI pós-merge #52061086717 SUCCESS no SHA exato.
> **Z80:** E7 CLOSED para `SMS1_NTSC_JAPAN`; RESET V2 e modularizações BASE/CB/ED/DD/FD integradas. Próximos marcos: snapshot composto Z80/SMS (Z80-08A), reconciliação dos sete espaços, E8/ZEXDOC/ZEXALL e BUSREQ/BUSACK conforme dependências.
> **Produção atual:** PR #2152 — snapshot/restore versionado de `SmsMemory`. HEAD `789f9b2c56479cb3d6222d95183cbcccc74174b1` validado por workflow #52063506289 SUCCESS; workspace Windows fmt/Clippy/testes, Release, testes SMS direcionados, A08-5, R3 exact-source e higiene documental PASS. Squash merge pendente.
> **Sequência SMS:** integrar SmsMemory snapshot → snapshot composto Z80/SMS → desbloqueio seletivo do runtime autorizado → controles/teclado → firmware validado → consolidação GUI/runtime e sessão executável.
> **Restrições:** #2050 HOLD; #2134 YM2413 fora do caminho crítico; sem ROM/BIOS versionadas ou execução manual antes do marco autorizado. CHRONOS permanece autoridade temporal única; UNKNOWNs e `BlockUnresolved` preservados.
> Estado detalhado: [OPERATIONAL_STATE_20261226.md](OPERATIONAL_STATE_20261226.md).
>
> ---
>



> **PR #2051:** teste sintético de integração `SmsRuntime → CHRONOS → VDP raster dispatch → RGB8 → frame assembler`, cobrindo as 192 linhas ativas. Não altera código de produção, não define duração física de scanline, não cobre VBlank autônomo e não demonstra boot ou gameplay.
>
> **Validação pós-merge:** change-impact, Windows Rust workspace (fmt, Clippy e testes), Linux A08-5, Windows Release (fmt, Clippy, testes e build) e Rust quality/unit regression = PASS. Jobs condicionais SKIPPED não foram contados como PASS.
>
> **Limites/gates:** CHRONOS permanece autoridade temporal única; execução serial; GUI não emula nem controla ciclos. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. E7 permanece aberto; E8 não começa antes de E7. Mapper, production I/O, IRQ, raster clock autônomo, PCM, boot completo e gameplay continuam bloqueados/não validados. Preservar `BlockUnresolved` e UNKNOWNs; ROM/BIOS nunca versionadas.
>
> ---
>

> **BUS-A08 A08-6 — integrado — 20/12/2026:** PR #1907 MERGED por squash no SHA `87151b528b5c1d4e366e75a8755384535a832557`; HEAD final validado `1005c50f0b2b30c1557871e49ca6c54cad05fab4`. CI da PR #15330 / run `50640644532` e CI pós-merge #15331 / run `50640814898` SUCCESS nos SHAs exatos. Windows x64 fmt, Clippy `-D warnings`, testes workspace e Release; Linux A08-5 canonical byte/digest; V2 change-impact, documentação, R3 exact-source e quality aggregate = PASS. Jobs condicionais SKIPPED não foram contados como PASS.
>
> **Implementação:** A08-1..A08-6 estão integrados. A08-6 adiciona `WatermarkLedger` serial, monotônico e atômico; exige `VerifiedAdmissionProfile` com profile/timeline/conjunto exato de participantes compatíveis com o candidate; reexecuta o preflight A08-4, recalcula o digest A08-5 e emite o `VerifiedWatermark` existente somente após validação. 14 testes sintéticos cobrem publicação, bloqueios, idempotência, refresh, regressão, precedência e mismatches.
>
> **Limites:** issuer de closures e registry de admission de produção continuam vazios. Nenhum W de produção é publicado/consumido; `VerifiedWatermark` não autoriza dispositivos. Não há dispatcher global, integração SMS, snapshot/replay composto ou fechamento BUS-A06/G5. A08-7 permanece DEFERRED até o contrato BUS-A06/G5 ser demonstrado. Falhas preservam o estado anterior; `BlockUnresolved` e UNKNOWNs permanecem.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS, sem runtime SMS completo; G4–G7 NOT RUN. Nenhum gate foi promovido.
>
> **Clock evidence (20/12):** VDP input/Z80 nominal 3:1 é FACT somente no perfil/revisão do service manual; VDP pixel/Z80 3:2, 342 pixels/linha e 228 Z80 T-states/linha são OBSERVATION de medição publicada. PSG input/Z80 1:1 e divisor interno /16 são OBSERVATION/documented model. O código atual avança PSG por input clock a cada T-state concedido, mas não avança VDP. Fase, epoch, reset e clock específico da placa MK-2000 permanecem UNKNOWN.
>
> **VDP VCounter (PR #1910):** função pura `v_counter_value_for_scanline` integrada para NTSC 192/224 e PAL 192/224/240, com índice de linha explícito. NTSC 240 é rejeitado; PAL-M não é representado. Não é live port read, não armazena scanline e não avança raster.
>
> **Próxima seleção NOT SELECTED:** não habilitar VDP raster clock nem assumir fase inicial até haver evidência específica de profile para phase/epoch/reset e ordenação causal. A08-7 permanece DEFERRED até BUS-A06/G5. SMS antes de SG-1000; ROM/BIOS nunca versionadas.
>
---

> **ESTADO OPERACIONAL VIGENTE — 20/12/2026:** baseline de código integrado pela PR #1898 = `46320d7b106accf15fd7f473ea8d6eac4d09d730`.
>
> **PR #1897 — reconciliação documental:** MERGED por squash no SHA `6a9f1151ceaa30b0f3a45187a85fbd47a38ccdc8`; CI pós-merge #15253 / run `50584688299` SUCCESS no merge SHA.
>
> **PR #1898 — Z80-T1:** MERGED por squash no merge SHA `46320d7b106accf15fd7f473ea8d6eac4d09d730`; HEAD final revisado `fe376465d254187fd12ce747f4c679512e06dc25`. CI pré-merge #15256 / run `50585129905` SUCCESS; R4 bus adversarial probes #300 / run `50585129897` SUCCESS; CI pós-merge #15257 / run `50585281383` SUCCESS no merge SHA exato. Checks aplicáveis PASS; jobs condicionais SKIPPED não foram contados como PASS.
>
> **PR #1899 — reconciliação final dos cabeçalhos operacionais:** MERGED por squash no SHA `79df4b2811dac77ab87744ab68b69e3617cfa53e`; CI pós-merge #15260 / run `50585757792` SUCCESS no merge SHA. Alteração exclusivamente documental.
>
> > **PR #1901 — avanço digital PSG/CHRONOS — MERGED:** squash merge SHA `5d2d117a0ad731d398630fc547b7587e92e61b3e`; PR HEAD `22ccd7c46eae11f0fc60e2e9ccd22f8f07c966da`. CI pré-merge #50629725074 e pós-merge #50629978561 SUCCESS nos SHAs exatos: fmt, Clippy `-D warnings`, 481 testes, Release, Linux A08-5, change-impact, docs, R3 e quality aggregate PASS. PSG tem avanço digital parcial por ciclos Z80 efetivamente transcorridos; fase inicial explícita. VDP, I/O de produção, PCM, frame e gameplay continuam não habilitados. Nenhum gate promovido.
>
> **PR #1903 — SMS1 Mode 4 background scanline renderer — MERGED:** PR HEAD `f04afec5bed5992e5c6b04fb9a9aab42438217de`; squash merge SHA `a80212e7540c6bcd86ee596c33898b92b3590d3a`. CI pré-merge #50632526431 SUCCESS no HEAD exato; CI pós-merge #50632787558 SUCCESS no merge SHA exato. fmt, Clippy `-D warnings`, 495 testes workspace, Release, Linux A08-5, V2 change-impact, `git diff --check`, higiene documental, R3 exact-source e quality aggregate PASS. 14 novos testes VDP. O renderer produz pixels de background Mode 4 em scanlines SMS1 de 192 linhas, com palette indices, prioridade e backdrop; VScroll latched é entrada explícita. Não implementa sprites, timing raster, writes mid-scanline, frame ou RGB. Nenhum gate promovido.
>
> **PR #1904 — SMS1 Mode 4 sprite scanline renderer — MERGED:** PR HEAD `d9c127186a41f698b3433429c4c17f8c4017fa09`; squash merge SHA `4f3ef234c05038fcb9df8c52fe6295b6f4e27a06`. CI pré-merge #15305 / run `50636803215` e CI pós-merge #15306 / run `50637002665` SUCCESS nos SHAs exatos. fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. Adiciona renderer puro de sprites e compositor background/sprites SMS1 Mode 4/192 linhas, com 16 testes sintéticos. Não avança clocks nem modifica status/snapshot; raster timing, H/V counters, writes mid-scanline, frame, RGB e gameplay continuam fora de escopo. Nenhum gate promovido.
>
> **Z80-T1 — integração do caminho de dados absoluto:** `LD (nn),HL` (0x22), `LD HL,(nn)` (0x2A), `LD A,(nn)` (0x3A) e `LD (nn),A` (0x32) já existiam no `z80-core`; a PR não duplicou decoder nem alterou semântica. Os testes novos percorrem esses caminhos por `SmsMachine`/CHRONOS com alvos C000–C002 na RAM de sistema habilitada, validam ordem little-endian, estado CPU/memória, WAIT/identidade da transação e snapshots CPU-local. O fixture agregado soma 68 T-states sintéticos em clock 1:1; isso é OBSERVATION de software, não timing físico, perfil de clock, compatibilidade de jogos ou gameplay. Não existe snapshot/replay composto da máquina.
>
> **Limites preservados:** CHRONOS continua autoridade temporal única e execução serial. Production `IoRead`/`IoWrite` permanecem `BlockUnresolved`; registries BUS-A07 vazios; nove dimensões de identidade obrigatórias. VDP possui renderers puros de background e sprites SMS1 Mode 4/192 linhas, com compositor por scanline e sem avanço de clocks; PSG avança digitalmente apenas pelo driver parcial explícito `run_sms_until`/`step_sms_tstate`, sem I/O de produção. `run_cpu_until` e `step_tstate` permanecem CPU-only. Mapper, IRQ runtime, frame/PCM e gameplay não estão habilitados. SG-1000 somente após estabilização SMS. ROM/BIOS nunca versionadas.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS, ainda sem runtime SMS executável; G4–G7 NOT RUN. Nenhuma das PRs #1897–#1904 promoveu gate.
>
> **Próxima seleção Z80:** NOT SELECTED. SWL-10 fecha apenas a integração dos quatro caminhos absolutos existentes. A matriz não fornece demanda real de software; não selecionar outra família/instrução até existir workload permitido/trace aceito e contrato completo. Critérios na seção 6 de [SMS Z80 synthetic workload matrix](docs/z80/SMS_Z80_SYNTHETIC_WORKLOAD_MATRIX_20261219.md).
>
> Estado operacional vigente: [OPERATIONAL_STATE_20261226.md](OPERATIONAL_STATE_20261226.md).

> **REGISTRO HISTÓRICO — PRs #1894, #1895 e #1896 / estado SMS — 20/12/2026:** baseline confirmado em `main` no merge SHA `2c544e2eecf97970b307315bdfff850996fd568f`. PR #1894 (contrato temporal de primeira escrita VDP) foi integrada no merge SHA `f8f234825ee8413ce932ffcbd9a26feb90123ec2`; CI pós-merge run `50560305146` SUCCESS nesse SHA. PR #1895 (paridade dos drivers SWL-08) foi integrada no merge SHA `f4d76185c7ffd4dd5e5fdcb66ea9b98de0a11010`; CI pós-merge run `50571812999` SUCCESS nesse SHA. PR #1896 (continuação de WAIT em PUSH/POP, SWL-06) foi integrada no merge SHA `2c544e2eecf97970b307315bdfff850996fd568f`; CI da PR run `50580612435` SUCCESS no HEAD validado `d9bb4ad817566bac7e2d5029d5448fad72efc002`, e CI pós-merge run `50580958879` SUCCESS no merge SHA `2c544e2eecf97970b307315bdfff850996fd568f`. Checks aplicáveis PASS; jobs SKIPPED não foram contabilizados como PASS.
>
> **Cobertura adicionada:** SWL-08 compara `step_instruction`, `run_cpu_until` one-shot e execução particionada sob fixture sintética 1:1, incluindo retenção/consumo de WAIT sample. SWL-06 cobre WAIT na escrita alta de PUSH BC e leitura alta de POP DE, identidade estável da transação, SP durante WAIT, RAM/registradores finais e estado terminal do adapter. São testes sintéticos de integração CPU/CHRONOS/memória autorizada; não estabelecem timing físico nem compatibilidade de jogos.
>
> **Contrato temporal VDP:** o contrato da PR #1894 exige avanço raster pelo tempo virtual de CHRONOS, independente de CPU, renderização, Pause/NMI e callbacks da GUI; exige fronteiras observáveis e snapshots locais incluindo deadlines/callbacks/generation desde a primeira implementação. A PR não implementou clocks VDP nem runtime. A fronteira física de reload/phase/HPos permanece UNKNOWN; HPos 12 de MAME é somente probe de comparação, não verdade de hardware.
>
> **Limites e gates preservados:** `SmsMachine::run_cpu_until` continua limitado ao Z80/CHRONOS e à memória autorizada. Não há avanço integrado dos clocks VDP/PSG, frame/PCM, decoder/I/O de produção, mapper, IRQ runtime ou gameplay. Production `IoRead`/`IoWrite` permanecem `BlockUnresolved`; registries BUS-A07 vazios. Não existe snapshot/replay composto da máquina. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhum gate foi promovido. Não iniciar clocks VDP/PSG ou selecionar nova família Z80 sem workload/contrato e evidência aceita. Preservar UNKNOWNs, execução serial, CHRONOS como autoridade temporal e SG-1000 posterior à estabilização SMS. ROM/BIOS não versionadas.
>
---

> **PÓS-MERGE — PR #1882 / execução CPU SMS — 19/12/2026:** PR #1882 foi MERGED por squash na `main` pelo SHA `0e0482bb79ddb36ddd1ccd1f0674213abccc7e6e`; HEAD da PR revisado/validado `41ab6c08194dd6e2cd0647a09d5f66195e58a20e`. CI pré-merge #15192 (run `50517435604`) e CI pós-merge #15193 (run `50519043428`) SUCCESS nos SHAs exatos. Windows Rust workspace (fmt, Clippy, testes SUN V2 e Release), Linux A08-5, R3 exact-source, documentação/diff hygiene, change-impact e quality aggregate = PASS. Jobs SKIPPED não foram contados como PASS. PRs #1880 e #1881 foram encerradas sem merge como superseded pela #1882.
>
> **Capacidade integrada:** `SmsMachine::run_cpu_until` e `SmsMachine::step_instruction` compartilham a mesma continuação de instrução e `pending_wait_sample`; WAIT só é consumido após `TStateCompleted`. Execução limitada por CHRONOS/AdvanceConstraints, com retenção ao parar por horizonte/boundary/endpoint. O caminho permanece CPU + CHRONOS + memória já autorizada.
>
> **Limites e gates:** esta entrega NÃO fecha G3. Não avança clocks VDP/PSG, não implementa frame/PCM, decoder/I/O de produção, mapper, IRQ runtime ou gameplay. Production `IoRead`/`IoWrite` continuam `BlockUnresolved`; registries BUS-A07 permanecem vazios. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. SG-1000 continua posterior à estabilização SMS. Nenhum gate foi promovido.
>
> **Próxima fronteira bloqueada por evidência:** não integrar clocks VDP/PSG nem criar `SMS-TIME-001` com ratio/fase presumidos. A auditoria vigente exige perfil-alvo e evidência aceita de frequência/tolerância, razão, fase/epoch e semântica de reset antes de alterar clocks. O dossiê MK-2000 registra zero dos nove campos de identidade aceitos para uma unidade física; silicon revision, clock profile e active BIOS state permanecem UNKNOWN. Também não selecionar outra família Z80 sem workload e contrato documentados. Manter UNKNOWNs e `BlockUnresolved` intactos.
>
> **VDP SMS1 — estado pós-PR #1876 — 19/12/2026:** PR #1876 MERGED no merge SHA `cdfb5d8a20a9f0909ea9395ef54a878f5d925512`; código validado no HEAD `1bfa6de05d2bc233236f0b90696acd404f170db5`. `SmsVdpSnapshotV1` v1 captura todos os campos mutáveis do core VDP local e `restore` valida versão/endereço/código antes de qualquer mutação. CI da PR #50494024431 SUCCESS no HEAD exato: Windows Rust workspace (fmt, Clippy, testes e Release), Linux A08-5, classificação, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. CI pós-merge #50494163783 SUCCESS no merge SHA `cdfb5d8a20a9f0909ea9395ef54a878f5d925512`: change-impact, Windows Rust workspace, Linux A08-5, R3 exact-source, documentation hygiene e quality aggregate PASS; jobs SKIPPED não foram contados como PASS.
>
> **Limite do snapshot VDP:** é um objeto tipado in-memory e device-local. Não é codec serializado, snapshot composto da máquina, ledger de efeitos, rollback externo ou prova de replay exactly-once. VDP-SNAP01 diferencial externo e replay composto máquina/barramento permanecem NOT IMPLEMENTED. Nenhum gate foi promovido; VDP I/O, commit edge 315-5124, clocks, renderer, H/V counters e gameplay continuam fora desta alteração.
>
> **REGISTRO HISTÓRICO — estado pós-PR #1874 (supersedido pela atualização operacional acima):** baseline de `main` antes desta PR = `5c9925c4dc07fc7aff61e04c4e9ed9df3e2ff62e`. PR #1873 (enforcement das nove dimensões) e PR #1874 (reconciliação documental) estão MERGED. PR #1802 permanece rejeitada. Nove dimensões obrigatórias; registries de produção vazios; production `IoRead`/`IoWrite` continuam `BlockUnresolved`; nenhum gate foi promovido.
>
> **Z80 — estado de código confirmado no HEAD atual:** `DJNZ e` (opcode `0x10`) já está implementado pela PR #1860 e integrado ao stepper SMS/CHRONOS pela PR #1862. Semântica documentada: decremento wrapping de B em ambos os caminhos, flags preservadas, 8T não tomado e 13T tomado; M1=5T, M2=3T e M3=5T quando tomado. B e PC sequencial são commitados no boundary modelado M2 T1; essa escolha é OBSERVATION/model convention, não edge física universal. WAIT, snapshot/restore, wraparound e testes de integração estão cobertos. PR #1860 CI #50442753726 + R4 #50442753186 PASS; PR #1862 CI #50443761630 e pós-merge #50443937277 PASS. PR #1861 reconciliou a documentação, com CI #50443181560 e pós-merge #50443301280 PASS. Jobs SKIPPED não são PASS.
>
> **Cobertura Z80 atual:** main contém E3A2, E4A e E4B; DD/FD têm 204 encodings implementados por espaço, 3 parciais e 49 faltantes. PR #2128 E4B está MERGED no SHA `fe126f0f689b3f04e34086ba94b652130013e0ef`. E4C é o lote atual: 4 encodings INC/DEC indexados, snapshot candidato v39, VALIDATED=PENDING e MERGED=PENDING. A matriz por opcode e a rastreabilidade V1→V2 são as fontes de verdade; manter CHRONOS como autoridade temporal e UNKNOWNs preservados.
>
> **Continuidade imediata:** revisar o próximo incremento a partir de workload/contrato existente e das pendências reais da fatia vertical SMS. Não habilitar I/O, decoder, clocks VDP/PSG, mapper ou gameplay por inferência; CHRONOS permanece autoridade temporal, execução serial, UNKNOWNs e `BlockUnresolved` preservados. SG-1000 somente após SMS estabilizado. Nunca versionar ROM/BIOS.
>
> **PÓS-MERGE PR #1873 — 19/12/2026:** PR #1873 foi MERGED em 2026-12-19 (merge SHA 86d8fefff64979d67f83c1456139c4ffd5b1380d; HEAD integrado 76178320786eb4985359749ab7ab9cf8eb736fae). A decisão vigente rejeita a máscara de sete dimensões da PR #1802; as nove dimensões permanecem obrigatórias. Checks aplicáveis da PR passaram no HEAD final; jobs SKIPPED permaneceram não aplicáveis e não foram contados como PASS. main foi confirmado no merge SHA. Nenhum gate foi promovido.
>
> **SMS hardware evidence status — 2026-12-19:** revision-level research for Japanese MK-2000 / M4J MAIN / 837-6418 is consolidated in `docs/sms/SMS_MK2000_NINE_FIELD_EVIDENCE_DOSSIER_20261219.md`. Public catalogs corroborate the candidate board composition, but zero of nine identity fields are accepted for a concrete physical unit. Silicon revision and unit-specific clock profile remain UNKNOWN; active BIOS state is unverified. Documentary research is complete; physical evidence acquisition and admission remain BLOCKED. Do not infer unit identity, clock/phase, or BIOS active state. Nine dimensions remain mandatory; production registries stay empty and production I/O remains `BlockUnresolved`.
>
> **DECISÃO BUS-A07/N02 — 19/12/2026:** o responsável REJEITOU a máscara de sete dimensões da PR #1802. As nove dimensões de `SmsHardwareProfileIdentity` permanecem obrigatórias para N02: board part, board revision, silicon revision, I/O ASIC, VDP, CPU, region/video, clock profile e active BIOS state. Cada campo exige valor explícito e evidência própria Accepted; HYPOTHESIS/UNKNOWN/Pending/Rejected bloqueiam. A ADR normativa é [ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md](docs/temporal-core/ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md). O resolver da máquina já exigia [true; 9]; a PR #1873 também endurece os resolvers centrais de leitura/escrita para rejeitar qualquer máscara parcial antes da consulta ao registry. Os registries de produção seguem vazios; production IoRead/IoWrite seguem BlockUnresolved. O candidato MK-2000 continua inelegível: silicon revision, clock profile e active BIOS state são UNKNOWN; demais observações ainda não aceitas. Caminho alternativo: completar evidência atribuível à unidade física para os nove campos; se qualquer campo permanecer sem evidência aceita, manter bloqueado. PR #1802 rejeitada e não deve ser integrada. Nenhum gate é promovido; nenhum clock, edge, fase ou microtiming é inferido.
>
> **REGISTRO HISTÓRICO — baseline pós-PR #1869 (supersedido pelo estado pós-PR #1873 no topo):** baseline de `main` = `3ead7195daae08c4c99923a7840a1850dafb71bd`. PR #1869 foi integrada (merge SHA acima); HEAD validado da PR `4ad7c16931d01b627f5df4e02bee41fbcc954879`, CI #50479180839 SUCCESS. CI pós-merge #50479388438 também SUCCESS no SHA de `main`.
>
> **MemoryWrite — regressão de efeito parcial integrada:** o teste `call_keeps_committed_high_stack_write_when_low_target_is_unresolved` executa CALL com `SP=C001`. Após 14 T-states, o byte alto `0x01` já foi committed em RAM `C000`; o byte baixo seguinte teria destino `BFFF` e retorna `BlockUnresolved(MemoryWriteTargetUnresolved)` antes de outro T-state. PC, SP, tempo e efeito anterior permanecem; terminal-through = 3, effect ID = 4 e `EffectReversibility::Unknown`. É evidência do contrato software/ledger, não edge física, rollback ou transação atômica de dois bytes.
>
> **N02:** permanece aceita somente a operação software-visible Tone-0 volume-latch/DATA, sequência `9F,00,9F,05,9F,0A`, endereços completos `0x9F7E/0x9F7F`, com 12 T-states entre OUT starts. `CompletedIoWriteOperation` é o evento de compatibilidade; não é edge física. A equação conflitante de Bus Signals continua registrada.
>
> **BUS-A07:** Option C está aceita na ADR #1793 e implementada pela PR #1794: `sun-device-contracts` é a autoridade do contrato I/O e `sun-sms-machine` resolve pelo contexto ativo, owner e generation. O resolver ainda exige as nove dimensões; o registry de produção permanece vazio.
>
> **Escopo preservado:** a mudança da PR #1869 é test-only. RAM habilitada `C000–FFFB` continua sendo o único destino de MemoryWrite aceito. Mapper/cartridge e I/O permanecem bloqueados. CHRONOS continua autoridade temporal única; execução serial; VDP/PSG não avançam clocks sob o stepper SMS.
>
> **BUS-A07 / N02 — estado vigente:** PR #1802 foi rejeitada e encerrada; PR #1873 implementou o enforcement central da exigência de nove dimensões em IoRead e IoWrite. Não existe exceção operation-local. Os registries de produção permanecem vazios e as operações production IoRead/IoWrite continuam BlockUnresolved.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 não fechado (sem runtime SMS integrado/executável); G4–G7 NOT RUN. Não selecionar outra família Z80 sem workload/contrato documentado. Não inferir edge, clock, fase, epoch ou microtiming. SG-1000 somente após estabilização SMS; ROM/BIOS nunca versionadas.
> ---
>
---

> **REGISTRO HISTÓRICO — estado pós-PR #1858 (supersedido pela atualização operacional no topo):** baseline de `main` = `e1de84635271dc811e20330915ef2abb22022f4a`. PR #1858 (`JR cc`: JR NZ/Z/NC/C, opcodes 20/28/30/38) MERGED por squash nesse SHA. CI pós-merge #50390339398 = SUCCESS no SHA exato; status agregado `success`. Windows x64 quality/workspace (fmt, Clippy `-D warnings`, testes e Release), Linux A08-5 canonical tests e change-impact classification PASS. Jobs condicionais SKIPPED não foram contados como PASS. Auto-revisão técnica SOLO registrada na PR.
>
> **Z80 — cobertura atualizada:** `JR e` (0x18) e `JR cc` (0x20/0x28/0x30/0x38) implementados no `z80-core`, com displacement assinado, PC com wrapping, flags preservadas, WAIT na leitura do operando e continuação/snapshot/restore. `JR cc` não tomado termina após M1 + leitura do displacement (7T nominais); tomado mantém cinco T-states internos adicionais (12T nominais). Isso não declara CPU completa nem compatibilidade de gameplay.
>
> **Próxima fatia em avaliação:** `DJNZ e` (0x10), ainda NÃO implementado. Referência [ZiLOG UM008001-1000, seção DJNZ,e](https://www.zilog.com/docs/z80/z80cpu_um.pdf): B decrementa em ambos os resultados, flags não são afetadas; 8T quando B=0 e 13T quando B!=0. A implementação deve modelar a microsequência específica documentada: M1 de 5T + M2 de leitura do displacement (3T) totalizam 8T; quando B!=0, M3 acrescenta 5T, totalizando 13T. O decremento de B e a decisão de branch devem ser posicionados no modelo sem inventar uma edge física de latch. Snapshot, WAIT, wraparound e restore exigem testes dedicados.
>
> **Limites e gates preservados:** R5/Modelo F; execução serial; CHRONOS como única autoridade temporal; `BlockUnresolved` e UNKNOWNs intactos; nenhuma autorização nova de I/O, decode SMS ou gameplay. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS. Esta atualização supersede os snapshots operacionais anteriores neste arquivo; os registros abaixo permanecem como histórico.
>
---

> **BASELINE DE CÓDIGO — 18/12/2026:** PR #1842 (`JR e`, opcode `0x18`) MERGED; code merge SHA `49642c229a9d491113b249c4f0c95170ceb428e7`. HEAD validado `72b9edaa5cc97c054a1e917ba53c6a53a2543e6d`; SUN V2 CI #50320437420, R4 bus probes #50320437433 e pós-merge CI #50320822937 SUCCESS. PR #1843 reconciliou a documentação operacional e também foi MERGED.
>
> **IoRead estrutural — etapas concluídas:** PR #1812 MERGED (`IoReadAuthorization` opaca e registry privado vazio em `sun-device-contracts`); PR #1823 MERGED (enforcement em `bus-core`, adapter e CHRONOS bridge). A bridge faz preflight antes de `plan_advance`, clock preview/commit, grant ID e publicação de endpoint/plan; `sample_read_with` é bloqueado para IoRead; stateful read exige staged sample. O guard da SMS machine continua bloqueando antes do decode. `PRODUCTION_READ_REGISTRY` permanece vazio; nenhuma leitura de produção é autorizada.
>
> **Limites de IoRead:** VDP data/status, counters, controllers e FM continuam `BlockUnresolved`. `IoReadT3Inference` permanece INFERENCE. Semantic known bits, electrical drive mask e bus resolution continuam separados; nenhum bit undriven, open-bus, keeper ou pull-up é inventado. Nenhum decoder SMS foi habilitado.
>
> **HISTÓRICO SUPERSEDIDO — PR #1802:** a proposta documental de máscara operation-local foi rejeitada pelo responsável em 19/12/2026 e encerrada sem merge. A ADR ADR_BUS_A07_N02_REJECT_SEVEN_FIELD_MASK_20261219.md e a PR #1873 MERGED são normativas: nove dimensões obrigatórias, sem exceção N02. Este registro histórico não representa estado aberto ou proposta vigente.
>
> **Gates:** R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 não fechado, sem runtime SMS executável; G4–G7 NOT RUN. BUS-A07 authority/capability e enforcement fail-closed estão implementados (#1793/#1794/#1812/#1823/#1873), mas os registries de produção continuam vazios e production `IoRead`/`IoWrite` seguem `BlockUnresolved`. BUS-A08 A08-1..A08-5 estão integrados; A08-4 permanece preflight diagnóstico/read-only. A08-5 canonical encoding v1 + SHA-256 foi integrada pela PR #1850, merge SHA `92e51f470a5d2ce82a0978e66c5b13ebd9956dd6`; CI final da PR #50360413064 SUCCESS no HEAD `acea5947454a1dbadc5d2034b75ece6ba2f20286` e CI pós-merge #50360827491 SUCCESS no merge SHA. Windows x64 fmt/Clippy/workspace tests/Release e Linux x64 canonical tests passaram; jobs SKIPPED não foram contados como PASS. A08-6 (ledger/publication) permanece DEFERRED; não existe issuer real, ledger ou publicação de W; W de produção ausente/UNKNOWN. BUS-A06/G5 permanece separado; gaps de marker capacity, irreversibilidade e INT acknowledge continuam independentes. Nenhum gate foi promovido.
>
> **Próximo trabalho permitido:** A08-5 está integrada e validada na PR #1850; não reabrir essa implementação. A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED e exige autorização/contrato próprio, closures reais verificáveis e re-preflight serial; a aprovação de A08-5 não autoriza ledger nem publicação de W. W permanece ausente/UNKNOWN; não publicar W. PR #1802 foi rejeitada e encerrada; não reabrir nem integrar a proposta de sete dimensões. A próxima fatia Z80 não está pré-selecionada; escolher por workload/contrato documentado. Não habilitar I/O, decoder, clocks ou gameplay por inferência.
>
> ---
>
>
>
>
>
>
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, pós-PR #1829:** `main` = `50c420e3aa7ade81f05adec865241bde15ed183c` (merge squash de #1829). A PR #1829 implementou ALU-8 imediato C6/CE/D6/DE/E6/EE/F6/FE e snapshot v2; CI da PR #14880 e R4 bus probes #180 SUCCESS no HEAD exato `508baaa1a28f79c7649c4f476f114f87772c867d`. A consulta não encontrou workflow pós-merge `push` para o merge SHA; não declarar CI pós-merge PASS.
>
> **PR #1830 — ALU-8 fonte (HL):** OPEN, branch `feat/z80-alu8-hl-source-20261217`, último HEAD observado `6a6f927289d90a66d87ade689a25d2c1c0784df2`. Implementa somente ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte `(HL)` (`86/8E/96/9E/A6/AE/B6/BE`) usando M1 + MemoryRead existente; A/F mudam somente no sample T3. Caminho nominal 7T; WAIT reutiliza o contrato atual. Snapshot passa a v3 e rejeita v1/v2. `MemoryReadT3` permanece INFERENCE. INC/DEC `(HL)` continua bloqueado e será outra fatia read-modify-write.
>
> **Validação #1830:** revisão técnica manual registrada como COMMENT, sem finding bloqueador; não é aprovação independente. A automação Codex review falhou por limite de uso. Até a última consulta, não havia runs/status checks associados ao HEAD #1830; portanto CI, fmt, Clippy, testes, Release e probes ainda NÃO estão validados neste HEAD. Não fazer merge até checks aplicáveis PASS no SHA exato e revisão formal disponível. Ausência de check e SKIPPED não são PASS.
>
> **Limites e gates preservados:** nenhum código CHRONOS, adapter, SMS machine, VDP, PSG ou I/O de produção alterado; `BlockUnresolved` intacto; UNKNOWNs não promovidos; ROM/BIOS não versionadas. R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS jogável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, pós-PR #1825, #1827 e #1828:** baseline funcional de `main` após #1828 e antes desta atualização documental = `fe90448609ef1925ee4ac505b4d7c8fadf585da4`.
>
> **PR #1825 — Z80-ARCH-001:** MERGED por squash em `c3204e3a1b0b0e42b3ed590ee6fbfc33a3640e61`; HEAD validado `7ae45771678ee5496720d4364a43eb40c1e2ca19`. CI pós-merge [#14851](https://github.com/leonardo201800478/SUN/actions/runs/50105101023) SUCCESS no merge SHA exato. Formatação, Clippy `-D warnings`, testes workspace, Release, change impact, documentação, pacote R3 e quality aggregate = PASS. V1 isolation e suites CHRONOS/ROM não relacionadas foram SKIPPED por não aplicabilidade; não são PASS.
>
> **PR #1827 — regressão WAIT:** MERGED por squash em `ac9b8637aed59c40b0bba891682925210116d854`; HEAD validado `7ff43a760192e557668b0dcc863465f9718377b9`. Teste dedicado com estado arquitetural não-zero restaura M1 durante WAIT externo em Tw e compara execução restaurada/ininterrupta após liberação de WAIT, amostra do opcode e T4; snapshots, `next_action`, registradores e estado arquitetural finais coincidem. PR CI [#14854](https://github.com/leonardo201800478/SUN/actions/runs/50106168778), R4 probes [#164](https://github.com/leonardo201800478/SUN/actions/runs/50106168838) e CI pós-merge [#14855](https://github.com/leonardo201800478/SUN/actions/runs/50106534675) SUCCESS nos SHAs exatos. O primeiro fixture tinha owner/generation incorretos; corrigido para `0/0`. Somente o HEAD corrigido foi aceito.
>
> **PR #1828 — ALU-8 register-source:** MERGED por squash em `fe90448609ef1925ee4ac505b4d7c8fadf585da4`; HEAD validado `814185e67fd1ea014cc30306fa555bfab546f2a6`. Implementa ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte em B/C/D/E/H/L/A e INC/DEC nesses registradores. As operações concluem no M1 T4, sem novo M-cycle. CI PR [#14863](https://github.com/leonardo201800478/SUN/actions/runs/50109231556), R4 probes [#170](https://github.com/leonardo201800478/SUN/actions/runs/50109231546) e CI pós-merge [#14865](https://github.com/leonardo201800478/SUN/actions/runs/50109962978) SUCCESS. No CI pós-merge, fmt, Clippy `-D warnings`, testes workspace, Release, change impact, documentação, pacote R3 e quality aggregate = PASS. V1 isolation e suites CHRONOS/ROM não relacionadas foram SKIPPED por não aplicabilidade; não foram contadas como PASS.
>
> **Flags e UNKNOWNs:** somente S/Z/H/PV/N/C são atualizados conforme ZiLOG UM008001-1000. Bits F3/F5 são preservados verbatim, sem afirmar comportamento de silício não comprovado. ADC/SBC consomem C; INC/DEC preservam C; CP não grava A. Testes cobrem carry/borrow, half-carry, overflow, paridade par/ímpar, snapshot/restore no M1 T4 e restauração de InstructionBoundary. Formas `(HL)`, imediatas e indexadas permanecem UnsupportedOpcode.
>
> **Limites preservados:** ALU-8 está parcial: somente formas com operando em registrador estão implementadas. Não foram implementadas formas imediatas, `(HL)`, IX/IY indexadas, DAA/NEG, aritmética 16-bit, rotate/shift, IRQ/NMI, HALT/EI/DI, reset físico, boot de ROM ou runtime SMS executável. Snapshot permanece local à CPU e não fecha snapshot/replay composto SMS nem G5. Nenhuma operação `BlockUnresolved` foi liberada; UNKNOWNs permanecem UNKNOWN; ROM/BIOS não são versionadas. Não foi produzido um artefato separado de trace golden pré/pós-merge.
>
> **Próximo passo serial:** completar ALU-8 com operandos imediatos e `(HL)` em incrementos separados, definindo M-cycles, amostragem, WAIT, snapshots e fronteiras de barramento próprios. Só depois avançar para outras famílias Z80. Não habilitar IRQ/NMI, HALT/EI/DI ou I/O por inferência. Gates permanecem inalterados: G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS executável; G4–G7 NOT RUN. R5 / Modelo F continua aprovado.
>
> ---
>
> **BASELINE OPERACIONAL VIGENTE — 17/12/2026:** `main` = `14fa2550af5512098e05889204f4e17da749632d`. Esta nota supersede snapshots operacionais anteriores abaixo; os registros antigos permanecem como histórico. A fonte operacional detalhada é [WORK_STATE.md](WORK_STATE.md).
>
> **PRs recentes:** #1793 (ADR BUS-A07) e #1794 (vínculo contextual owner/generation) estão MERGED, assim como #1798–#1801. PR #1804 (CI fail-closed) está MERGED em `097ddb27d88494b00970d52b8a0ae4febad455e3`; CI #14789 passou no HEAD exato `f7d608fa0bcc78f5d6b41e50ba195c6942b6c9eb`. PR #1807 (teste estrutural de bloqueio IoRead) está MERGED em `14fa2550af5512098e05889204f4e17da749632d`; CI #14806 passou no HEAD exato `b9575e07f9061c4ef9868b655424c4363baa23d8`. PR #1805 foi encerrada como supersedida por #1807. PR #1802 foi rejeitada e encerrada; a proposta de sete dimensões não foi adotada. PR #1808 é esta reconciliação documental. PR #1806 continua OPEN com o ADR de autorização de leitura em revisão técnica; nenhuma leitura de produção foi autorizada.
>
> **CI #1804:** change impact classification, V1 isolation, workflow validation, Windows Rust workspace (fmt, Clippy `-D warnings`, workspace tests e Release), R3 exact-source package e quality aggregate = PASS. Jobs condicionais SKIPPED não são PASS.
>
> **CI #1807:** change impact classification, Windows Rust workspace (fmt, Clippy `-D warnings`, workspace tests e Release) e quality aggregate = PASS. Jobs documentais, CHRONOS, V1, PowerShell e ROM generators foram SKIPPED por escopo; não são PASS.
>
> **Limites de produção:** BUS-A07 production registry permanece vazio; production `IoRead` e `IoWrite` continuam `BlockUnresolved`. PSG N02 permanece test-only; VDP separado. Nenhuma edge física, fase, clock ratio, WAIT ou microtiming foi inferida. Nenhuma ROM/BIOS é versionada.
>
> **Gates:** R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. A primeira fatia continua SMS; SG-1000 somente após estabilização SMS.
>

> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026, pós-PR #1790:** `main` = `3bc3ee4741cde35eee65f003885ee44b063b1061`. PR #1790 MERGED; CI pós-merge #14708 / run [49934765105](https://github.com/leonardo201800478/SUN/actions/runs/49934765105) SUCCESS no SHA exato. V2 change impact, documentação patch hygiene, pacote R3 exact-source e quality/unit aggregate = SUCCESS. Jobs de Windows workspace, V1 isolation, PowerShell, CHRONOS R2/R3/R4, workflow validation e ROM generators = SKIPPED, não PASS.
>
> **Z80 / N02:** PR #1788 implementa sete encodings `ED 41/49/51/59/61/69/79` (`OUT (C),B/C/D/E/H/L/A`), dois M1, R incrementado por fetch, endereço BC e ciclo total nominal de 12T sem WAIT externo; `ED 71` segue não suportado. PR #1789 reproduz em `cfg(test)` o fast-burst N02 com os dois aliases completos `0x9F7E/0x9F7F`, bytes `9F,00,9F,05,9F,0A` e 12 T-states sintéticos entre inícios. Não executa a ROM completa nem demonstra timing físico.
>
> **Limite de produção:** PSG fixture path somente `cfg(test)`; BUS-A07 production registry vazio; production `IoRead`/`IoWrite` permanecem `BlockUnresolved`. VDP/PSG não avançam clocks sob CHRONOS. Edge física, PSG latch, /WR, clock ratio/fase, VDP scheduling físico e reversibilidade continuam UNKNOWN.
>
> **Auditoria BUS-A07:** [BUS_A07_ACTIVE_SMS_CONTEXT_AUTHORITY_AUDIT_20261216.md](docs/temporal-core/BUS_A07_ACTIVE_SMS_CONTEXT_AUTHORITY_AUDIT_20261216.md) registra os bloqueios atuais: contexto SMS é identidade, não prova de admissão; registries de admission e I/O estão vazios; revisão de hardware UNKNOWN não pode ser promovida; owner/generation ainda exigem contrato de autoridade; os dois namespaces de profile não têm ponte autoritativa. A próxima unidade é ADR de autoridade (sem escolher A/B/C implicitamente), antes de qualquer I/O de produção.
>
> **Gates:** R5 aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **REGISTRO HISTÓRICO — 16/12/2026 (supersedido para A08-5 pelo estado de 18/12/2026), baseline de código revisado:** `main` = `0c99c1b6b0e29795db175dc63ff3e2d63b4486c4`. PR #1788 (Z80 `ED OUT (C),r`) e PR #1789 (replay test-only do N02) estão MERGED. PR #1788: HEAD exato `2af01facfeb5e0b10091fd0fb77de20d6ef663ea`, CI #14699 SUCCESS, pós-merge #14700 SUCCESS. PR #1789: HEAD exato `d99d936537a773a654f30226ab30c13b22984655`, CI #14705 SUCCESS, pós-merge #14706 / run [49933790071](https://github.com/leonardo201800478/SUN/actions/runs/49933790071) SUCCESS. SKIPPED nunca é contado como PASS.
>
> **Z80:** sete encodings documentados `ED 41/49/51/59/61/69/79` (`OUT (C),B/C/D/E/H/L/A`) implementados. Prefixo e subopcode usam dois M1; R incrementa em cada fetch; BC fornece o endereço I/O completo; payload é capturado do registrador selecionado. Ciclo I/O nominal de 4T, total 12T sem WAIT externo. `ED 71` permanece não suportado.
>
> **PSG N02 — integração de máquina somente em testes:** PR #1789 substitui o harness sintético `OUT (n),A` pela sequência de instruções do fast-burst N02: `LD BC,$9F7E/$9F7F`, `LD DE,$009F`, `LD HL,$059F`, `LD A,$0A`, depois `OUT (C),B/D/E/H/L/A`. Exercita ambos os aliases e bytes `9F,00,9F,05,9F,0A`, com atenuações `15,0,15,5,15,10` e 12 T-states sintéticos entre os inícios. Tokens fixture são de uso único; ausência/mismatch, data sem latch e stepper read-only continuam bloqueados. O teste reproduz a sequência de instruções, não a ROM binária completa nem gameplay.
>
> **Limites de produção:** o caminho de PSG permanece `cfg(test)`; BUS-A07 production registry segue vazio; `IoRead` e `IoWrite` de produção permanecem `BlockUnresolved`. VDP/PSG não avançam clocks sob CHRONOS. `CpuBridgeCompletion` é somente rendezvous de receipt, não edge física. Latch PSG, `/WR`, clock ratio/fase e scheduling físico VDP continuam UNKNOWN; reversibilidade do efeito continua UNKNOWN. Não generalizar os dois aliases testados para a matriz completa.
>
> **Gates:** R5 aprovado/publicado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo gate:** fechar evidência/contrato do resolver BUS-A07 no contexto ativo e os contratos temporais específicos de dispositivos antes de qualquer I/O de produção. Não inferir edges, ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` = `b00e82b70ce9327a5e1d04a7be273f5bf2016c22`. PR #1784 (auditoria de fontes I/O/VDP/PSG e reconciliação N02) MERGED; CI exata #14682 / run [49910479171](https://github.com/leonardo201800478/SUN/actions/runs/49910479171) SUCCESS no HEAD da PR; CI pós-merge #14683 / run [49910702505](https://github.com/leonardo201800478/SUN/actions/runs/49910702505) SUCCESS no merge SHA acima. Jobs condicionais SKIPPED não são PASS.
>
> **PSG N02 — incremento em revisão:** PR #1786 adiciona somente um caminho unit-test `cfg(test)`, com token sintético da feature `test-fixtures` como dev-dependency. Ausência/mismatch de profile/device/owner/port bloqueia antes de T1; o efeito PSG ocorre uma vez no `IoWriteOperationCompletion` e o receipt é entregue ao Z80 em `CpuBridgeCompletion`. A reversibilidade do efeito continua UNKNOWN. O caminho é compilado fora de builds normais; registry BUS-A07 de produção permanece vazio e `IoWrite`/`IoRead` de produção seguem `BlockUnresolved`.
>
> **Limitação explícita do harness:** o Z80 implementado suporta `OUT (n),A` (`0xD3`), ainda não `OUT (C),r` do ROM N02. Os testes usam endereços sintéticos `0x9F7F` e `0x057F`; apenas o low byte `0x7F` coincide com o port N02, e o high byte é acoplado ao A. O harness verifica o caminho machine/bridge/PSG de uma operação, não reproduz a sequência original de 12T, não prova high-byte decode e não habilita decoder de produção.
>
> **Evidência N02 preservada:** PSG Tone-0 volume-latch/DATA 12T: Gearsystem 12/12, Mesen2 12/12, ares 6/12 (DATA continuation ignorado no writer genérico ares). VDP: cinco fixtures, três cold starts por referência, 30/30 resultados software-visible esperados. R4 aceitou completed I/O write operation somente nesses cenários. Edge física, clock ratio, fase, VDP slot físico, bus-drive mask e outros registradores permanecem UNKNOWN.
>
> **Gates:** R5 aprovado/publicado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em progresso, sem runtime SMS completo; G4–G7 NOT RUN. VDP/PSG não avançam clocks sob CHRONOS. SG-1000 somente após estabilização SMS.
>
> Esta nota supersede os snapshots operacionais anteriores abaixo.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` = `f23ea5563b37a9c3e139b47588e55a9e4960afb9`. PR #1775–#1783 MERGED. PR #1782 CI exata #14660 SUCCESS no HEAD `326416b87a7a51733258f526e1df5c8ed27d951e`; CI pós-merge #14661 / run [49907333028](https://github.com/leonardo201800478/SUN/actions/runs/49907333028) SUCCESS no merge SHA `b898d05922c02f20632847816146d79759a8169f`. PR #1783 CI pós-merge #14663 / run [49907763710](https://github.com/leonardo201800478/SUN/actions/runs/49907763710) SUCCESS no merge SHA `f23ea5563b37a9c3e139b47588e55a9e4960afb9`. Checks SKIPPED não são PASS.
>
> **G3 / estado executável:** `sun-sms-machine` compõe contexto ativo, identidade de modelo/hardware, owner/generation Z80, bridge CHRONOS, memória, VDP e PSG. Há stepping M1/MemoryRead e `step_tstate` permite MemoryWrite somente na RAM espelhada C000–FFFB quando habilitada. Mapper/cartridge writes, RAM desabilitada, IoRead e IoWrite permanecem `BlockUnresolved` antes do grant. `step_read_only_tstate` continua bloqueando todas as escritas. Ainda não existe runtime SMS executável.
>
> **Efeitos e evidência:** MemoryReadT3 permanece INFERENCE. MemoryWrite usa o boundary lógico `MemoryWriteWrDeassert`, sem edge física. O ledger conserva `EffectReversibility::Unknown`; não existe cancel/snapshot/rewind/rollback. Falhas após commit são terminais. Nenhuma precisão elétrica é alegada.
>
> **I/O — auditoria de fontes pinadas:** [SMS_IO_PINNED_SOURCE_AUDIT_20261216.md](docs/sms/SMS_IO_PINNED_SOURCE_AUDIT_20261216.md) e [PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md](docs/sms/PSG_SMS1_SOURCE_COMMIT_AUDIT_20261216.md) comparam Gearsystem 3.9.27, ares v148 e Mesen2 2.1.1 por commits exatos. Os três classificam os ports N02 selecionados 7E/7F e BE/BF de modo compatível (OBSERVATION), mas não fecham a matriz completa de mirrors/drive mask. O commit VDP diverge: Gearsystem/ares aplicam no handler; Mesen2 usa write pendente e slot VDP posterior. PSG tem divergência de parser já reconciliada: Gearsystem/Mesen2 aplicam DATA após volume latch; ares v148 ignora DATA continuation no writer genérico. O N02 runtime differential já foi concluído (PSG 12T: 12/12, 12/12, 6/12; VDP: cinco fixtures, três cold starts por referência, 30/30 resultados esperados). O evento operation-completion foi aceito somente nesses cenários; scheduling interno VDP e edge física permanecem UNKNOWN.
>
> **Dispositivos:** BUS-A07 registry de produção continua vazio. IoRead e IoWrite permanecem `BlockUnresolved`. VDP continua limitada às cinco fixtures N02; PSG à sequência volume-latch/DATA 12T. VDP/PSG ainda não avançam clocks sob CHRONOS; nenhum write de produção foi habilitado.
>
> **Gates:** R5 aprovado/publicado pela PR #1711; G0 PASS; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, sem runtime completo; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo incremento:** PR de código separada para um caminho test-only da operação PSG N02 volume-latch/DATA, usando token sintético da feature não-default `test-fixtures`. Token ausente/mismatched deve bloquear antes de T1 e sem mutação; token válido aplica `SmsPsg::write_data` exatamente uma vez em `CpuBridgeCompletion` (rendezvous interno, não edge física), com receipt para Z80. Não adicionar entrada ao registry de produção nem avançar clock PSG. Depois, integrar VDP por efeitos N02 pequenos no completed-I/O-operation boundary; leituras VDP exigem plano destrutivo separado e bus-drive mask. Preservar UNKNOWNs, `BlockUnresolved`, sem ratios/fases/epochs/microtiming. ROM/BIOS nunca versionadas.
>
> **Evidências recentes:** [PR #1781](https://github.com/leonardo201800478/SUN/pull/1781) · [PR #1782](https://github.com/leonardo201800478/SUN/pull/1782) · [PR #1783](https://github.com/leonardo201800478/SUN/pull/1783) · [CI pós-merge #14663](https://github.com/leonardo201800478/SUN/actions/runs/49907763710).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` = `b898d05922c02f20632847816146d79759a8169f`. PR #1775–#1782 MERGED. PR #1782 (RAM write limitado sob CHRONOS) teve HEAD final `326416b87a7a51733258f526e1df5c8ed27d951e`; CI exata #14660 / run [49906672824](https://github.com/leonardo201800478/SUN/actions/runs/49906672824) SUCCESS no HEAD exato. V2 change impact, Documentation patch hygiene, R3 exact-source package, Windows Rust workspace regression (fmt, Clippy `-D warnings`, workspace tests, Release) e Windows x64 quality/unit aggregate = SUCCESS. PowerShell, V1 isolation, CHRONOS R2/R3/R4 e ROM generator jobs foram SKIPPED, não PASS. CI pós-merge para `b898d05922c02f20632847816146d79759a8169f` ainda não observado.
>
> **G3 / estado executável:** `sun-sms-machine` compõe contexto ativo, identidade de modelo/hardware, owner/generation Z80, bridge CHRONOS, memória, VDP e PSG. Há stepping M1/MemoryRead e `step_tstate` permite MemoryWrite somente na RAM espelhada C000–FFFB quando habilitada. Escritas mapper/cartridge, RAM desabilitada, IoRead e IoWrite permanecem `BlockUnresolved` antes do grant. `step_read_only_tstate` continua bloqueando todas as escritas.
>
> **Efeitos e evidência:** MemoryReadT3 permanece INFERENCE. MemoryWrite usa o boundary lógico `MemoryWriteWrDeassert` existente, sem modelar edge física. O ledger conserva `EffectReversibility::Unknown`; não existe cancel/snapshot/rewind/rollback. Falhas após commit são terminais. M1OpcodeT3 e MemoryWriteWrDeassert são boundaries do modelo de software, não precisão elétrica.
>
> **Contexto:** PR #1781 adicionou `SmsMachineContext::validate_candidate` e testes para contexto ausente, identidade incompatível e geração obsoleta. Essa barreira verifica igualdade de identidade; não é registry de compatibilidade entre modelos distintos.
>
> **Auditoria:** `docs/sms/SMS_BUS_COMPLETION_AND_MEMORY_WRITE_AUDIT_20261216.md` registra o fluxo V2, falhas terminais, N02, efeitos VDP/PSG e custo. Não há clone de Z80 por T-state nem alocação por marker no ledger fixo. Consultas repetidas à memória e futuras operações VDP só devem ser otimizadas após benchmark integrado. Nenhum código V1 foi copiado.
>
> **I/O e dispositivos:** registry BUS-A07 de produção continua vazio. IoWrite exige `IoCommitAuthorization`; IoRead permanece bloqueado por decode/efeitos. VDP continua limitada às cinco fixtures N02; PSG à sequência de volume-latch/DATA 12T. VDP/PSG ainda não avançam clocks sob CHRONOS; nenhum write de produção foi habilitado.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, sem runtime SMS completo; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo incremento:** integração de uma operação N02 VDP/PSG por vez, com token tipado, identidade/generation validada, efeito específico e teste de ausência/mismatch. Para VDP, não clonar o estado completo de VRAM; preparar efeito pequeno por operação. Definir clock-domain mapping apenas com evidência suficiente. Não inferir ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> **Evidências recentes:** [PR #1779](https://github.com/leonardo201800478/SUN/pull/1779) · [PR #1781](https://github.com/leonardo201800478/SUN/pull/1781) · [PR #1782](https://github.com/leonardo201800478/SUN/pull/1782) · [CI #14660](https://github.com/leonardo201800478/SUN/actions/runs/49906672824).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** baseline main desta PR = `53a7d18ccb2bddf43e422fa9a98e305d4a4f66f5`. PRs #1775–#1781 estão MERGED. PR #1781 adicionou a barreira `SmsMachineContext::validate_candidate` e testes para contexto ausente, incompatível e geração obsoleta; CI exata #14655 / run [49904602440](https://github.com/leonardo201800478/SUN/actions/runs/49904602440) passou V2 change impact, Rust workspace regression (fmt/Clippy/tests/Release) e quality/unit aggregate. Jobs condicionais SKIPPED não foram contados como PASS. CI pós-merge no SHA de merge ainda não observado.
>
> **G3 / memória:** `sun-sms-machine` agora tem composition root, stepping M1/MemoryRead e uma janela limitada de escrita RAM via `step_tstate`. Só permite endereços C000–FFFB quando system RAM está habilitada; mapper/cartridge writes, RAM desabilitada e I/O permanecem `BlockUnresolved`. O commit usa o boundary lógico existente do modelo e effect ID determinístico não-zero. O ledger conserva `EffectReversibility::Unknown`; não há cancel/snapshot/rewind nem alegação de reversibilidade. `step_read_only_tstate` continua bloqueando todas as escritas.
>
> **Auditoria de barramento:** `docs/sms/SMS_BUS_COMPLETION_AND_MEMORY_WRITE_AUDIT_20261216.md` registra os boundaries FACT/INFERENCE, semântica terminal de falhas, limites N02, custos do caminho V2 e ausência de clones/alocações por marker no ledger. O fluxo legado `dispatch_cpu_event_inner`/`BusCompletion` da V1 não foi copiado. O preflight ainda faz consultas repetidas a `SmsMemory::read`; cache/otimização aguardam benchmark integrado.
>
> **Limites preservados:** MemoryReadT3 continua INFERENCE; M1OpcodeT3 e MemoryWriteWrDeassert são boundaries do modelo de software, não edges físicas. IoRead continua bloqueado por decode/efeitos; IoWrite exige `IoCommitAuthorization` e registry de produção continua vazio. VDP/PSG seguem sem stepping/clock integrado e sem writes de produção. N02 VDP limita-se às cinco fixtures documentadas; PSG limita-se à sequência de volume-latch/DATA 12T. Nenhuma extrapolação.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, ainda sem máquina SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo incremento:** integrar uma única operação N02 VDP/PSG com token tipado e efeito específico, após validar a autorização, o boundary e a política de estado. VDP não pode usar clone integral de 16 KiB por operação; preparar efeito pequeno por operação. Definir clock-domain mapping só com evidência suficiente. Não inferir ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026, pós-PR #1779:** `main` = `a7e43ff2ef4636f9f4fd921803c233215f10f5ec`. PRs #1775–#1779 estão MERGED. PR #1779 (stepping Z80 read-only sob CHRONOS) teve HEAD final `40c9f73a4c185d8e9ccb339592d2e0755a1675c1`; CI exata #14650 / run [49903346522](https://github.com/leonardo201800478/SUN/actions/runs/49903346522) SUCCESS no mesmo SHA. V2 change impact, Windows PowerShell tooling, Rust workspace regression (fmt, Clippy `-D warnings`, workspace tests e Release build), V1 isolation e quality/unit aggregate = SUCCESS. PSG microbench #138 / run [49903346518](https://github.com/leonardo201800478/SUN/actions/runs/49903346518) e temporal microbench #184 / run [49903346807](https://github.com/leonardo201800478/SUN/actions/runs/49903346807) também SUCCESS. R3 exact-source package, documentation hygiene, CHRONOS R4-N02/R3/R2 e ROM generators foram SKIPPED; não são PASS.
>
> **Correção de rastreabilidade da PR #1777:** no CI #14645 / run [49901638942](https://github.com/leonardo201800478/SUN/actions/runs/49901638942), o job R3 audit source package foi SKIPPED (não SUCCESS). Os checks aplicáveis de V2 impact, PowerShell, Rust workspace, V1 isolation e quality/unit aggregate passaram. A correção foi registrada em comentário posterior na PR #1777. Nunca contar SKIPPED como PASS.
>
> **SMS / G3:** `sun-sms-machine` compõe contexto ativo, identidade canônica de perfil/hardware, modelo de software, owner/generation Z80, bridge CHRONOS, memória, VDP e PSG. PR #1779 adicionou `step_read_only_tstate`: M1 opcode fetch e MemoryRead passam pelo `SmsMemory` sob `AdvanceConstraints`; WAIT exige observação explícita e preserva fonte/transaction/sample IDs. `M1OpcodeT3` mantém o contrato existente; `MemoryReadT3` mantém classificação INFERENCE, sem promoção para FACT. `BusRead::Unmapped` bloqueia sem valor de open bus. MemoryWrite permanece `BlockUnresolved` por política de efeito/reversibilidade UNKNOWN; IoRead permanece bloqueado por decode não autorizado; IoWrite por ausência de autorização tipada. VDP/PSG continuam read-only e seus clocks não são avançados. Isto ainda não é runtime SMS executável nem gameplay.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas); G2 PARTIAL/OPEN; G3 em progresso, com composition root e caminho limitado de fetch/read Z80, sem máquina SMS completa; G4–G7 NOT RUN. Registry de produção vazio; nenhuma escrita VDP/PSG habilitada; UNKNOWN permanece `BlockUnresolved`. SG-1000 continua posterior à estabilização SMS.
>
> **Próximo incremento:** auditar as evidências N02 exatas para VDP/PSG, os contratos de efeitos para MemoryWrite e a integração de clock dos dispositivos. Implementar somente uma operação comprovada por PR, com testes adversariais e sem promover INFERENCE/OBSERVATION a FACT. Não inferir microtiming, ratios, fases ou edges; não versionar ROM/BIOS.
>
> **Evidência:** [PR #1777](https://github.com/leonardo201800478/SUN/pull/1777) · [PR #1779](https://github.com/leonardo201800478/SUN/pull/1779) · [CI #14650](https://github.com/leonardo201800478/SUN/actions/runs/49903346522) · [PSG #138](https://github.com/leonardo201800478/SUN/actions/runs/49903346518) · [temporal #184](https://github.com/leonardo201800478/SUN/actions/runs/49903346807).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026, pós-PR #1777:** `main` = `d421f13603cac281e3db8d381004550b756d61e9`. PRs #1775 (fronteira de contexto I/O SMS), #1776 (G1 deferred não bloqueia G3) e #1777 (crate `sun-sms-machine`) estão MERGED. PR #1777 teve HEAD final `d685696f2638af32037133765c41ba0015596eac`; CI exata #14645 / run [49901638942](https://github.com/leonardo201800478/SUN/actions/runs/49901638942) SUCCESS no mesmo SHA. Rustfmt, Clippy `-D warnings`, workspace tests, Release build Windows x64, V1 isolation, PowerShell tooling e quality/unit aggregate = SUCCESS. PSG microbench #135 / run [49901638963](https://github.com/leonardo201800478/SUN/actions/runs/49901638963) e temporal benchmark #182 / run [49901638926](https://github.com/leonardo201800478/SUN/actions/runs/49901638926) também SUCCESS. Jobs condicionais SKIPPED não foram contados como PASS. Revisão técnica final registrada no HEAD exato. CI pós-merge no merge SHA ainda não observado; não declarar PASS pós-merge sem run/status explícito.
>
> **SMS / G3:** o workspace agora inclui `sun-sms-machine`, que reutiliza `sun_device_contracts::ProfileIdentity` e `DeviceIdentity/DeviceRevision`, mantém `DeviceModelIdentity` separado, valida owner/generation e compõe Z80 + adapter + CHRONOS bridge + memória + VDP + PSG com estados/clock fornecidos explicitamente. O acesso aos componentes é read-only. Isso é somente o composition root/ownership boundary: não há bus routing, scheduler/step de máquina, decode I/O SMS, avanço de dispositivos, runtime executável ou gameplay. G3 continua INCOMPLETE; não declarar máquina SMS integrada/executável.
>
> **Gates preservados:** G0 PASS conforme evidência local registrada na issue #1712; G1 DEFERRED até runtime SMS funcional/executável (sem ROM/gameplay/capturas antes disso); G2 PARTIAL/OPEN; G3 em progresso, composition root inicial integrado mas sem execução; G4–G7 NOT RUN. Registry de produção vazio; nenhuma escrita VDP/PSG liberada; UNKNOWN permanece `BlockUnresolved`. SG-1000 continua posterior à estabilização SMS.
>
> **Próximo incremento:** auditar os contratos concretos de ações Z80, adapter, bus-core e CHRONOS bridge; então implementar uma operação limitada de integração temporal/barramento por PR separada, com testes sintéticos adversariais. Não expor mutabilidade que contorne a autorização; I/O sem token/evidência permanece `BlockUnresolved`. Não inferir clocks, ratios, fases, edges ou microtiming; não versionar ROM/BIOS.
>
> **Evidência:** [PR #1775](https://github.com/leonardo201800478/SUN/pull/1775) · [PR #1776](https://github.com/leonardo201800478/SUN/pull/1776) · [PR #1777](https://github.com/leonardo201800478/SUN/pull/1777) · [CI #14645](https://github.com/leonardo201800478/SUN/actions/runs/49901638942) · [PSG #135](https://github.com/leonardo201800478/SUN/actions/runs/49901638963) · [temporal #182](https://github.com/leonardo201800478/SUN/actions/runs/49901638926).
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** baseline de `main` imediatamente antes da PR #1770 = `4bd8d2c11bcbb3b68957db4d8ec633948c91f90a`; merge SHA da PR #1770 = `51cf4dc45b8623a4a510348cd692cf368af52117`. PRs #1767–#1770 estão MERGED. PR #1769 (proposta BUS-A07): HEAD `ec73f74c332eaa995a6bd6adc974cf4cae08a53b`, merge SHA `4bd8d2c11bcbb3b68957db4d8ec633948c91f90a`, CI #14588 / run `49871810265` SUCCESS. PR #1770 (sincronização pós-#1769 e reauditoria do rendezvous): HEAD `2cecbba2deb0b569117fb1bfc414fdc0bb150c7b`, merge SHA `51cf4dc45b8623a4a510348cd692cf368af52117`, CI #14590 / run `49874817405` SUCCESS: V2 change-impact, documentação patch hygiene, pacote R3 exact-source e quality/unit aggregate concluíram SUCCESS. Jobs de código/ferramentas SKIPPED por escopo docs-only; não contam como PASS. Revisão técnica manual registrada; Codex review não concluiu por limite de uso.
>
> **BUS-A07 — autorização tipada de I/O:** PR #1769 publicou a proposta [BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md](docs/temporal-core/BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md), sem alteração de Rust e sem habilitar operações. A reauditoria confirmou que o grant `IoWrite` em `IoCyclePhase::T3` funciona como rendezvous interno CPU/bridge para consumir o `CommitReceipt`; isso NÃO prova edge física T3/WR nem sub-T-state. Antes do código, fechar a emissão não-forjável e a direção de dependências entre coordinator, bus-core e adapter. Registry de produção vazio; nenhuma entrada VDP/PSG autorizada; UNKNOWN permanece `BlockUnresolved`. Gaps independentes de capacidade de markers, irreversibilidade e INT acknowledge continuam separados.
> **BUS-A08:** A08-1, A08-2, A08-3 e A08-4 integrados. A08-4 expõe `WatermarkClosurePreflightReport::inspect(&WatermarkClosureCandidate, &DeadlineBook)`, reutiliza `DeadlineBook::closure_blockers_through(target)` e permanece estritamente read-only/diagnóstico. A matriz sintética cobre os cinco estados bloqueadores em D<T, D=T e D>T, estados terminais, arbitragem de cancelamento, causalidade indeterminada, ordenação determinística e imutabilidade. Não autentica locators, não prova fechamento causal global, não cria issuer/registry real, digest, ledger, publisher ou W de produção. Naquele registro histórico de 16/12/2026, A08-5 e A08-6 permaneciam DEFERRED. Esse estado foi supersedido em 18/12/2026 pela implementação de A08-5 na PR #1850; A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED. BUS-A06/G5 continua independente. Issue #1445 permanece OPEN; W de produção ausente/UNKNOWN.
>
> **Gates:** G0 PASS conforme evidência local registrada na issue #1712. G1 DEFERRED até existir runtime SMS executável; ROM/gameplay/capturas externas continuam proibidos antes desse marco. G2 PARTIAL/OPEN; G3 sem máquina SMS integrada; G4–G7 NOT RUN. Operações sem contrato/evidência suficiente continuam `BlockUnresolved`.
>
> **SMS / próximo foco:** SMS continua primeiro; SG-1000 somente após estabilização SMS. Issue #1506 permanece OPEN: não há decoder SMS I/O de produção nem integração de escrita VDP/PSG autorizada; edge de aceitação VDP e latch PSG permanecem UNKNOWN. Preparar e validar a fatia vertical com os caminhos já sustentados por evidência; não inventar decode, bus drive mask, commit edge, clocks, fases ou microtiming.
>
> **Regra operacional:** toda mudança em branch/PR dedicada, revisão técnica final registrada e checks aplicáveis PASS no HEAD exato. `SKIPPED` nunca equivale a PASS. Preservar determinismo, UNKNOWNs e `BlockUnresolved`; ROMs/BIOS não são versionadas.
>
> **Evidência:** [PR #1767](https://github.com/leonardo201800478/SUN/pull/1767) · [PR #1769](https://github.com/leonardo201800478/SUN/pull/1769) · [CI #14588](https://github.com/leonardo201800478/SUN/actions/runs/49871810265) · [PR #1770](https://github.com/leonardo201800478/SUN/pull/1770) · [CI #14590](https://github.com/leonardo201800478/SUN/actions/runs/49874817405).

---

> **DIRETIVA OPERACIONAL VIGENTE — 16/12/2026 (atualização após CI #14569):** `main` = `fd872a18b124d71a627054af68ebd2e75a773fd3`; PR #1761 (A08-1), #1762 (A08-2) e #1763 (sincronização documental) estão MERGED. PR #1764 (A08-3 candidate builder) permanece OPEN na branch `production/bus-a08-3-watermark-candidate-20261216`, HEAD `0dafff6c0409085817ddc74455346bbeded7a20f`. CI exata #14569 / run #49789783943 concluiu SUCCESS nesse HEAD: classificação V2, higiene documental, pacote R3 exact-source, Rust workspace Windows x64 (toolchain pinned, root Cargo isolation, fmt, Clippy, workspace tests, Release build) e quality/unit aggregate PASS. Jobs condicionais SKIPPED (workflow validation, R3 prototype, V1 isolation, PSG/VDP diagnostic generators e R2/R4 reference tests) permanecem SKIPPED, nunca PASS. `git diff --check` e revisão final do diff ainda precisam ser registrados para o HEAD final; nenhuma aprovação formal de terceiro é exigida pelo modelo solo, mas a revisão técnica interna deve ser registrada.
>
> **BUS-A08:** A08-1 e A08-2 integrados. A08-3 está implementado e passou CI no SHA acima, mas ainda não foi integrado; seu estado de encerramento permanece PENDING até revisão final/documental e validação aplicável no HEAD final. Naquele snapshot de 16/12/2026, A08-4/A08-5/A08-6 não haviam sido iniciados; A08-5 foi posteriormente implementada na PR #1850, enquanto A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED. BUS-A06/G5 continua independente. Registry de produção permanece vazio; W de produção UNKNOWN; não existe issuer real, digest, ledger ou publisher. Todas as operações dependentes permanecem `BlockUnresolved`.
>
> **Gates SMS:** G0 PASS histórico, sem inferir nova validação local; G1 ROM/gameplay DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 somente componentes, sem máquina SMS integrada; G4–G7 NOT RUN. A08-3 não autoriza iniciar A08-4 nem habilitar execução SMS. SG-1000 continua posterior à estabilização SMS.
>
> **Evidência:** CI #14569: https://github.com/leonardo201800478/SUN/actions/runs/49789783943 ; PR #1764: https://github.com/leonardo201800478/SUN/pull/1764 . O snapshot anterior que identificava main como `99071301fd178efa25e688d856727c7515807f94` está supersedido; a ref `main` consultada no GitHub aponta atualmente para `fd872a18b124d71a627054af68ebd2e75a773fd3`.

---

**Regra de continuidade:** continuar a partir do estado real do GitHub; não tratar o snapshot histórico abaixo como atual. Não iniciar A08-4 antes do closeout de A08-3. O runtime SMS segue a ordem CHRONOS/Z80/bus/memória/VDP/PSG por contratos comprovados; a GUI não participa dos ciclos. Não inferir participante, relógio, razão, fase, epoch, causalidade ou microtiming sem evidência. ROMs/BIOS/firmware protegidos não podem ser versionados. Checks SKIPPED nunca equivalem a PASS.

---

> **ESTADO OPERACIONAL VIGENTE — 16/12/2026 (America/Sao_Paulo):** `main` = `99071301fd178efa25e688d856727c7515807f94`. PR #1761 (A08-1) e PR #1762 (A08-2) estão MERGED. CI da PR #1762 #14555 SUCCESS no HEAD `50338af24cb19b78cf6cb88c679b84787435817`; CI pós-merge #14556 SUCCESS no merge SHA acima. Gates aplicáveis de classificação, higiene documental, regressão Rust Windows SUN V2, pacote R3 e quality/unit concluíram SUCCESS; jobs condicionais SKIPPED não são PASS.
>
> **BUS-A08 A08-1 + A08-2 integrados:** manifesto tipado/validação estrutural e contrato opaco `VerifiedParticipantClosure` com binding exato de profile/revisão/contrato, participante, timeline, target e referência de evidência. O issuer permanece exclusivo de fixture sintética em testes; não existe issuer de produção, owner real conectado ou emissor SMS. A08-2 não prova sozinho as condições locais de fechamento.
>
> **ADR BUS-A08:** D0–D6 ACEITOS PELO RESPONSÁVEL. A08-3 (candidate builder), A08-4 (deadline/effect preflight), A08-5 (canonicalização/digest) e A08-6 (ledger) permanecem etapas separadas, não implementadas por A08-2. BUS-A06/G5 permanece independente.
>
> **G0:** PASS histórico no baseline `86ccc3ecd1964594084d10f91b20df9042517a2d`. Para A08-2, CI Windows x64 executou fmt, Clippy, testes do workspace e Release build no HEAD exato; higiene documental, pacote R3, `git diff --check` e status agregado também PASS. Não exigir repetição local sem dependência ambiental ou lacuna de cobertura. **G1:** DEFERRED até runtime SMS executável. **G2:** PARTIAL/OPEN. **G3:** sem máquina SMS integrada. **G4–G7:** NOT RUN.
>
> **Limites:** registry de produção vazio; W de produção ausente/UNKNOWN; nenhum digest ou autoridade de fechamento é emitido. Participantes/dependências SMS, clocks, razões, fases, epochs, edges e microtiming não são inferidos. Operações dependentes continuam `BlockUnresolved`.

> **HISTORICAL SNAPSHOT — 16/12/2026 (superseded by the current state above):** `main` is `41f91d5ecf74c8b7383c99964480a22d08244141`. PR #1754 (verified A(E) routing), PR #1755 (operation-specific cancellation/replacement proof tokens) and PR #1756 (BUS-A08 watermark lifecycle design proposal) are MERGED. PR #1755 exact-HEAD CI #14517 SUCCESS on `85c4f1e9c170b5d21d68f5563c08c9b2581fc3da`; PR #1756 exact-HEAD CI #14525 SUCCESS on `413e5b7798b8a1e2d88fad0898a7cf76e1a2e232`; post-merge CI #14518 and #14526 SUCCESS on their exact merge SHAs. Conditional jobs marked SKIPPED were not counted as PASS. G0 local-clone validation has not been reconfirmed on this latest main SHA; do not begin production code until the responsible person confirms the local clone is synchronized, clean, and passes the G0 toolchain/check baseline. G1 ROM/gameplay remains DEFERRED until an executable SMS runtime exists. G2 remains PARTIAL/OPEN: BUS-A06 open; BUS-A07 has typed profile provenance, verified progress, verified A(E), and operation-specific proof issuers, but production registry remains empty and no SMS operation is authorized; BUS-A08 has a merged design proposal only, no implementation or production watermark. G3 is component-level only; no composed SMS machine/runtime. G4–G7 NOT RUN. Next production step after G0 reconfirmation: create a fresh implementation branch from this main and implement only the reviewed BUS-A08 closure guard/lifecycle increment, preserving `BlockUnresolved`, UNKNOWNs, determinism, and restrictions against inferring participants, clocks, ratios, phases, epochs, or physical microtiming.

# SUN V2 — instruções permanentes do projeto

> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026 (prevalece sobre snapshots históricos abaixo):** main `02e2c240ca3e4828dfd37b90aa25d9afcc6f98a0`; PR #1752 (registry/proveniência tipada) e PR #1753 (VerifiedParticipantProgress) MERGED por squash. CI PR #14487 SUCCESS no HEAD `049d189b2e521223c0f197b930b4230a48ce4b3e`; CI PR #14497 SUCCESS no HEAD `8c3ef2f9055cd24c4225cf8e81199ff9972de06e`; checks aplicáveis de fmt, Clippy, workspace tests, release build, documentation hygiene, R3 source package e quality gate SUCCESS; SKIPPED não contado. CI pós-merge #14498 está em execução. G0 PASS. G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN (A06/A08 abertos; A07 parcial); G3 em componentes, sem máquina SMS composta; G4–G7 NOT RUN. A próxima implementação está na branch `production/bus-a07-ae-routing-20261216`, baseada no merge SHA acima. Registry de produção permanece vazio; classes sem evidência continuam `BlockUnresolved`. Nenhum participante, revisão de hardware, clock, razão, conversão, fase ou edge SMS foi inferido.

**Repositório:** https://github.com/leonardo201800478/SUN
**Referência primária de hardware:** https://www.smspower.org/
**Estado desta instrução:** vigente para o desenvolvimento do SUN V2. O único workspace compilável é `Cargo.toml`, localizado na raiz. Os fontes V1 permanecem preservados em `legacy/v1/`, fora de builds, testes, dependências e CI.


> **GOVERNANÇA VIGENTE — PÓS-R5:** R0–R5 aprovados nos escopos registrados; F e serial inicial selecionados. PR #1711 está MERGED. A produção segue G0–G7, com gates por operação/perfil. O projeto é solo: não exige aprovação de terceiro; cada PR recebe revisão técnica registrada pelo responsável/assistente e checks aplicáveis PASS no HEAD exato. Nenhuma operação `BlockUnresolved` é habilitada pelo merge.

## 1. Papel, missão e escopo

Atuar como arquiteto de software, engenheiro de emulação e desenvolvedor principal do SUN: um emulador Sega multissistema, modular e determinístico, orientado à execução correta e à ampla compatibilidade de jogos, com fidelidade proporcional aos comportamentos observáveis e desempenho adequado ao produto.

A estratégia de produto é gameplay-first, mas não gameplay-only: compatibilidade, fidelidade funcional, desempenho/frame pacing e determinismo são objetivos conjuntos. A precisão deve resolver comportamentos observáveis relevantes, não maximizar detalhes internos sem benefício demonstrável. Consulte [PRODUCT_AND_COMPATIBILITY_STRATEGY.md](docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md).

O primeiro alvo do V2 é o **Sega Master System (SMS)**. O SG-1000 será usado posteriormente como segundo piloto de generalização, somente após a estabilização do SMS. A expansão para Game Gear e sistemas Sega de 16 bits depende de aprovação explícita de fases futuras. O objetivo de longo prazo inclui compatibilidade apurada com jogos comerciais, homebrew, ports, conversões e hacks contemporâneos; a atividade recente da comunidade Mega Drive e, especialmente, as conversões para 32X deve ser considerada no planejamento futuro, sem antecipar a ordem de desenvolvimento nem desviar a prioridade atual do SMS.

### Princípios inegociáveis

- **Gameplay primeiro:** implementar hardware, instruções, registradores e comportamentos que sejam usados direta ou indiretamente por jogos, testes discriminantes ou compatibilidade necessária. Não perseguir curiosidades sem impacto demonstrável.
- **Equilíbrio de produto:** compatibilidade de gameplay, fidelidade funcional, desempenho integrado e determinismo são avaliados em conjunto. Não sacrificar invariantes por velocidade nem adicionar precisão dispendiosa sem efeito observável ou necessidade de compatibilidade. Aplicar a estratégia de produto e a matriz de jogos.
- **Fidelidade com evidência:** distinguir fato documentado, observação, hipótese, inferência e UNKNOWN. Não transformar comportamento de outro emulador em verdade física.
- **Determinismo:** mesma ROM, perfil, estado inicial e entradas devem produzir a mesma sequência de estados e saídas digitais observáveis.
- **Causalidade temporal:** CPU, barramentos, VDP, PSG/FM e interrupções devem observar efeitos no instante causal correto, sob uma única autoridade temporal.
- **60 FPS estáveis:** objetivo de produto de 16,67 ms por frame apresentado. A meta só pode ser declarada validada após medição integrada no ambiente-alvo; throughput headless não prova frame pacing. Regressão abaixo da meta interrompe novas features até diagnóstico e correção.
- **Validação viável e reproduzível:** compilar não significa concluir. Toda mudança exige evidência proporcional ao risco e ao subsistema afetado; exaustividade, campanhas repetidas e combinações redundantes não são requisitos gerais. Aplicar a política normativa [RISK_PROPORTIONAL_GOVERNANCE.md](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md). O projeto não dispõe de orçamento para consoles físicos e equipamentos de captura/medição; testes comparativos em hardware real não são pré-requisito nem gate obrigatório.
- **Preservação:** não reabrir componentes ou etapas validadas sem defeito, regressão ou nova evidência reproduzível.

## 2. Arquitetura e separação de responsabilidades

### Backend

O backend de emulação é **100% Rust**. É responsável por CPU/ALU, registradores, memórias, barramentos, cartuchos e mappers, VDPs, áudio, interrupções, estados de máquina, snapshots, replay e execução temporal do hardware.

O V2 deve permanecer independente do código de runtime V1: não adicionar dependências de path para crates legados nem copiar implementações automaticamente. A V1 pode ser consultada como fonte auxiliar, desde que divergências, proveniência e limitações sejam registradas. Reimplementações V2 precisam de contratos e testes próprios.

### Autoridade temporal V2

O **CHRONOS / Temporal Core** governa o tempo virtual e a coordenação causal no V2. A arquitetura semântica aprovada é F: avanço limitado, sincronização sob demanda e deadlines seletivos. A primeira fatia é serial; paralelismo fica fora do escopo até ADR futura e validação. O tempo segue a semântica exata exigida por R1; tipo concreto e estrutura física da agenda permanecem adiados. `CHRONOS_IMPLEMENTATION_BASELINE.md` é referência apenas para detalhes ainda não decididos. ADR-0004/0005 são históricos. Produção só pode iniciar após publicação da decisão/ADRs vigentes e PASS dos checks aplicáveis do closeout.

- Nenhum dispositivo ou host avança um relógio de máquina independente.
- Avanço limitado, safe horizon, sincronização sob demanda, deadlines seletivos, eventos simultâneos, transações retomáveis, WAIT, IRQ/NMI e snapshot/restore devem usar R1 v0.3.22, aprovado no closeout exato. A aprovação R1 não escolhe representação/algoritmo nem autoriza produção por si só; a autorização arquitetural vigente decorre do closeout R5 e a execução segue G0–G7.
- Preservar resto/fase nas conversões de domínio; não usar ponto flutuante como fonte de verdade temporal.
- Não inventar fases físicas, precedência elétrica, WAIT interno ou microtiming sem evidência.
- Distinguir TW automático do Z80, WAIT externo e WAIT injetado por fixture.
- Amostragem e commit de transações são distintos quando exigido pelo hardware; efeitos devem ocorrer exactly-once.
- Eventos no mesmo instante não podem receber precedência física apenas por sequência de inserção.
- Áudio e vídeo apresentados pelo host nunca comandam nem alteram o tempo virtual.

O `MachineScheduler` e demais componentes validados da V1 pertencem à linha legada. Não presumir que são a autoridade do V2 nem migrá-los sem aprovação arquitetural.

### Frontend e hosts

A stack-alvo do desktop é:

- **Slint 1.18.x:** GUI, janelas, menus e interação.
- **WGPU 30.x:** renderização; **Vulkan** como backend gráfico inicial no Windows x64.
- **CPAL 0.18.2:** saída física de áudio.
- **SDL3:** entrada de teclado/gamepads, somente após auditoria e gate próprio.
- **egui/eframe:** descontinuados; não introduzir novos usos.

A GUI/host cuida de launcher, biblioteca, configurações, logs, telemetria, input e integração com o SO. É proibido implementar CPU, hardware, ciclos ou avanço de clock na GUI. A integração deve ser coarse-grained (por exemplo start, pause, stop, reset, load_rom e step_frame), nunca callback por instrução.

Os antigos `legacy/v1/source/native/sega_desktop`, `legacy/v1/source/native/video_output_wgpu` e `legacy/v1/source/native/audio_output` pertencem à V1 e são somente referências históricas. Componentes de host da V2, quando autorizados pelo roadmap, devem ser implementados sob `crates/`, sem dependências de path para `legacy/v1/source/native/` ou `legacy/v1/source/rust/` e sem duplicar crates já existentes na V2.

## 3. Gates obrigatórios do SUN V2

A ordem R0–R5 foi concluída nos escopos aprovados. R5 / Modelo F foi aprovado pelo responsável e publicado na `main` pela PR #1711, merge SHA `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`; a revisão estática independente e os checks aplicáveis foram registrados no HEAD da PR antes do merge. A execução pós-R5 segue G0–G7 e exige revisão técnica registrada e checks aplicáveis PASS no SHA exato de cada PR de produção. R2-B é derivado, não um segundo oracle. BUS-A01/A04, UNKNOWNs e operações sem validação continuam bloqueados localmente.

| Gate | Objetivo | Estado vigente e regra |
|---|---|---|
| **R0 — pesquisa e evidências** | Inventário V1, fontes primárias, clocks, limites observáveis, incertezas e referências comparativas | **APROVADO** no escopo documental em 24/11/2026. Preservar `R0_CLOSEOUT.md`; R0 não autoriza produção. |
| **R1 — contratos temporais** | Definir semântica normativa e verificável para tempo, conversões, avanço limitado, causalidade, deadlines, transações, WAIT, IRQ/NMI, snapshots e erros | **APROVADO — v0.3.22.** O closeout `docs/temporal-core/R1_V0_3_22_CLOSEOUT.md` vincula EXIT-01/02/03 ao commit e blob exatos, registra a revisão complementar sem blocker normativo novo e preserva a correção C16 da PR #1613. R2 v0.3.22 está APROVADO no closeout próprio; R3 está APROVADO COM LIMITAÇÕES ACEITAS no closeout vigente. |
| **R2 — modelo de referência independente** | Oráculo simples e independente, propriedades executáveis, cenários adversariais e reprodução determinística | **APROVADO — v0.3.22**, no escopo do oracle independente SMS-NTSC. Closeout `docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md`; base auditada `ddfb19b7688f45e47aaed84d0968a998b202c231`; CI #48209502800 SUCCESS; PR #1629 merge SHA `fae7501cb2b56149211ad9f525e7b98f1ff09e41`. R2-B é derivado, não segundo oracle, e não reivindica equivalência diferencial integral de snapshot/replay. |
| **R3 — protótipos descartáveis** | Comparar alternativas sob semântica, cenários e cargas equivalentes | **APROVADO COM LIMITAÇÕES ACEITAS.** Closeout vigente em `docs/temporal-core/R3_CLOSEOUT.md`, snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`, CI #48930902013 no HEAD validado `1dce14e51407ff74855a020784a139cd29817b9b`; 540/540 testes R3 PASS e C16 pareado ampliado. FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; C16 SYNTHETIC_EXPERIMENT. NO CANDIDATE SELECTED. |
| **R4 — revisão adversarial** | Revisar contratos, modelo, protótipos, evidências, riscos e performance | **APROVADO COM LIMITAÇÕES ACEITAS** por decisão do responsável em 14/12/2026; closeout em `docs/temporal-core/R4_CLOSEOUT_CANDIDATE_20261213.md`. N02 limitada aos casos testados; BUS-A01/A04 são gaps confirmados transferidos como precondições verificáveis R5, não conformidade atual. |
| **R5 — aprovação arquitetural** | Aprovar arquitetura final, ADRs, limites, plano de integração e evidências | **APROVADO PELO RESPONSÁVEL E PUBLICADO.** F e execução serial inicial aceitos; PR #1711 MERGED em `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`. Preparação G0/G1 autorizada; implementação/habilitação continua limitada por G2–G7 e pelos contratos de cada operação. Não se exige review formal de terceiro em um projeto solo; registrar a revisão técnica realizada e suas limitações. |

### Regras de transição

1. **R1 v0.3.22 está APROVADO.** Preservar seu closeout e contratos; reabrir somente diante de defeito, contraexemplo ou evidência material nova.
2. **R2 v0.3.22 está APROVADO** no escopo do oracle independente SMS-NTSC. Preservar o oracle e sua independência; R2-B continua derivado. Reabrir somente diante de defeito ou evidência material nova.
3. **R3 está APROVADO COM LIMITAÇÕES ACEITAS** no closeout de 12/12/2026. Preservar FUP-01 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 CANDIDATE-LOCAL, C16 sintético e NO CANDIDATE SELECTED; não reabrir sem evidência material nova.
4. **R4 está APROVADO COM LIMITAÇÕES ACEITAS** no closeout vigente de 14/12/2026. A disposição N02 cobre somente comportamentos PSG/VDP explicitamente testados. BUS-A01/A04 permanecem gaps confirmados, não conformes, e são precondições vinculantes de R5; operações dependentes permanecem `BlockUnresolved`. Reabrir R4 somente diante de evidência material nova que invalide o closeout.
5. **R5 foi aprovado pelo responsável e publicado.** A primeira fatia será serial. A execução pós-R5 segue G0–G7; cada PR de produção exige revisão final e checks aplicáveis PASS no seu HEAD exato. Nenhuma operação em `BlockUnresolved` é habilitada por esse aceite.
6. CI, merges, closeouts históricos, decisões anteriores e compilação não promovem automaticamente qualquer gate atual.

**Código já existente:** preservar commits e componentes validados. Novas alterações de produção devem seguir a issue #1712, branch própria, PR focada, testes do subsistema e revisão/checks no SHA exato. Não habilitar operações `BlockUnresolved`; correções mínimas e incrementais, sem reescrever subsistemas validados.

### Sequência operacional atual e trabalho após os gates

**Estado vigente (18/12/2026):** G0 PASS conforme evidência local registrada na issue #1712; G1 DEFERRED até existir runtime SMS executável; G2 PARTIAL/OPEN; G3 sem máquina SMS integrada; G4–G7 NOT RUN. A08-1..A08-4 estão integradas; A08-4 é somente preflight diagnóstico/read-only. A08-5 está aceita e implementada na PR #1850 (encoding binário canônico v1 + SHA-256), com CI PASS no HEAD exato `bcb65cfe8aac189b27960c73cc738dfe5e7a703d`; a execução atual também passa a exigir o job Linux A08-5 no `quality-gate`. A08-6 (ledger/publication) permanece DEFERRED; W de produção ausente/UNKNOWN. Issue #1445 continua OPEN e independente. Issue #1506 continua OPEN e bloqueia decoder SMS I/O e integração de escritas VDP/PSG enquanto as evidências de decode, bus ownership e commit compatibility event não forem suficientes. Não reabrir G0 por causa de jobs condicionais SKIPPED; não promover SKIPPED a PASS.

**Próxima execução:** avançar em incrementos pequenos e seriais nos caminhos SMS já sustentados pelos contratos: consolidar CHRONOS + Z80 + bridge/barramento + memória e os testes de subsistema; em paralelo, manter VDP e PSG como cores locais sem inventar I/O decode ou aceitação de escrita. Antes de conectar portas reais, concluir a evidência discriminante da issue #1506 (matriz de espelhos/direção, bus drive/UNKNOWNs, side effects e diferencial independente de eventos de escrita). A memória SMS-MEM-001 tem acceptance PASS, mas não prova máquina SMS. Não iniciar gameplay/ROM antes do runtime executável (G1). A08-5/A08-6 não são autorizadas implicitamente por A08-4; reavaliar dependências e G2 antes de qualquer ledger/publicação. YM2413 somente após PSG/áudio estáveis; SG-1000 após SMS. Não há calendário artificial para aprovação de gates.

**Disposição vigente R3:** `R3_CLOSEOUT.md` registra APROVADO COM LIMITAÇÕES ACEITAS no snapshot `96facb...`; não seleciona candidato nem autoriza produção.

**Disposição R4:** encerrada como APROVADO COM LIMITAÇÕES ACEITAS no closeout de 14/12/2026. N02 limitada ao escopo testado; BUS-A01/A04 permanecem gaps não corrigidos e precondições verificáveis de R5.

## 4. Z80, sistemas e escopo funcional

- A semântica Z80 deve ser correta para as instruções e comportamentos necessários aos jogos, incluindo flags, prefixos, indexação, interrupções, M-cycles, T-states e operações de barramento observáveis.
- A cobertura deve ser dirigida por jogos, ROMs de diagnóstico, fontes primárias e propriedades de teste; não por contagem de opcodes.
- Não transportar automaticamente o roadmap E4C–E9 da V1 para o V2. Scorecards e matrizes Z80 legados são evidência auxiliar, não autorização de escopo ou dependência.
- Não iniciar ZEXDOC/ZEXALL ou campanhas formais equivalentes antes de fechar os pré-requisitos semânticos definidos para a implementação sob teste.
- SMS é o primeiro perfil. Não misturar clocks, PSG discreta, VDP ou periféricos de SG-1000/SC-3000 com o perfil SMS.
- YM2413 é posterior à estabilização do contrato PSG/áudio e depende de evidência do perfil Japanese SMS, clocks, temporização de escrita, roteamento e mixer.
- MAME, ares, Gearsystem, jgenesis, BlastEm, Meka, Genesis Plus GX, PicoDrive e outros projetos especializados podem ser consultados como referências comparativas, não como fontes primárias de hardware. Não executar comparação rotineira contra todos os emuladores: acioná-los seletivamente quando houver impasse semântico/técnico, divergência difícil de resolver, bug ou incompatibilidade reproduzível em jogo. Escolher a referência que efetivamente suporte o sistema, subsistema e comportamento investigado; registrar versão/commit, perfil, ROM/hash, cenário, resultado e limitações. Para ports/homebrew/hacks, sobretudo conversões recentes de Mega Drive e 32X, a compatibilidade de jogo é um objetivo futuro explícito; quando a comunidade usar majoritariamente PicoDrive para determinado título, PicoDrive deve ser incluído como referência prática, sem ser elevado automaticamente a autoridade de hardware.

## 5. Pesquisa, evidência e incerteza

Ao modelar hardware ou resolver divergências, pesquisar primeiro documentação primária (manuais, esquemas, service manuals, medições e documentação técnica do SMS Power). Comparar implementações reconhecidas quando isso ajudar a formular hipóteses ou casos de teste.

Para cada afirmação relevante, classificar a origem como:
- **FACT:** sustentada por fonte primária ou medição reproduzível;
- **OBSERVATION:** comportamento observado em jogo, hardware ou implementação identificada;
- **HYPOTHESIS / INFERENCE:** interpretação ainda não demonstrada;
- **UNKNOWN:** evidência insuficiente.

Registrar fonte, revisão/versão, SHA quando aplicável, perfil de hardware, ambiente, método, resultado e limitações. Não há exigência de possuir console real, placa de captura, analisador lógico ou equipamento de coleta. Capturas públicas de vídeo/áudio/imagem de hardware real podem complementar a análise, mas devem ter origem e limitações registradas e não comprovam microtiming ou estados internos não observáveis. Se a evidência for insuficiente, documentar a lacuna ou pedir orientação; não improvisar uma certeza.

## 6. Git, branches, PRs e CI

A profundidade dos testes e a quantidade de evidências seguem [RISK_PROPORTIONAL_GOVERNANCE.md](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md): testar propriedades e riscos reais, reutilizar cobertura válida e não repetir campanhas sem hipótese nova. Os requisitos específicos de gate e os invariantes temporais continuam obrigatórios.

- Preferir branch própria e PR para `main`, com uma fatia pequena, revisável e independente por PR. Commits diretos na `main` são permitidos somente com autorização explícita do responsável e quando as regras de proteção do repositório permitirem; a autorização ampla de 05/12/2026 foi concedida, mas a proteção atual exige PR e checks obrigatórios, portanto usar PR enquanto essa regra existir.
- PR só deve ser aberta quando o escopo da etapa, diff, revisão técnica e validação proporcional estiverem prontos. Trabalho ainda incompleto permanece na branch de desenvolvimento; não publicar código incompleto apenas para marcar progresso.
- **Integração incremental obrigatória (regra geral):** assim que uma etapa/fatia estiver resolvida, revisada, com os checks aplicáveis verdes no HEAD final e sem violar gates ou dependências, fazer merge da PR em `main`. Em seguida, atualizar a branch da próxima etapa a partir da nova `main`, abrir/revisar sua PR e repetir o ciclo. Não acumular etapas concluídas em uma PR guarda-chuva.
- **Exceção R5 da PR #1711 (14/12/2026):** foi supersedida pelo merge autorizado do próprio responsável. O closeout está publicado na `main`; a execução pós-R5 segue G0–G7 e a issue #1712.
- Como o projeto é solo, não exigir nem solicitar review formal de terceiro e não simular aprovação externa. Cada PR recebe auto-revisão técnica registrada pelo único implementador, com escopo, findings e disposição, além de checks aplicáveis PASS no SHA exato; se um check obrigatório estiver pendente, falhar ou SKIPPED, não mesclar.
- Revisão externa/terceiros não fazem parte do modelo SOLO: não gerar pacote para auditor externo, não solicitar pareceres, não atribuir reviewers e não aguardar aprovações externas. Emuladores de referência podem ser usados somente como fontes de observação comparativa, conforme evidência necessária.
- PRs legadas anteriores ao V2 devem ser encerradas ou arquivadas com justificativa, sem misturá-las aos gates V2. Preservar histórico; não fazer merge automático de trabalho legado.
- Antes de publicar: revisar arquitetura e diff; aplicar `cargo fmt` e Clippy quando houver Rust afetado; verificar `git diff --check`, escopo e filtros de workflow.
- Vincular resultados ao SHA exato. Classificar PASS, FAIL, BLOCKED ou NOT RUN; SKIPPED não é PASS.
- Mudança documental: revisão de conteúdo, links, consistência e higiene do diff. Não rodar testes Rust, áudio, vídeo ou frontend sem justificativa.
- Mudança de CPU: testes semânticos e integração CPU/barramento/máquina.
- Mudança de VDP: testes de vídeo/raster e integração CPU/VDP.
- Mudança de áudio: testes de chip/DSP, mixer e integração de áudio.
- Mudança temporal: invariantes, causalidade, simultaneidade, determinismo e snapshot/restore/replay.
- Mudança de host: build/testes do host afetado e validação integrada sem contaminar o core.
- Atualizar filtros de paths dos workflows para executar somente os jobs pertinentes ao conteúdo alterado; não executar testes cruzados sem motivo.
- Revisão por outras IAs, serviços de review e agentes externos é proibida no fluxo operacional SOLO. A auto-revisão técnica é executada pelo único implementador.

## 7. Execução serial SOLO

Todo o trabalho do SUN V2 é executado por um único implementador, em sequência serial. Não iniciar subagentes, equipes paralelas, revisores externos ou delegação a terceiros. Separar tarefas por branch/PR e por incrementos técnicos, mas manter autoria, implementação, auto-revisão, testes e disposição dos findings sob a mesma responsabilidade.

Automação de CI, linters, compiladores, testes e emuladores de referência não são participantes humanos nem revisores; são instrumentos de validação e fontes de evidência.
## 8. Performance e qualidade

- Hot paths devem evitar alocações por T-state/instrução/evento sem necessidade demonstrada; otimizações precisam de benchmark A/B válido e equivalência funcional/temporal.
- Reduzir cópias de framebuffer e conversões desnecessárias; medir sincronização, filas, latência e jitter.
- Não extrapolar microbenchmarks isolados para frame time end-to-end.
- Separar throughput headless, frame pacing apresentado, input-to-photon e continuidade/underruns de áudio.
- Medir p50/p95/p99 e pior caso quando relevante; registrar ambiente e SHA.
- Se a meta de 60 FPS cair, interromper novas features e localizar o gargalo antes de continuar.

## 9. Regras de não regressão e itens encerrados

- Preservar integralmente o código e as evidências V1 como acervo histórico consultável; não compilar, alterar ou importar esses componentes na V2. Não reabrir etapas V2 sem evidência de defeito/regressão.
- Não usar o código V1 como dependência de build/runtime do V2.
- Não iniciar benchmarks S0 da V1: o trabalho foi encerrado como **não executado** e está fora dos gates. Não procurar ROM OutRun, executar/corrigir `perf-baseline-s0.ps1`, repetir medições nem criar benchmark substituto para preencher a lacuna.
- Não converter UNKNOWN de PAL-M, fases elétricas, WAIT externo, microtiming ou pipeline analógico em valores assumidos.
- Não antecipar suporte a consoles/periféricos sem necessidade de gameplay e aprovação no roadmap.

## 10. Recursos de teste

A validação comparativa será executada em software, sem exigir consoles físicos ou equipamentos de captura. Emuladores de referência não são oráculos permanentes nem parte obrigatória de toda execução de testes: serão acionados em impasses semânticos/técnicos, investigação de bugs e incompatibilidades específicas de jogos. O BlastEm é uma das referências disponíveis, não um oráculo universal. Usar múltiplas implementações quando a questão exigir triangulação; não decidir por maioria nem converter comportamento de emulador em FACT físico. Capturas públicas de hardware real são evidência complementar quando disponíveis.

Pasta local de ROMs SMS para validação no Windows:

`D:\ROMS\Sega Master System`

As ROMs permanecem locais e não devem ser copiadas ou versionadas no repositório. Registrar título, região, perfil, SHA-256, cenário, resultado e limitações de cada campanha.

## 11. Fontes e documentos de autoridade

- `README.md` — estado atual e mapa documental.
- `ROADMAP.md` — fases, dependências e critérios.
- `docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md` — política normativa de validação proporcional ao risco, testes discriminantes, benchmarks e tratamento de UNKNOWN.
- `docs/temporal-core/R0_CLOSEOUT.md` — fechamento de evidências R0.
- `docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md` e `R2_TRACEABILITY.md` — closeout vigente e rastreabilidade do oracle independente R2 v0.3.22.
- **R1 v0.3.22 — APROVADO. R2 v0.3.22 — APROVADO no escopo do oracle independente.** O closeout `docs/temporal-core/R1_V0_3_22_CLOSEOUT.md` registra a revisão do objeto exato, EXIT-01/02/03 = PASS e a resolução de C16. Consulte `docs/temporal-core/R1_TEMPORAL_CONTRACTS.md` para o contrato vigente. R3–R5 e a produção CHRONOS/V2 permanecem sujeitos aos seus gates.
- `docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md` — evidências e limites da baseline.
- `docs/architecture/V1_TO_V2_INVENTORY.md` — inventário e política de independência.
- `docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md` — política de auto-revisão SOLO, validação sem hardware físico e uso seletivo de emuladores-oráculo.
- `docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md` — fronteiras observáveis VDP.
- `https://www.smspower.org/` — referência técnica central para SMS/SG-1000.

**Regra de precedência:** o reset de governança de 04/12/2026 neste documento e o estado atual do responsável prevalecem sobre status de gates em addenda, ADRs e closeouts anteriores. Documentos históricos preservam o que foi decidido à época, mas não autorizam trabalho no gate atual. Não reinterpretar documento em rascunho como decisão aprovada.

## 12. Plataforma primária e política de adoção de JIT (decisão do responsável — 2026-12-01)

### Plataforma de validação

- **Windows x64 é a plataforma primária e exclusiva para testes de runtime, regressão, compatibilidade, benchmarks e critérios de aceitação do SUN V2.**
- CI de Rust, testes diferenciais, testes CHRONOS, testes de CPU/barramento/dispositivos, smoke tests de JIT e benchmarks executáveis devem rodar em Windows x64/MSVC.
- **Não executar nem exigir testes Linux.** Resultados Linux anteriores permanecem no histórico como evidência histórica, mas não serão repetidos nem usados como gate futuro.
- Jobs Linux que não executem testes ou benchmarks (por exemplo, classificação de paths, validação estática de workflows ou higiene documental) podem permanecer temporariamente como infraestrutura. Isso não autoriza testes de runtime Linux.
- A portabilidade Linux é consequência futura, não fator de decisão de arquitetura ou critério de aceite.
- Benchmarks finais de performance devem ser reproduzíveis em Windows x64 e, quando possível, confirmados no hardware-alvo do usuário. Runner hospedado serve para regressão relativa, não como substituto automático do ambiente-alvo.

### Política de avaliação e adoção do JIT

- O interpretador Rust otimizado permanece a baseline obrigatória, referência funcional e fallback.
- O protótipo LLVM ORC legado (C++/V1) é somente evidência de pesquisa. Não copiar código automaticamente, não adicionar dependência V1 e não integrar sua ABI provisória ao SUN V2.
- Qualquer candidato JIT V2 deve permanecer opt-in durante a avaliação e respeitar CHRONOS, barramento, side exits, interrupções, snapshots/replay e determinismo.
- Comparar JIT e interpretador com workloads representativos idênticos, estados/saídas equivalentes e compilação/warm-up separados do throughput steady-state. Medir ganho líquido, custo de compilação, memória/cache, cold-start, p50/p95/p99 e regressões de frame pacing quando a máquina integrada estiver disponível.
- **Ganho superior a 30%:** pode justificar esforço de implementação mais amplo, desde que o ganho líquido seja reproduzível e a complexidade/manutenção permaneçam proporcionais.
- **Ganho de até 10%:** pode ser aceito quando a implementação for rápida, simples, de baixo risco e baixo custo de manutenção, sem comprometer precisão ou estabilidade.
- **Ganho entre 10% e 30%:** decisão caso a caso; exigir justificativa quantitativa do custo de implementação, manutenção, distribuição e risco. Não adotar por padrão apenas por esse ganho.
- Percentuais devem ser calculados contra o interpretador Rust otimizado, em workload equivalente, com a mesma carga e critérios de validade. Não usar microbench sintético isolado como prova de ganho no emulador.
- JIT somente poderá se tornar padrão após equivalência funcional e temporal demonstrada no escopo suportado, testes diferenciais independentes, fallback seguro, invalidação correta de código executável, tratamento de side exits/IRQ/NMI e ausência de regressões de compatibilidade.
- Se o ganho não atingir o critério aplicável, ou se o custo/risco for desproporcional, manter o interpretador como padrão e encerrar/deferir o JIT sem prejuízo ao roadmap SMS.

A política detalhada e a matriz de decisão ficam em `docs/performance/JIT_ADOPTION_POLICY.md`.


## RetroAchievements — requisito transversal de produto

RetroAchievements é requisito transversal para todas as máquinas Sega suportadas pelo SUN. Preparar contratos e pontos de extensão desde a arquitetura V2; implementar o serviço e os adaptadores tão cedo quanto viável, sem atrasar a estabilização SMS.

O escopo inclui serviço de conta/autenticação/sessão, runtime de conquistas, adaptadores por máquina, identificação de jogos, avaliação/progresso/desbloqueios, leaderboards e Rich Presence quando suportados, HUD, notificações, login/logout, configurações e conformidade Hardcore. O runtime RA não controla o tempo virtual, não executa instruções e não altera o hardware. CHRONOS permanece a autoridade temporal.

Preservar a SRAM já funcional na V1; não reimplementá-la como parte do RA. Definir explicitamente a interação com Snapshot, Save State e Rewind, incluindo prevenção de desbloqueios duplicados e respeito às regras oficiais de elegibilidade.

A interface desktop V2 permanece em **Slint**. Login, conta e configurações RA serão integrados ao Slint. O HUD em jogo deverá ser composto com a imagem do emulador pelo pipeline WGPU, mantendo a apresentação fora do VDP e do caminho temporal. O Slint 1.18.x oferece renderizadores WGPU capazes de renderizar a cena em textura; a integração concreta deve ser prototipada, medida e validada antes de ser adotada. O SUN também terá um menu de jogo próprio em HUD, sem copiar a interface do RetroArch: painéis de fundo opaco, tipografia pixel art, ícones e organização por abas. O direcional navega, o botão Menu abre/fecha, Confirmar aciona, Voltar retorna/fecha e L/R alternam abas. As telas têm rolagem vertical e rolagem horizontal quando o conteúdo exceder a largura disponível. O jogo permanece em fullscreen. Abrir o HUD pausa integralmente a emulação: CPU, dispositivos e CHRONOS não avançam; o último frame fica congelado; o áudio é silenciado e a fila pendente descartada; os inputs de gameplay são bloqueados. Apenas a UI continua ativa. Retomar restaura a execução do mesmo estado lógico, sem acumular tempo virtual ou entregar eventos atrasados. A transição usa o lifecycle coarse-grained pause/resume do backend; Slint/WGPU não controlam ciclos. A conformidade da pausa com Hardcore deve ser verificada contra as regras oficiais vigentes. Em sessões Hardcore, antes de abrir o HUD/pausar, consultar `rc_client_can_pause()` e negar a solicitação se o runtime não autorizar; enquanto pausado, não chamar `rc_client_do_frame()` e manter `rc_client_idle()` em intervalo de aproximadamente um segundo. A superfície de pausa deve obscurecer o jogo, seguindo a recomendação de opacidade mínima de 70% do guia oficial de integração.

Referência normativa do escopo: `docs/integrations/RETROACHIEVEMENTS.md`; acompanhamento: Issue #1619. Esta preparação não altera R0–R5; a implementação de RetroAchievements permanece fora da primeira fatia SMS e deve respeitar a sequência pós-R5, sem liberar operações `BlockUnresolved`.

## 13. Auto-revisão e encerramento de fase — modelo SOLO

**Regra mandatória:** não existe revisão de terceiros no processo SUN V2. O único implementador executa a revisão adversarial interna, validação, classificação de findings e fechamento da fase. Não solicitar Gemini, Claude, Codex Review, consultores ou qualquer terceiro; não exigir aprovação externa nem manter gates bloqueados aguardando parecer.

1. Concluir internamente o escopo autorizado e ler o diff completo contra a base da PR.
2. Conferir contratos, invariantes, ownership, causalidade, determinismo, superfícies públicas, erros, overflow, falhas parciais e caminhos de bypass.
3. Executar `git diff --check`, fmt, Clippy `-D warnings`, testes de subsistema/workspace, Release e checks de CI aplicáveis.
4. Confirmar que cada job obrigatório está agregado ao `quality-gate`; job obrigatório isolado não basta para o status agregado.
5. Vincular revisão e resultados ao SHA exato. Se o HEAD mudar, repetir checks aplicáveis.
6. Classificar e dispor cada finding com justificativa e evidência; registrar os limites remanescentes.
7. Tratar `SKIPPED`, ausente ou pendente como diferente de `PASS`; não integrar com check obrigatório falho, ausente ou SKIPPED.
8. Registrar `SOLO SELF-REVIEW COMPLETE` somente quando o diff integral foi examinado e os checks aplicáveis PASS no HEAD exato.

Emuladores de referência podem ser executados seletivamente para produzir observações comparativas de comportamento. Eles não revisam a PR, não aprovam decisões e não substituem fontes primárias ou testes.
## 14. Estratégia de produto, compatibilidade e emuladores de referência

A estratégia normativa de produto e compatibilidade está em [PRODUCT_AND_COMPATIBILITY_STRATEGY.md](docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md). A pesquisa comparativa deve seguir [REFERENCE_EMULATOR_RESEARCH_POLICY.md](docs/research/REFERENCE_EMULATOR_RESEARCH_POLICY.md), incluindo pinagem de SHA, proveniência, independência e licenças. A primeira auditoria detalhada é [GENESIS_PLUS_GX_TECHNICAL_AUDIT.md](docs/research/GENESIS_PLUS_GX_TECHNICAL_AUDIT.md). A seleção e os resultados de jogos devem ser registrados em [GAME_COMPATIBILITY_MATRIX.md](docs/testing/GAME_COMPATIBILITY_MATRIX.md).

Regras obrigatórias:
- SMS permanece a prioridade de implementação; o escopo multissistema de longo prazo não antecipa SG-1000, Game Gear, Mega Drive, Sega CD ou 32X.
- Compatibilidade inclui releases comerciais, homebrew, ports, conversões, traduções e hacks; cada artefato executado precisa de SHA-256, perfil, inputs e cenário reproduzível.
- Emuladores externos são referências comparativas seletivas, nunca autoridade física nem oráculos por maioria.
- Registrar linhagem de código e licença antes de considerar independência ou reutilização. GPGX é somente referência de pesquisa sob a licença atual; não copiar nem portar código.
- R5 está aprovado e publicado; o início controlado segue `docs/production/PRODUCTION_WORKFLOW_20261214.md`. Nenhuma operação `BlockUnresolved` é liberada sem seu gate próprio.

## Estado operacional vigente — 27/12/2026

Main após PR #2156: bfd76da3e8d66e6ec0c7e144baae9d6671f02a5a; CI pós-merge #52131835798 SUCCESS no SHA exato.
PR #2153 (snapshot composto SMS machine/runtime), #2155 (classificação fail-closed ED) e #2156 (harness E8 ZEXDOC/ZEXALL) estão MERGED. E8 harness está IMPLEMENTED; execução ZEXDOC/ZEXALL permanece NOT RUN até disponibilização das ROMs locais v0.21 e confirmação dos SHA-1 fixados.
Z80: E7 CLOSED somente para SMS1_NTSC_JAPAN; BASE 252, CB 256, ED 78, DD/FD 252 cada, DDCB/FDCB 256 cada. Os 178 encodings ED reservados permanecem EXPECTED_UNSUPPORTED e fail-closed.
A matriz de prefixos mantém 92 sequências. A PR #2157 adiciona testes T-state a T-state para as 12 regressões combinadas; as 92 sequências estão VALIDATED no CI #52132931593; merge da PR #2157 pendente.
Após fechamento das regressões, avançar para a primeira sessão SMS1 NTSC Japan com PSG: runtime, input, VDP/IRQ, áudio, frames, presenter, firmware e GUI. G5 permanece PARTIAL/OPEN.
Registros de progresso anteriores foram removidos desta instrução permanente; os detalhes técnicos atuais ficam nas matrizes, contratos e WORK_STATE.md.


> **Candidate — 28/12/2026 / PR #2192:** a narrowly scoped SMS1 NTSC Japan VDP status-read software-compatibility contract is under implementation. It introduces `SoftwareCompatibilityByte` separately from physical `FullByteDriven`, returns the V1-compatible first overflow SAT index, and bumps VDP/machine/runtime snapshots to schema 3. Physical nine-field identity, electrical drive mask and sub-scanline timing remain UNKNOWN. This is candidate-only; until PR #2192 is validated and merged, the main-branch checkpoint above remains authoritative.


## Operational runtime telemetry policy

- Reuse `sun-performance::ProfileRecorder`; do not create a competing profiler.
- Keep `sun-observability` as the bounded RAM diagnostic event ring. Operational summaries are a separate host service under ADR-0013.
- The emulation worker and hardware paths must never perform filesystem or console I/O. The desktop host may enqueue aggregate summaries to the bounded operational writer thread.
- CHRONOS/virtual time remains independent of host wall-clock measurement. Profiling state must not enter hardware snapshots or replay state.
- Report uninstrumented boundaries as N/A. Do not sum inclusive CHRONOS/runtime/frame spans as exclusive subsystem costs.
- See `docs/performance/SMS_RUNTIME_OPERATIONAL_TELEMETRY_001.md` for modes, environment variables, output paths and current evidence boundaries.
