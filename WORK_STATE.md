# SUN V2 — estado de trabalho

**Atualizado:** 27/12/2026
**Main de referência:** `56d01c8449292afe9fab9938c84480c05d8376df`
**CI pós-merge #2163:** #52156537615 SUCCESS.

## Marcos recentes

- PR #2161: readiness do runtime SMS1 e separação da região de firmware do perfil temporal integradas.
- PR #2162: botão físico PAUSE encaminhado como borda NMI ao Z80; pausa de transporte permanece independente.
- PR #2163: teclado → worker → sessão → runtime → máquina → leituras Z80 de `$DC/$DD`, estado ativo-baixo, snapshot V2 e liberação em perda de foco. CI PR #52156160798 e pós-merge #52156537615 SUCCESS.
- Limite atual do PAUSE: o worker consome comandos entre operações de frame; não há alegação de latência sub-frame.

## Marcos integrados

- PR #2153: snapshot composto SMS Machine + Runtime MERGED; process-local/in-memory.
- PR #2155: classificação ED MERGED; 78 implementados, 178 reservados EXPECTED_UNSUPPORTED; fail-closed.
- PR #2156: harness E8 ZEXDOC/ZEXALL MERGED; execução externa NOT RUN até ROMs locais com hashes confirmados.
- PR #2157: 12 regressões combinadas de prefixos MERGED.
- PR #2158: DD/FD BASE fallback snapshot-boundary conformance MERGED; CI pós-merge #52146266748 SUCCESS.
- PR #2159: escritas PSG autorizadas do perfil SMS1 MERGED.

## Z80

| Espaço | Implemented | Estado diferencial |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | implementado |
| ED | 78 | 178 EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | probes de workload PENDING |
| FDCB | 256 | probes de workload PENDING |

Matriz de prefixos: 92/92 VALIDATED; inventário exige 92 sequências e zero PENDING. A matriz de opcodes cobre 7×256 encodings. BASE 253 PASS/3 FAIL corresponde às entradas prefix DD/ED/FD, não a três instruções BASE ordinárias falhando. DDCB/FDCB estão implementados, mas as 512 probes de workload permanecem PENDING. E7 CLOSED somente para `SMS1_NTSC_JAPAN`; não declarar conformance integral. E8 harness IMPLEMENTED/MERGED; execução NOT RUN.

## Runtime SMS

A composição desktop/runtime, worker, raster por CHRONOS, captura de frames/PSG, DSP/PCM, host WASAPI e presenter Slint/WGPU está integrada. PR #2163 conectou teclado às portas `$DC/$DD`, com estado ativo-baixo, snapshot V2 e liberação das teclas na perda de foco; gamepad físico e remapeamento continuam pendentes. Noise rate 3 (clock Tone 2) permanece `BlockUnresolved`; rates 0-2 e demais writes PSG não são bloqueados por essa limitação. VDP INT é propagado ao Z80 no despacho de scanline; status `$BF` e H/V counter reads continuam bloqueados. Seleção de firmware ainda não chega à `main`; branch `feat/sms-firmware-boot-integration-20261227` conecta firmware catalogado validado ao worker e mantém bypass como opção explícita. CPAL 0.18.2 ainda não substitui o host WASAPI existente.

## GUI e execução

A PR #2161 faz `session-ready` refletir a criação bem-sucedida do runtime e da sessão de áudio: o worker só confirma readiness no primeiro `WorkerStatus::Info`. Falha de inicialização mantém a sessão não pronta e permite nova tentativa. A PR #2162 separa o botão PAUSE do console da pausa de transporte. Isso não significa que a ROM execute gameplay; no SHA-base `d588de1`, o estado de teclado ainda não chegava à máquina, as leituras de controle $DC/$DD estavam bloqueadas, firmware selecionado ainda não compunha o boot e leituras I/O/VDP continuavam com gates documentados.

## Input SMS — integrado

PR #2163 MERGED no commit `56d01c8449292afe9fab9938c84480c05d8376df`; CI pós-merge #52156537615 SUCCESS. O teclado percorre GUI → worker → SmsAudioSession → SmsRuntime → SmsMachine; o Z80 lê os valores ativos-baixos das portas `$DC/$DD`. O estado é preservado no snapshot V2 e as teclas são liberadas na perda de foco. A atualização de input não avança CHRONOS e o worker não declara latência sub-frame. Gamepad, hotplug, dispositivos especiais, port $3F e remapeamento permanecem fora desta fatia.

## Firmware SMS — implementação em andamento

Branch `feat/sms-firmware-boot-integration-20261227` parte do main `56d01c8449292afe9fab9938c84480c05d8376df`. Conecta a seleção persistida de firmware à composição da sessão, revalida tamanho/SHA-256 no worker e no Reset, preserva o mapeamento catalogado fail-closed e torna o bypass de compatibilidade uma opção explícita (não default). O caminho selecionado é software-compatibility boot / OBSERVATION; não declara BootProfile físico aceito nem boot evidence verificada. Estado: IMPLEMENTED candidate; VALIDATED PENDING; MERGED PENDING.

## Snapshot

G5 PARTIAL/OPEN. Snapshot atual é process-local; não é persistência, rewind nem captura global do coordenador CHRONOS, filas externas, PCM/host, WGPU/Slint ou SO.

## Evidências e processo

`IMPLEMENTED != VALIDATED != MERGED`. Classificar FACT, OBSERVATION, HYPOTHESIS/INFERENCE e UNKNOWN. Uma PR de produção por vez; nunca commitar diretamente em main. Validar fmt, Clippy `-D warnings`, testes workspace, Release e diff no SHA exato. SKIPPED nunca é PASS. ROMs/BIOS nunca versionadas.
