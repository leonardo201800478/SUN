> **Checkpoint operacional confirmado — 25/12/2026:** `main` = `f1404236d3e5b8ddd042b0ad568d7c3cf984c4cb`. PR #2111 (Z80 ED LD A,I/R e aliases RETN/RETI) e PR #2112 (RAM control port $3E, bit 4) estão MERGED; CI pós-merge #16717 = SUCCESS no SHA exato de main. Estado detalhado em [OPERATIONAL_STATE_20261225.md](OPERATIONAL_STATE_20261225.md).
>
> **Port Z80 V1 → V2 autorizado pelo responsável em 25/12/2026:** ZiLOG é a autoridade arquitetural; V1 é oráculo comportamental. A autorização permite retomar as instruções restantes em fatias pequenas e sequenciais, sem importar/copiar arquitetura V1, sem promover OBSERVATION/UNKNOWN a FACT e sem iniciar E8/ZEXDOC/ZEXALL antes do fechamento de E7.
>
> **PR #2113 — RRD/RLD:** draft validado no HEAD `f07bdf3a85ceb49ef99d16234f14d82f397cb5af`. SUN V2 CI #16735 = SUCCESS e R4 bus adversarial probes #518 = SUCCESS nesse SHA exato. Jobs condicionais SKIPPED continuam SKIPPED, não PASS.
>
> **Limites/gates:** CHRONOS continua a única autoridade temporal; execução serial. E7 permanece OPEN; E8 permanece BLOCKED. Mapper/production I/O fora das autorizações explícitas, IRQ, raster clock autônomo, PCM, boot completo e gameplay continuam não validados. Preservar `BlockUnresolved` e UNKNOWNs; ROM/BIOS nunca versionadas.
>
> ---
>
>
> **Port Z80 V1 → V2 autorizado pelo responsável em 25/12/2026:** ZiLOG é a autoridade arquitetural; V1 é oráculo comportamental. A autorização permite retomar as instruções restantes em fatias pequenas e sequenciais, sem importar/copiar arquitetura V1, sem promover OBSERVATION/UNKNOWN a FACT e sem iniciar E8/ZEXDOC/ZEXALL antes do fechamento de E7.
>
> **PR #2113 — RRD/RLD:** draft aberto na branch `feat/z80-04-ed-rrd-rld-20261225`. SHA vigente e execuções de CI são acompanhados diretamente na PR, que recebeu correções de formato, estados de continuação, fixture de opcodes e documentação. A validação do HEAD vigente está pendente; não contar execuções anteriores/supersedidas como PASS.
>
> **Limites/gates:** CHRONOS continua a única autoridade temporal; execução serial. E7 permanece OPEN; E8 permanece BLOCKED. Mapper/production I/O fora das autorizações explícitas, IRQ, raster clock autônomo, PCM, boot completo e gameplay continuam não validados. Preservar `BlockUnresolved` e UNKNOWNs; ROM/BIOS nunca versionadas.
>
> ---
>
>
> **Port Z80 V1 → V2 autorizado pelo responsável em 25/12/2026:** ZiLOG é a autoridade arquitetural; V1 é oráculo comportamental. A autorização permite retomar as instruções restantes em fatias pequenas e sequenciais, sem importar/copiar arquitetura V1, sem promover OBSERVATION/UNKNOWN a FACT e sem iniciar E8/ZEXDOC/ZEXALL antes do fechamento de E7.
>
> **PR #2113 — RRD/RLD:** draft aberto na branch `feat/z80-04-ed-rrd-rld-20261225`, HEAD `84c6da8f3da2989fa6e953a862a0a3f461e8370c`, base `main` no SHA acima. Implementa ED 67/6F em 18T nominais, WAIT, snapshots v27 e testes de replay. CI #16723 pendente; probes R4 #506 em execução. Não classificar gates como PASS até conclusão no HEAD exato.
>
> **Limites/gates:** CHRONOS continua a única autoridade temporal; execução serial. E7 permanece OPEN; E8 permanece BLOCKED. Mapper/production I/O fora das autorizações explícitas, IRQ, raster clock autônomo, PCM, boot completo e gameplay continuam não validados. Preservar `BlockUnresolved` e UNKNOWNs; ROM/BIOS nunca versionadas.
>
> ---
>
>
> **Port Z80 V1 → V2 autorizado pelo responsável em 25/12/2026:** ZiLOG é a autoridade arquitetural; V1 é oráculo comportamental. A autorização permite retomar as instruções restantes em fatias pequenas e sequenciais, sem importar/copiar arquitetura V1, sem promover OBSERVATION/UNKNOWN a FACT e sem iniciar E8/ZEXDOC/ZEXALL antes do fechamento de E7.
>
> **PR #2113 — RRD/RLD:** draft aberto na branch `feat/z80-04-ed-rrd-rld-20261225`, HEAD `832db6f9c97a721a96f9a2453f92ae7456f56a08`, base `main` no SHA acima. Implementa ED 67/6F com continuação 18T, WAIT, snapshots v27 e testes. CI #16718 e probes R4 #501 estão em execução; ainda não classificar os gates como PASS.
>
> **Limites/gates:** CHRONOS continua a única autoridade temporal; execução serial. E7 permanece OPEN; E8 permanece BLOCKED. Mapper/production I/O fora das autorizações explícitas, IRQ, raster clock autônomo, PCM, boot completo e gameplay continuam não validados. Preservar `BlockUnresolved` e UNKNOWNs; ROM/BIOS nunca versionadas.
>
> ---
>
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
> Estado operacional detalhado: [SUN V2 — Operational State 2026-12-20](OPERATIONAL_STATE_20261220.md).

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
> **Cobertura Z80 atual:** além de `DJNZ`, `JR e`, `JR cc`, `CALL nn`, `RET` e `PUSH/POP BC/DE/HL/AF` estão integrados conforme suas slices. `Z80_SNAPSHOT_VERSION = 14`, integrado na PR #1956 (merge SHA `b58aa80187878ee3701298c4c5b16db92c80c515`); WZ/MEMPTR, Q e previous-Q são carriers opcionais, `None = UNKNOWN`, sem atualização por instruções. Isso preserva estado, mas não implementa semântica WZ/Q nem fecha a CPU Z80. Isso não significa CPU completa nem gameplay compatibility. Não reimplementar DJNZ. Não retomar PR #1871/#1864 (ADC/SBC HL,ss) sem autorização expressa. Não selecionar outra família/instrução sem workload e contrato documentados. G1 continua DEFERRED, G2 PARTIAL/OPEN, G3 não fechado; G4–G7 NOT RUN.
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


## Addendum de governança — publicação do candidato R4 (30/11/2026)

A PR #1353 foi mesclada em `main` com autorização explícita do responsável do projeto.

- PR: https://github.com/leonardo201800478/SUN/pull/1353
- HEAD validado da PR: `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`
- Merge commit publicado: `b4a3659a98cfd7efdae27e0f68591fca34f2fc40`
- CI pré-merge vinculada ao HEAD exato: #46420151895 — SUCCESS.
- R3: 490/490 Linux e 490/490 Windows; R2 independente: 256/256 Linux; R2 Python: 256/256 Windows; corpora canônico/replayable/W05 equivalentes; hygiene, change-impact e Rust quality/unit regression PASS.
- Jobs de runtime/hardware (CPAL, SDL3, WGPU, scheduler stress, SMS frame pacing, Z80, PSG, VDP, YM2413 e Rust workspace) foram SKIPPED/NOT RUN; não são PASS.

A revisão Gemini de acompanhamento disponível foi executada contra o HEAD da PR `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`, antes da publicação do merge commit. Seu veredito foi CONDITIONAL, não aprovação de R4/R5. Ela registra ADV-R4-03 parcialmente mitigado, FUP-01/W05 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, e itens ADV-R4-06/07 deferidos. A revisão não incluiu o diff bruto integral contra a base nem logs JSON completos da CI; baseou-se no snapshot, hashes e declarações de CI.

**Obrigação histórica (posteriormente dispensada pelo responsável):** naquele momento, a política previa revisão externa do ZIP completo do SHA exato publicado em `main`. O responsável posteriormente dispensou nova revisão Gemini e marcou R4-001 como WAIVED BY OWNER, não PASS. Este registro não cria obrigação atual de revisão externa; o modelo operacional vigente é SOLO.

**Estado histórico deste addendum (supersedido):** R4 IN PROGRESS — NOT APPROVED e R5 BLOCKED naquele momento. O closeout R4/R5 e a atualização normativa pós-merge ao final deste documento prevalecem.


> **Registros históricos:** todos os addenda de governança e decisões de implementação a partir desta seção descrevem o estado da sequência anterior até 03/12/2026. Expressões como “prevalece”, “autorização” ou “estado vigente” nesses registros são relativas à decisão histórica na data indicada. Para o estado atual, prevalece exclusivamente o cabeçalho e a tabela de gates no início deste arquivo: R0, R1 v0.3.22 e R2 v0.3.22 aprovados; R3 aprovado com limitações aceitas; R4 aprovado com limitações aceitas; R5 aprovado e publicado; execução pós-R5 segue G0–G7.

## Addendum de governança — aceite Gemini de R4 (30/11/2026)

O responsável aceitou formalmente, respondendo “prossiga”, as disposições R4-010/C, R4-011 e R4-012 **com limites** descritos no parecer Gemini de 30/11/2026 e em `docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`.

O aceite não aprova R4 ou R5. W05/FUP-01 permanece PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; P-D/P-E permanecem snapshots candidate-local e não satisfazem isoladamente R1 C11. Eventos causais distintos no mesmo `at_common` permanecem fora do modelo candidato. Hardware físico, runtime Rust e frame pacing não foram validados.

FINDING-R4-PUB-01 foi mitigado por manifesto de proveniência no dossiê R4, com compare do GitHub, patch da PR #1353, run #46420151895, SHA esperado e inventário de IDs/digests dos artefatos. Isso não transforma o ZIP em pacote autossuficiente nem promove resultados SKIPPED a PASS.

**Estado histórico deste addendum (supersedido):** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED naquele momento. O closeout R4/R5 posterior prevalece.


## Addendum de governança — closeout R4 por decisão do responsável (30/11/2026)

O responsável encerrou R4 como **CLOSED — APPROVED WITH ACCEPTED LIMITATIONS** e dispensou nova revisão Gemini do SHA publicado, por considerar que ela repetiria os mesmos findings já conhecidos. Esta decisão prevalece sobre os estados históricos IN PROGRESS / NOT APPROVED registrados acima.

- R4-001: **WAIVED BY OWNER**, não PASS. O parecer Gemini CONDITIONAL existente mantém seu escopo e suas limitações; não é reclassificado como revisão APPROVED do merge SHA.
- R4-003/W05: **CLOSED — PARTIAL, ACCEPTED LIMITATION**. Casos sem contraparte permanecem NOT REPRESENTED / NOT COMPARABLE.
- R4-010/C, R4-011 e R4-012: aceitos formalmente com os limites descritos no closeout R4.
- W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 P-D/P-E candidate-local; hardware/runtime Rust/frame pacing NOT VALIDATED.
- NO CANDIDATE SELECTED permanece. R4 não escolhe P-A/P-D/P-E e não aprova arquitetura final.
- **R5 estava BLOCKED / NOT STARTED naquele momento; foi posteriormente aprovado no closeout R5 abaixo.**
- A regra de não iniciar produção antes de R5 foi satisfeita pelo closeout formal R5 em 30/11/2026.

Não solicitar nova revisão Gemini para repetir os findings já conhecidos. Reabrir R4 somente diante de evidência nova/material que altere a decisão ou revele defeito reproduzível.


## Addendum de governança — início da deliberação R5 (2026-12-01)

Após R4 CLOSED — APPROVED WITH ACCEPTED LIMITATIONS, a deliberação documental R5 foi iniciada na branch `docs/r5-architecture-decision-proposal-20261201`.

- Dossiê: `docs/temporal-core/R5_ARCHITECTURE_DECISION_DOSSIER.md`.
- ADR-0004: proposta de híbrido mínimo; status PROPOSED, não aceito.
- ADR-0005: política semântica de tempo exato; status PROPOSED, codificação concreta ainda não decidida.
- A proposta não declara P-F prototipado/medido nem seleciona P-A/P-D/P-E como implementação.
- P-F ausente, representação numérica concreta, estrutura da agenda e restrições decorrentes de W05/W06/W07/W09 permanecem itens explícitos de deliberação.
- **Estado histórico:** R5 estava IN PROGRESS — PROPOSAL UNDER REVIEW / NOT APPROVED no momento deste addendum; foi posteriormente aprovado e encerrado.
- **Estado histórico:** produção CHRONOS/V2 estava BLOCKED até o aceite dos ADRs e closeout R5; essa condição foi satisfeita em 30/11/2026.
- Nenhum código de produção foi criado nesta etapa; somente documentação.


## Addendum de decisão R5 — 30/11/2026

O responsável aceitou explicitamente a arquitetura CHRONOS híbrida mínima e a política semântica de tempo exato (ADR-0004 e ADR-0005). Também aceitou a ausência de P-F prototipado/medido como risco residual: a composição será validada na primeira fatia vertical integrada, sem exigir experimento P-F descartável anterior.

**Escopo aceito:** avanço limitado por horizonte seguro; sincronização sob demanda; agenda seletiva de deadlines autônomos; caminho causal serial inicialmente; ownership local dos dispositivos; CHRONOS como autoridade temporal comum; host sem autoridade temporal.

**Pendências técnicas obrigatórias antes de congelar implementação:** prova de intervalo/overflow e conversões para a codificação numérica escolhida; testes de preservação de fase/resíduo, diferenciação contra R2 e serialização/restore/replay; benchmark direcionado para escolher estrutura física da agenda. A interface semântica da agenda deve preservar owner, identidade, generation, cancelamento e erros.

**Limitações preservadas:** P-F NÃO PROTOTIPADO/NÃO MEDIDO; R3 NO CANDIDATE SELECTED; W05 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 P-D/P-E candidate-local; R4-001 WAIVED BY OWNER, não PASS; hardware/runtime Rust/frame pacing não validados. Não inventar precedência física nem promover SKIPPED/NOT RUN a PASS.

**Autorização:** após o closeout formal R5, iniciar a primeira fatia vertical integrada SMS (Z80, barramento/memória, VDP e PSG). SG-1000 permanece posterior à estabilização do SMS. Nenhum código de produção foi iniciado por este registro.


## Closeout R5 — decisão do responsável (30/11/2026)

**Estado:** R5 CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS.

O responsável aceitou a arquitetura CHRONOS híbrida mínima, a política semântica de tempo exato e a ausência de P-F prototipado/medido como risco residual. A composição será validada na primeira fatia vertical integrada SMS; não será exigido protótipo P-F descartável anterior.

**Autorização:** iniciar a primeira fatia vertical integrada SMS (Z80 + barramento/memória + VDP + PSG), com CHRONOS como autoridade temporal. O caminho causal inicial é serial. O host permanece fora do controle do tempo virtual.

**Gates técnicos que permanecem obrigatórios durante a implementação:**
- provar intervalo máximo, overflow checked, conversões exatas e preservação de resto/fase para a codificação numérica escolhida;
- comparar propriedades e traces com o modelo independente R2;
- escolher a estrutura física da agenda por benchmark direcionado, mantendo a interface semântica independente dela;
- validar transações suspensíveis, sample/commit exactly-once, WAIT, IRQ/NMI e snapshot/restore/replay nos cortes suportados;
- medir desempenho A/B, p50/p95/p99, throughput headless e frame pacing separadamente;
- manter W05 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 candidate-local e R4-001 WAIVED BY OWNER, não PASS.

P-F não foi construído nem medido. Hardware SMS, runtime Rust integrado, frame pacing e snapshot integral SMS não estão validados por este closeout. SG-1000 permanece posterior à estabilização SMS. Nenhum resultado SKIPPED/NOT RUN pode ser contado como PASS.

## Registro histórico de implementação pós-R5 — 01/12/2026 (SUPERSEDED)

Este registro descreve o estado declarado em 01/12/2026 e é preservado apenas para rastreabilidade histórica. Foi supersedido pelas instruções atuais do projeto e pelo estado dos gates registrado no topo deste documento: R1 e R2 v0.3.22 aprovados; R3/R4 aprovados com limitações aceitas; R5 aprovado e publicado.

- **R4:** CLOSED — APPROVED WITH ACCEPTED LIMITATIONS. R4-001 = WAIVED BY OWNER (não PASS); W05 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED.
- **R5:** CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS. ADR-0004 e ADR-0005 aceitos. P-F não foi prototipado/medido; ausência aceita como risco residual para validação na máquina SMS integrada.
- **Publicação R5:** PR #1364, merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`.
- **Fatia técnica CHRONOS/Z80:** PR #1368, merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`. Inclui `sun-chronos-time`, `sun-z80-core`, `sun-bus-core`, `sun-z80-bus-adapter`, M1/NOP, LD A,n, LD (HL),A e 96 vetores diferenciais R2.
- **CI vinculada:** run #46552335496, HEAD validado `97a87c2c67935b7c12fca75fc104720013c060fc`. Rust workspace regression (fmt, Clippy, testes V2 e regressão do workspace), Rust quality, Actionlint/workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental = PASS. Jobs VDP, PSG, YM2413, R3, frame pacing, desktop e Z80 focused legado = SKIPPED; SKIPPED não é PASS. CI pós-merge #46561137759 no merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1` = SUCCESS nos jobs aplicáveis; VDP/PSG/YM2413/R3/frame pacing/desktop/input e Z80 focused legado = SKIPPED.
- **Limite:** #1368 não entrega a máquina SMS integrada nem conclui F2. Não declara precisão elétrica, compatibilidade de ROM, IRQ/NMI, VDP/PSG, frame pacing ou performance.
- **Próxima atividade:** coordenador CHRONOS e integração da máquina SMS, incluindo mapa/decode, memória/cartucho e snapshot composto; depois VDP SMS1 e PSG SN76489. SG-1000, YM2413 e otimizações continuam fora desta etapa.

**Regra daquele snapshot (01/12/2026):** naquele momento R5 ainda não estava aprovado, e a restrição de não iniciar código de produção CHRONOS/V2 era válida para o estado então vigente. Essa condição foi supersedida pela aprovação formal de R5/Modelo F publicada pela PR #1711 em 14/12/2026. No estado atual, a produção segue os gates pós-R5 G0–G7; a aprovação de R5 não habilita operações que permaneçam `BlockUnresolved`.

## Fechamento da consolidação GitHub — pós-merge

- #1364 e #1368 publicados na main; #1369 atualizou README, PROJECT_INSTRUCTIONS, ROADMAP e contratos Z80.
- #1366/#1367 foram consolidadas em #1368; #1334 foi encerrada após confirmação de cobertura S8 na main.
- #1362/#1363 foram encerradas como DEFERRED, preservando branches, especificações, assets e histórico para fases de host/GUI/CLI.
- Main no fechamento desta consolidação: `d5eef73673c9698b8f1817abd89e1fc987068cd4`.
- CI #46561137759 no merge #1368: SUCCESS nos jobs aplicáveis. SKIPPED permanecem explicitamente fora de PASS.
- Estado final do inventário: zero PRs abertas; branches preservadas; nenhum force push ou commit direto em main.


## Atualização de implementação CHRONOS — fundação do coordenador

O crate `sun-chronos-coordinator` foi adicionado ao workspace V2 para concentrar a política de seleção de limite de avanço e validação dos resultados dos participantes. A camada depende de `sun-chronos-time`; todos os limites recebidos já devem estar convertidos para a linha temporal comum do perfil.

Esta fundação não seleciona estrutura física de agenda, não despacha eventos, não resolve empates físicos, não executa dispositivos e não fornece snapshot integral. Esses itens continuam sujeitos aos contratos R1, comparação independente R2 e benchmark antes de congelamento. Não contar esta fatia como máquina SMS integrada ou Gate F2.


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


## Addendum histórico — closeout R4 e início de R5 (14/12/2026)

O responsável orientou: “correções feitas, finalize a R4 alterando dados se necessário for via Pr e tenha liberdade de publicação na Main, habilite a ultima fase R5 para fechar o projeto e iniciar a programação em si”. Esta decisão encerra R4 como **APROVADO COM LIMITAÇÕES ACEITAS** e inicia a deliberação R5. Ela não transforma findings reproduzidos em conformidade nem dispensa os gates R5 antes de código de produção.

BUS-A01 e BUS-A04 continuam reproduzíveis nos probes registrados: o ledger aceita marcador posterior antes do prefixo e o adapter não retorna o resultado terminal idempotente exigido pelo R1. Não há correção de código registrada nesta atualização. Os critérios de correção/validação e as restrições `BlockUnresolved` constam da matriz R5. N02 é aceita somente para a sequência PSG de 12T e os cinco cenários VDP descritos em seu relatório; flags ativos, read-ahead exaustivo, outras operações/perfis, edges físicos, integração de máquina e runtime continuam UNKNOWN/NOT RUN conforme indicado.

Esse parágrafo registrava o estado de abertura de R5 publicado na PR documental #1697, baseado em main `4eb1c6ffa0a1e99ca3aeb0975477550bd3009436`; está supersedido pelo closeout e merge efetivo da PR #1711. O responsável aprovou F e execução serial inicial; a execução atual segue G0–G7, com revisão final e checks aplicáveis exigidos no HEAD exato de cada PR de produção.

## Diretiva operacional do responsável — testes com ROM (15/12/2026)

**Testes com ROM só podem começar depois que o SUN V2 tiver uma implementação SMS funcional e executável, capaz de iniciar e executar jogos.** Esta diretiva supersede qualquer instrução anterior que transforme ROM, gameplay, captura externa ou manifesto de ROM em pré-requisito para iniciar a implementação de produção.

Até esse marco:
- não executar testes de compatibilidade ou gameplay com ROM;
- não capturar gameplay/áudio em emuladores externos para validar o SUN;
- não abrir campanhas de validação de jogos comerciais, incluindo Kenseiden;
- não preparar manifests ou exigir ROMs como gate de produção;
- desenvolver e testar somente código do emulador, usando unit tests, integração por subsistema e fixtures sintéticas;
- manter hardware/edges sem evidência como UNKNOWN e operações dependentes em `BlockUnresolved`.

Quando a primeira versão SMS estiver implementada e executável, a validação com ROM poderá começar como fase posterior. ROMs e BIOS permanecem locais e nunca devem ser versionadas.


## Estado de implementação — atualização 15/12/2026 (após PR #1729)

A construção incremental está autorizada pelo responsável e deve continuar em branches/PRs próprias, sem limite artificial de quantidade de PRs. Integrar cada unidade assim que a revisão final e todos os checks aplicáveis PASSarem no HEAD exato. Nunca fazer commit direto na main enquanto a proteção do repositório exigir PR.

- PR #1724: BUS-A01/A04 corrigidos nos escopos registrados.
- PR #1725: BUS-A02/A03/A05 implementados nos escopos registrados.
- PR #1726: `LD A,(HL)` (0x7E).
- PR #1727: `LD A,(BC)` (0x0A).
- PR #1728: `LD A,(DE)` (0x1A).
- PR #1729: `LD (BC),A` (0x02) e `LD (DE),A` (0x12).
- HEAD main: `f17b6700e70867c26683955b737ee6727d665776`; CI pós-merge #49559621055 SUCCESS.
- G0 local-clone permanece UNKNOWN até verificação local pelo responsável. G1 de ROM/gameplay está adiado até runtime SMS executável; fixtures sintéticas e testes de subsistemas são permitidos.
- G2 não está fechado: BUS-A06/A07/A08 e integrações associadas permanecem pendentes. Não habilitar operações dependentes sem evidência.
- G3 está em andamento apenas no nível de componentes; CHRONOS, Z80, bus/memory, VDP e PSG ainda não formam uma máquina SMS integrada.
- Não declarar Z80 completo, compatibilidade de jogos, precisão elétrica, frame pacing ou gameplay. SG-1000 continua posterior à estabilização do SMS.


## Estado de implementação — atualização 15/12/2026 (após PR #1731)

- PR #1731 implementa `LD B,n` (0x06), `LD C,n` (0x0E), `LD D,n` (0x16), `LD E,n` (0x1E), `LD H,n` (0x26), `LD L,n` (0x2E) e generaliza `LD A,n` (0x3E) pelo mesmo caminho.
- O operando é lido pelo M-cycle retomável existente; o registrador destino e PC são atualizados somente na amostragem T3.
- Snapshot/restore preserva o registrador destino pendente e valida o endereço de operando contra PC.
- Testes unitários e integração com cartucho sintético cobrem os sete opcodes.
- HEAD main: `4a072548576083e8724387de3990eba691e3a389`; CI pós-merge #49565391727 SUCCESS no SHA de merge `4a072548576083e8724387de3990eba691e3a389`.
- Próxima unidade planejada: `LD (HL),n` (0x36), encadeando leitura imediata e escrita de memória com transações distintas, snapshot/restore e integração sintética. Não introduzir novos edges ou microtiming.


## Estado de implementação — atualização 15/12/2026 (após PR #1737)

- PR #1734 implementa `LD (HL),n` (0x36), com leitura do imediato e escrita via transação distinta; 10 T-states (4+3+3) conferidos com ZiLOG UM008001-1000 p.89.
- PR #1735 implementa `LD BC,nn` (0x01), `LD DE,nn` (0x11) e `LD HL,nn` (0x21), little-endian, com commit no sample do byte alto; SP (0x31) não é modelado.
- PR #1736 implementa `LD (HL),B/C/D/E/H/L` (0x70–0x75), reutilizando o ciclo de escrita existente; 7 T-states (4+3) conforme ZiLOG p.86.
- PR #1737 implementa `LD B/C/D/E/H/L,(HL)` (0x46/4E/56/5E/66/6E); a temporização total permanece UNKNOWN porque a tabela ZiLOG p.83 apresenta `7 (4,6)`, internamente inconsistente. Não inferir estado adicional.
- HEAD main: `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; CI pós-merge #49570510212 SUCCESS no momento desta atualização.
- Próxima unidade planejada: `LD r,r'` entre registradores A/B/C/D/E/H/L, excluindo qualquer transferência que envolva (HL) e HALT (0x76). Usar somente M1 e preservar os UNKNOWNs temporais não pertinentes.


## Atualização operacional — 15/12/2026, após PR #1746

- main atual: `b7e220039855b63f3a92efe05e3f63d7c25ba962`; CI pós-merge #49648244039 SUCCESS.
- PR #1745 MERGED: `LD (nn),HL` (0x22), merge SHA `fcfd0dff3c4d5dd96c64f28ebb7a3abc855a56ca`.
- PR #1746 MERGED: cálculo puro de A(E) com conjunto completo de participantes, conversões previamente válidas e watermark, merge SHA `b7e220039855b63f3a92efe05e3f63d7c25ba962`.
- `C=D` em cancelamento/substituição permanece `IndeterminateCausalOrder`; microstep numérico sozinho não substitui evidência causal tipada/profile-owned. Não permitir mutação nesse caso.
- PR #1747 OPEN: proof tokens de cancelamento/substituição só são emitidos após validar A(E) para a classe específica; integrar somente após revisão final e checks aplicáveis PASS no HEAD exato.
- G2 permanece parcial: BUS-A06/A07/A08 não estão fechados. O cálculo puro e o token de cancelamento não equivalem à integração completa de admissão, provenance tipada, publication, watermark ou snapshot composto.
- G3 permanece em componentes; não há máquina SMS integrada/executável. ROM/gameplay continua adiado até runtime SMS funcional.
- Próximo passo após PR #1747: admissão de publicação de deadlines com exceção controlada `D=P_owner`, microstep e evidência profile-owned; preservar `BlockUnresolved`, UNKNOWNs e ausência de microtiming presumido.


## Atualização operacional — 15/12/2026, após PR #1747

- main: `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`; CI pós-merge #49650321471 SUCCESS.
- PR #1747 MERGED: admission A(E) para cancelamento/substituição. `C=D` continua `IndeterminateCausalOrder` sem binding causal profile-owned.
- PR #1748 OPEN: emissão de tokens crate-private; publicação bruta de deadlines não é mais API pública; helper de publicação direta existe apenas em builds de teste.
- Não permitir consumidores externos criarem proof tokens nem habilitar operações dependentes antes de BUS-A07 (profile provenance), consistência de watermark e BUS-A06/A08.
- Próximo passo: identidade/proveniência tipada e fonte confiável do conjunto de participantes por classe/perfil/revisão; manter publicação/cancelamento/substituição em `BlockUnresolved` no runtime até completar a integração.


> **Atualização operacional — 16/12/2026:** A08-5/A08-6 não são pré-requisitos globais para preparação de componentes que não publiquem W. R4/N02 já delimitou a evidência software-visible de cinco fixtures VDP e da sequência PSG 12T; edges físicas e operações não testadas permanecem UNKNOWN. A integração de I/O depende de fechar a autorização tipada BUS-A07 proposta em [BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md](docs/temporal-core/BUS_A07_DEVICE_IO_COMMIT_AUTHORIZATION_DESIGN_20261216.md). G2 PARTIAL/OPEN; G3 sem máquina SMS composta; G1 gameplay DEFERRED até runtime executável. Não inferir clocks, fases, epochs ou microtiming; preservar `BlockUnresolved`.


## Atualização operacional — autoridade BUS-A07 aceita (17/12/2026)

A ADR `ADR_BUS_A07_ACTIVE_CONTEXT_AUTHORITY.md` foi aceita pelo responsável e integrada pela PR #1793. A autoridade I/O pertence a `sun-device-contracts`; CHRONOS continua autoridade temporal; `sun-sms-machine` deve resolver capabilities somente a partir do contexto ativo. Owner Z80 e generation são identidades distintas; generation é monotônica por linhagem e não pode sofrer wrap.

A PR #1794 implementa o vínculo de software model/profile/hardware/operação/porta/evidência com owner/generation e validação no bus-core. A geração é alocada por `SmsMachineContextAuthority`; a unicidade do owner entre lifetimes/processos permanece responsabilidade do composition root. Esta PR não adiciona registros de produção nem habilita I/O.

G0 PASS; G1 ROM/gameplay DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento (composition root presente, runtime ainda não executável); G4–G7 NOT RUN. Production `IoRead`/`IoWrite` continuam `BlockUnresolved`; registry BUS-A07 vazio; PSG N02 test-only; VDP separado. Nenhum ROM/gameplay/captura externa antes do runtime executável. Não promover UNKNOWNs nem inferir edges, clocks, ratios, fases, epochs ou microtiming.


**Closeout da implementação BUS-A07 (17/12/2026):** PR #1794 MERGED em `008d05f97e0582dff84cb5329dc7371fbe156c17`. Checks aplicáveis no HEAD da PR, R4 bus probes #49942249053 e CI pós-merge #49942457339 concluíram PASS. SKIPPED permanece não-PASS. A implementação continua fail-closed: registry de produção vazio; `IoRead`/`IoWrite` permanecem `BlockUnresolved`; PSG N02 test-only; VDP separado.

## Estado de implementação — atualização 21/12/2026 (após PR #1954)

- Último merge com alteração de runtime após PR #1954: `1575bd16118a9fd7e814f677a8241f120de74c54`; PR #1955 foi documental e atualizou a base main para `404971dbabf006d7c77c38125fb1add0cce68c12`. Runtime baseline funcional: `ce683394acbb908a0e53d7742a6b01200a915e58`.
- PRs #1951–#1953 concluíram catálogo de firmware e documentação associada; PR #1954 integrou teste de leitura de ROM/cartucho via Z80/CHRONOS.
- PR #1954 cobre a região fixa `0000–03FF` e os três slots ROM com bancos sintéticos explícitos `[5, 7, 9]`; não alterou comportamento de produção, mapper writes ou reset.
- CI pré-merge #50836936642 e pós-merge #50837447345 SUCCESS nos SHAs correspondentes. fmt, Clippy `-D warnings`, testes direcionados e quality aggregate PASS. Jobs não aplicáveis permaneceram SKIPPED, não PASS.
- G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. SMS-MEM-002 read path tem cobertura integrada; mapper writes, memory-control, SRAM e BIOS mapping continuam `BlockUnresolved` até identidade/profile, mapper, boundary, efeito e reversibilidade serem aceitos.
- A08-6 ledger/publication está integrada pela PR #1907; A08-7 permanece DEFERRED e não deve ser confundida com A08-6.
- VDP não possui clock raster autônomo; fronteiras são fornecidas externamente. PSG recebe input-clock advancement como relação de software parcial, não como caracterização física universal. IRQ VDP→Z80, production I/O, PCM, boot real e gameplay não foram validados.
- O estado atual detalhado e as evidências permanecem em [WORK_STATE.md](WORK_STATE.md), [ROADMAP.md](ROADMAP.md) e [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md). Registros anteriores neste arquivo são snapshots históricos, não substituem o estado atual.
