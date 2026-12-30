> **SUPERSEDED — 30/12/2026.** Este estado de trabalho foi atualizado em 27/12 e contém contagens/PRs anteriores à conclusão da F1 e às integrações SMS posteriores. Não usar como estado corrente. A fonte operacional vigente é [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); o histórico abaixo permanece preservado.

---

# SUN V2 — estado de trabalho

**Atualizado:** 27/12/2026
**Main de referência:** `c6ad9a8278167fe0df247804b9468a4cfa3046cb`
**CI pós-merge #2164:** #52159910663 SUCCESS.

## Marcos recentes

- PR #2161: readiness do runtime SMS1 e separação da região de firmware do perfil temporal integradas.
- PR #2162: botão físico PAUSE encaminhado como borda NMI ao Z80; pausa de transporte permanece independente.
- PR #2163: teclado → worker → sessão → runtime → máquina → leituras Z80 de `$DC/$DD`, estado ativo-baixo, snapshot V2 e liberação em perda de foco. CI PR #52156160798 e pós-merge #52156537615 SUCCESS.
- PR #2164: firmware catalogado validado integrado ao boot SMS1; bypass direto somente por escolha explícita. CI pós-merge #52159910663 SUCCESS.
- Limite atual do PAUSE: o worker consome comandos entre operações de frame; não há alegação de latência sub-frame.

## Marcos integrados

- PR #2153: snapshot composto SMS Machine + Runtime MERGED; process-local/in-memory.
- PR #2155: classificação ED MERGED; 78 implementados, 178 reservados EXPECTED_UNSUPPORTED; fail-closed.
- PR #2156: harness E8 ZEXDOC/ZEXALL MERGED; execução externa NOT RUN até ROMs locais com hashes confirmados.
- PR #2157: 12 regressões combinadas de prefixos MERGED.
- PR #2158: DD/FD BASE fallback snapshot-boundary conformance MERGED; CI pós-merge #52146266748 SUCCESS.
- PR #2159: escritas PSG autorizadas do perfil SMS1 MERGED.
- PR #2161: readiness do runtime e sessão de áudio MERGED.
- PR #2162: botão PAUSE dedicado → NMI MERGED.
- PR #2163: input teclado P1/P2 → ports `$DC/$DD` MERGED.
- PR #2164: firmware catalogado validado no boot SMS1 MERGED.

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

A composição desktop/runtime, worker, raster por CHRONOS, captura de frames/PSG, DSP/PCM, host WASAPI e presenter Slint/WGPU está integrada. PR #2163 conectou teclado às portas `$DC/$DD`, com estado ativo-baixo, snapshot V2 e liberação das teclas na perda de foco. PR #2164 conectou firmware catalogado validado ao boot SMS1; bypass permanece opção explícita, sem aceitar identidade física nem declarar boot evidence verificada. PR #2165 torna configurável o mapa de seis ações do teclado P1; gamepad físico continua pendente. Noise rate 3 (clock Tone 2) permanece `BlockUnresolved`; rates 0-2 e demais writes PSG não são bloqueados por essa limitação. VDP INT é propagado ao Z80 no despacho de scanline; status `$BF` e H/V counter reads continuam bloqueados. CPAL 0.18.2 ainda não substitui o host WASAPI existente.

## GUI e execução

PR #2161 faz `session-ready` refletir a criação bem-sucedida do runtime e da sessão de áudio. PR #2162 separa o botão PAUSE dedicado (NMI) da pausa de transporte. PR #2163 conecta teclado e ports `$DC/$DD`; PR #2164 conecta firmware catalogado validado ao boot. Isso ainda não significa gameplay: leituras I/O/VDP `$BF` e H/V counters continuam com gates documentados; gamepad físico e CPAL ainda pendentes.

## Input SMS — remapeamento em andamento

PR #2163 MERGED no main `c6ad9a8278167fe0df247804b9468a4cfa3046cb`; CI pós-merge #52156537615 SUCCESS. O teclado percorre GUI → worker → SmsAudioSession → SmsRuntime → SmsMachine; o Z80 lê valores ativos-baixos das portas `$DC/$DD`. O estado é preservado em snapshots V2 e liberado na perda de foco. PR #2165 adiciona configuração persistente das seis ações P1, validação de duplicatas, atualização do worker e bloqueio de modificadores no key-press. Estado: IMPLEMENTED candidate; VALIDATED PENDING; MERGED PENDING. Gamepad/hotplug/dispositivos especiais e port `$3F` permanecem fora desta fatia.

## Firmware SMS — integrado

PR #2164 MERGED no commit `c6ad9a8278167fe0df247804b9468a4cfa3046cb`; CI pós-merge #52159910663 SUCCESS. O runtime consome a seleção persistida de firmware, revalida tamanho/SHA-256 no worker e no Reset, aceita somente catálogo compatível com SMS1 NTSC Japão e mantém bypass como escolha explícita. O caminho selecionado é software-compatibility boot / OBSERVATION; não declara BootProfile físico aceito nem boot evidence verificada.

## Snapshot

G5 PARTIAL/OPEN. Snapshot atual é process-local; não é persistência, rewind nem captura global do coordenador CHRONOS, filas externas, PCM/host, WGPU/Slint ou SO.

## Evidências e processo

`IMPLEMENTED != VALIDATED != MERGED`. Classificar FACT, OBSERVATION, HYPOTHESIS/INFERENCE e UNKNOWN. Uma PR de produção por vez; nunca commitar diretamente em main. Validar fmt, Clippy `-D warnings`, testes workspace, Release e diff no SHA exato. SKIPPED nunca é PASS. ROMs/BIOS nunca versionadas.
