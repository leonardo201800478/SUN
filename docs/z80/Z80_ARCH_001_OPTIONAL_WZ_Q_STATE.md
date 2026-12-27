# Z80-ARCH-001 — preservação de WZ/Q opcional

**Estado:** E7 IMPLEMENTATION CLOSED para `SMS1_NTSC_JAPAN` (PR #2145 integrada).  
**Snapshot atual:** Z80 schema v48.  
**Classificação:** FACT para estado/documentação ZiLOG; OBSERVATION para transições V1/F-023; UNKNOWN para comportamento físico não estabelecido.

## Contrato de estado

O DTO arquitetural preserva:
- `wz: Option<u16>` — latch WZ/MEMPTR;
- `q: Option<u8>` — latch Q;
- `q_previous: Option<u8>` — contexto Q anterior.

`None` significa UNKNOWN. Não substituir por zero nem inferir valores físicos. Snapshot v48 serializa os três campos e as continuações retomáveis relacionadas; versões anteriores sem migração são rejeitadas conforme o contrato do core.

## Política E7 — perfil SMS1_NTSC_JAPAN

- WZ/MEMPTR: transições delimitadas para controle de fluxo, serviço de interrupção, transferências indiretas/absolutas, aritmética 16-bit, I/O e instruções ED de bloco, conforme os casos validados nas PRs #2141–#2144.
- Q: na admissão normal de instrução, o Q anterior é deslocado para Q-previous e Q é limpo. Writers de F suportados atualizam Q para o F resultante. RES/SET não são writers de F.
- SCF/CCF: quando Q-previous é conhecido, F3/F5 seguem a OBSERVATION V1; quando UNKNOWN, os bits permanecem preservados.
- INTACK: bypass da admissão normal preserva Q/Q-previous.
- DD/FD: reset/seleção de latches segue a OBSERVATION de compatibilidade registrada no E7.
- RRD/RLD: a evidência Q/previous-Q está documentada em [Z80-ARCH-002](Z80_ARCH_002_RRD_RLD_WZ_EVIDENCE.md).

## Proveniência

| Marco | PR | Escopo |
|---|---:|---|
| E7.1 | #2140 | Q latch e semântica inicial ED |
| E7.2 | #2141 | controle de fluxo e serviço de interrupção |
| E7.3 | #2142 | transferências indiretas/absolutas |
| E7.4 | #2143 | aritmética 16-bit |
| E7.5 | #2144 | I/O |
| E7.6 | #2145 | Q e writers de flags |

A sequência de implementação está integrada. As transições derivadas da V1/F-023 são OBSERVATION de compatibilidade, não FACT universal de silício. CMOS/clones e variantes fora do perfil permanecem UNKNOWN.
