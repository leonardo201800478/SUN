# SUN V2 — Strife Uranus Neptune

## Checkpoint operacional — 29/12/2026 (após PR #2212)

- Main: `64cf0dd5595086b5485f1ff9e9269d0d62b2e020`; PR #2212 integrada por squash.
- Gates da PR #2212: workflow SUN V2 CI e R4 adversarial PASS no HEAD `a071cc236ce0a5ed862399c4a73bf7606c037934`. CI pós-merge no SHA resultante: NOT RUN.
- Incremento seguinte em revisão: dispatch BASE de `LD A,(nn)` e `LD (nn),A` (`0x3A`/`0x32`), capturando o dado de store no SAMPLE do opcode e preservando a continuação de fetch, transações, WAIT, SAMPLE/COMMIT e validação de snapshot no sequenciador.
- F1 permanece IN PROGRESS: dispatch especializado não equivale ao executor direto completo; sem declaração de gameplay ou ganho de desempenho.

SUN V2 é um emulador Sega Master System em Rust, com CHRONOS como autoridade temporal única. O workspace ativo está na raiz do repositório; `legacy/v1/` é apenas referência histórica e não participa da compilação nem da arquitetura V2.

## Sprint ativa — SUN-Z80-DIRECT-01 (28/12/2026)

O plano `SMS-FUNCTIONAL-01` foi substituído por `docs/sprints/Z80_DIRECT_EXECUTION_01_20261228.md`. A migração segue com executor direto no crate existente `crates/z80-core`, preservando CHRONOS, bus transactions, WAIT, SAMPLE/COMMIT, interrupções, snapshots e replay. Não criar outro crate Z80 de produção.

Main confirmado em 29/12/2026: `64cf0dd5595086b5485f1ff9e9269d0d62b2e020`. PR #2210 e #2211 MERGED. CI pós-merge de #2211: NOT RUN; não promover como PASS. F1 permanece em migração incremental; F2 tem 512 probes DDCB/FDCB PASS no sequenciador atual.

F1 — primeira fatia PASS: lote de T-states internos CHRONOS/SMS/PSG integrado por PR #2199. A branch `feat/z80-cb-dispatch-module-02` (PR de extração CB) isola o dispatch estático da família CB; isso ainda não é executor direto completo nem gameplay. F2: 512 probes DDCB/FDCB PASS no sequenciador atual; port das famílias para o executor direto ainda pendente.
## Estado atual — 28/12/2026

- Main de referência da sprint SUN-Z80-DIRECT-01: `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`.
- PR #2189 recuperou a paridade V1 dos writes `$F0-$F2` sem YM2413; CI da PR #52198599252 e pós-merge #52200797797: SUCCESS.
- PR #2188 integrou regressões Z80/snapshot para SRAM/ROM fail-closed; CI da PR #52201727169 e pós-merge #52202102786: SUCCESS no SHA exato.
- Nova etapa ativa: classificador V1 de mapper em `sms-memory` e `sms-runtime`. Sega Standard é admitido; Codemasters/Sega Extended são detectados e rejeitados antes da sessão até haver implementação completa.
- PR #2187 integrou mirrors VDP por A7/A6/A0 e leitura de VCounter no perfil SMS1 NTSC 192; HCounter e status read/ack continuam fail-closed.
- Auditoria S1 de mapper/memória em andamento: SRAM de cartucho permanece fora do contrato e fail-closed; a ROM permanece imutável.
- PRs #2153, #2155, #2156, #2157, #2158, #2159, #2161, #2162, #2163 e #2164: MERGED.
- PR #2163 integrou teclado às portas `$DC/$DD`; PR #2164 conectou firmware catalogado validado ao boot SMS1. PR #2165 implementa remapeamento persistente das seis ações de teclado P1.
- Z80: E7 CLOSED somente para `SMS1_NTSC_JAPAN`; E8 harness CPU-only IMPLEMENTED/MERGED, execução ZEXDOC/ZEXALL NOT RUN até ROMs locais v0.21 com SHA-1 confirmado.
- ED: 78 encodings implementados; 178 undefined/reserved classificados EXPECTED_UNSUPPORTED e fail-closed.
- Matriz de prefixos: 92/92 VALIDATED; inventário exige zero sequências PENDING.
- Matriz de opcodes: sete espaços, 256 encodings cada. DDCB/FDCB têm 256 encodings implementados por espaço e 512 probes V2 PASS; o modelo de referência é test-only e não constitui evidência de silício físico.
## Cobertura Z80

| Espaço | Implementados | Estado adicional |
|---|---:|---|
| BASE | 253 | 2 partial-prefix (DD, FD); 1 expected unsupported (ED) |
| CB | 256 | implementado |
| ED | 78 | 178 undefined/reserved fail-closed |
| DD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) |
| FD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) |
| DDCB | 256 | workload probe PASS (parte dos 512 testes) |
| FDCB | 256 | workload probe PASS (parte dos 512 testes) |

IMPLEMENTED, VALIDATED e MERGED são estados distintos; nenhum deles, isoladamente, declara gameplay compatível.

## Arquitetura

- CPU, memória, barramentos, mapper, VDP, PSG/FM, IRQ, snapshots, replay e tempo virtual pertencem ao backend Rust.
- CHRONOS mantém execução serial, determinística e sem ponto flutuante no núcleo temporal.
- GUI Slint cuida de interface, entrada e apresentação; não emula nem avança ciclos.
- Sem JIT, frame skipping ou timing hacks.
- Evidências: FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- Perfil de compatibilidade de software não substitui identidade física do hardware.

## Estado do SMS

A composição de sessão/worker, raster por CHRONOS, captura de frames/PSG, DSP/PCM e presenter Slint/WGPU está integrada; as escritas PSG autorizadas do perfil SMS1 foram integradas na PR #2159. PR #2163 conectou teclado às portas `$DC/$DD`, com estado ativo-baixo e snapshot V2; PR #2164 conectou firmware catalogado validado ao boot, com bypass explícito e sem aceitar identidade física. PR #2165 adiciona mapeamento persistente e configurável das seis ações do teclado P1, com prevenção de duplicatas e liberação na perda de foco. Gamepad físico continua pendente. Noise rate 3 (clock Tone 2) continua `BlockUnresolved`; VDP INT é propagado ao Z80, mas leituras `$BF` e H/V counters continuam bloqueadas. O host atualmente integrado é WASAPI; CPAL 0.18.2 ainda precisa ser reconciliado. Readiness confirma composição runtime/áudio, não gameplay. PR #2166 exige WGPU 30/Vulkan sem fallback OpenGL e distingue runtime integrado de sessão ativa; a inicialização do presenter e a publicação sustentada de frames ainda dependem de validação local. G5 permanece PARTIAL/OPEN: snapshot process-local, não persistência nem replay global.

## Governança

- Uma PR de produção por vez; nunca commitar diretamente em `main`.
- Validar workflows no SHA exato; distinguir PASS, FAIL, BLOCKED e NOT RUN. SKIPPED nunca é PASS.
- PR #2050 permanece HOLD.
- Não versionar ROMs ou BIOS; testes manuais somente no marco autorizado.

## Licença

SUN-CNR 1.0. Consulte o arquivo de licença distribuído com o repositório.
