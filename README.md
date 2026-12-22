> **Registro P0.1 Z80 — 22/12/2026 (PR #1987):** fixture de workload sintético SMS-like (`crates/z80-core/tests/workload_fixture.rs`) e matriz de cobertura (`docs/sms/Z80_COVERAGE_MATRIX_20261222.md`) integrados. HEAD validado `4ea7378ce6451dfaed6557aa7e5ad7fca1b26f09`; resultado observado: workload de 59 instruções concluídas; sonda base **212 Implemented / 44 UnsupportedOpcode / 0 OtherError** e ED **7 / 249 / 0** (somente `OUT (C),r`). Nenhum código de produção alterado; CB/DD/FD/HALT seguem falha explícita. Isso não mede cobertura de jogos reais nem aprova semântica/timing SMS. Auditoria atualizada em `docs/architecture/AUDIT_Z80_PSG_VDP_20261222.md` §1. Nenhum gate promovido; `BlockUnresolved`/UNKNOWNs preservados.
>
> **Atualização de continuidade — 22/12/2026 (main HEAD confirmado: `51e81b7e4597d9051d7f79f4486dade27c59b086`):** após o snapshot `b72d3002a53f9e60de25e51920567a4c93f0f89c`, foram integrados #1977 (tile-row fetch cache), #1978 (planar row LUT e A/B de renderer) e #1980 (matriz documental SMS-MEM-002). O HEAD atual da main é o merge de #1980. Na auditoria inicial de 22/12, #1981 e #1982 eram as PRs abertas encontradas; esta própria PR #1983 foi criada depois para reconciliar a documentação. As três têm base no HEAD indicado e permanecem Draft/hold, sem reviews formais registradas. #1981 (Desktop) tem CI PASS no HEAD `202cf891c24898ba486dbfcc88612f67b9a1bf4c`, mas UI-5 físico Windows permanece pendente. #1982 (benchmark VDP isolado) tem CI e benchmark dedicado PASS no HEAD `0c17fbfde7eb26f17d02adc79f5050c2bc9ea5ec`, mas aguarda revisão independente. Em ambas, VDP mainline A/B está SKIPPED e não conta como PASS. PRs antigas #1917 e #1929 foram fechadas como supersedidas pelas portagens #1981 e #1982. Nenhuma das duas PRs está autorizada para merge; não alterar main diretamente. Preserve CHRONOS como autoridade temporal, execução serial, `BlockUnresolved`, UNKNOWNs e a proibição de versionar ROM/BIOS. Nenhum gate foi promovido.
>
> **Atualização operacional — 22/12/2026 (main `b72d3002a53f9e60de25e51920567a4c93f0f89c`):** PRs #1972, #1968, #1973, #1974 e #1975 estão MERGED. PR #1975 adicionou somente regressão unitária para os quatro valores de bank shift `FFFC[1:0]` nos três slots `FFFD–FFFF`, com ROM sintética 512 KiB e verificação do espelho RAM; não alterou produção. HEAD validado da PR #1975: `ca2960c994faa608eacdc3dbb65445fd762c17cf`; CI PR #51122469727 e CI pós-merge #51123017639 SUCCESS nos SHAs exatos. Z80, VDP, PSG, SMS memory e SMS machine tiveram fmt, Clippy `-D warnings` e testes direcionados PASS; change-impact, diff hygiene e required quality status PASS. Workspace completo, Release, FM, firmware, R2/R3/R4, V1 isolation e outros jobs não aplicáveis ficaram SKIPPED e não contam como PASS. Mapper writes em `SmsMachine` continuam `BlockUnresolved`; SMS-MEM-002 permanece OPEN/BLOCKED.
>
> **Capacidade atual:** `SmsRuntime` fornece orquestração serial headless até fronteiras CHRONOS fornecidas pelo chamador; `SmsRuntimeFrameAssembler` monta 192 scanlines ativas ordenadas em fixture sintética, sem alegação de raster timing físico. `SmsRuntimeMedia` carrega bytes e identidade em buffer imutável. A GUI Slint mantém o host e a mídia, mas não cria sessão, não executa Z80 e não controla ciclos. Boot, mapper, I/O de produção, IRQ, PCM e gameplay continuam não implementados/validados.
>
> **Governança:** CHRONOS permanece autoridade temporal única; preservar `BlockUnresolved` e UNKNOWNs; não inferir microtiming; nenhum gate foi promovido (G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN). PRs #1967 e #1969 foram fechadas como supersedidas. Permanecem abertas em Draft/hold: #1958, #1961, #1932, #1929 e #1917; nenhuma está apta a merge no estado auditado. ROM/BIOS nunca versionadas.
>
> **Estado operacional — último snapshot auditado em 21/12/2026:** main estava em 9717cca9470c67918bff9b4137fd0e806d0cfbb0 após merge da PR #1963 (CI #50911427761 SUCCESS; commit status Rust quality and unit regression SUCCESS). O snapshot source-level VDP foi coletado antes da correção CI, em f91e10c75a62fa88eb5c32029a9ff246b7b52cd1 após PR #1960. O SHA 1d33029260009c9bc9d18d348edf5088fae55a5c é o merge da PR #1937, não o HEAD atual. Este é um registro pontual; verifique a referência main antes de novas decisões. Consulte [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md) para FACT/OBSERVATION/HYPOTHESIS/UNKNOWN, gates e limites completos.
>
> **Sprint S01 — snapshot de execução:** PR #1958 HOLD (A/B válido no benchmark branch, mas base divergente e dependência tile-row cache fora da main); PR #1959 é uma PR documental revisada; será revalidada após a integração do publisher de status pela #1963. O merge depende do required status no novo HEAD e dos checks aplicáveis PASS.; PR #1961 HOLD por ausência de workload/contrato DI/EI. G1 permanece DEFERRED; SMS-TIME-001 tem crosswalk source-only com divergências explicitadas, runtime não executado; PSG e BUS/I/O permanecem parciais; nenhuma unidade de produção foi autorizada. Ver [SMS-TIME-001 crosswalk](docs/temporal-core/SMS_TIME_001_COUNTER_SOURCE_CROSSWALK_20261221.md) e issue #1962.
>
> **Restrições atuais:** `SmsMachine` só aceita system-RAM writes; mapper/cartridge writes permanecem `BlockUnresolved` até SMS-MEM-002 (identity/profile, mapper, boundary, efeito e reversibilidade) ser aceito. VDP recebe apenas fronteiras externas CHRONOS; nenhum raster clock, fase, HPos ou timing físico é inferido. FM ainda não possui crate. Não promover gates, não iniciar E8 antes de E7, SMS antes de SG-1000, ROM/BIOS fora do Git.
>
---

> **VDP control-port first-byte latch regression — integrated — 20/12/2026:** PR [#1912](https://github.com/leonardo201800478/SUN/pull/1912) MERGED por squash. HEAD revisado e validado: `badd9bd1bd93b39a4601a41c80be1dd2dc248c76`; merge SHA / main HEAD: `4c848c7a891faa3eb2896203d2a3c3b762616875`. CI pré-merge #15344 / run `50646536068` e CI pós-merge #15345 / run `50648076521` SUCCESS nos SHAs exatos. A PR adiciona somente dois testes em `sms-vdp/src/lib.rs`: latch imediato de A7..A0 no primeiro byte de controle e uso do endereço atualizado no acesso seguinte ao data port, preservando o code existente. A implementação de produção já possuía esse comportamento; nenhum código de produção foi alterado. Change-impact, Windows Rust workspace (fmt, Clippy, testes e Release) e Linux A08-5 PASS. Jobs condicionais SKIPPED não foram contados como PASS. Nenhum clock, raster, I/O ou gate foi habilitado/promovido.
>
> **Continuidade após #1912:** não há outra unidade de produção selecionada que possa ser implementada sem uma decisão/evidência adicional. VDP raster stepping continua bloqueado por phase/epoch/reset e ordenação causal UNKNOWN; I/O de produção permanece `BlockUnresolved` com registries vazios; A08-7 depende do contrato BUS-A06/G5; nova família Z80 exige workload/trace e contrato aceitos. Não fabricar microtiming nem promover UNKNOWNs. Manter execução serial, SMS antes de SG-1000 e ROM/BIOS fora do Git.
>
---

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

> **ESTADO OPERACIONAL SMS/Z80 — pós-PR #1898 — 20/12/2026:** baseline de código integrado pela PR #1898 = `46320d7b106accf15fd7f473ea8d6eac4d09d730`. PR #1897 foi integrada no SHA `6a9f1151ceaa30b0f3a45187a85fbd47a38ccdc8` com CI pós-merge #50584688299 SUCCESS. PR #1898 concluiu Z80-T1: os quatro caminhos absolutos já existentes no `z80-core` agora têm integração sintética SMS/CHRONOS e testes de WAIT/snapshot CPU-local. HEAD validado `fe376465d254187fd12ce747f4c679512e06dc25`; CI pré-merge #50585129905, probes R4 #50585129897 e CI pós-merge #50585281383 SUCCESS. Checks aplicáveis PASS; SKIPPED não é PASS.
>
> **PR #1899 — reconciliação final dos cabeçalhos operacionais:** MERGED por squash no SHA `79df4b2811dac77ab87744ab68b69e3617cfa53e`; CI pós-merge #15260 / run `50585757792` SUCCESS no merge SHA. Alteração exclusivamente documental.
>
> > **PR #1901 — avanço digital PSG/CHRONOS — MERGED:** squash merge SHA `5d2d117a0ad731d398630fc547b7587e92e61b3e`; PR HEAD `22ccd7c46eae11f0fc60e2e9ccd22f8f07c966da`. CI pré-merge #50629725074 SUCCESS no HEAD exato e CI pós-merge #50629978561 SUCCESS no merge SHA. fmt, Clippy `-D warnings`, 481 testes workspace, Release, Linux A08-5, change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não contados como PASS. PSG possui avanço digital parcial por ciclos Z80 transcorridos; fase inicial explícita. Nenhum gate promovido.
>
> **PR #1903 — SMS1 Mode 4 background scanline renderer — MERGED:** PR HEAD `f04afec5bed5992e5c6b04fb9a9aab42438217de`; squash merge SHA `a80212e7540c6bcd86ee596c33898b92b3590d3a`. CI pré-merge #50632526431 SUCCESS no HEAD exato; CI pós-merge #50632787558 SUCCESS no merge SHA exato. fmt, Clippy `-D warnings`, 495 testes workspace, Release, Linux A08-5, V2 change-impact, `git diff --check`, higiene documental, R3 exact-source e quality aggregate PASS. 14 novos testes VDP. O renderer produz pixels de background Mode 4 em scanlines SMS1 de 192 linhas, com palette indices, prioridade e backdrop; VScroll latched é entrada explícita. Não implementa sprites, timing raster, writes mid-scanline, frame ou RGB. Nenhum gate promovido.
>
> **PR #1904 — SMS1 Mode 4 sprite scanline renderer — MERGED:** PR HEAD `d9c127186a41f698b3433429c4c17f8c4017fa09`; squash merge SHA `4f3ef234c05038fcb9df8c52fe6295b6f4e27a06`. CI pré-merge #15305 / run `50636803215` e CI pós-merge #15306 / run `50637002665` SUCCESS nos SHAs exatos. fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. Adiciona renderer puro de sprites e compositor background/sprites SMS1 Mode 4/192 linhas, com 16 testes sintéticos. Não avança clocks nem modifica status/snapshot; raster timing, H/V counters, writes mid-scanline, frame, RGB e gameplay continuam fora de escopo. Nenhum gate promovido.
>
> **Limites:** a PR #1901 não altera decoder/semântica Z80 nem cria snapshot/replay composto. O VDP possui renderers puros de background e sprites SMS1 Mode 4/192 linhas, com compositor por scanline, sem avanço de clocks; o PSG tem avanço digital parcial apenas pelo caminho explícito `step_sms_tstate`/`run_sms_until`. Production I/O, mapper, IRQ runtime, frame/PCM e gameplay continuam bloqueados. `BlockUnresolved` e UNKNOWNs permanecem. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. Nenhuma próxima família Z80 está selecionada; workload/trace permitido e contrato completo continuam exigidos. SG-1000 permanece posterior à estabilização SMS; ROM/BIOS nunca versionadas.
>
---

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
> **Próximo trabalho permitido:** concluir a revisão técnica e obter aprovação do responsável para a PR #1850; não iniciar A08-6 até A08-5 mergeada e closures reais. W permanece ausente/UNKNOWN; não publicar W. PR #1802 foi rejeitada e encerrada; não reabrir nem integrar a proposta de sete dimensões. A próxima fatia Z80 não está pré-selecionada; escolher por workload/contrato documentado. Não habilitar I/O, decoder, clocks ou gameplay por inferência.
>
> ---
>
>
>
>
>
>
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, pós-merge PR #1830:** `main` = `205efc301672a8dbfb83a580c72ede748f9f8df3` (merge commit de #1830). A implementação ALU-8 com fonte `(HL)` foi integrada após CI aplicável e R4 bus probes SUCCESS no HEAD exato `70562dca1ecd5b946479f673ec02105d41dc9577`. Não declarar CI pós-merge PASS sem workflow executado no merge SHA.
>
> **PR #1830 — MERGED:** branch `feat/z80-alu8-hl-source-20261217`, HEAD integrado `70562dca1ecd5b946479f673ec02105d41dc9577`, merge SHA `205efc301672a8dbfb83a580c72ede748f9f8df3`. Implementa ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte `(HL)` (`86/8E/96/9E/A6/AE/B6/BE`) usando M1 + MemoryRead existente; A/F mudam somente no sample T3. Caminho nominal 7T; WAIT reutiliza o contrato atual. Snapshot v3 rejeita v1/v2. `MemoryReadT3` permanece INFERENCE. INC/DEC `(HL)` continua bloqueado para fatia read-modify-write separada.
>
> **PR #1831 — follow-up de cobertura:** aberta e em Draft, branch `review/z80-alu8-hl-findings-20261217`, agora baseada em `main` no merge SHA `205efc301672a8dbfb83a580c72ede748f9f8df3`; HEAD de código antes desta reconciliação documental `04aae05e3e25a43439bf3014172b1c065e6eae5a`. Acrescenta 15 vetores explícitos, preservação F3/F5 para os oito opcodes, WAIT com múltiplos Tw e rejeição de identidade transacional estrangeira. A revisão independente foi favorável, sem findings adicionais. CI `50178521264` concluiu SUCCESS nesse HEAD antes do retarget; a validação após a mudança de base ainda precisa ser executada no HEAD final. `SKIPPED` não é PASS. O status GitHub COMMENTED não invalida o parecer independente.
>
>
> **Limites e gates preservados:** nenhum código CHRONOS, adapter, SMS machine, VDP, PSG ou I/O de produção alterado; `BlockUnresolved` intacto; UNKNOWNs não promovidos; ROM/BIOS não versionadas. R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS jogável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **REGISTRO HISTÓRICO — 17/12/2026 (supersedido pelo estado de 18/12/2026):** `main` = `14fa2550af5512098e05889204f4e17da749632d`. Esta nota supersede snapshots operacionais anteriores abaixo; os registros antigos permanecem como histórico. A fonte operacional detalhada é [WORK_STATE.md](WORK_STATE.md).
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
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026, baseline de código revisado:** `main` = `0c99c1b6b0e29795db175dc63ff3e2d63b4486c4`. PR #1788 (Z80 `ED OUT (C),r`) e PR #1789 (replay test-only do N02) estão MERGED. PR #1788: HEAD exato `2af01facfeb5e0b10091fd0fb77de20d6ef663ea`, CI #14699 SUCCESS, pós-merge #14700 SUCCESS. PR #1789: HEAD exato `d99d936537a773a654f30226ab30c13b22984655`, CI #14705 SUCCESS, pós-merge #14706 / run [49933790071](https://github.com/leonardo201800478/SUN/actions/runs/49933790071) SUCCESS. SKIPPED nunca é contado como PASS.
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
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` base da PR documental #1774 = `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d`. PRs #1767–#1773 MERGED. [PR #1773](https://github.com/leonardo201800478/SUN/pull/1773) (BUS-A07 ledger integration) teve HEAD revisado `1e87198e839459aa66b7a9e973e71ad69cda48a8`, merge SHA `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d` e CI exata #14621 / run `49890309497` SUCCESS. Consulte o link da PR para histórico e checks; não reutilize SHAs intermediários como validação final.
>
> **BUS-A07 — autorização tipada de I/O:** PR #1772 (contrato neutro) e PR #1773 (integração ledger/adapter/bridge) estão MERGED. `IoWrite` exige exatamente um marker 0, boundary `IoWriteOperationCompletion` e `IoCommitAuthorization` opaco vinculado a profile/device/operation/port/evidence/owner. O bridge valida owner/port antes de avançar MachineTime; bus-core revalida; descriptor/retry/terminal snapshot/restore preservam o mesmo token; Z80 aceita somente o receipt operation-local. `CpuBridgeCompletion` é rendezvous interno, não edge física T3/WR nem sub-T-state. CI #14621 passou fmt, Clippy, testes, Release, isolamento V1, PowerShell, hygiene documental, R3 exact-source e quality/unit; R4 bus probes #117, PSG microbench #121 e temporal benchmark #169 também SUCCESS. Jobs CHRONOS R2/R4-N02 e ROM generators VDP/PSG foram SKIPPED e não são contados como PASS. Registry de produção continua vazio; o coordinator ainda não resolve tokens a partir de `VerifiedAdmissionProfile` nem valida profile/device ativos na máquina SMS composta. Nenhuma entrada VDP/PSG ou operação SMS de produção foi habilitada. `test-fixtures` é não-default e restrita a testes. UNKNOWN permanece `BlockUnresolved`. Gaps independentes de capacidade de markers, irreversibilidade e INT acknowledge continuam separados.
> **BUS-A08:** A08-1, A08-2, A08-3 e A08-4 integrados. A08-4 expõe `WatermarkClosurePreflightReport::inspect(&WatermarkClosureCandidate, &DeadlineBook)`, reutiliza `DeadlineBook::closure_blockers_through(target)` e permanece estritamente read-only/diagnóstico. A matriz sintética cobre os cinco estados bloqueadores em D<T, D=T e D>T, estados terminais, arbitragem de cancelamento, causalidade indeterminada, ordenação determinística e imutabilidade. Não autentica locators, não prova fechamento causal global, não cria issuer/registry real, digest, ledger, publisher ou W de produção. Naquele snapshot de 16/12/2026, A08-5 e A08-6 permaneciam DEFERRED. Esse estado foi supersedido em 18/12/2026 pela implementação de A08-5 na PR #1850; A08-6 foi integrada posteriormente na PR #1907; A08-7 permanece DEFERRED. BUS-A06/G5 continua independente. Issue #1445 permanece OPEN; W de produção ausente/UNKNOWN.
>
> **Gates:** G0 PASS conforme evidência local registrada na issue #1712. G1 DEFERRED até existir runtime SMS executável; ROM/gameplay/capturas externas continuam proibidos antes desse marco. G2 PARTIAL/OPEN; G3 sem máquina SMS integrada; G4–G7 NOT RUN. Operações sem contrato/evidência suficiente continuam `BlockUnresolved`.
>
> **SMS / próximo foco:** SMS continua primeiro; SG-1000 somente após estabilização SMS. Issue #1506 permanece OPEN: não há decoder SMS I/O de produção nem integração de escrita VDP/PSG autorizada; edge de aceitação VDP e latch PSG permanecem UNKNOWN. Preparar e validar a fatia vertical com os caminhos já sustentados por evidência; não inventar decode, bus drive mask, commit edge, clocks, fases ou microtiming.
>
> **Regra operacional:** toda mudança em branch/PR dedicada, revisão técnica final registrada e checks aplicáveis PASS no HEAD exato. `SKIPPED` nunca equivale a PASS. Preservar determinismo, UNKNOWNs e `BlockUnresolved`; ROMs/BIOS não são versionadas.
>
> **Evidência:** [PR #1767](https://github.com/leonardo201800478/SUN/pull/1767) · [PR #1769](https://github.com/leonardo201800478/SUN/pull/1769) · [CI #14588](https://github.com/leonardo201800478/SUN/actions/runs/49871810265) · [PR #1770](https://github.com/leonardo201800478/SUN/pull/1770) · [CI #14590](https://github.com/leonardo201800478/SUN/actions/runs/49874817405) · [PR #1772](https://github.com/leonardo201800478/SUN/pull/1772) · [CI #14611](https://github.com/leonardo201800478/SUN/actions/runs/49887208163) · [PR #1773](https://github.com/leonardo201800478/SUN/pull/1773) · [CI #14621](https://github.com/leonardo201800478/SUN/actions/runs/49890309497) · [R4 bus probes #117](https://github.com/leonardo201800478/SUN/actions/runs/49890309516) · [PSG microbench #121](https://github.com/leonardo201800478/SUN/actions/runs/49890309494) · [temporal benchmark #169](https://github.com/leonardo201800478/SUN/actions/runs/49890309501) · [PR #1774](https://github.com/leonardo201800478/SUN/pull/1774).

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `e3af9d79e885d62379f2edf36a3608ba20e5fc47`; CI pós-merge #49652338187 SUCCESS (escopo documental). PR #1749 integrada; PRs #1745–#1748 integradas anteriormente. **G0 permanece IN PROGRESS** e bloqueia novo código de produção até confirmação local do clone Windows, Rust 1.100.1 e rollback/disable path. G1 ainda não libera gameplay; G2 segue parcial; G3 ainda não tem máquina SMS integrada. Esta nota supersede os snapshots de estado anteriores.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `430c47373b9fe986f278d88336e00bf948ee59b3`; CI pós-merge #49651669053 SUCCESS. PRs #1745–#1748 integradas. **G0 permanece IN PROGRESS** e bloqueia novo código de produção até confirmação local do clone Windows, Rust 1.100.1 e rollback/disable path pelo responsável. G1 ainda não libera gameplay; G2 permanece parcial (BUS-A06/A07/A08 abertos); G3 ainda não tem máquina SMS integrada. SG-1000 somente após SMS estabilizado. Esta nota supersede os snapshots de estado anteriores.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`; CI pós-merge #49650321471 SUCCESS. PRs #1745, #1746 e #1747 integradas. PR #1748 restringe a emissão de tokens de admissão à camada interna e remove a publicação bruta como API pública. G2 segue parcial; G3 ainda não tem máquina SMS integrada. G0 local-clone UNKNOWN; ROM/gameplay só após runtime SMS executável; SG-1000 posterior à estabilização SMS. Esta nota supersede os snapshots de estado anteriores.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `b7e220039855b63f3a92efe05e3f63d7c25ba962`; CI pós-merge #49648244039 SUCCESS. PR #1745 (`LD (nn),HL`) e PR #1746 (cálculo puro A(E)) integradas. PR #1747 integra o proof de admissão A(E) para cancelamento/substituição; merge condicionado à revisão final e aos checks aplicáveis PASS no HEAD exato. G2 segue parcial; G3 ainda não tem máquina SMS integrada. G0 local-clone UNKNOWN; ROM/gameplay só após runtime SMS executável; SG-1000 posterior à estabilização do SMS. Esta nota supersede os snapshots de estado anteriores.

# SUN V2

> **R5 APROVADO E PUBLICADO — 14/12/2026:** o responsável aprovou o Modelo F e a execução serial inicial; PR #1711 integrada. O closeout vigente é [R5_CLOSEOUT_20261214.md](docs/temporal-core/R5_CLOSEOUT_20261214.md). Essa aprovação autoriza somente a primeira fatia controlada, não habilita operações cujos contratos permanecem BlockUnresolved.

> **ESTADO OPERACIONAL — 15/12/2026:** main `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; CI pós-merge #49570510212 SUCCESS. PRs #1724–#1737 integradas. BUS-A01/A04 corrigidos (#1724), BUS-A02/A03/A05 implementados (#1725), Z80 ampliado até `LD r,(HL)` (#1737). G0 local-clone UNKNOWN; G1 ROM/gameplay adiado até runtime SMS executável; G2 parcial (BUS-A06/A07/A08 pendentes); G3 em andamento apenas por componentes, sem máquina SMS composta; G4–G7 NOT RUN.

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Continuidade operacional:** [WORK_STATE.md](WORK_STATE.md) registra tarefas ativas, SHAs validados, evidências de CI, limites e próximo passo.

**Snapshot funcional após PR #1954:** último merge com alteração de runtime `1575bd16118a9fd7e814f677a8241f120de74c54`; PR #1955 foi documental e atualizou a base main para `404971dbabf006d7c77c38125fb1add0cce68c12`. Runtime baseline `ce683394acbb908a0e53d7742a6b01200a915e58`. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. `sun-sms-machine` compõe contexto, Z80/bridge CHRONOS, memória, VDP e PSG. PR #1954 adicionou cobertura de leitura de cartucho via `LD A,(nn)` no stepping Z80/CHRONOS para a região fixa `0000–03FF` e os três slots ROM, usando bancos sintéticos explicitamente selecionados; não alterou comportamento de produção. Mapper/cartridge writes e memory-control continuam `BlockUnresolved`; `IoRead`/`IoWrite` de produção também permanecem `BlockUnresolved`. VDP continua sem clock raster autônomo; PSG tem avanço de input-clock na composição como relação de software parcial, não caracterização física universal. Não há IRQ VDP→Z80 em runtime, PCM, boot real, ROM comercial executada ou gameplay. A08-5 e A08-6 estão integrados; A08-7 permanece DEFERRED. Não promover edges, decode, reset ou clock mapping sem evidência.

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **APROVADO — v0.3.22.** Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) e [R1_V0_3_22_CLOSEOUT.md](docs/temporal-core/R1_V0_3_22_CLOSEOUT.md).
- **R2:** **APROVADO — v0.3.22**, no escopo do oracle independente SMS-NTSC. Closeout [R2_CLOSEOUT_V0_3_22_20261209.md](docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md), base auditada `ddfb19b7688f45e47aaed84d0968a998b202c231`, CI [#48209502800](https://github.com/leonardo201800478/SUN/actions/runs/48209502800) SUCCESS e PR #1629 merge SHA `fae7501cb2b56149211ad9f525e7b98f1ff09e41`. R2-B é derivado e não é segundo oracle; não reivindica equivalência diferencial integral de snapshot/replay.
- **R3:** **APROVADO COM LIMITAÇÕES ACEITAS** no snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`. CI #48930902013 no HEAD validado `1dce14e...`: 540/540 testes R3 PASS e C16 com 96 pontos pareados P-A/P-D. FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; NO CANDIDATE SELECTED. Ver [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md) e [R3_C16_RESOURCE_AUDIT.md](docs/temporal-core/R3_C16_RESOURCE_AUDIT.md).
- **R4:** **APROVADO COM LIMITAÇÕES ACEITAS** por decisão do responsável em 14/12/2026. N02 aceita somente as sequências documentadas/testadas de PSG/VDP; UNKNOWNs e `BlockUnresolved` permanecem. BUS-A01/A04 foram corrigidos pela PR #1724; BUS-A02/A03/A05 foram implementados nos escopos registrados pela PR #1725. BUS-A06/A07/A08 e operações dependentes ainda mantêm G2 PARTIAL/OPEN.
- **R5:** **APROVADO E PUBLICADO** pela PR #1711; Modelo F e execução serial inicial aceitos. A execução de produção é pós-R5 e segue G0–G7, com gates por operação/perfil.
- **Produção:** R5 aprovado; G0 PASS, G1 DEFERRED, G2 PARTIAL/OPEN e G3 IN PROGRESS, sem runtime SMS executável. A08-4 read-only, A08-5 canonical encoding e A08-6 ledger/publication estão integrados; A08-7 permanece DEFERRED. PR #1954 validou somente o caminho de leitura de ROM/cartucho com estado inicial sintético explícito. Decoder I/O, mapper writes, VDP raster/IRQ, PCM e boot/gameplay continuam bloqueados ou não implementados conforme os contratos vigentes. Snapshot/replay composto e desempenho integrado seguem em gates próprios.
- **PRs legadas:** PRs abertas anteriores ao V2 foram encerradas sem merge, preservando histórico e branches. O trabalho legado não será incorporado automaticamente à V2.

A política de governança proporcional ao risco está em [RISK_PROPORTIONAL_GOVERNANCE.md](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md). A política de validação e auto-revisão em modelo SOLO está em [VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md): o único implementador realiza revisão adversarial interna; revisões de terceiros não são solicitadas nem exigidas. Emuladores de referência são fontes de observação comparativa seletiva, não revisores ou aprovadores; consoles físicos e equipamentos de captura não são pré-requisitos.

A baseline V1 foi congelada no commit `207ccc4cebbc4f8c0aed45c68262eae963491689` (23/11/2026). O inventário foi reconfirmado contra código e documentação desse SHA; drift documental, limites e incertezas estão registrados na matriz de evidências.

A arquitetura CHRONOS **híbrida mínima F é a decisão vigente aprovada em R5 e publicada pela PR #1711**. P-F não foi prototipado/medido; não há alegação de superioridade de desempenho. A composição integrada será validada na primeira fatia vertical SMS sob G3; tipos concretos e estrutura física de agenda permanecem adiados conforme as ADRs aprovadas.

O benchmark S0 da V1 foi encerrado como **não executado** e está fora dos gates do V2. Não procurar ROM OutRun, executar ou corrigir `perf-baseline-s0.ps1`, repetir medições ou criar benchmarks substitutos para preencher essa lacuna.

## Estratégia de produto e compatibilidade

A direção do produto, os critérios de priorização e o uso de referências comparativas estão formalizados em:
- [Estratégia de produto, desempenho e compatibilidade](docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md).
- [Política e matriz de emuladores de referência](docs/research/REFERENCE_EMULATOR_RESEARCH_POLICY.md).
- [Auditoria técnica Genesis Plus GX](docs/research/GENESIS_PLUS_GX_TECHNICAL_AUDIT.md).
- [Matriz de compatibilidade de jogos](docs/testing/GAME_COMPATIBILITY_MATRIX.md).

Esses documentos ampliam a estratégia de pesquisa e validação, sem alterar a prioridade SMS-first, os gates R0–R5 ou a proibição de produção antes de R5.

## Instruções permanentes

As regras oficiais de arquitetura, escopo, pesquisa, gates, Git/PR, CI, testes, agentes, desempenho e validação estão em [PROJECT_INSTRUCTIONS.md](PROJECT_INSTRUCTIONS.md). Em caso de conflito, prevalecem o estado vigente registrado em `ROADMAP.md` e as aprovações atuais dos gates; registros históricos não substituem decisões vigentes.

## Princípios

- O código legado permanece intacto e fora da árvore de dependências do V2.
- A V1 é fonte auxiliar de consulta e comparação, nunca dependência de runtime ou build.
- Código, testes, benchmarks e documentação do V2 ficam organizados diretamente na raiz do repositório.
- O Temporal Core/CHRONOS é a autoridade do tempo virtual, dos limites seguros de avanço e da coordenação causal.
- Cada dispositivo mantém a propriedade do próprio estado.
- A execução temporal deve ser determinística; paralelismo é seletivo e orientado por evidência.
- Otimizações devem provar equivalência funcional/temporal e ganho líquido no caminho real.
- O objetivo é executar jogos com compatibilidade, fluidez, baixa latência e áudio/vídeo estáveis.

## Decisões iniciais

- Primeiro sistema: Sega Master System.
- SG-1000: segundo piloto de generalização, somente após SMS estável.
- Estratégia de paralelismo: seletiva; não existe obrigação de uma thread por dispositivo ou núcleo.
- Prioridade de produto: equilíbrio entre compatibilidade de gameplay, frame pacing, latência de entrada e qualidade/continuidade de áudio.
- Stack de host prevista: Slint 1.18.x, WGPU 30.x, Vulkan inicialmente no Windows x64 e CPAL 0.18.2. SDL3 permanece sujeito a auditoria.
- CHRONOS: arquitetura híbrida mínima permanece proposta para deliberação R5; R1 e R2 v0.3.22 estão aprovados. O trabalho atual segue R3 → R4 → R5. Avanço limitado, sincronização sob demanda, agenda seletiva, codificação temporal e integração de produção só podem ser congelados/autorizados conforme decisão vigente de R5.

## Roadmap e decisões

- [Governança proporcional ao risco](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md) — evidência suficiente, classificação de risco, testes e critérios de parada.
- [Roadmap SUN V2](ROADMAP.md) — fases, prioridades, primeira fatia vertical mínima, critérios de validação e política de uso da V1.
- [Política de validação e auto-revisão SOLO](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md) — auto-revisão interna, validação por CI no SHA exato, ausência de hardware físico e uso seletivo de emuladores como referências.
- [ADR-0003 — fatia vertical mínima](docs/decisions/ADR-0003-minimal-vertical-slice.md) — decisão de integrar CPU, barramento, VDP e PSG desde o primeiro protótipo.
- [Inventário V1 → V2](docs/architecture/V1_TO_V2_INVENTORY.md) — inventário reconfirmado no SHA congelado.
- [Matriz de evidências da baseline V1](docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md) — fatos, fontes primárias, confiança, divergências, riscos e testes discriminantes.
- [Boundaries observáveis do VDP SMS](docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md) — granularidade temporal, limites conhecidos, testes e prioridades por impacto em jogos.
- [Observabilidade e diagnóstico de falhas](docs/architecture/OBSERVABILITY_AND_FAILURE_DIAGNOSTICS.md) — trace essencial RAM-only, persistência pontual em falha/encerramento, limites de panic e integração futura com host/HUD.

## Documentos do Temporal Core

- [Proposta arquitetural do híbrido mínimo](docs/temporal-core/CHRONOS_MINIMAL_HYBRID_SPEC.md) — responsabilidades, mecanismos, invariantes, prototipagem e gates.
- [Avaliação arquitetural](docs/temporal-core/CHRONOS_ARCHITECTURE_EVALUATION.md) — comparação dos modelos e análise técnica.
- [Avaliação estratégica](docs/temporal-core/CHRONOS_STRATEGIC_ASSESSMENT.md) — SWOT, stakeholders, riscos e roadmap.
- [Plano de pesquisa e especificação](docs/temporal-core/RESEARCH_AND_DESIGN_PLAN.md) — perguntas, entregáveis, provas e gates.
- [Fechamento R0](docs/temporal-core/R0_CLOSEOUT.md) — evidências, incertezas e limites da aprovação documental.
- [Fechamento R2 v0.3.22](docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md) — closeout vigente do oracle independente e suas limitações.
- [Rastreabilidade R2 T01–T15](docs/temporal-core/R2_TRACEABILITY.md) — ligação entre propriedades, seções/contratos R1 e testes.
- [Precheck da reauditoria R2 — 08/12/2026](docs/temporal-core/R2_REAUDIT_PRECHECK_2026-12-08.md) — evidência, ratificação AUD-005 e findings preliminares ainda abertos.
- [Brief de auditoria independente R2](verification/r2_reference/ANTIGRAVITY_AUDIT_BRIEF.md) — escopo e método de revisão adversarial.
- [Prompt Manus — resolução das lacunas R2](verification/r2_reference/MANUS_R2_GAP_RESOLUTION_PROMPT.md) — instrução operacional para confirmar/refutar R2-RA-001, tratar R2-RA-006 e entregar PR isolada.
- [Contratos temporais R1](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) — contrato vigente v0.3.22, aprovado no closeout [R1_V0_3_22_CLOSEOUT.md](docs/temporal-core/R1_V0_3_22_CLOSEOUT.md).

- [ADR-0010 — SUN V2 como raiz operacional do repositório](docs/decisions/ADR-0010-repository-root-sun-v2.md) — estrutura canônica e isolamento do V1.

## Localização do código de produção

**O código-fonte Rust do SUN V2 está em `crates/`.** Esse é o diretório dos crates que compõem a implementação V2; não confundir com o código legado/V1 preservado em `legacy/v1/`. O workspace Cargo que reúne esses crates está em `Cargo.toml`.

Crates atualmente presentes no workspace:

- `crates/chronos-time/`: tipos e operações fundamentais de tempo virtual.
- `crates/chronos-coordinator/`: coordenação CHRONOS e contratos de admissão/fechamento temporal.
- `crates/z80-core/`: núcleo e estado arquitetural do Z80.
- `crates/z80-bus-adapter/` e `crates/z80-chronos-bridge/`: integração temporal e de barramento do Z80.
- `crates/bus-core/`: abstrações do barramento.
- `crates/sms-memory/`: memória do Master System.
- `crates/sms-vdp/`: Video Display Processor do SMS.
- `crates/sms-psg/`: áudio PSG do SMS.
- `crates/observability/`: observabilidade e diagnóstico.

O código de cada crate fica em seu subdiretório `src/`; seus testes unitários ficam junto ao código (módulos `#[cfg(test)]`) e/ou nos diretórios de teste definidos pelo próprio crate. A documentação técnica e os registros de decisão ficam em `docs/`; testes de integração e ferramentas específicas ficam nos diretórios próprios do workspace.

**Estado de integração:** a presença desses crates não significa que exista uma máquina SMS completa ou runtime de gameplay validado. A integração CHRONOS + Z80 + barramento/memória + VDP + PSG continua sujeita aos gates e à validação descritos neste README, no `ROADMAP.md` e no `WORK_STATE.md`. Não trate componentes isolados como emulador SMS pronto.

## Estrutura

- `docs/architecture/`: princípios, inventário e arquitetura.
- `docs/temporal-core/`: pesquisa, especificação e decisões do núcleo temporal.
- `docs/quality/`: política de testes, revisão e desempenho.
- `crates/`: crates independentes do V2, criados após aprovação das especificações.
- `tests/`: testes exclusivos do V2.
- `benchmarks/`: benchmarks exclusivos do V2.

A estrutura poderá evoluir por ADR. Não criar abstrações ou crates antecipadamente sem necessidade demonstrada.

## Regra de independência

O workspace V2 não deve adicionar dependências de path para crates do legado. Se uma ideia for reutilizada, sua origem deve ser registrada, criticada e reimplementada com testes próprios.


> **Registro histórico:** o closeout formal R5 de 30/11/2026 substituiu, à época, o estado R5 BLOCKED registrado em addenda anteriores. O reset de governança de 04/12/2026 supersede esse status para a sequência atual; o closeout e a PR #1364 permanecem apenas como histórico e não autorizam produção.


## R5 — deliberação arquitetural histórica (30/11/2026)

Na sequência anterior, R5 foi registrado como **CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS** em 30/11/2026 e publicado pela PR #1364 (merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`). ADR-0004 e ADR-0005 foram aceitos naquela data. P-F não foi prototipado/medido; essa ausência foi registrada como risco residual para validação da primeira máquina SMS integrada. **Este registro não é aprovação vigente após 04/12/2026.**

## Implementação V2 publicada — 01/12/2026

A PR [#1368](https://github.com/leonardo201800478/SUN/pull/1368) foi merged em `main` pelo merge commit `df79727ae3b55ad375567b198df72c950d3e15e1`.

Escopo publicado:
- workspace Cargo ativo na raiz e crates `sun-chronos-time`, `sun-z80-core`, `sun-bus-core` e `sun-z80-bus-adapter`;
- conversões de tempo exatas com resto/fase, preview/commit e restore validado;
- Z80 temporal com M1, NOP, LD A,n e LD (HL),A;
- ledger transacional com WAIT tipado, sample e commit exactly-once;
- 96 vetores diferenciais CHRONOS/R2 e integração no workspace CI.

**CI da PR:** run [#46552335496](https://github.com/leonardo201800478/SUN/actions/runs/46552335496), HEAD validado `97a87c2c67935b7c12fca75fc104720013c060fc`. Rust workspace regression, Rust quality, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental = PASS. Os jobs de VDP, PSG, YM2413, R3, frame pacing, desktop e Z80 focused legado ficaram SKIPPED e não contam como PASS. CI pós-merge [#46561137759](https://github.com/leonardo201800478/SUN/actions/runs/46561137759), executada no merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`, = SUCCESS nos jobs aplicáveis; jobs de VDP/PSG/YM2413/R3/frame pacing/desktop/input e Z80 focused legado = SKIPPED.

Esta publicação é uma fatia técnica CHRONOS/Z80, **não** a máquina SMS integrada e não conclui F2. Não há declaração de compatibilidade geral SMS, precisão elétrica, performance ou frame pacing.

Próximos marcos: coordenador CHRONOS + máquina SMS; decode/memória/cartucho; snapshot composto CPU+adapter+CHRONOS; VDP SMS1; PSG SN76489; testes integrados e benchmark antes de congelar representação numérica/agenda.

## Consolidação de Pull Requests

- **#1364:** R5 aprovado e merged em `5e709d472044e2555cc4c15644f725314437e3d3`.
- **#1366 e #1367:** fechadas por consolidação em #1368; conteúdo e commits preservados.
- **#1368:** CHRONOS/Z80 merged em `df79727ae3b55ad375567b198df72c950d3e15e1`; CI pré-merge #46552335496 e CI pós-merge #46561137759 SUCCESS nos jobs aplicáveis.
- **#1369:** atualização documental merged em `d5eef73673c9698b8f1817abd89e1fc987068cd4`.
- **#1334:** fechada por consolidação; os casos S8 CANCELLED/ready_marker/wait_source estão cobertos pelo teste vigente em `test_r4_011_disposition_policy.py`.
- **#1362 e #1363:** fechadas como DEFERRED; GUI/assets e CLI permanecem preservadas em suas branches para fases futuras de host.
- **Estado auditado:** nenhuma PR aberta após a consolidação; branches históricas não foram apagadas.


## CHRONOS coordinator — primeira fundação

A branch `feat/sun-v2-chronos-coordinator-foundation` inicia o crate `sun-chronos-coordinator`, dependente apenas de `sun-chronos-time`. A fatia implementa seleção do limite conservador de avanço e validação dos resultados `Reached`, `StoppedAt`, `Blocked` e `Failed`.

A implementação registra limites simultâneos como conjunto, preserva identidade owner/ID/generation dos limites selecionados e não inventa precedência física. Ela **não** implementa agenda, dispatch, microsteps, avanço de dispositivos, integração SMS nem snapshot composto; portanto não conclui CHRONOS nem F2. Ver [CHRONOS_COORDINATOR_FOUNDATION.md](docs/temporal-core/CHRONOS_COORDINATOR_FOUNDATION.md).


## CHRONOS coordinator — cross-check R2

A PR [#1372](https://github.com/leonardo201800478/SUN/pull/1372) foi merged por squash em `8d5546f3215376378f587d7be835b1f710e63e6c`. A fatia adiciona 12 cenários determinísticos compartilhados entre o oráculo Python R2 e o teste de integração Rust. O escopo é somente a interseção R2-A/R2-T04: target, horizonte seguro inclusivo, obrigações causais e endpoints. Não valida lifecycle de deadlines, conversões de clocks, WAIT, IRQ/NMI, transações completas, snapshots, replay, microsteps ou performance.

A validação de resultados também exige rejeitar `Reached(T)` quando um deadline, boundary externo ou limite causal ainda está pendente exatamente em T. Um horizonte seguro inclusivo isolado não impede `Reached(T)` quando todas as obrigações foram resolvidas. A fundação do coordenador continua sem agenda, dispatch, orquestração de participantes ou integração com a máquina SMS; F2 permanece NOT RUN/BLOCKED.


## Workspace ativo e isolamento da V1

`Cargo.toml` é o **único workspace Cargo ativo do repositório**, e `Cargo.lock` é o único lockfile de compilação ativo. O workspace e seu lockfile ficam na raiz; comandos Cargo sem manifest explícito resolvem somente este workspace V2.

Comandos oficiais executados a partir da raiz:

```powershell
cargo fmt --manifest-path Cargo.toml --all -- --check
cargo clippy --manifest-path Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path Cargo.toml --release --workspace --locked
```

Os fontes V1 continuam nos caminhos históricos `legacy/v1/source/native/` e `legacy/v1/source/rust/` e são preservados para consulta. Manifests e lockfiles V1 que poderiam criar workspaces autônomos foram arquivados/desativados; workflows que compilavam V1 foram retirados de `.github/workflows/` e preservados em `legacy/v1/workflows/`. Nenhum pacote local resolvido pelo workspace V2 pode apontar para `legacy/v1/`.

O índice de arquivos, scripts, workflows e regras de consulta da V1 está em [legacy/v1/README.md](legacy/v1/README.md). A documentação normativa ativa fica em `docs/`; a documentação histórica V1 está em `legacy/v1/docs/`.


## Plataforma e otimização JIT

Windows x64/MSVC é a plataforma primária e exclusiva para testes de runtime, compatibilidade e benchmarks executáveis. A matriz Linux foi retirada dos testes futuros. A adoção de LLVM ORC JIT depende de ganho líquido mensurável contra o interpretador Rust otimizado e de equivalência funcional/temporal. Consulte [política de adoção JIT](docs/performance/JIT_ADOPTION_POLICY.md) e [instruções permanentes](PROJECT_INSTRUCTIONS.md#12-plataforma-primária-e-política-de-adoção-de-jit-decisão-do-responsável--2026-12-01).


## Licensing status — SUN-CNR 1.0 active

SUN V2 Covered Materials are distributed prospectively under [SUN-CNR 1.0](LICENSE), effective 2026-12-15. The Licensor named in the operative text is Leonardo da Silva Paiva; the selected venue is Volta Redonda, State of Rio de Janeiro, Brazil. The owner confirms that third parties reviewed the text under Brazilian legal requirements.

The license permits non-commercial study, execution, modification, forks and free redistribution. All Commercial Use is prohibited without prior, express written authorization. The root repository `LICENSE` applies SUN-CNR 1.0 to SUN V2. The archived V1 MIT license remains preserved at `legacy/v1/LICENSE`; third-party materials remain under their own terms. Earlier MIT grants are preserved and are not revoked retroactively. Third-party materials remain under their own terms. See [the licensing ADR](docs/legal/SUN_CNR_LICENSE_ADR_20261214.md) and [transition record](docs/legal/LICENSING_TRANSITION_AND_COMPATIBILITY.md).


### Registro histórico da integração SMS — 17/12/2026

Este snapshot é histórico e antecede as PRs #1951–#1954. Para o estado atual, consulte [WORK_STATE.md](WORK_STATE.md) e [OPERATIONAL_STATE_20261221.md](OPERATIONAL_STATE_20261221.md).

Naquele snapshot de 17/12/2026, A08-5/A08-6 continuavam DEFERRED e não bloqueavam componentes que não publicassem W; A08-5 foi implementada posteriormente na PR #1850 e A08-6 foi integrada na PR #1907. A08-7 permanece DEFERRED. A ADR BUS-A07 de autoridade contextual foi aceita e integrada pela PR #1793; `sun-device-contracts` é a autoridade única de admissão I/O e `sun-sms-machine` vincula a capability ao contexto ativo. A implementação contextual foi integrada pela [PR #1794](https://github.com/leonardo201800478/SUN/pull/1794), merge SHA `008d05f97e0582dff84cb5329dc7371fbe156c17`; checks aplicáveis no HEAD da PR e CI pós-merge PASS. Jobs SKIPPED não foram contados como PASS.

G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento: existe composition root `sun-sms-machine`, mas ainda não há runtime SMS executável; G4–G7 NOT RUN. O registry de produção BUS-A07 permanece vazio e production `IoRead`/`IoWrite` continuam `BlockUnresolved`. PSG N02 permanece test-only; VDP separado. UNKNOWNs de hardware, edges físicas, clocks, ratios, fases, epochs e microtiming não são promovidos. ROMs/BIOS permanecem locais; SG-1000 somente após estabilização SMS.
