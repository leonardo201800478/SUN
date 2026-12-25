# SUN V2 — estado operacional (25/12/2026)

## Baseline confirmado

- Repositório: `leonardo201800478/SUN`.
- `main` antes da PR de aliases: `4eb409e7270e154d952a13b17c53a740d1d4cc6d`.
- PR #2118 (reconciliação documental após #2113–#2117): MERGED no SHA `4eb409e7270e154d952a13b17c53a740d1d4cc6d`; os checks aplicáveis da PR passaram.
- Snapshot CPU-local no baseline da main: schema v31.
- A PR de produção seguinte é um candidato separado para ED 70/71; não considerar seu conteúdo integrado até o squash merge e CI pós-merge.

## Registro de produção — sequência Z80

### PR #2113 — ED RRD/RLD

- MERGED; PR HEAD `5b05aad6f735269528f749a7eb97c213639817c4`; merge SHA `69f19f7d512eac39feed47886d39026ab0e3b13c4`.
- ED 67 RRD e ED 6F RLD; 18T nominais, leitura de (HL), quatro T-states internos e escrita.
- ZiLOG: transformação, timing nominal e flags documentadas. F3/F5 e WZ=HL+1: OBSERVATION da V1.
- Snapshot CPU-local v27.

### PR #2114 — Q/previous-Q para RRD/RLD

- MERGED; PR HEAD `dd0fa12c78331f74a26de071eb0b2b7fc52443fd`; merge SHA `4078fa1ae639967ec1f060c1497770f775a587df`.
- Para RRD/RLD somente: previous-Q captura Q de entrada; Q é limpo na admissão e recebe F resultante ao fim dos quatro T-states internos.
- F3/F5, WZ e transições Q são OBSERVATIONS delimitadas à família. Snapshot CPU-local v28.

### PR #2115 — ED block transfer

- MERGED; PR HEAD `4244fe3a4947a3a614e4a3ba23c54e97b5137261`; merge SHA `7113cdb2cf70dd51ee6e0be53ba97d988a30218a`.
- Implementadas LDI/LDD/LDIR/LDDR (A0/A8/B0/B8), com leitura HL e escrita DE em transações independentes.
- Cauda interna e repetição são estados retomáveis; WAIT, snapshot/restore e partição determinística cobertos.

### PR #2116 — ED block compare

- MERGED; PR HEAD `17d322acd292038dbc13e28af08a82f5c1cd3e48`; merge SHA `a8acd02a0679f6cdc7982e5d8379b70314a6b22e`.
- Implementadas CPI/CPD/CPIR/CPDR (A1/A9/B1/B9), leitura de memória, cinco T-states internos e cinco adicionais para repetição.
- WAIT, snapshots, restore, validação e partição determinística cobertos.

### PR #2117 — ED block I/O

- MERGED; PR HEAD `43ded2d1f93db05854467dc8eb113ba996b37a79`; merge SHA `0e7e8bd2d57d9dcc9de9ca6060096b143dd6b8f9`.
- Implementadas INI/IND/INIR/INDR (A2/AA/B2/BA) e OUTI/OUTD/OTIR/OTDR (A3/AB/B3/BB).
- WAIT, identidade de transação, snapshots, restore e partição determinística foram validados.
- F-021 (Block I/O) permanece separado de F-022 (Block transfer/compare). E7.7 permanece IN_PROGRESS.

### PR #2118 — reconciliação documental

- MERGED no SHA `4eb409e7270e154d952a13b17c53a740d1d4cc6d`.
- Sincronizou OPERATIONAL_STATE, ROADMAP, PROJECT_INSTRUCTIONS, README do Z80 e matriz descritiva após os lotes #2113–#2117.
- Checks aplicáveis da PR: targeted SMS regression, Rust quality/unit regression, R3 audit source, R4 bus probes, change-impact e documentation hygiene = SUCCESS. Jobs condicionais SKIPPED não foram contados como PASS.
- CI pós-merge run `51824672473`: SUCCESS no SHA exato `4eb409e7270e154d952a13b17c53a740d1d4cc6d`.

## PR #2119 — ED 70/71 (OPEN; não integrada)

- PR #2119 aberta sobre base `4eb409e7270e154d952a13b17c53a740d1d4cc6d`; escopo: ED 70 `IN (C)` e ED 71 `OUT (C),0`, ambos encodings não documentados.
- ED 70 lê a porta BC, descarta o byte e atualiza flags conforme o padrão IN; F3/F5, WZ=BC+1 e Q/previous-Q são OBSERVATIONS da V1.
- ED 71 escreve zero na porta BC, preserva flags e atualiza WZ=BC+1 como OBSERVATION da V1.
- Ambos usam dois M1 + ciclo I/O T1/T2/TW automático/T3, 12T nominais, WAIT suspensível e transação de barramento com commit exactly-once para escrita.
- Snapshot CPU-local schema v32 no candidato; contexto valida PC, R, transação, BC, flags, Q/previous-Q e WZ. Sem migração implícita.
- A implementação não habilita portas de produção SMS nem prova comportamento físico. Evidência = OBSERVATION da V1; não promover a FACT.
- F-021 e F-022 não são alterados.

## Z80 — cobertura

A matriz executável `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` no candidato ED70/71 registra:

| Espaço | Implementados | Outros estados |
|---|---:|---|
| BASE | 252 | 2 prefixos parciais; 2 prefixos ausentes |
| CB | 256 | nenhum |
| ED | 78 | 178 undefined |
| DD / FD / DDCB / FDCB | 0 | 256 missing em cada espaço |

Esses números são inventário do harness, não fechamento semântico, timing físico ou compatibilidade com jogos. O candidato ED70/71 só passa a baseline de main após merge e CI pós-merge.

## Próxima execução

- Após integrar ED70/71, retomar DD/FD, IX/IY, precedência de prefixos repetidos, fallback de prefixo ignorado e exceções H/L, em lotes coesos.
- Depois DDCB/FDCB; manter E7 como gate anterior à validação E8.
- E7 permanece OPEN; E8, ZEXDOC e ZEXALL permanecem BLOCKED até o fechamento de E7.
- Não declarar gameplay ou compatibilidade com ROM a partir de testes sintéticos.

## Restrições preservadas

- CHRONOS é a autoridade temporal única; execução serial, sem JIT, frame skipping ou timing hacks.
- Backend Rust é dono de CPU/hardware/bus/memória/mapper/VDP/PSG/IRQ/snapshot/replay; GUI não emula nem avança ciclos.
- Uma PR de produção por vez; branch derivada de main; validar no SHA exato; squash merge somente após checks aplicáveis PASS; confirmar CI pós-merge.
- `SKIPPED` nunca é `PASS`.
- Não versionar ROMs ou BIOS.
- Preservar `BlockUnresolved` e UNKNOWNs fora do escopo explicitamente admitido.
- SG-1000 somente após estabilização do SMS.
