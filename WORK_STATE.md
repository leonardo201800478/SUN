# SUN V2 — estado de trabalho

**Atualizado:** 27/12/2026
**Main:** bfd76da3e8d66e6ec0c7e144baae9d6671f02a5a
**CI pós-merge #2156:** #52131835798 SUCCESS.

## Marcos integrados

- PR #2153: snapshot composto SMS Machine + Runtime MERGED; process-local/in-memory.
- PR #2155: regressão ED MERGED; 78 implementados, 178 reservados EXPECTED_UNSUPPORTED; nenhum OtherError.
- PR #2156: harness E8 ZEXDOC/ZEXALL MERGED; CPU-only, hashes v0.21 fixados, ROMs externas.

## Z80

| Espaço | Implemented | Limite |
|---|---:|---|
| BASE | 252 | 2 partial-prefix, 2 missing-prefix |
| CB | 256 | inclui RMW (HL) |
| ED | 78 | 178 reserved fail-closed |
| DD | 252 | 3 partial-prefix, 1 missing |
| FD | 252 | 3 partial-prefix, 1 missing |
| DDCB | 256 | diferencial adicional não fechado |
| FDCB | 256 | diferencial adicional não fechado |

E7 CLOSED somente para SMS1_NTSC_JAPAN. E8 harness IMPLEMENTED/MERGED; execução ZEXDOC/ZEXALL NOT RUN até os arquivos locais serem fornecidos e os SHA-1 conferidos. A matriz de prefixos contém 92 sequências; PR #2157 implementa 12 testes compostos, VALIDATED no CI #52132931593; merge pendente.

## SMS runtime e gates

Prioridade após Z80: runtime autorizado, input, VDP/IRQ, PSG e host audio, frames/presenter, firmware e GUI. A primeira meta é uma sessão SMS1 NTSC Japan com PSG; FM não bloqueia. G5 PARTIAL/OPEN: snapshot composto ainda não captura o estado global CHRONOS/replay e host.

## Evidências e limites

IMPLEMENTED != VALIDATED != MERGED. Classificar resultados como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN. Nenhum resultado Z80 atual declara gameplay ou compatibilidade comercial. ROMs/BIOS nunca versionadas.

## Processo por PR

Uma PR de produção por vez. Confirmar origin/main, implementar menor unidade completa, adicionar testes discriminantes, atualizar docs/matrizes, validar fmt/Clippy/test/workspace Release/diff no SHA exato, squash merge e confirmar CI pós-merge. SKIPPED não é PASS.
