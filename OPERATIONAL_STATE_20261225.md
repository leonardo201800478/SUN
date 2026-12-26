# SUN V2 — estado operacional (26/12/2026)

## Baseline confirmado

- Repositório: `leonardo201800478/SUN`.
- `main`: `fe126f0f689b3f04e34086ba94b652130013e0ef`; PR #2127 E4A e PR #2128 E4B MERGED.
- Snapshot CPU-local Z80 em `main`: schema v38.
- E4A PR HEAD validado: `6dbf62b558d5921bb8bab1eac3eefd680106db73`; testes aplicáveis PASS, workspace tests PASS, Z80 package 171/171 PASS, CHRONOS A08-5 PASS e R4 bus adversarial probes PASS.
- CI pós-merge E4A #51874861040: FAIL somente por formatação; os testes dependentes foram SKIPPED, não PASS. A correção de formatação foi incorporada na PR #2128.
- E4B PR HEAD final validado: `adfb492b700da4655ba785c23d7ed09d53f98d6d`; CI pré-merge #51878150507: workspace/component fmt, Clippy e testes PASS; CHRONOS A08-5 PASS; R3 exact-SHA source package PASS; documentação e change-impact PASS. R4 bus adversarial probes #51878150475 PASS no mesmo HEAD.
- CI pós-merge E4B #51878475609: workspace tests PASS, Z80 component regression PASS, workspace fmt/Clippy PASS, A08-5 PASS, R3 PASS e documentação PASS. Windows Release build não é gate intermediário e não foi contado como PASS.
- A PR #2128 também corrigiu a formatação E4A; não houve PR de produção intermediária empilhada.

## Lote DD/FD E4C — PR #2129 (em validação)

- Estado: OPEN, não integrado. Branch `feat/z80-indexed-incdec-e4c-20261226`; HEAD corrigido após primeira execução CI.
- Escopo: INC/DEC `(IX/IY+d)`, 2 opcodes × DD/FD = 4 encodings; read-modify-write retomável, 23T/6 M-cycles, WAIT, snapshot CPU-local v39, wrap de endereço e prefixos repetidos/alternados.
- CI inicial no HEAD `aaf402e118535749077b0465ff011a4a84bc5d4e`: R4 probes PASS; workspace e targeted Z80 FAIL por uma expectativa de teste que importava X/Y derivados do resultado na V1, em desacordo com o contrato V2 de preservar bits 3/5 indefinidos.
- Correção: testes agora esperam a política V2 já implementada por `increment()`/`decrement()`; documentação e matriz classificam a divergência como OBSERVATION V1, sem promovê-la a FACT de silício. Reexecução no HEAD atualizado ainda PENDING.
- `fmt`, Clippy e release build permanecem fora do gate intermediário. Não fazer merge antes de workspace/component tests, A08-5, R3, R4 e higiene documental aplicáveis PASS; SKIPPED não é PASS.

## Lote DD/FD E4A — PR #2127

- Estado: MERGED em `359fae3a3bc2b27450939dba970ef3dc47b40d66`.
- HEAD validado: `6dbf62b558d5921bb8bab1eac3eefd680106db73`.
- 15 opcodes por prefixo DD/FD (30 encodings): 0x36, 0x46, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, 0x7E.
- Timing nominal ZiLOG: 19T/5 M-cycles, sequência 4,4,3,5,3; signed displacement, wrap de 16 bits, WAIT, exceções H/L e snapshot/restore retomável.
- Snapshot CPU-local v37 integrado.

## Lote DD/FD E4B — PR #2128

- Estado: MERGED no SHA `fe126f0f689b3f04e34086ba94b652130013e0ef`.
- PR HEAD final validado: `adfb492b700da4655ba785c23d7ed09d53f98d6d`; base `359fae3a3bc2b27450939dba970ef3dc47b40d66`.
- Escopo: ADD/ADC/SUB/SBC/AND/XOR/OR/CP com `(IX/IY+d)`, 8 opcodes × DD/FD = 16 encodings.
- Execução reutiliza `Alu8Operation`, `alu8_indirect_hl_operation()` e `apply_accumulator()`; ADC/SBC preservam carry-in; CP não altera A.
- Sequência nominal: 19T/5 M-cycles (4,4,3,5,3); prefixos adicionais acrescentam 4T.
- Contexto E4A reutilizado; propósito `IndexedAlu` captura A e mantém WAIT/snapshot/replay; operação comita somente após a amostra de leitura efetiva.
- Snapshot CPU-local v38 integrado.
- CP X/Y: V1 derivar X/Y do operando é OBSERVATION histórica; V2 mantém política ALU existente e classificação UNKNOWN.
- CI #51878150507 no HEAD exato: Z80 package e workspace fmt/Clippy/testes PASS; A08-5, R3, documentação e change-impact PASS. R4 bus probes #51878150475 PASS.
- CI pós-merge #51878475609: testes workspace/component, fmt/Clippy, A08-5, R3 e documentação PASS. Release build não é pré-requisito intermediário.
- Estados: IMPLEMENTED; VALIDATED=PASS; MERGED=PASS. As 16 linhas E4B da matriz têm workload status PASS.

## Lote DD/FD E4C — candidato atual

- Branch: `feat/z80-indexed-incdec-e4c-20261226`, baseada no main `fe126f0f689b3f04e34086ba94b652130013e0ef`.
- Escopo: INC/DEC com `(IX/IY+d)`, opcodes 0x34/0x35 × DD/FD = 4 encodings.
- Reutiliza `increment()`/`decrement()` e o contrato RMW existente de `INC/DEC (HL)`; A preservado, carry preservado, flags comitam no T4 da leitura e escrita ocorre em transação separada.
- Timing FACT ZiLOG: 23T/6 M-cycles (4,4,3,5,4,3); prefixos adicionais acrescentam 4T.
- WAIT em M1, displacement read, effective read e write; cinco T-states internos após displacement; read T4 local; snapshot/replay CPU-local v39.
- V1 X/Y de INC/DEC é OBSERVATION; V2 reutiliza a política compartilhada. UNKNOWN físico permanece preservado.
- Testes: `dd_fd_indexed_inc_dec_e4c_covers_all_4_encodings_waits_flags_and_replay` e `dd_fd_indexed_inc_dec_e4c_handles_signed_wrap_and_repeated_prefixes`.
- Estados: IMPLEMENTED; VALIDATED=PENDING workflow; MERGED=PENDING. Workload matrix status PENDING até validação do SHA exato.

## Próximo lote

- DDCB/FDCB permanece executor separado; E7/ZEXDOC/ZEXALL e PR #2050 mantêm seus bloqueios existentes.


## Lote DD/FD E3A2 — PR #2126

- Estado: MERGED no SHA 5153149f7f21bcae9b2eb6d837ce416cf1602166.
- Snapshot CPU-local v36.
- Implementa LD (nn),IX/IY, LD IX/IY,(nn), PUSH IX/IY, POP IX/IY e EX (SP),IX/IY.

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

### PR #2121 — prefixos DD/FD e fallback (MERGED)

- PR HEAD validado `adb472761833658f1fd9a1f091569cf2d74caed6`; merge SHA `406afd8853d1345e89b98bc538d63129cf23e3dc`.
- Prefix M1 DD/FD, repetidos/alternados com last-prefix-wins, DD/FD→ED, fallback BASE sem refetch, HALT prefixado e EI delay.
- Snapshot CPU-local schema v33. Não implementa ainda as operações indexadas restantes nem DDCB/FDCB.

### PR #2122 — JP (IX)/(IY) (MERGED)

- PR HEAD validado `837680493b88fefb98ac62c807c4740a118e27aa`; merge SHA `8fa4699a8cc1e349f4e4bbf8a9f440d516a56d21`.
- Implementa JP (IX) e JP (IY), respeitando o último prefixo e preservando a fronteira prefixada/snapshot.

### PR #2123 — aritmética 16-bit IX/IY (MERGED)

- PR HEAD validado `c3231517ba45d18d7cca7b15a331542e1f9335d0`; merge SHA `6e3b84470793827bfd5ab4acb5e7b860494716d8`.
- Implementa INC/DEC IX/IY, ADD IX/IY,BC/DE/IX|IY/SP e LD SP,IX/IY, com estados internos retomáveis e snapshot schema v34.

### PR #2124 — LD IX/IY,nn (MERGED)

- PR HEAD validado `1873eec58c98d276ee37bd78323b8c3cebeccde5`; merge SHA `c18807fbce82c4fde86e82487336a32683d79601`.
- Implementa DD 21 / FD 21: leitura low/high em M-cycles separados, commit do IX/IY somente após a amostragem do byte alto, preservação de flags/PC/R e restore validado em cada fronteira testada.
- Snapshot CPU-local schema v35. Não inclui ainda LD (nn),IX/IY, LD IX/IY,(nn), PUSH/POP IX/IY ou EX(SP),IX/IY.
- CI pré-merge, R4 e CI pós-merge passaram nos SHAs exatos; jobs condicionais SKIPPED não contam como PASS.

## Z80 — cobertura

A matriz executável `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` no baseline main `c18807fbce82c4fde86e82487336a32683d79601` registra:

| Espaço | Implementados | Outros estados |
|---|---:|---|
| BASE | 252 | 2 prefixos parciais; 2 prefixos ausentes |
| CB | 256 | nenhum |
| ED | 78 | 178 undefined |
| DD | 176 | 3 prefixos parciais; 77 faltantes |
| FD | 176 | 3 prefixos parciais; 77 faltantes |
| DDCB | 0 | 256 faltantes |
| FDCB | 0 | 256 faltantes |

Os 176 em DD/FD são 167 encodings de fallback BASE já implementados mais 9 instruções IX/IY (ADD IX/IY,ss; INC/DEC IX/IY; JP (IX/IY); LD SP,IX/IY; LD IX/IY,nn). Prefixos parciais representam continuação DD/FD/ED, não instruções completas. Esses números são inventário de dispatch/código, não fechamento semântico, timing físico ou compatibilidade com jogos.

## Próxima execução

- Próximo lote DD/FD — E3A2: `LD (nn),IX/IY` (22), `LD IX/IY,(nn)` (2A), `PUSH IX/IY` (E5), `POP IX/IY` (E1) e `EX (SP),IX/IY` (E3). Referências V1: `indexed_absolute_transfer_e3a2a.rs`, `indexed_stack_e3a2b.rs`, `indexed_exchange_stack_e3a2c.rs`. Portar como sequências retomáveis V2, preservando ordem de leitura/escrita, WAIT, wraparound, snapshots e commits exactly-once.
- Lotes seguintes: E4A (LD com displacement), E4B (ALU A,(IX/IY+d)), E4C (INC/DEC indexed); depois IXH/IXL/IYH/IYL e exceções H/L; DDCB/FDCB como executor compartilhado.
- Em seguida fechar interrupções (HALT/INT/NMI, EI delay, IFF1/IFF2, IM0/1/2, acknowledge e integração de barramento), snapshots/replay e critérios E7. E8/ZEXDOC/ZEXALL seguem bloqueados até fechamento de E7.
- A V1 é oráculo comportamental; sua arquitetura, crates e runtime não são importados nem compilados. Cada lote deve ser reimplementado em Rust V2 com CHRONOS como autoridade temporal única.
- Após concluir Z80, planejar o port integral do YM2413/OPLL da V1 para Rust V2 sob CHRONOS, respeitando o pré-requisito de SMS PSG/runtime funcional.
- E7 permanece OPEN; E8, ZEXDOC e ZEXALL permanecem BLOCKED até o fechamento de E7. Não declarar gameplay ou compatibilidade com ROM a partir de testes sintéticos.

## Restrições preservadas

- CHRONOS é a autoridade temporal única; execução serial, sem JIT, frame skipping ou timing hacks.
- Backend Rust é dono de CPU/hardware/bus/memória/mapper/VDP/PSG/IRQ/snapshot/replay; GUI não emula nem avança ciclos.
- Uma PR de produção por vez; branch derivada de main; validar no SHA exato; squash merge somente após checks aplicáveis PASS; confirmar CI pós-merge.
- `SKIPPED` nunca é `PASS`.
- Não versionar ROMs ou BIOS.
- Preservar `BlockUnresolved` e UNKNOWNs fora do escopo explicitamente admitido.
- SG-1000 somente após estabilização do SMS.
