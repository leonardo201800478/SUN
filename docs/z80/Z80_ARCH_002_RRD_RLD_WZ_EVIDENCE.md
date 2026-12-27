# Z80-ARCH-002 — evidência WZ, Q e flags de RRD/RLD

**Estado:** implementado e integrado no core V2.  
**Escopo:** ED 67 (RRD) e ED 6F (RLD).  
**Snapshot atual:** Z80 schema v48 (a versão 28 foi a introdução histórica do estado específico RRD/RLD).  
**Classificação:** semântica documentada da instrução = FACT; comportamento de flags/latches não documentados = OBSERVATION; generalização física = UNKNOWN.

## Comportamento documentado

ZiLOG UM008011-0816 descreve RRD/RLD como instruções de 18 T-states que trocam nibbles entre A e o byte em (HL):

- RRD (ED 67): A' = (A & F0) | (M & 0F); M' = ((A & 0F) << 4) | (M >> 4).
- RLD (ED 6F): A' = (A & F0) | (M >> 4); M' = (M << 4) | (A & 0F).
- S/Z/PV derivam de A'; H e N são limpos; C é preservado.
- Timing nominal: dois M1 (8T), leitura de memória (3T), quatro T-states internos (4T), escrita (3T), total 18T. WAIT estende apenas o ciclo externo correspondente.

## Estado não documentado

WZ/Q/previous-Q e os detalhes de flags não especificados pelo manual seguem a OBSERVATION V1 delimitada ao perfil `SMS1_NTSC_JAPAN`. Nenhuma regra é promovida a FACT físico.

## Validação preservada

- `ed_rrd_rld_nibble_transform_and_flags_cover_all_byte_pairs`
- `ed_rrd_rld_are_eighteen_tstates_and_resume_wait_snapshot_restore`
- `ed_rrd_rld_internal_and_write_snapshots_reject_mutated_results`

As snapshots de microestado incluem read pendente, internal tail e write pendente; o snapshot CPU atual é v48. A família RRD/RLD é parte dos 78 encodings ED implementados na matriz vigente.
