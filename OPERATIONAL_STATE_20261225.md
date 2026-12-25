# SUN V2 — estado operacional (25/12/2026)

## Baseline confirmado

- Repositório: `leonardo201800478/SUN`.
- `main`: `4cbd45fc3a9d919420a78665f2caa14c0b6500a3` (squash merge da PR #2119).
- PR #2118 sincronizou a documentação após #2113–#2117; PR #2119 integrou ED 70/71.
- Snapshot CPU-local no baseline atual: schema v32.
- CI pós-merge da PR #2119: run `51827676868`, SUCCESS no SHA exato `4cbd45fc3a9d919420a78665f2caa14c0b6500a3`. Checks aplicáveis: change-impact, workspace Rust Windows (fmt/Clippy/testes), Release Windows, targeted SMS, Linux A08-5, documentation hygiene, R3 audit e quality/unit regression = SUCCESS. Jobs condicionais SKIPPED não foram contados como PASS.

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

### PR #2119 — ED 70/71 aliases I/O (MERGED)

- PR #2119 MERGED por squash; PR HEAD validado `298112b5c480c382ecc1f8bb304d8b3b5525c1f6`; merge SHA `4cbd45fc3a9d919420a78665f2caa14c0b6500a3`.
- ED 70 `IN (C)`: lê a porta BC, descarta o byte e atualiza flags conforme o padrão IN. F3/F5, WZ=BC+1 e Q/previous-Q são OBSERVATIONS da V1.
- ED 71 `OUT (C),0`: escreve zero na porta BC, preserva flags e atualiza WZ=BC+1 como OBSERVATION da V1.
- Ambos usam dois M1 + ciclo I/O T1/T2/TW automático/T3, 12T nominais, WAIT suspensível e transação de barramento; escrita tem commit exactly-once.
- Snapshot CPU-local schema v32; contexto valida PC, R, transação, BC, flags, Q/previous-Q e WZ. Sem migração implícita.
- Não habilita portas de produção SMS nem prova comportamento físico. Evidência dos aliases = OBSERVATION da V1; não promover a FACT.
- CI pré-merge e CI pós-merge (run `51827676868`) SUCCESS nos SHAs exatos; jobs condicionais SKIPPED não foram contados como PASS.
- F-021 e F-022 não foram alterados.

## Z80 — cobertura

A matriz executável `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` no baseline main `4cbd45fc3a9d919420a78665f2caa14c0b6500a3` registra:

| Espaço | Implementados | Outros estados |
|---|---:|---|
| BASE | 252 | 2 prefixos parciais; 2 prefixos ausentes |
| CB | 256 | nenhum |
| ED | 78 | 178 undefined |
| DD / FD / DDCB / FDCB | 0 | 256 missing em cada espaço |

Esses números são inventário do harness, não fechamento semântico, timing físico ou compatibilidade com jogos. ED 70/71 estão implementados na main como aliases de compatibilidade OBSERVATION, não como instruções documentadas nem prova de comportamento físico.

## Próxima execução

- Próxima frente Z80: portar por subsistemas, não por pequenos lotes de opcodes: DD/FD e IX/IY com executor compartilhado; precedência de prefixos repetidos, fallback de prefixos ignorados e exceções H/L; depois DDCB/FDCB com executor compartilhado.
- Em seguida fechar interrupções (HALT/INT/NMI, EI delay, IFF1/IFF2, IM0/1/2, acknowledge e integração de barramento), snapshots/replay e critérios E7. E8/ZEXDOC/ZEXALL seguem bloqueados até fechamento de E7.
- Após concluir Z80, planejar o port integral do YM2413/OPLL da V1 para Rust V2 sob CHRONOS, respeitando o pré-requisito de SMS PSG/runtime funcional. A V1 é oráculo comportamental; a implementação V2 deve ser otimizada, determinística e sem timing ownership no host de áudio.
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
