# OPERATIONAL_STATE — 28/12/2026

## Main e evidência confirmada

- Main: `2b718d1291eda38d10a45f7ddcce94108a75cc7b`.
- PR #2199 MERGED em `ed8beb0e0900265663c3ddf2c7a06b402217dce6`; CI pós-merge #52372057433 SUCCESS.
- PR #2200 MERGED em `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; CI pré-merge #52375570342 SUCCESS, CI pós-merge #52376311951 SUCCESS, R4 bus adversarial #52375570373 SUCCESS.
- Main atual tem 512 workload probes DDCB/FDCB PASS e 92/92 prefix sequences VALIDATED.

## Estado Z80

- F1 — IN PROGRESS. PR #2199 integrou apenas o lote seguro de T-states internos com preview/commit CHRONOS e avanço/captura PSG. Não substitui o sequenciador por executor direto completo.
- F2 — NOT STARTED para migração do executor direto. As probes DDCB/FDCB agora têm evidência de workload no sequenciador atual; isso não equivale à migração de todas as famílias para o executor novo.
- E7 permanece CLOSED somente para `SMS1_NTSC_JAPAN`; E8/ZEXDOC/ZEXALL continua bloqueado até pré-requisitos e ROMs locais verificadas. Nenhuma ROM/BIOS foi usada nesta fatia.
- BASE 252; CB 256; ED 78 implementados e 178 reserved/undefined fail-closed; DD/FD 253 cada; DDCB/FDCB 256 cada. As classificações de prefixos parciais permanecem explícitas na matriz.

## Próxima unidade de produção

Branch ativa: `feat/z80-cb-dispatch-module-01`.

A unidade extrai o dispatch estático CB para `crates/z80-core/src/execute/cb.rs`, mantendo M1 SAMPLE como pré-condição, transações tipadas de memória, identidade dos transactions, flags, PC/R e fronteira de instrução. O módulo não acessa CHRONOS, bus ou dispositivos diretamente; continua dentro do único `z80-core`.

## Aceites ainda ausentes

- Executor direto completo e cursor retomável para as sete famílias.
- Equivalência diferencial integral de instruções, bus, WAIT, IRQ/NMI, snapshots e replay no novo caminho.
- Integração real de CPU/memória/mapper/VDP/PSG em sessão SMS.
- Frame efetivamente apresentado, PCM renderizado e áudio físico audível.
- GUI WGPU/Vulkan validada em runtime de produção e gameplay reproduzível.

Jobs ROM/runtime e ferramentas condicionais dos workflows recentes foram SKIPPED; não são PASS. O benchmark #2197/#2199 permanece descartável e não prova desempenho do runtime integrado.
