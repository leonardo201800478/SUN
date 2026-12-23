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
| ED (2º byte) | 7 | 249 | 0 | 256 |

ED implementado: somente `OUT (C),r` — `41 49 51 59 61 69 79`
(correspondentes a B, C, D, E, H, L, A).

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

Bytes ED explicitamente não suportados (249): todos exceto
`41 49 51 59 61 69 79`.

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

**FACT — fonte semântica e temporal:** Zilog UM008011-0816, seção RETN (p. 290; [manual oficial](https://www.zilog.com/docs/z80/um0080.pdf#page=304)), especifica que RETN restaura PC da pilha e copia IFF2 para IFF1; a instrução usa quatro M-cycles e 14 T-states (4, 4, 3, 3). A resposta NMI usa o vetor 0066h, mas a aceitação/entrada NMI permanece fora desta fatia. A seção Nonmaskable Interrupt Response do manual (p. 14) descreve a operação e os sinais, mas não publica um total/posicionamento completo dos T-states de entrada; essa temporização permanece UNKNOWN.

**OBSERVATION — implementação no fixture (CI pré-merge no HEAD 634c4496):** ED 45 concluiu via dois M1 e duas leituras de pilha; a matriz de sonda ED classificou 12 Implemented / 244 Unsupported / 0 OtherError. O teste interno cobre IFF2 verdadeiro e falso, preservação de IFF2/flags, SP/PC, R, snapshot/restore nas duas leituras e total de 14 T-states. Os gates aplicáveis passaram nesse HEAD e a CI pós-merge run 51308291326 concluiu SUCCESS no merge SHA 3223f410.

**Limites:** RETN não implementa aceitação NMI, HALT, entrada de vetor, DI/EI funcional, nem IRQ/INT acknowledge. A matriz sintética não valida o fluxo completo Pause→NMI→RETN nem gameplay SMS. Não há alteração no CHRONOS, barramento de produção ou BlockUnresolved.


## 11. Captura da borda NMI (entrada lógica)

**FACT — contrato:** o R1/CHRONOS §5.1 separa publicação da linha, amostragem/aceitação da CPU e acknowledge; o cenário Pause exige uma borda NMI por pressionamento, sem retrigger enquanto mantido e rearmamento após liberação. O pino físico /NMI é ativo em nível baixo; a API Z80 expõe níveis lógicos ativos.

**IMPLEMENTAÇÃO CANDIDATA — validação CI do PR #2008 pendente:** `Z80::set_interrupt_lines(int_active, nmi_active)` atualiza os níveis lógicos e faz latch sticky em `nmi_edge_pending` na transição inativo→ativo de NMI. Manter NMI ativo não cria nova borda; liberar rearma o detector sem limpar a pendência já latched. INT permanece apenas como nível. Snapshot/restore preserva linha e latch. A API não avança tempo e deve ser chamada pelo coordenador na fronteira causal CHRONOS correspondente; a pendência fica sticky até uma futura aceitação NMI.

**Limites:** isso implementa somente captura de entrada, não amostragem/aceitação, prioridade NMI, saída de HALT, acknowledge, push de PC, vetor 0066h, IFF1, nem duração de entrada. Sem integração com Pause/VDP/CHRONOS; gameplay permanece BLOCKED. A temporização da entrada NMI continua UNKNOWN.


## 12. DAA — ajuste decimal do acumulador (PR #2009)

**FACT — referência:** ZiLOG UM008011-0816, seção DAA (pp. 173–174), define o opcode `0x27`, um M-cycle de quatro T-states, e a correção decimal para ADD/ADC/INC e SUB/SBC/DEC/NEG. A escolha da correção usa A e os flags prévios H/N/C; S/Z/PV são derivados do resultado, N é preservado e H/C seguem a tabela da instrução. Exemplo publicado: 15 + 27 produz `0x3C` antes de DAA e `0x42` depois.

**OBSERVATION — implementação candidata:** `alu8::decimal_adjust` seleciona `0x06`/ `0x60` conforme A/H/N/C, soma ou subtrai sem overflow de debug, deriva H da transição do bit 4 e calcula paridade do resultado. O dispatch base `0x27` conclui no boundary do M1; não cria T-state interno nem estado de snapshot.

**UNKNOWN preservado:** F3/F5 são mantidos como bits não especificados pelo perfil atual; não são derivados do resultado. Não se declara comportamento universal de silício para esses bits.

**Validação:** testes candidatos cobrem o vetor oficial de adição, subtração BCD, ajuste superior com carry, subtração com carry, boundary M1 e preservação dos demais registradores/estado. O fixture executável agora classifica `0x27` como implementado; contagens finais só devem ser registradas após execução no HEAD final da PR. CI e revisão ainda pendentes neste aditivo.

**Limites:** não adiciona evidência de gameplay, CHRONOS composto, hardware SMS ou timing além do M1 de quatro T-states já concedido serialmente pelo CHRONOS. Nenhum clock é avançado pelo Z80.
