# Z80 V2 — matriz consolidada de opcodes e prefixos

**Estado verificado:** 27/12/2026
**Main:** `d4d9b86f2d4b86cf79154fe560b80d1011be8ba6` (PR #2157 MERGED; CI pós-merge #52134070611 SUCCESS)
**Inventário:** 7 espaços × 256 bytes = 1.792 encodings.

A fonte tabular de opcodes é Z80_OPCODE_MATRIX_20261225.tsv; cadeias e exceções estão em Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv. opcode_matrix_inventory.rs valida unicidade, contagens, metadados e rastreabilidade.

## Estado por espaço

| Espaço | IMPLEMENTED | Parcial / ausente | Não implementado |
|---|---:|---:|---|
| BASE | 252 | 2 partial-prefix + 2 missing-prefix | — |
| CB | 256 | 0 | 0 |
| ED | 78 | 0 | 178 undefined/reserved EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix + 1 missing | — |
| FD | 252 | 3 partial-prefix + 1 missing | — |
| DDCB | 256 | 0 | 0 |
| FDCB | 256 | 0 | 0 |

DD/FD incluem fallbacks BASE; contagens de encoding não são contagens de operações semânticas distintas. IMPLEMENTED não significa cobertura diferencial completa. DDCB/FDCB têm 256 encodings implementados cada, mas suas 512 workload probes continuam PENDING.

## ED — estado de conformance

78 encodings implementados e validados por probe; 178 undefined/reserved explicitamente EXPECTED_UNSUPPORTED. PR #2155 MERGED/VALIDATED. O teste percorre o complemento exato, exige UnsupportedOpcode persistente, 8T, PC/R esperados e ausência de efeitos de memória/I/O. ED70/ED71, aliases e flags/WZ/Q derivados da V1 permanecem OBSERVATION, não FACT físico.

## Prefixos

A matriz de sequências contém 92 linhas; as 92 estão VALIDATED e o inventário exige zero PENDING. A coluna v2_status representa classificação de implementação; validation_status separa VALIDATED de PENDING. PR #2157 MERGED integrou as 12 regressões compostas: prefixos repetidos com operandos, fallback DD/FD→ED, EX DE,HL com prefixo ignorado, HALT prefixado e fallback NOP. CI pós-merge #52134070611 SUCCESS.

## Limites

ZiLOG UM008011-0816 é autoridade para instruções documentadas. V1 fornece rastreabilidade comportamental; arquitetura V1 não é importada, compilada nem dependência. E7 é CLOSED somente para SMS1_NTSC_JAPAN. E8 harness está MERGED, mas ZEXDOC/ZEXALL continuam NOT RUN até ROMs locais v0.21 com SHA-1 confirmado. A matriz não declara Z80 integralmente validado, runtime SMS, gameplay ou compatibilidade comercial.
