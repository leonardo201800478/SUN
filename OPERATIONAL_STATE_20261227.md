> **SNAPSHOT HISTÓRICO — 28/12/2026.** Este documento contém estados anteriores à conclusão da F1 (#2223) e às integrações SMS posteriores. Preservado para proveniência; não usar como estado corrente. Consulte [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md).

---

# SUN V2 — Operational State — 28/12/2026

## ATUALIZAÇÃO OPERACIONAL — 28/12/2026 (PREVALECE SOBRE OS REGISTROS ABAIXO)

**Main confirmado:** `2b718d1291eda38d10a45f7ddcce94108a75cc7b`.

### SUN-Z80-DIRECT-01

- **F0 — PASS:** ADR-0011 integrada pela PR #2198. O workflow pós-merge documental não foi disparado (NOT RUN).
- **F1 — primeira fatia PASS:** PR #2199 MERGED por squash no SHA `ed8beb0e0900265663c3ddf2c7a06b402217dce6`; PR HEAD `dde145354440ada577fdc3c78b69448dfb17afda`; CI PR run `52371119220` SUCCESS. O workflow pós-merge no SHA resultante não foi encontrado (NOT RUN). A fatia implementa lote de T-states internos com preview/commit CHRONOS e integração real SMS/PSG; M1, memória/I/O, WAIT e transações pendentes não são absorvidos pelo lote.
- **F2 — IN PROGRESS:** PR #2200 MERGED por squash no SHA `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; PR HEAD `afbfd2ed2233c221cd65ca72013a8158e752d390`; CI PR run `52375570342` SUCCESS. Os três testes DDCB/FDCB agora existem no V2 e o inventário exige seus símbolos e `PASS` em todas as 512 entradas. O workflow pós-merge no SHA resultante não foi encontrado (NOT RUN).
- **DDCB/FDCB:** 512/512 probes PASS com modelo de referência test-only independente dos helpers de produção; cobertura de resultado/flags, destino de registrador, WZ, R, PC, leituras/escritas, 20/23 T-states, WAIT, snapshot/restore, replay e substituição de prefixo. Evidência de comportamento do software V2; não é prova de silício físico.
- **Z80:** E7 CLOSED somente para `SMS1_NTSC_JAPAN`. E8 harness ZEXDOC/ZEXALL v0.21 IMPLEMENTED/MERGED; execução externa NOT RUN até ROMs locais autorizadas e SHA-1 confirmado. Não versionar ROMs/BIOS.
- **F3–F7:** ainda não concluídos. Nenhuma evidência de gameplay, frame visível ou áudio físico é promovida por estas PRs.

### Validação e limites

- PR #2199: fmt, Clippy `-D warnings`, testes workspace, Release, regressões direcionadas e gates aplicáveis PASS no HEAD exato.
- PR #2200: fmt, Clippy `-D warnings`, testes workspace, Release, regressões Z80 direcionadas, Linux A08-5, R3 source package, documentation hygiene e quality aggregate PASS no HEAD exato.
- Jobs ROM/hardware e suites externas condicionais marcados SKIPPED não são PASS.
- CHRONOS continua autoridade temporal única; execução serial; sem JIT, frame skipping, timing hacks ou clocks independentes. V1 permanece apenas referência comportamental, nunca arquitetura de produção.

---



**Main reconciliado:** `4dc0ac663a29cb917afaaab59470c96dcd818a53`.
**CI do baseline:** SUN V2 CI run `52359380634` SUCCESS; Rust quality and unit regression SUCCESS.

## Sprint ativa — SUN-Z80-DIRECT-01 (28/12/2026)

O plano `SMS-FUNCTIONAL-01` foi substituído por `docs/sprints/Z80_DIRECT_EXECUTION_01_20261228.md`. A migração segue com executor direto no crate existente `crates/z80-core`, preservando CHRONOS, bus transactions, WAIT, SAMPLE/COMMIT, interrupções, snapshots e replay. Não criar outro crate Z80 de produção.

Main após a reconciliação documental: `4dc0ac663a29cb917afaaab59470c96dcd818a53`. F0 PASS: ADR-0011 integrada na PR #2198; Documentation patch hygiene, R3 audit source package e Rust quality/unit regression PASS no SHA validado. O workflow pós-merge não foi disparado para a PR documental (NOT RUN), sem alterações de código.

F1 IN PROGRESS — PR #2199: primeira fatia implementa cursor/token de lote para T-states internos consecutivos em `z80-core`, preview/commit temporal exato no bridge e integração real em `sms-machine`, incluindo avanço/captura PSG. M1, memória/I/O, WAIT, NMI-internal, transações pendentes e fronteiras causais permanecem fora do lote. CI e equivalência estão pendentes; isso ainda não fecha o executor Z80 completo nem comprova gameplay.
---

# Operational State — snapshot histórico anterior à SUN-Z80-DIRECT-01 — 28/12/2026

**Main histórico:** `c6ad9a8278167fe0df247804b9468a4cfa3046cb`.
**PR #2164:** MERGED — firmware catalogado validado integrado ao boot SMS1.
**CI pós-merge #2164:** #52159910663 — SUCCESS no merge SHA exato.
**PR #2163:** MERGED — teclado/controles `$DC/$DD`.
**PR #2157:** MERGED; PR HEAD `b8075a0afd6544f82362430846c3ca7a2a8adc9a`.
**CI pós-merge #2157:** #52134070611 — SUCCESS no merge SHA exato.

## Z80 — estado reconciliado

| Espaço | Encodings implementados | Estado adicional |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | 256 implementados |
| ED | 78 | 178 undefined/reserved = EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | 256 implementados; workload probes PENDING |
| FDCB | 256 | 256 implementados; workload probes PENDING |

A matriz combinada contém **92/92 sequências VALIDATED**. `opcode_matrix_inventory.rs` exige 92 sequências classificadas e zero PENDING. As 12 regressões combinadas da PR #2157 estão integradas. A matriz de opcodes contém 1.792 linhas (256 por espaço); os 178 ED reservados permanecem fail-closed. BASE registra 253 probes PASS e 3 FAIL correspondentes especificamente aos bytes de prefixo DD/ED/FD, conforme esperado pelo inventário. DDCB/FDCB têm implementação classificada, mas as 512 probes diferenciais ainda estão PENDING.

**E7:** CLOSED somente para `SMS1_NTSC_JAPAN`; isso não equivale a conformance integral ou gameplay.
**E8:** harness ZEXDOC/ZEXALL v0.21 IMPLEMENTED/MERGED; execução externa NOT RUN até ROMs locais e SHA-1 conferido. Não versionar ROMs.

## Runtime SMS — estado real

- PR #2088 integrou a composição desktop do runtime, worker, avanço serial CPU/PSG até fronteiras VDP, captura de frame/PSG, DSP/PCM, host WASAPI e presenter Slint/WGPU.
- PR #2161 corrigiu readiness; PR #2162 encaminha PAUSE dedicado como NMI ao Z80; PR #2163 integra teclado e reads Z80 de `$DC/$DD`, com estado ativo-baixo e snapshots V2.
- PR #2164 integra firmware catalogado validado ao boot do runtime SMS1 NTSC Japão, revalidando tamanho/SHA-256 no worker e no Reset. Bypass direto permanece apenas como escolha explícita. Classificação: software-compatibility boot / OBSERVATION; identidade física permanece UNKNOWN e boot evidence não é promovida a verificada.
- PR #2165 adiciona mapeamento persistente das seis ações do teclado P1, prevenção de duplicatas, atualização do worker sem avanço CHRONOS e liberação de teclas. Gamepad/hotplug ainda pendentes.
- A linha INT combinada do VDP é propagada ao latch INT do Z80 no despacho de fronteira de scanline. A leitura de status `$BF` e leituras de contadores H/V permanecem bloqueadas/não admitidas; não declarar a cadeia completa de acknowledge/clear validada.
- A PR #2159 implementa decode/authorization PSG de `$40-$7F`, incluindo `$7E/$7F`, com commit CHRONOS; o N02 físico permanece separado. Noise rate 3 (clock Tone 2) continua `BlockUnresolved` até admissão da relação de fase; rates 0-2 e demais writes PSG seguem operacionais.
- O host de áudio atualmente integrado é WASAPI. CPAL 0.18.2 ainda precisa ser reconciliado com a arquitetura-alvo antes do aceite final.
- Não há demonstração documentada de gameplay com ROM comercial/homebrew local. A sessão aberta pela GUI e a janela renderizada, isoladamente, não são critério de aceite.

## Snapshot e gates

`SmsMachineSnapshotV2` e `SmsRuntimeSnapshotV2` são process-local/in-memory. Não incluem codec persistente, rewind, ledger global CHRONOS, filas externas, PCM/host, WGPU/Slint ou estado do SO. **G5 PARTIAL/OPEN**.

## Unidade de produção em andamento

PR #2165 — branch `feat/keyboard-remapping-20261227`.
Escopo: tornar configurável e persistente o mapeamento das seis ações de teclado P1; validação de duplicatas; liberação pressionar/soltar; atualizações para worker sem avançar CHRONOS; controles bloqueados enquanto o worker está ativo.
Estado: IMPLEMENTED candidate; VALIDATED PENDING; MERGED PENDING.

## Próximas unidades

1. Validar/merge remapeamento de teclado e confirmar CI pós-merge.
2. Integrar gamepad físico/hotplug/desconexão, direcional/botões e PAUSE→NMI com gate próprio.
3. Reconciliar CPAL 0.18.2 com o host WASAPI atual, preservando DSP/resampler/SPSC e CHRONOS.
4. Completar testes end-to-end VDP/IRQ, frame atômico, presenter e saída de áudio; manter `$BF` e H/V counters fail-closed até contrato/evidência próprios.
5. Executar teste manual somente quando ROM/BIOS locais autorizados estiverem disponíveis.

## Restrições

CHRONOS é autoridade temporal única; execução serial/determinística. Sem JIT, frame skipping, timing hacks, clocks independentes ou floats no núcleo temporal. Backend Rust contém toda a emulação; GUI apenas input/apresentação/SO. Perfil de software separado da identidade física; UNKNOWN e BlockUnresolved seletivos. PR #2050 HOLD. Não versionar ROMs/BIOS. SKIPPED nunca é PASS.


## Atualização operacional — 28/12/2026 — pós-PR #2187

- **Main:** `13e300946f7bf11fec486923eada1ed2b133f637`.
- **PR #2187:** MERGED por squash; PR HEAD validado `f9093f5b10625d904f4d05165ec7c3b2f1b5898e`.
- **CI da PR:** #52194264039 — SUCCESS no HEAD exato.
- **CI pós-merge:** #52194728866 — SUCCESS no merge SHA exato.
- **Validações PASS:** V2 change-impact; `git diff --check`; Windows workspace format, Clippy e testes; componentes SMS direcionados (incluindo Z80, VDP, PSG, DSP, FM, memória, firmware, CHRONOS bridge e SMS integration); Linux A08-5; Windows Release workspace.
- **SKIPPED:** somente jobs condicionais sem escopo de execução nesta mudança; não contabilizados como PASS.

### VDP — estado após PR #2187

A decodificação VDP por A7/A6/A0 agora reconhece mirrors de data/control; a leitura de VCounter está ligada ao cursor raster CHRONOS-owned para o perfil de software SMS1 NTSC 192. HCounter e status read/ack permanecem fail-closed. O resultado é software-compatibility contract/OBSERVATION, não prova de decode elétrico, fase física ou identidade de silício. Nenhum gate de gameplay foi promovido.

### S1 — Mapper/memória: auditoria em andamento

**FACT — código no merge SHA `13e3009...`:**
- Sega mapper implementa três slots ROM de 16 KiB, com os primeiros 1 KiB do slot 0 fixos.
- System RAM: 8 KiB espelhada em `$C000-$FFFF`, condicionada ao bit 4 do Memory Control.
- Snapshot `SmsMemorySnapshot` inclui Memory Control, System RAM, mapper control e bancos; a ROM imutável é vinculada por SHA-256 e tamanho.
- O bit 3 do controle do mapper seleciona SRAM no slot 2 no modelo do componente, mas não existe backing SRAM admitido: leitura retorna `Unmapped`, e a máquina bloqueia operações de leitura/escrita não suportadas antes do grant/commit.
- O bit 7 de `$FFFC` é um latch admitido no perfil, não uma autorização para modificar a imagem ROM. A ROM continua imutável.
- SRAM, SRAM bank select, external RAM, ROM-write effect e revisões não admitidas permanecem fora do contrato atual.

**Próxima regressão:** PR #2188 adiciona testes integrados Z80 para SRAM selecionada, write-protect/ROM imutável, matriz de valores não admitidos de `$FFFC` e preservação do estado no snapshot/restore. Nenhuma SRAM é implementada nesta unidade.

**Estado:** S1 IN PROGRESS; gameplay NÃO VALIDATED; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN.


## Atualização operacional — 28/12/2026 — recuperação de paridade V1

- **PR #2189:** squash-merged em `b0d98070c287cba4acbfe1e97ed6e0f00ce4fa47`.
- **HEAD validado da PR:** `59a1ba94ce25e97110cd178ad33f4ee89edea0fb`; CI #52198599252 SUCCESS.
- **Correção de paridade:** no perfil SMS1 PSG-only sem YM2413, writes em `$F0-$F2` agora completam como no-effect no boundary de commit CHRONOS. `$E0-$EF` e `$F3-$FF` continuam fail-closed.
- **CI pós-merge:** #52200797797 SUCCESS no merge SHA `b0d98070c287cba4acbfe1e97ed6e0f00ce4fa47`; workspace, Clippy, testes, SMS components, Release e A08-5 PASS.
- **PR #2188:** HEAD validado `d292fa70b1cf497ff5b6ae258357cc0dfc10cd7e`; CI #52201040472 SUCCESS. Format, Clippy, workspace tests, SMS component tests, Release, A08-5, source package, docs hygiene e quality status PASS; jobs condicionais SKIPPED permanecem fora do PASS. A branch-base está sendo reconciliada com `main` antes do squash merge.
- **Sprint ativa:** `docs/sprints/SUN_V1_BEHAVIOR_PARITY_20261228.md` e `docs/sprints/V1_V2_PARITY_MATRIX_20261228.md`. Primeiro caso de paridade implementado; mapper/memória e gameplay permanecem em auditoria, sem alegação de sessão funcional.


## Atualização operacional — 28/12/2026 — PR #2188 e mapper V1

- **PR #2188:** squash-merged em `74c2f96c29eb504459d53e7acfcc5cf1b54b4f38`.
- **CI pré-merge:** #52201727169 SUCCESS no HEAD validado da PR.
- **CI pós-merge:** #52202102786 SUCCESS no merge SHA exato; workspace Windows, Clippy, testes, SMS components, Release, A08-5, R3 source package, docs hygiene e quality status PASS.
- Jobs condicionais SKIPPED permanecem fora do PASS.
- **Nova etapa:** classificador V1 de mapper portado na branch `feat/sms-mapper-detection-v1-parity-20261228`; Sega Standard admitido, Codemasters/Sega Extended identificados e rejeitados antes da sessão. Nenhuma identidade física é inferida.


## Candidate update — 28/12/2026 / PR #2192 (Ready for review)

The prior `$BF` status-read block is being superseded for the exact `SMS1_NTSC_JAPAN` software profile by a distinct `SoftwareCompatibilityByte` result disposition. The candidate carries the first overflow SAT index through the renderer and runtime, performs the destructive status sample at the existing inferred T3 boundary, clears pending VDP status/control state, and refreshes Z80 INT. VDP, machine and runtime snapshots are schema 3. Physical electrical bus drive, silicon identity and sub-scanline timing remain UNKNOWN. This candidate is not merged and does not promote the gameplay gate.


## Atualização operacional — 28/12/2026 — retomada PR #2191

- **Main confirmada:** `ca7edc0b6e6dc00adffe1ec8138e6e6af107f430` (PR #2192 integrada; status read `$BF` usa `SoftwareCompatibilityByte` restrito ao perfil `SMS1_NTSC_JAPAN`). Drive elétrico físico e sub-scanline timing permanecem UNKNOWN; `$7F` HCounter continua bloqueado.
- **PR ativa:** #2191, Draft, branch `test/quick-sms-diagnostic-roms-20261228`.
- **HEAD reconciliado:** `9f223162c399cb1261cd4fe41c53b71a1aa737c2`; merge parent main `ca7edc0b6e6dc00adffe1ec8138e6e6af107f430` + branch anterior `bc9ac37cf2380a098ec24e2cdc31ea2c301328b5`. PR compare: 49 commits ahead / 0 behind.
- **Correção de fixture:** teste de RGB estático ajustado para `R1=0x00` visível; fixtures de runtime e sprite renderer também usam D6=0 para imagem visível. A condição blank permanece `R1.D6=1`.
- **Evidência histórica:** CI #52223326928 no SHA `bc6e04ece62f32764860ef228b2cf464cbbb236a` falhou no teste RGB (fixture em blank) e na execução estrita antiga: ZEXALL `BIT 3,A` divergente; SMSVDPTest bloqueada em `$BF` antes da integração #2192. ZEXDOC e SMS Test Suite passaram naquele HEAD. Estes resultados não validam o HEAD reconciliado.
- **Estado atual de gates:** PR HEAD `9f223162c399cb1261cd4fe41c53b71a1aa737c2` = VALIDATION PENDING / NOT RUN; aguardar CI acionado após atualização documental. Não declarar Z80, VDP, gameplay, PSG host ou apresentação concluídos.
- **Limitação visual mantida:** as capturas PPM históricas eram marcadores uniformes. A ROM VDP ainda não comprova checkerboard, tiles variados, sprite em posição conhecida nem pixels discriminantes. Captura PSG digital não prova entrega física ao host.