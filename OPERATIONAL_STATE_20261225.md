# SUN V2 — estado operacional (26/12/2026)

## Checkpoint vigente — PR funcional-mestre Z80 #2138 (Draft)

- A PR #2138 é a única PR funcional para completar o Z80 (estágios 07B–13). Commits incrementais são permitidos; merge parcial é proibido. A PR permanece Draft até todos os estágios, E7/E8, documentação e gates finais estarem concluídos e PASS no HEAD exato.
- **07B — aceitação INT:** VALIDATED no SHA `5f890dc77e82b02f19471787fa1814f49ad5d4bd`; SUN V2 CI `51975789151` SUCCESS; R4 `51975789109` SUCCESS. Ainda não mergeada isoladamente.
- **07C predecessor cinco-T:** VALIDATED historicamente no SHA `fc892bc01885f8f5c758659b4ae8cd9e2394f973`, mas SUPERSEDED pelo T4 refresh-tail. O candidato atual está no HEAD `4e35809de7bcae9f8ac41cd54838dd81e474e97b`; R4/CI exatos pendentes.
- 07C implementa T1/T2/TW1/TW2/T3 (cinco T-states), dois TW automáticos e amostras WAIT em T2/TW1/TW2; WAIT assertado após TW2 prolonga TW externo até release. `BusOperation::InterruptAcknowledge` tem descriptor próprio e capability opaca. SMS1 software compatibility autoriza somente IM1, vetor ignorado e efeito VDP NONE.
- Snapshot CPU-local atual: schema v45. INTACK é modelado com seis estados T1/T2/TW1/TW2/T3(vector sample)/T4(refresh tail). R incrementa e ledger termina em T4; PC/nível INT externo são preservados. T4 expõe I:R por `refresh_address` e MREQ/RFSH, sem afirmar sub-edge físico.
- **Pendências:** serviço IM1/IM2 (07D), IM0 (07E), snapshot composto (08A), replay (08B), reset, modularização, E7, E8 e BUSREQ/BUSACK (13). Não executar ROM/BIOS antes do gate manual após conclusão integral do Z80.

---

## Candidato Z80-07B — aceitação INT (26/12/2026)

- Branch: feat/z80-07b-int-acceptance-20261226, baseada no HEAD 31795e4fba643c3eaabe9406d5f1e48946dbf8eb após #2136.
- Escopo implementado no candidato: latch CPU-local int_accept_pending; aceitação no boundary de instrução após expiração correta de EI delay; IFF1/IFF2 limpos; linha INT externa preservada; NMI pendente tem prioridade; HALT sai quando INT é aceita no boundary de refresh; snapshot CPU-local v42.
- Fail-closed de transição: como 07C ainda não implementa o ciclo Interrupt Acknowledge, begin_instruction retorna Z80Error::InterruptServicePending sem reservar transaction ID nem buscar opcode quando INT já foi aceita. Não há M1 comum/callback substituindo acknowledge.
- Testes adicionados: INT habilitada/desabilitada; EI→NOP; EI→ED prefix; DI; prioridade NMI; desasserção após aceitação; round-trip de snapshot; INT em HALT.
- PENDING: revisão adversarial interna, CI do SHA exato, correções decorrentes, merge. Não marcar VALIDATED/MERGED antes dos checks.
- Próxima etapa: Z80-07C — adapter/bridge Interrupt Acknowledge com M1+IORQ, dois TW automáticos, WAIT externo, SAMPLE do vetor e efeito/COMMIT device-side conforme evidência aceita.


## Checkpoint vigente após PR #2133 e auditoria integral Z80 (26/12/2026)

- Baseline auditada de `main`: `3baf43ebe5bf9865f35c7b49e53f61f5f7a6eba4`.
- PR #2133 F-028 integrada; merge SHA coincide com o baseline acima.
- CI pós-merge #16925 / run `51958990568`: SUCCESS no merge SHA; jobs condicionais SKIPPED não foram contabilizados como PASS.
- Snapshot CPU-local Z80: schema v41.
- DD/FD: 252 implementados, 3 estados de prefixo parciais e 1 linha classificada como missing por espaço; DDCB/FDCB: 256/256 por espaço.
- IXH/IXL/IYH/IYL: E4D (48) + E4E (32) + F-028 (12) = 92 encodings integrados.
- Auditoria integral registrada em `docs/z80/Z80_FULL_AUDIT_20261226.md`, [PR #2135](https://github.com/leonardo201800478/SUN/pull/2135), branch `audit/z80-full-20261226`. Nenhum código de produção alterado nesta auditoria.
- Achado P0 confirmado: HALT não sai por INT/NMI; o caminho HaltFetch não amostra as linhas em T4. INT é publicado pelo SMS/VDP em `int_level`, mas o executor Z80 não o consulta. IM0/IM1/IM2 e acknowledge não possuem serviço operacional; o adapter rejeita `InterruptAcknowledge`.
- Snapshot/restore CPU-local e adapter local existem; snapshot composto da bridge Z80/CHRONOS não existe. E7 permanece OPEN; E8/ZEXDOC/ZEXALL BLOCKED.
- PRs Draft #2134 (YM2413/Manus) e #2054 (PSG) permanecem intocadas.

## Checkpoint histórico após PR #2130 (supersedido pelo checkpoint acima)

- `main`: `9c398417777b87b5b8d9910f8d018fbbf7dea6f6`; PR #2130 E5 DDCB/FDCB integrada por squash.
- Snapshot CPU-local Z80 em main: schema v40.
- E5: 512 encodings integrados (256 DDCB + 256 FDCB), executor compartilhado, BIT read-only, RMW, WAIT e restore/replay.
- CI exato da PR #2130 no HEAD `c042a7c3d04d26c12f91e88d0df39bfe40d8f378`: SUN V2 CI SUCCESS; workspace Windows fmt/Clippy/tests SUCCESS; targeted Z80 fmt/Clippy/tests SUCCESS; Windows release build SUCCESS; A08-5, R3, documentação e change-impact SUCCESS; R4 adversarial probes SUCCESS. Jobs condicionais SKIPPED não foram contados como PASS.
- Squash merge SHA: `9c398417777b87b5b8d9910f8d018fbbf7dea6f6`. A consulta pós-merge não localizou workflow `push` nem status agregado publicado para esse SHA; pós-merge CI = NOT VERIFIED, não PASS.
- Main DD/FD permanece em 206 implementados + 3 prefixos parciais + 47 faltantes por espaço (167 fallbacks BASE + 39 operações IX/IY). DDCB/FDCB estão completos em main.

## Lote DD/FD E4D — candidato em branch

- Branch: `feat/z80-indexed-half-registers-e4d-e4e-20261226`.
- Escopo implementado neste lote: 24 formas register-only `LD r,r'` por prefixo DD/FD, total 48 encodings.
- Seleção do último prefixo, preservação de HL convencional, flags e byte não selecionado de IX/IY; sem acesso de memória e sem T-state interno adicional.
- Testes adicionados: `dd_fd_indexed_half_register_ld_e4d_covers_all_48_register_only_encodings` e `dd_fd_indexed_half_register_ld_e4d_waits_and_last_prefix_wins`.
- Matriz atualizada para 230 encodings implementados por espaço DD/FD no candidato; teste de inventário ajustado. Contrato E4D e prefix matrix atualizados na mesma branch.
- Estado: IMPLEMENTED no branch; VALIDATED=PENDING; MERGED=PENDING. Run #51948588475: fmt, Clippy, Release build, A08-5, R3, change-impact, docs e R4 PASS; testes Z80 falharam em duas expectativas de R (os testes mascaravam os 7 bits e esperavam 0x82/0x83 em vez de 2/3). Corrigido no mesmo branch em bce5fc657d24a80fb45953892ce9b950690d6263; CI novo pendente.
- Escopo restante dos 92 index-half: F-028 INC/DEC e LD imediato = 12 encodings; E4E ALU = 32 encodings. Não declarar família completa até integrar ambos.
- Exceções de memória H/L DD/FD 66/6E/74/75 permanecem no caminho E4A, usando H/L convencional.

## Próxima sequência

1. Validar E4D no CI da PR, corrigindo qualquer falha no mesmo branch.
2. Integrar E4D após checks aplicáveis PASS.
3. Portar F-028 (12 encodings) e E4E (32 encodings) em PRs sequenciais, com documentação e matriz na mesma PR.
4. Z80-07: HALT/INT/NMI, IFF1/IFF2, EI delay, IM0/1/2 e acknowledge.
5. Z80-08: fechar contratos de barramento/CHRONOS para Refresh e InterruptAcknowledge sem inventar sample boundaries.
6. Z80-09: auditoria E7 com classificação FACT/OBSERVATION/HYPOTHESIS/UNKNOWN; E8/ZEXDOC/ZEXALL permanecem BLOCKED até fechamento E7.

---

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

## Lote DD/FD E4C — PR #2129 MERGED

- Estado: MERGED no SHA `7817692142f86214b01bc5918501fa3de8033f87`; HEAD validado `477491962184bd3e6af267021188d03625eb0f73`.
- Escopo: INC/DEC com `(IX/IY+d)`, opcodes 0x34/0x35 × DD/FD = 4 encodings.
- Reutiliza `increment()`/`decrement()` e o contrato RMW existente de `INC/DEC (HL)`; A preservado, carry preservado, flags comitam no T4 da leitura e escrita ocorre em transação separada.
- Timing FACT ZiLOG: 23T/6 M-cycles (4,4,3,5,4,3); prefixos adicionais acrescentam 4T.
- WAIT em M1, displacement read, effective read e write; cinco T-states internos após displacement; read T4 local; snapshot/replay CPU-local v39.
- V1 X/Y de INC/DEC é OBSERVATION; V2 reutiliza a política compartilhada. UNKNOWN físico permanece preservado.
- Testes: `dd_fd_indexed_inc_dec_e4c_covers_all_4_encodings_waits_flags_and_replay` e `dd_fd_indexed_inc_dec_e4c_handles_signed_wrap_and_repeated_prefixes`.
- Estados: IMPLEMENTED; VALIDATED=PASS; MERGED=PASS. PR CI `51895274004`, R4 `51895274357` e CI pós-merge `51895616526` PASS. Workload matrix status PASS.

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

A matriz executável `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` no baseline main `7817692142f86214b01bc5918501fa3de8033f87` registra:

| Espaço | Implementados | Outros estados |
|---|---:|---|
| BASE | 252 | 2 prefixos parciais; 2 prefixos ausentes |
| CB | 256 | nenhum |
| ED | 78 | 178 undefined |
| DD | 206 | 3 prefixos parciais; 47 faltantes |
| FD | 206 | 3 prefixos parciais; 47 faltantes |
| DDCB | 0 | 256 faltantes |
| FDCB | 0 | 256 faltantes |

Os 206 em DD/FD são 167 encodings de fallback BASE mais 39 operações IX/IY, incluindo E3A2, E4A, E4B e E4C. Prefixos parciais representam continuação DD/FD/ED, não instruções completas. Esses números são inventário de dispatch/código, não fechamento semântico, timing físico ou compatibilidade com jogos.

## Próxima execução

- Próxima fatia: E5 DDCB/FDCB indexed-CB (512 encodings no inventário), com executor compartilhado, leitura de displacement/opcode, BIT sem escrita, RMW para rotate/shift/RES/SET, cópia opcional para registrador, WAIT, snapshot/replay e prefixos repetidos/alternados. Referência V1: `legacy/v1/source/native/z80_cpu/tests/indexed_cb_e5.rs` e testes semânticos associados.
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


## Atualização de validação — PR #2131 (E4D), 2026-12-26

- HEAD validado pelo workflow: `528e12ec5c6ab5b559901c485c3cbac3882468de` — CI `51950856143` terminou `FAIL`.
- Causa identificada nos jobs Windows workspace (`160622376560`) e SMS/Z80 targeted (`160622376569`): `cargo fmt --check` rejeitou duas assertions longas em `crates/z80-core/src/tests.rs`; Clippy e testes foram `SKIPPED` em consequência, não contabilizados como PASS.
- Correção de formatação aplicada no mesmo branch: commit `1b726c20be42e34752bb8739a539400094601d00`. Nova execução do workflow no HEAD corrigido pendente.
- Resultados do HEAD anterior que passaram: R4 adversarial probes, A08-5 Linux, R3 source package, documentação e Windows Release build. A08-5/R3/docs/change-impact não substituem os gates Rust obrigatórios.
- Estado da PR #2131: `IMPLEMENTED`; `VALIDATED` pendente; `MERGED` não. Não iniciar lote seguinte até CI aplicável PASS no HEAD exato.

- Novo CI `51951470838` no HEAD `a7d27b9d7ba14cf8c881ff981ae0891d7da271c2`: fmt e Clippy Windows PASS, Release PASS, A08-5 PASS, R3 PASS, docs PASS, R4 run `51951470915` PASS. Os testes workspace e targeted falharam no mesmo teste de inventário: `repeated_prefix_matrix_records_precedence_and_exceptions` classificava `DD FD 65` como `missing`, embora a linha TSV esteja corretamente `implemented` pelo novo E4D. Não foi falha no executor; era lacuna do classificador do inventário.
- Corrigido no mesmo branch em `269592b9df0840b28154bbd749cf8c3624913ec5`: o teste agora reconhece sequências repetidas/alternadas DD/FD para os 24 opcodes E4D. Novo workflow no HEAD corrigido pendente; E4D permanece VALIDATED pendente até todos os testes passarem.


## Atualização de validação — PR #2131 (E4D), 2026-12-26 — correção de rustfm

- CI #51951907889 no HEAD `1670288b1a3c864fe4bce037dfc4a0e4cbef8d4a`: `FAIL`.
- Jobs com falha: Windows workspace (`160625642550`) e SMS/Z80 targeted (`160625642551`), ambos no passo `cargo fmt --check`.
- Causa: a lista de opcodes em `is_e4d_repeated_sequence` no inventário de prefixos estava formatada fora do padrão rustfmt. Clippy e testes foram `SKIPPED` em consequência; não contam como PASS.
- A08-5 Linux, Windows Release, R3, documentação, change-impact e R4 adversarial probes passaram. Esses resultados não substituem fmt/Clippy/testes obrigatórios.
- Correção aplicada no mesmo branch em `c65867dbe70854779c25faddac81ebadb9cc230d`, somente formatação do predicado E4D. Novo CI no HEAD corrigido pendente.
- Estado: E4D permanece `IMPLEMENTED`; `VALIDATED=PENDING`; `MERGED=PENDING`. Não iniciar lotes dependentes até obter PASS nos checks aplicáveis no HEAD exato.


## Continuidade CI PR #2131 — correção adicional de formatação (2026-12-26)

- O workflow #51952525566 (run 16902), no HEAD `95e0a1ccb3fc77dc000c21ae725c199692da0ee0`, concluiu `FAIL`.
- A causa foi exclusivamente formatação rustfmt da lista `matches!` em `is_e4d_repeated_sequence`, no inventário `crates/z80-core/tests/opcode_matrix_inventory.rs`: rustfmt exige uma alternativa por linha após o primeiro item. A correção anterior havia agrupado vários itens por linha e não satisfazia o formatter.
- Jobs Windows workspace (`160627577840`) e SMS targeted (`160627577946`) falharam no gate de formato. Clippy/testes não executaram nesses jobs; não classificar como PASS.
- Windows Release, documentação, R3 source package, A08-5 Linux, change-impact e R4 probes passaram.
- Correção estritamente de formatação aplicada em `a389c49d51b03f19a500c3cf1e051cab77c8491f`. Novo workflow necessário para validar o SHA atualizado.
- Estado E4D: IMPLEMENTED; VALIDATED=PENDING; MERGED=PENDING.


## PR nova Z80-10A — E4E ALU index-half (2026-12-26)

- Branch nova: `feat/z80-e4e-indexed-half-alu-20261226`, criada diretamente do main pós-PR #2131 (`7c696a410e2617c36e8c46e284341f0f7d2b2e84`); nenhuma branch antiga foi reaberta ou reutilizada.
- Escopo: 32 encodings E4E (16 DD + 16 FD), com IXH/IXL/IYH/IYL como fonte das oito operações ALU.
- Execução no fechamento do M1 terminal; 8T/2 M-cycles, sem memória ou T-state interno adicional; WAIT continua pertencendo ao M1/CHRONOS.
- Testes novos cobrem todos os 32 encodings, CP sem alteração de A, flags via contrato ALU8, preservação de IX/IY, prefixos alternados, WAIT e restore.
- Matriz executável, matriz de sequências, contrato técnico e inventário de opcodes atualizados nesta PR.
- Estado: IMPLEMENTED no branch; CI/VALIDATED=PENDING; MERGED=PENDING. O CI pós-merge #16905 da PR #2131 terminou SUCCESS nos jobs aplicáveis; jobs condicionais SKIPPED permanecem SKIPPED.
- Próximos lotes permanecem em branches novas e sequenciais: F-028 (12 encodings), depois interrupções/integração temporal, depois auditoria E7.


## PR nova Z80-10B — F-028 index-half INC/DEC/LD imediato (2026-12-26)

- Branch nova: `feat/z80-f028-indexed-half-incdec-load-20261226`, derivada do HEAD da PR #2132 para formar fila encadeada; não reabre nem reutiliza branches antigas.
- Escopo implementado: 12 encodings — 8 INC/DEC e 4 LD imediato para IXH/IXL/IYH/IYL.
- INC/DEC executa no M1 terminal (8T/2 M-cycles); LD imediato usa leitura de operando separada (11T/3 M-cycles), com commit após sample e snapshot/restore validado.
- WAIT, prefixos repetidos/alternados e último-prefixo-vencedor cobertos.
- Matriz executável, matriz de prefixos, inventário e contrato técnico atualizados.
- Estado: IMPLEMENTED no branch; CI/VALIDATED=PENDING; MERGED=PENDING. PR #2133 deverá apontar para a base da PR #2132, preservando ordem de implantação.


## Atualização CI — PR #2133 F-028 e correções herdadas E4E (2026-12-26)

- Workflow #51955546540 / run #16907 falhou em `cargo fmt --check` nos testes F-028 e no inventário E4E/F-028. Correções rustfmt aplicadas em branch nova.
- O teste direcionado anterior executou 182 testes de unidade com PASS; no inventário, a única falha observada foi a contagem DD/FD desatualizada (esperava 230; E4E eleva para 246).
- Atualizada a contagem para 252 em cada espaço DD/FD no candidato encadeado (230 base E4D + 16 E4E + 6 F-028), commit `8c63cb2e8b7975f6b3e01e0a39a0a1a374863d54`.
- Estado F-028: IMPLEMENTED; VALIDATED=PENDING; MERGED=PENDING. Novo CI no HEAD corrigido pendente.


## Pós-merge PR #2132 — E4E integrado (2026-12-26)

- PR #2132 foi squash-merged na main no SHA `c6fa2789c0cbe15141a4c9ae8590ec5f3d398440`.
- CI pré-merge #16914: todos os gates aplicáveis SUCCESS; R4 #674 SUCCESS. Jobs condicionais SKIPPED permanecem SKIPPED.
- CI pós-merge #16917: IN PROGRESS no momento desta atualização; ainda não declarar pós-merge PASS.
- PR #2133 F-028 foi retargeted para main após a integração do predecessor. Estado F-028: IMPLEMENTED; VALIDATED=PENDING; MERGED=PENDING.


## Validação pré-merge — PR #2133 F-028 (2026-12-26)

- HEAD validado: `adf014c2f4be8b855bab366d3ffbbdc8b716d5da`.
- CI #16921: PASS nos gates aplicáveis — Windows Rust workspace (fmt, Clippy e testes), Windows SMS/Z80 targeted, Windows Release build, V2 change-impact, documentation hygiene, R3 exact-source e Linux A08-5.
- R4 adversarial probes #678: PASS.
- Jobs condicionais `SKIPPED` permanecem `SKIPPED` e não foram contados como PASS.
- Escopo: 12 encodings F-028 (8 INC/DEC + 4 LD imediato), snapshot CPU-local v41, WAIT, seleção do último prefixo e restore/replay cobertos pelos testes da PR.
- Estado: IMPLEMENTED; VALIDATED=PASS; MERGED=PENDING. Não abrir a próxima PR de produção antes do merge deste lote.

## Candidato Z80-07A — HALT/NMI (26/12/2026)

- Branch: `fix/z80-halt-nmi-exit-20261226`, baseada na main `f1ed34e98d1c4d775763607b4d34f71e7272b29a` após CI pós-merge da auditoria #2135 SUCCESS.
- Alteração: `HaltFetch` T4 amostra `nmi_edge_pending`; quando pendente, limpa `halted` sem alterar PC e mantém a borda para consumo no início do M1 de acknowledge após a fronteira.
- Teste: `nmi_exits_halt_only_on_repeated_m1_t4_and_resumes_acknowledge`, com snapshot/restore antes/depois de T4.
- INT, IM0/1/2 e InterruptAcknowledge permanecem não implementados; este lote fecha apenas saída HALT por NMI.
- Estado no HEAD `51cc88f47d1452753821a746644a1fca043dd231`: IMPLEMENTED=PASS; VALIDATED=PASS (CI #16935 / run `51966979815`, R4 #686); MERGED=PENDING. Nova atualização documental requer validação do novo HEAD.


## Pesquisa primária para Z80-07D — IM1/IM2 (26/12/2026)

- Fonte: ZiLOG *Z80 CPU User Manual*, UM008011-0816, seção CPU Response, pp. 19–20, Figura 17.
- IM1: resposta por RST para 0038h, com PC empilhado; a descrição é equivalente à resposta NMI, mas com destino 0038h e os dois wait states do acknowledge.
- IM2: ponteiro de tabela usa I como byte alto e o valor do dispositivo como byte baixo. A convenção periférica descrita pela ZiLOG requer sete bits e LSB zero; a tabela guarda primeiro o byte baixo do endereço de serviço e depois o byte alto. PC é empilhado e o destino é obtido da tabela. A ZiLOG informa 19 períodos: 7 acknowledge/vector + 6 save PC + 6 table fetch.
- Preservar o byte bruto de 8 bits amostrado no INTACK. A codificação de sete bits + LSB zero deve ser tratada como convenção mode/device-specific, não como máscara genérica do core. O contrato SMS1 autorizado continua IM1-only; nenhuma autorização IM2 foi criada.
- **Estado:** pesquisa de fonte primária concluída; implementação 07D ainda PENDING. Nenhuma semântica foi marcada IMPLEMENTED por esta atualização documental.


## Z80-07D IM1 service — candidate implementation (26/12/2026)

- Functional PR #2138 HEAD `4e35809de7bcae9f8ac41cd54838dd81e474e97b`.
- Core IM1 T3 now enters the resumable RST 38h stack sequencer: T5 internal, push PC high then low via separate memory transactions, WAIT and WR-deassert commit, SP wrapping, final PC `0038h`.
- CPU snapshot version 44. Tests cover snapshots across the IM1 service phases and stack wrap; SMS machine test exercises the integrated bus path using system RAM.
- Status: IMPLEMENTED candidate; R4 `51986072298` SUCCESS; SUN V2 CI `51986072360` still in progress at this checkpoint. IM2 and IM0 remain fail-closed/PENDING. No widening of SMS1 authorization beyond IM1.


## Z80-07C timing correction — T4 refresh tail (26/12/2026)

- FACT (ZiLOG UM008011-0816, CPU Response pp. 19–20): IM1 takes two cycles more than NMI; IM2 response is described as 19 clocks split 7 acknowledge/vector + 6 stack + 6 table fetch.
- OBSERVATION (cycle-stepped Z80 netlist trace): IM1 sequence is six acknowledge T-states, one extra internal clock, then two 3-T memory writes (13 T-states total). The trace source warns about possible undocumented differences in its Z8400-derived netlist; use as corroboration, not silicon identity.
- INFERENCE adopted for V2: INTACK is T1/T2/TW1/TW2/T3(vector sample)/T4(refresh tail). T3 retains the vector SAMPLE boundary; T4 asserts refresh address/MREQ/RFSH, updates R and completes the adapter ledger. This yields 6T INTACK + T5 + 6T stack = 13T IM1 and provides the 7+6+6=19 structure for IM2.
- Earlier five-T-state implementation at fc892bc01885f8f5c758659b4ae8cd9e2394f973 remains historically validated but is superseded; current T4 correction is VALIDATED as the V2 software timing model; physical sub-T-state split remains INFERENCE. Snapshot schema v45 stores the raw vector between T3 and T4. No vector normalization is performed.


## Z80-07C T4 refresh-tail correction — 26/12/2026

- The five-T predecessor was historically validated at fc892bc01885f8f5c758659b4ae8cd9e2394f973 but is superseded by the six-T candidate.
- The current sequence is T1/T2/TW1/TW2/T3(vector SAMPLE)/T4(refresh tail). T3 captures the raw vector when the mode requires it. T4 exposes I:R through refresh_address, asserts MREQ/RFSH, updates R and completes the adapter ledger. The transaction identity address remains the interrupted PC so the ledger is stable.
- FACT: ZiLOG UM008011-0816 says IM1 consumes two clocks more than NMI and IM2 takes 19 clocks (7 acknowledge/vector + 6 stack + 6 table). OBSERVATION: floooh cycle-stepped Z80 netlist trace shows six acknowledge T-states + one internal clock + two 3T writes for 13T IM1. INFERENCE: the final Figure 9 T3 region is represented as vector-sample T3 plus refresh T4; not a claim about sub-T-state silicon edges.
- Snapshot schema v45 persists raw vector between T3/T4. R4 passed on previous code SHA 1cf86084f541ad48748f2234d6ee370ea0aa42c5; current docs HEAD 846c0c666fafb408467274ddcdca1c8966ed92c5 awaits exact-HEAD R4/CI. No vector masking/normalization.


## Z80-07D IM2 genérico — VALIDATED (26/12/2026)

- Código validado: SHA 1ff93ea6a34089dff21f49bf307d13d2a3392217, PR #2138 OPEN/Draft, não mergeada.
- SUN V2 CI 51991704119 SUCCESS; R4 bus probes 51991704132 SUCCESS.
- Regressão Windows: 197 testes sun-z80-core PASS (inclui im2_service_preserves_raw_vector_wraps_table_and_snapshots_all_phases), 124 testes sms-machine PASS e demais pacotes direcionados PASS. Workspace Windows, Linux A08-5, docs hygiene, R3 e Rust quality SUCCESS. Gates condicionais SKIPPED não contam como PASS.
- Serviço: INTACK sample bruto → T4 refresh/R increment → T5 interno → push PC high/low em transações distintas → vector table low/high; wrap FFFF→0000; WAIT e snapshot/restore por fase. Total do modelo de software: 19T.
- Snapshot CPU schema v46 persiste contexto IM2, raw vector, original registers e estado arquitetural relevante. Validação do contexto não congela input lines: INT pode cair e NMI edge pode ser latched durante o serviço.
- O core não mascara o byte do vetor. Convenção periférica de sete bits + LSB zero é device-specific. Fixture de teste não cria capability de INTACK. SMS1 permanece IM1-only; nenhuma autorização IM2 foi concedida.
- WZ/MEMPTR não recebe atribuição nova sem evidência; valor anterior é preservado. Divisão T3 SAMPLE/T4 refresh é contrato do modelo de software/INFERENCE, não afirmação de microtiming físico sub-T-state.
- Próxima etapa: 07E IM0 injected opcode. Sem ROM/BIOS; sem merge intermediário.
