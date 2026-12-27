# SUN V2 — estado de trabalho

**Atualizado:** 27/12/2026
**Main de referência:** `d787a7c0aca3f62e2011e077dcb38645357dbeb9`
**CI pós-merge #2158:** #52146266748 SUCCESS.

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

A composição desktop/runtime, worker, raster por CHRONOS, captura de frames/PSG, DSP/PCM, host WASAPI e presenter Slint/WGPU está integrada. As escritas PSG autorizadas do perfil SMS1 foram integradas na PR #2159. Noise rate 3 (clock Tone 2) permanece `BlockUnresolved`; rates 0-2 e demais writes PSG não são bloqueados por essa limitação. A GUI recebe teclas, mas ainda não transmite o estado ao backend; reads $DC/$DD pendentes. VDP INT é propagado ao Z80 no despacho de scanline; status $BF e H/V counter reads continuam bloqueados. Seleção de firmware ainda não chega ao runtime. CPAL 0.18.2 ainda não substitui o host WASAPI existente.

## GUI e execução

A correção em revisão nesta branch faz `session-ready` refletir a criação bem-sucedida do runtime e da sessão de áudio: o worker só confirma readiness no primeiro `WorkerStatus::Info`. Falha de inicialização mantém a sessão não pronta e permite nova tentativa. Esse estado não significa que a ROM executa gameplay; input ainda não chega à máquina, firmware selecionado não compõe o boot e leituras I/O/VDP continuam com gates documentados.

## Snapshot

G5 PARTIAL/OPEN. Snapshot atual é process-local; não é persistência, rewind nem captura global do coordenador CHRONOS, filas externas, PCM/host, WGPU/Slint ou SO.

## Evidências e processo

`IMPLEMENTED != VALIDATED != MERGED`. Classificar FACT, OBSERVATION, HYPOTHESIS/INFERENCE e UNKNOWN. Uma PR de produção por vez; nunca commitar diretamente em main. Validar fmt, Clippy `-D warnings`, testes workspace, Release e diff no SHA exato. SKIPPED nunca é PASS. ROMs/BIOS nunca versionadas.
