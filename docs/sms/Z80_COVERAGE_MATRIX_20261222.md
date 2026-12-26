> **Atualização de escopo — 26/12/2026:** esta matriz P0.1 continua sendo evidência do harness BASE/ED descrito abaixo; ela não mede os novos encodings DD/FD. Para o inventário atual por encoding, use `docs/z80/Z80_OPCODE_MATRIX_20261225.tsv` e `Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`. E4A está integrado em `main` (196 implementados por espaço DD/FD); E4B tem 16 encodings ALU validadas na PR #2128 (HEAD `1b27d80067479dfd63b8a85d287e0cdc29b16bf6`). Não contar esta fixture histórica como validação E4A/E4B nem como gameplay.
>
# Matriz de cobertura do núcleo Z80 — fixture de workload (P0.1)

Data: 2026-12-22 · Branch: `feat/z80-workload-fixture-matrix-20261222` · PR #1987
Fixture: `crates/z80-core/tests/workload_fixture.rs`
Origem do backlog: `docs/architecture/AUDIT_Z80_PSG_VDP_20261222.md` (item P0.1)

> **Status (22/12/2026):** fixture e matriz entregues pela PR #1987. HEAD validado `4ea7378ce6451dfaed6557aa7e5ad7fca1b26f09`; CI da PR PASS nos jobs aplicáveis (SKIPPED não contado como PASS). Nenhum código de produção foi alterado. Esta matriz inventaria conclusão/falha explícita **neste harness**; não mede cobertura de jogos reais, não aprova semântica completa nem timing de SMS. Ver `AUDIT_Z80_PSG_VDP_20261222.md` §1 (P0/P1 marcados como concluídos) e `OPERATIONAL_STATE_20261222.md`.

## 1. O que esta matriz prova — e o que não prova

**OBSERVATION (execução observada neste harness):** para cada um dos 256 bytes
base e dos 256 segundos bytes ED, o núcleo público `sun-z80-core` foi dirigido
T-state a T-state contra RAM sintética e classificado em exatamente uma de três
classes:

- `Implemented` — a instrução concluiu e atingiu a fronteira
  (`acknowledge_instruction_boundary`) com os operandos do fixture;
- `Unsupported` — o núcleo rejeitou explicitamente com
  `Z80Error::UnsupportedOpcode` (falha explícita, nunca travamento silencioso);
- `OtherError` — qualquer outro erro. **Resultado observado: nenhum opcode**
  caiu nesta classe nas duas tabelas.

**Limites do harness (FACT sobre o método):**

- Uma instrução por sonda, operandos `0x00` (programa
  `[opcode, 00, 00, 00, 00, 00, 00, 00]` em `0x8000`; ED:
  `[ED, segundo_byte, 00, 00]`). Instruções condicionais foram exercitadas com
  flags zerados: o caminho tomado/não-tomado observado é apenas um dos dois.
- Registradores iniciais da sonda: `SP=0xDFF0`, `HL=0x9000`, `BC=0x00BF`,
  `DE=0x4000`, `A=0x5A`, demais zero (flags zerados).
- Nenhum WAIT externo afirmado; sem IRQ/NMI; sem CHRONOS; sem ROM comercial;
  RAM de 64 KiB sintética. A identidade da CPU do fixture é `(owner=1,
  generation=1)` via `new_with_identity`, a mesma dos testes internos de I/O.
- Prefixos `CB`/`DD`/`FD` foram sondados como bytes base: nenhum conclui como
  instrução base (todos `Unsupported`). HALT (`0x76`) é `UnsupportedOpcode`
  explícito — comportamento já coberto pelo teste interno
  `unsupported_opcode_faults_explicitly_after_m1`.
- "Implemented" **não** significa correção semântica completa, timing de SMS,
  nem aprovação em ZEXDOC/ZEXALL (pré-requisitos semânticos ainda não cumpridos,
  conforme as instruções permanentes). Esta matriz é um inventário de
  existência de caminho de execução e de falha explícita — não um atestado de
  fidelidade de hardware.

## 2. Resumo quantitativo

| Tabela | Implemented | Unsupported | OtherError | Total |
|---|---:|---:|---:|---:|
| Base (1 byte) | 212 | 44 | 0 | 256 |
| ED (2º byte) | 21 | 235 | 0 | 256 |
| CB (2º byte) | 217 | 39 | 0 | 256 |

ED implementado: `41 42 44 45 46 49 4A 4D 51 52 56 59 5A 5E 61 62 69 6A 72 79 7A`
(ADC/SBC HL,rr, NEG, RETN/RETI, IM 0/1/2 e OUT (C),r).

CB implementado: 217 subopcodes — 49 rotações/shifts de CB-1 e 168 formas
BIT/RES/SET de CB-2, sempre com registrador B,C,D,E,H,L,A. Permanecem 39
subopcodes não suportados: todas as formas (HL) e SLL (30–37).

## 3. Tabela base (256 bytes)

`SIM` = concluiu no harness · `—` = `UnsupportedOpcode` explícito.
Linhas = nibble alto, colunas = nibble baixo.

| | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | A | B | C | D | E | F |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **0** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — | — | SIM | SIM | SIM | SIM | SIM | SIM | — |
| **1** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — |
| **2** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — |
| **3** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — | SIM | SIM | SIM | SIM | SIM | SIM | SIM | — |
| **4** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **5** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **6** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **7** | SIM | SIM | SIM | SIM | SIM | SIM | — | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **8** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **9** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **A** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **B** | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM | SIM |
| **C** | — | SIM | SIM | SIM | — | SIM | SIM | — | — | SIM | SIM | — | — | SIM | SIM | — |
| **D** | — | SIM | SIM | SIM | — | SIM | SIM | — | — | — | SIM | SIM | — | — | SIM | — |
| **E** | — | SIM | SIM | — | — | SIM | SIM | — | — | SIM | SIM | — | — | — | SIM | — |
| **F** | — | SIM | SIM | — | — | SIM | SIM | — | — | — | SIM | — | — | — | SIM | — |

Bytes base explicitamente não suportados (44):
`07 08 0F 17 1F 27 2F 37 3F 76 C0 C4 C7 C8 CB CC CF D0 D4 D7 D8 D9 DC DD DF E0 E3 E4 E7 E8 EB EC ED EF F0 F3 F4 F7 F8 F9 FB FC FD FF`

## 4. Tabela ED (segundo byte, 256 valores)

| | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | A | B | C | D | E | F |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **0** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **1** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **2** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **3** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **4** | — | SIM | — | — | — | — | — | — | — | SIM | — | — | — | — | — | — |
| **5** | — | SIM | — | — | — | — | — | — | — | SIM | — | — | — | — | — | — |
| **6** | — | SIM | — | — | — | — | — | — | — | SIM | — | — | — | — | — | — |
| **7** | — | — | — | — | — | — | — | — | — | SIM | — | — | — | — | — | — |
| **8** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **9** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **A** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **B** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **C** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **D** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **E** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |
| **F** | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — | — |

Bytes ED explicitamente não suportados (235): todos exceto
`41 42 44 45 46 49 4A 4D 51 52 56 59 5A 5E 61 62 69 6A 72 79 7A`.

## 5. Workload sintético SMS-like

Programa de boot-like sem ROM/BIOS (`BOOT_PROGRAM` no fixture): pilha,
`OUT (0xBF),A`, limpeza de 16 bytes em `0x8000..0x8010` via loop `(HL)`,
`CALL`/`RET`, `DJNZ`, `JP`. Resultado observado: **59 instruções concluídas**,
estado final `SP=0xDFF0`, `HL=0x8010`, `BC=0`, `A=0`, `PC=0x0019`,
I/O gravado `[(0x00BF, 0x00)]`, região `0x8000..0x8010` zerada.

Histograma exato de opcodes do workload:

| Opcode | Qtd | Instrução |
|---|---:|---|
| 0x31 | 1 | LD SP,nn |
| 0x3E | 1 | LD A,n |
| 0xD3 | 1 | OUT (n),A |
| 0x21 | 1 | LD HL,nn |
| 0x06 | 1 | LD B,n |
| 0x77 | 16 | LD (HL),A |
| 0x23 | 16 | INC HL |
| 0x10 | 16 | DJNZ |
| 0xCD | 1 | CALL |
| 0x32 | 1 | LD (nn),A |
| 0x3C | 1 | INC A |
| 0xC9 | 1 | RET |
| 0x3A | 1 | LD A,(nn) |
| 0xC3 | 1 | JP |

## 6. Reprodução

```bash
cargo test -p sun-z80-core --test workload_fixture -- --nocapture
```

A sonda imprime os contadores e as listas das seções 3–4 via `eprintln!`;
qualquer divergência entre esta matriz e a saída impressa é uma regressão do
fixture ou do núcleo e deve ser tratada como tal (não atualizar a matriz sem
evidência de execução).

## 7. Leitura para o roadmap

- O subconjunto base cobre os caminhos usados pelo workload de boot sintético
  e pela sondagem de operandos nulos; isso **não** mede cobertura de jogos
  reais. A priorização continua guiada por jogos/testes (instruções
  permanentes, §5), não por contagem de opcodes.
- **Baseline histórica de 22/12:** a lista de lacunas abaixo foi superada pelas
  fatias posteriores e não deve ser usada como estado atual. Ver os aditivos
  desta matriz para CB-1, ED IM/NEG e as instruções base entregues depois.
- Nenhuma afirmação de hardware SMS é feita por esta matriz: clocks, WAIT e
  microtiming permanecem UNKNOWN até evidência própria (gates R1–R5).


## 8. Aditivo de cobertura — 23/12/2026 (PR #2001, CB-1)

Este aditivo **supersede somente os totais ED/CB** da seção 2 acima. A tabela base permanece 212 Implemented / 44 Unsupported / 0 OtherError neste harness; não foi ampliada pela PR #2001.

**OBSERVATION — ED:** após #2003 (seleção IM0/IM1/IM2) e #2004 (NEG), a lista implementada no fixture/código é `41 49 51 59 61 69 79 46 56 5E 44` (11 bytes). Assim, o total ED atualizado é 11 Implemented / 245 Unsupported / 0 OtherError. Isto é inventário de caminhos de execução, não valida reconhecimento/entrada real de INT/NMI nem timing.

**OBSERVATION — CB-1:** PR #2001 implementa 49 dos 256 segundos bytes CB: sete operações documentadas (RLC, RRC, RL, RR, SLA, SRA, SRL) × sete registradores (B, C, D, E, H, L, A), excluindo o campo r=6 (`(HL)`). A matriz semântica contém 2.058 vetores (49 × 7 valores de entrada × 6 padrões de F), verificando resultado, carry, S/Z/PV, H/N e preservação UNKNOWN de F3/F5.

| Tabela CB | Implemented | Unsupported | OtherError | Total |
|---|---:|---:|---:|---:|
| CB (segundo byte) | 49 | 207 | 0 | 256 |

Bytes CB implementados: `00–05, 07, 08–0D, 0F, 10–15, 17, 18–1D, 1F, 20–25, 27, 28–2D, 2F, 38–3D, 3F`.

Permanecem explicitamente não suportados nesta fatia: todos os subopcodes com `(HL)` (incluindo ciclos de memória), BIT/RES/SET e SLL (`30–37`). CB `76` continua sendo BIT 6,(HL), não HALT. HALT é o opcode base `76` e permanece Unsupported nesta etapa.

**FACT — limites de validação:** o CI de #2001 no HEAD `66c6e4c06989fdc2d0ca7082f9790cd6616251ce` executou com sucesso os jobs aplicáveis de qualidade Rust e regressão dos pacotes SMS direcionados, além de change-impact e R4 bus probes. Jobs SKIPPED não são PASS. A matriz de CB vem da suíte discriminante CB-1; ela não afirma integração CHRONOS, interrupções operacionais, timing físico ou compatibilidade com jogos.


## 9. Política de UNKNOWN — rotações do acumulador e CPL (PR #2005)

**FACT — contrato implementado nesta fatia:** RLCA/RRCA/RLA/RRA preservam S/Z/PV, zeram H/N e atualizam C com o bit deslocado. CPL define H/N e preserva S/Z/PV/C.

**UNKNOWN preservado:** F3/F5 não são derivados do A resultante nesta implementação. A rotina preserva os valores anteriores para não impor um perfil NMOS ou generalizar uma observação de implementação a comportamento universal. A decisão é explícita e pode ser revisitada quando houver perfil de CPU/evidência aprovada.

PR #2005 também acrescenta EX DE,HL e LD SP,HL; o fixture de cobertura foi ampliado para exigir a conclusão dos opcodes 07/0F/17/1F/EB/F9. Os totais quantitativos da tabela base devem ser atualizados somente após leitura da saída do fixture no CI do HEAD final; não inferir contagens a partir do diff.


## 10. Aditivo de cobertura — RETN (ED 45), 23/12/2026

**FACT — fonte semântica e temporal:** Zilog UM008011-0816, seção RETN (p. 290; [manual oficial](https://www.zilog.com/docs/z80/um0080.pdf#page=304)), especifica que RETN restaura PC da pilha e copia IFF2 para IFF1; a instrução usa quatro M-cycles e 14 T-states (4, 4, 3, 3). A resposta NMI usa o vetor 0066h. Naquele corte, a aceitação/entrada NMI ainda estava fora da fatia; a seção 12 registra a implementação posterior e sua base temporal no manual Zilog.

**OBSERVATION — implementação no fixture (CI pré-merge no HEAD 634c4496):** ED 45 concluiu via dois M1 e duas leituras de pilha; a matriz de sonda ED classificou 12 Implemented / 244 Unsupported / 0 OtherError. O teste interno cobre IFF2 verdadeiro e falso, preservação de IFF2/flags, SP/PC, R, snapshot/restore nas duas leituras e total de 14 T-states. Os gates aplicáveis passaram nesse HEAD e a CI pós-merge run 51308291326 concluiu SUCCESS no merge SHA 3223f410.

**Limites:** RETN isoladamente não implementa aceitação NMI; a seção 12 registra a entrada NMI separada. HALT, saída de HALT, DI/EI funcional e IRQ/INT acknowledge continuam fora. A matriz sintética não valida o fluxo completo Pause→NMI→RETN nem gameplay SMS. A integração de linhas no CHRONOS/host ainda está pendente.


## 11. Captura da borda NMI (entrada lógica)

**FACT — contrato:** o R1/CHRONOS §5.1 separa publicação da linha, amostragem/aceitação da CPU e acknowledge; o cenário Pause exige uma borda NMI por pressionamento, sem retrigger enquanto mantido e rearmamento após liberação. O pino físico /NMI é ativo em nível baixo; a API Z80 expõe níveis lógicos ativos.

**OBSERVATION — implementação integrada e validada:** `Z80::set_interrupt_lines(int_active, nmi_active)` atualiza os níveis lógicos e faz latch sticky em `nmi_edge_pending` na transição inativo→ativo de NMI. Manter NMI ativo não cria nova borda; liberar rearma o detector sem limpar a pendência já latched. INT permanece apenas como nível. Snapshot/restore preserva linha e latch. A API não avança tempo e deve ser chamada pelo coordenador na fronteira causal CHRONOS correspondente; a pendência fica sticky até uma futura aceitação NMI. CI pré-merge no HEAD 55a50138: 107 testes unitários Z80 + 3 testes fixture, fmt, Clippy, change-impact, R3, higiene documental e R4 bus probes PASS; CI pós-merge run 51310680203 SUCCESS no merge SHA 56eeebef.

**Limites:** essa fatia implementa somente captura de entrada. A aceitação, push de PC e vetor 0066h foram adicionados separadamente na seção 12. Saída de HALT e integração com Pause/VDP/CHRONOS continuam pendentes; gameplay permanece BLOCKED.


## 12. Entrada NMI (acknowledge, stack e vetor)

**FACT — fonte primária:** Zilog UM008011-0816, *Nonmaskable Interrupt Response* e *CPU Response*: o byte lido no ciclo de resposta é ignorado, PC é salvo e a execução reinicia em `0066h`; o comportamento é descrito como restart. A instrução RST é documentada em 11 T-states (`5,3,3`). O *Z80 Family Product Specifications Handbook* (Feb. 1984), seção CPU Timing, Fig. 9, mostra o M1 da resposta NMI com T1–T5. Com os dois writes de memória padrão de 3T, a sequência implementada é 5+3+3=11T. NMI é independente de IFF1; IFF1 é limpo e IFF2 preservado. Fontes: [UM008011-0816](https://www.zilog.com/docs/z80/um0080.pdf), [Z80 Family Product Specifications Handbook, Fig. 9](https://bitsavers.computerhistory.org/components/zilog/z80/Z80_Family_Product_Specifications_Handbook_Feb84.pdf).

**OBSERVATION — corroboration:** as tabelas de interrupção de [redcode/Z80](https://github.com/redcode/Z80/wiki/Interrupts) e [CPCWiki](https://www.cpcwiki.eu/index.php/Z80) também registram M1=5T e dois memory writes=3T cada; são observações documentais independentes, não captura física do SMS.

**OBSERVATION — implementação:** `begin_instruction` aceita a borda pendente somente na fronteira de instrução. O M1 `NmiAcknowledge` lê em PC, ignora o byte e não incrementa PC; T4 incrementa R. `NmiInternalTState(T5)` completa o M-cycle de 5T. Dois writes de 3T gravam PC alto e depois baixo; SP é decrementado antes de cada write; PC passa a `0066h`. Total de 11 T-states. NMI vence o fetch normal e o nível INT; IFF1 é limpo, IFF2 e F são preservados. O próximo `begin_instruction` inicia o handler em `0066h`. O snapshot v18 permite retomar M1 NMI, T5 interno e cada write sem replay.

**Testes adicionados:** `nmi_entry_is_eleven_tstates_and_pushes_current_pc_to_0066` (fronteira, NMI sobre INT, byte M1 ignorado, pilha, vetor, IFFs, R, 11T e restore nas fases); `nmi_is_accepted_even_when_iff1_is_clear`.

**Limites:** HALT/saída de HALT, NMI enquanto halted, INT operacional, DI/EI funcional e integração real Pause→NMI→RETN com VDP/CHRONOS permanecem em aberto. A API de linhas deve ser chamada pelo coordenador na fronteira causal; a regressão de gameplay ainda está BLOCKED.

### Base opcode 0x27 — DAA

- Status: implemented in the shared Z80 core as a single M1 instruction; no additional internal T-state or bus cycle is introduced.
- Arithmetic correction uses prior N/H/C flags, preserves N, preserves C for subtraction, recomputes H from the bit-4 transition, and updates documented S/Z/PV. X/Y are undocumented/UNKNOWN for DAA; the current deterministic fallback preserves their previous F bits rather than claiming a hardware value.
- Unit vectors cover BCD addition, BCD subtraction, decimal carry, subtraction carry preservation and X/Y preservation.
- Integration test verifies one-M1 completion, PC/R progression, unrelated architectural-state preservation and snapshot round-trip.
- Reference: ZiLOG Z80 CPU User Manual, UM008011-0816, DAA instruction description and examples, p.174: https://www.zilog.com/docs/z80/um0080.pdf


## 10. CB-2 — BIT/RES/SET register-only

**Status:** implementation and 168 encoding tests are present in PR #2022. The first CI exposed a stale aggregate probe expectation inherited from CB-1; the fixture now checks the union of CB-1 and CB-2. Final CI validation remains pending.

- Implemented by CB-2: 168 encodings — BIT/RES/SET × bits 0..7 × registers B,C,D,E,H,L,A.
- Aggregate CB probe: 217 Implemented / 39 Unsupported / 0 OtherError. The 217 are the 49 CB-1 rotate/shift register encodings plus the 168 CB-2 BIT/RES/SET register encodings.
- Each operation completes after the two CB M1 fetches: 8 T-states (4+4), matching the Zilog instruction table for register forms.
- BIT: Z is set when the tested bit is zero; H is set; N is reset; C is preserved. S and P/V are explicitly UNKNOWN in UM008011-0816; F3/F5 are not specified. The implementation preserves S/PV/F3/F5 from prior F rather than inventing values.
- RES/SET: operand bit is cleared/set; all flags are unchanged.
- Still unsupported: every (HL) memory form and SLL (CB 30–37). No memory bus cycles or additional timing are introduced.
- Tests cover all 168 register encodings, all bit positions, varied flag inputs, preservation of UNKNOWN flags, and explicit rejection of HL-indirect/SLL forms.

**Evidence:** ZiLOG UM008011-0816, *BIT b,r* p.243 (8 T-states; S and P/V unknown; Z/H/N/C behavior), *SET b,r* p.251 and *RES b,m* p.259 (flags unaffected): https://www.zilog.com/docs/z80/um0080.pdf


## 11. ED — ADC/SBC HL,rr

**Status:** oito formas ED (ADC HL,BC/DE/HL/SP e SBC HL,BC/DE/HL/SP) implementadas na PR seguinte à CB-2, com commit de HL e F somente ao final da sequência interna.

- O segundo M1 completa em T8; sete T-states internos T5–T11 levam o total a 15T.
- O par fonte é amostrado na fronteira do segundo M1; HL e F não são publicados parcialmente durante os T-states internos.
- S/Z/H/PV/N/C são calculados para o resultado de 16 bits; F3/F5 permanecem UNKNOWN e são preservados.
- Snapshots dos estados internos são validados por opcode, par, fonte, resultado, flags e fase; restore round-trip coberto nos sete estados.
- Evidência: ZiLOG UM008011-0816, ADC HL,ss p.190 e SBC HL,ss p.192; ambos indicam 4 M-cycles e 15 T-states (4,4,4,3), e documentam S/Z/H/PV/N/C. F3/F5 não são especificados nessas descrições e permanecem UNKNOWN. Fonte: https://www.zilog.com/docs/z80/um0080.pdf.


## 9. Aditivo de cobertura — DI/EI (23/12/2026)

**OBSERVATION — fixture atualizado:** a implementação base agora inclui DI (F3) e EI (FB) como instruções de um M1 (4 T-states). A execução do probe no CI mediu **251 Implemented / 5 Unsupported / 0 OtherError** para a tabela base. Os cinco bytes explicitamente Unsupported são `76` (HALT), `DD` e `FD` (prefixos IX/IY ainda não implementados), `E3` (EX (SP),HL) e `ED` (prefixo; as instruções ED suportadas são classificadas na tabela ED separada). Este aditivo atualiza a expectativa do fixture; F3 e FB passam a SIM, sem promover outras instruções.

**FACT — semântica ZiLOG UM008011-0816:** DI reseta IFF1 e IFF2; EI seta ambos. EI impede reconhecimento de INT durante sua execução e a instrução imediatamente seguinte. Nenhuma condição de flag é afetada. A implementação mantém ei_delay como estado arquitetural serializável: o acknowledge da fronteira de EI não consome o atraso; a fronteira da próxima instrução, base ou prefixada, consome-o. Um EI consecutivo reinicia o atraso.

**Limites:** isso implementa o estado arquitetural e a inibição de um limite de aceitação futura; não implementa aceitação/acknowledge de INT, HALT, IM0–IM2, nem entrega VDP IRQ→Z80. A classificação do fixture é existência de caminho de execução, não prova de gameplay ou timing físico SMS. E7 permanece aberto e E8/ZEXDOC/ZEXALL continuam bloqueados.


## 13. RETI (ED 4D) — retorno de interrupção

**FACT — ZiLOG UM008011-0816, p. 288:** RETI restaura PC a partir da pilha, sinaliza ao dispositivo de I/O que a rotina de interrupção terminou e ocupa 4 M-cycles / 14 T-states (`4,4,3,3`). A descrição afirma que RETI não habilita automaticamente interrupções que estavam desabilitadas quando a rotina foi iniciada; a restauração IFF2→IFF1 é especificada para RETN (`ED 45`), não para RETI. Nenhuma condition flag é afetada.

**OBSERVATION — implementação do core:** `ED 4D` percorre dois M1 de opcode e duas leituras de pilha, atualiza PC/SP e termina em `PrefixedInstructionBoundary { prefix: Ed, opcode: 4D }`. O byte ED-4D permanece observável no caminho de fetch para eventual periférico daisy-chain. O estado IFF1/IFF2 é preservado; não é criado um controlador de daisy-chain nem uma sinalização externa sintética no core SMS.

**OBSERVATION — validação no HEAD `9a71f8cbfe1d928d2038b8dd96518fbb47b98a9b`:** `ed_reti_returns_without_changing_iff_state_in_fourteen_tstates` passou; a suíte Z80 registrou 124 testes PASS e o `workload_fixture` registrou 3 PASS, incluindo `opcode_probe_classifies_every_base_and_ed_byte`. A lista ED esperada agora contém 21 Implemented / 235 Unsupported / 0 OtherError, com `4D` incluído. O teste verifica IFF1/IFF2 divergentes, PC/SP/R/F, snapshots nas duas leituras, snapshot da fronteira e 14 T-states. CI `51408462533` SUCCESS; R4 `51408462565` SUCCESS.

**Limites:** RETI não implementa aceitação INT, acknowledge, IM0–IM2 operacional, nesting, periféricos daisy-chain ou IRQ VDP→Z80. A sinalização para periféricos só é reivindicada como sequência de opcode ED-4D disponível no barramento; nenhum dispositivo SMS foi modelado como daisy-chain. E7 permanece aberto; E8/ZEXDOC/ZEXALL bloqueados.


## 14. SMS/CHRONOS — entrada NMI, RETN e drivers de alto nível

**OBSERVATION — integração sintética:** o teste `pending_nmi_entry_and_retn_run_through_sms_chronos` inicializa `nmi_edge_pending=true` no estado arquitetural explícito do fixture e executa a entrada NMI através de `SmsMachine`, Z80ChronosBridge, adapter e memória SMS. A sequência consome 11 T-states sob clock sintético 1:1, alcança PC=`0066h`, grava o PC interrompido na pilha (alto em `CFFF`, baixo em `CFFE`), limpa IFF1, preserva IFF2/flags e consome a pendência.

**OBSERVATION — handler RETN:** o fixture coloca `ED 45` em `0066h`; após o fetch do handler, RETN executa pela mesma composição em 14 T-states, restaura PC=`1234h`, SP=`D000h` e IFF1←IFF2. O tempo total sintético é 25 ciclos. Os snapshots VDP/PSG permanecem inalterados.

**OBSERVATION — retomada dos drivers:** NMI entry termina com o Z80 em Ready no vetor, sem emitir uma fronteira normal de instrução. O helper `next_action_or_begin_after_nmi_entry` faz os drivers de alto nível iniciarem o fetch do handler nesse estado, sem fabricar uma fronteira. `high_level_drivers_resume_handler_fetch_after_nmi_entry` valida `step_instruction` e `run_cpu_until`; os WAIT samples são fornecidos explicitamente pelo fixture e permanecem desassertados. `run_sms_until` compartilha o mesmo driver interno, mas não é reivindicado como um teste separado nesta PR.

**Validação do HEAD de código `b5ab145628d4761d2d99d6b5e5252d85993735ae`:** SUN V2 CI run `51414084488` SUCCESS; change-impact, regressão direcionada dos pacotes SMS (fmt, Clippy e testes), R3 exact-SHA, documentação/hygiene e Rust quality/unit regression passaram. Jobs condicionais SKIPPED não foram contabilizados como PASS. A atualização documental desta seção requer CI no HEAD final da PR.

**Limites:** o NMI pendente é estado inicial de teste, não publicação de linha externa. Não há integração Pause→NMI, entrega causal de INT/VDP IRQ, saída de HALT, IM0–IM2, snapshot/replay composto ou gameplay. Clock 1:1 e WAIT desassertado são fixtures, não perfil físico SMS. E7 permanece aberto; E8/ZEXDOC/ZEXALL bloqueados.


## 15. CB-3 — CB read-modify-write em (HL) (25/12/2026)

**Status:** implementação de produção na branch `feat/z80-03-cb-rmw-hl-20261225`; validação e integração dependem dos gates da PR.

- Implementadas as 24 formas: RLC/RRC/RL/RR/SLA/SRA/SLL/SRL `(HL)` e RES/SET para os oito bits.
- Sequência nominal: dois M1 (4+4T), leitura de memória (4T, com T4 de fechamento) e escrita de memória (3T): **15 T-states**, não 14. O manual ZiLOG UM008011-0816 documenta `RLC (HL)` em quatro M-cycles e 15 T-states `(4,4,4,3)`; as demais formas documentadas seguem a tabela correspondente. SLL é undocumented e seu comportamento permanece OBSERVATION comparada com a V1, não FACT ZiLOG.
- O valor transformado deriva do sample real do barramento. A escrita usa endereço original de HL, payload calculado e `CommitReceipt` no limite `MemoryWriteWrDeassert`.
- Rotações/deslocamentos atualizam S/Z/PV/C e zeram H/N; F3/F5 são preservados como UNKNOWN. RES/SET preservam o byte F integralmente. Flags de rotações são comprometidas no T4 de fechamento da leitura, conforme a sequência RMW já estabelecida em INC/DEC `(HL)`; esse ponto é uma escolha de software compatível com o sequenciador, não alegação de edge física ZiLOG.
- Snapshot v22 preserva os estados de leitura, T4 pendente e escrita, com validação de endereço, PC, HL, R, flags, subopcode, payload e continuidade de IDs.
- Testes discriminantes percorrem as 24 codificações pela API pública, verificam valores de borda, flags, ordem dos ciclos, endereço/payload de escrita, WAIT e restore em cada fase. O workload de opcode CB passa a exigir 256/256 implementados.
- Nenhuma ROM/BIOS foi adicionada; E8/ZEXDOC/ZEXALL continuam bloqueados até o fechamento de E7.

## 8. Atualização posterior — ED IN r,(C), 25/12/2026

A matriz acima é o baseline histórico da PR #1987 (22/12). A cobertura corrente foi atualizada no inventário normativo de opcodes em docs/z80/Z80_OPCODE_MATRIX_20261225.tsv.

A fatia Z80-04 adiciona os sete ED IN r,(C): 40, 48, 50, 58, 60, 68 e 78. O probe externo continua dirigindo a CPU pública T-state a T-state e fornece uma leitura de I/O de fixture autorizada no porto BC capturado. Resultado esperado após a execução do probe: **28 ED encodings implementados**, 228 explicitamente não suportados, zero OtherError. Isso continua sendo OBSERVATION de execução no harness sintético, não compatibilidade de ROM comercial nem autorização de I/O de produção.

A sequência nominal é 12 T-states (M1 4T + M1 4T + I/O read 4T), com TW automático e WAIT externo suspensível. O destino é atualizado somente no sample T3. Flags S/Z/PV, H/N e C seguem ZiLOG; F3/F5 copiadas do byte de entrada são OBSERVATION da V1. A autorização de leitura permanece exata por dispositivo/perfil, e o registry de produção SMS continua vazio.

## 9. Atualização posterior — ED absolute register-pair transfers, 25/12/2026

A cobertura corrente também inclui ED 43/4B, 53/5B, 63/6B e 73/7B:
- LD (nn),BC / LD BC,(nn)
- LD (nn),DE / LD DE,(nn)
- LD (nn),HL / LD HL,(nn)
- LD (nn),SP / LD SP,(nn)

**FACT — ZiLOG UM008011-0816 §7:** 20 T-states nominais, com dois M1, duas leituras dos bytes de endereço e duas operações de dados (duas leituras para load; duas escritas para store). O byte baixo é transferido primeiro; o segundo endereço usa wrapping de 16 bits. Nenhuma flag é alterada.

O teste cobre todos os oito encodings, quatro pares, endereços de fronteira incluindo 0xFFFF→0x0000, WAIT externo, snapshot/restore em cada T-state e replay contínuo versus particionado. Stores só avançam após o receipt WR-deassert de cada byte; loads só atualizam o par após o sample do byte alto.

O inventário ED passa a **36 encodings implementados**. O resultado do workload fixture é evidência de execução sintética do core, não declaração de compatibilidade com ROM comercial.

## 10. Atualização posterior — ED LD I,A / LD R,A, 25/12/2026

Implementados ED 47 (`LD I,A`) e ED 4F (`LD R,A`).

**FACT — ZiLOG UM008011-0816 §7:** cada instrução totaliza 9 T-states (dois M1 e um T5 interno) e não altera flags. `LD I,A` copia A para I e mantém R após os dois incrementos M1. `LD R,A` copia A para R no final do T5, sobrescrevendo o valor incrementado pelos dois M1; o byte inteiro, inclusive bit 7, é transferido.

**OBSERVATION — V1:** o commit do registrador especial é representado no T5 interno. Essa fronteira é uma observação do modelo V1, não uma alegação de edge elétrica de silício.

Testes cobrem os 256 valores de A em ambos os opcodes, flags preservadas, valores de R que atravessam bit 7, WAIT externo nos dois M1, snapshot/restore do T5, snapshots adulterados e replay contínuo versus particionado. O snapshot schema passa a 25. O inventário ED chega a **38 encodings implementados**. `LD A,I`/`LD A,R` (ED 57/5F) permanecem fora desta fatia devido ao contrato de P/V pós-interrupção.

## 11. Atualização posterior — ED NEG/IM aliases, 25/12/2026

Implementados os aliases observados no sequenciador V1:
- `NEG`: ED 4C/54/5C/64/6C/74/7C, com a mesma operação e política de flags do ED 44 canônico.
- `IM 0`: ED 4E/66/6E, equivalente ao ED 46 canônico.
- `IM 1`: ED 76, equivalente ao ED 56 canônico.
- `IM 2`: ED 7E, equivalente ao ED 5E canônico.

**OBSERVATION — V1:** o decode por máscara confirma esses aliases e sua equivalência comportamental com as formas canônicas. **FACT — ZiLOG UM008011-0816 §7:** as formas canônicas têm dois M1 e total nominal de 8 T-states; o alias mapping não é promovido a fato de documentação ZiLOG.

Testes cobrem todos os valores de A para NEG, flags documentadas com F3/F5 preservados pela política UNKNOWN do V2, modos de interrupção, preservação de flags/IFF, WAIT nos M1, snapshots de boundary e rejeição de opcode/mode adulterados. O inventário ED passa de 38 para **50 encodings implementados**. Snapshot schema permanece 25.
