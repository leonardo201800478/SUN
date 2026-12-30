> **Aviso de proveniência — 30/12/2026:** esta matriz de contagens foi verificada em 28/12/2026 na main SHA `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d`. Não reutilizar as contagens nem o estado de validação como inventário da main atual sem reexecutar `opcode_matrix_inventory.rs` e os probes vinculados ao SHA corrente. A conclusão de F1 pela PR #2223 é uma evidência posterior de composição/execução, não uma promoção automática de todos os encodings a cobertura diferencial. Estado atual e limites: [OPERATIONAL_STATE_20261230.md](../../OPERATIONAL_STATE_20261230.md).

---

# Z80 V2 — matriz consolidada de opcodes e prefixos

**Estado verificado:** 28/12/2026
**Main:** `ae779ea8ec6c8901e5409eacbad95a29c9a7fa9d` (PR #2200 MERGED; CI PR run `52375570342` SUCCESS no HEAD `afbfd2ed2233c221cd65ca72013a8158e752d390`; CI pós-merge `52376311951` SUCCESS no SHA `2b718d1291eda38d10a45f7ddcce94108a75cc7b`).
**Inventário:** 7 espaços × 256 bytes = 1.792 encodings.

A fonte tabular de opcodes é Z80_OPCODE_MATRIX_20261225.tsv; cadeias e exceções estão em Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv. opcode_matrix_inventory.rs valida unicidade, contagens, metadados e rastreabilidade.

## Estado por espaço

| Espaço | IMPLEMENTED | Parcial / ausente | Não implementado |
|---|---:|---:|---|
| BASE | 253 | 2 partial-prefix (DD, FD); 1 expected unsupported (ED) | — |
| CB | 256 | 0 | 0 |
| ED | 78 | 0 | 178 undefined/reserved EXPECTED_UNSUPPORTED |
| DD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) | — |
| FD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) | — |
| DDCB | 256 | 0 | 0 |
| FDCB | 256 | 0 | 0 |

DD/FD incluem fallbacks BASE; contagens de encoding não são contagens de operações semânticas distintas. IMPLEMENTED não significa cobertura diferencial completa. DDCB/FDCB têm 256 encodings implementados cada e 512 workload probes PASS pela PR #2200: modelo de referência test-only, validação de flags/registradores/WZ/R/PC, bus reads/writes, 20/23 T-states, WAIT, snapshot/restore e prefix replacement. Isso valida a política de software V2, não silício físico.

## ED — estado de conformance

78 encodings implementados e validados por probe; 178 undefined/reserved explicitamente EXPECTED_UNSUPPORTED. PR #2155 MERGED/VALIDATED. O teste percorre o complemento exato, exige UnsupportedOpcode persistente, 8T, PC/R esperados e ausência de efeitos de memória/I/O. ED70/ED71, aliases e flags/WZ/Q derivados da V1 permanecem OBSERVATION, não FACT físico.

## Prefixos

A matriz de sequências contém 92 linhas; as 92 estão VALIDATED e o inventário exige zero PENDING. A coluna v2_status representa classificação de implementação; validation_status separa VALIDATED de PENDING. PR #2157 MERGED integrou as 12 regressões compostas: prefixos repetidos com operandos, fallback DD/FD→ED, EX DE,HL com prefixo ignorado, HALT prefixado e fallback NOP. CI pós-merge #52134070611 SUCCESS.

## Limites

ZiLOG UM008011-0816 é autoridade para instruções documentadas. V1 fornece rastreabilidade comportamental; arquitetura V1 não é importada, compilada nem dependência. E7 é CLOSED somente para SMS1_NTSC_JAPAN. E8 harness está MERGED, mas ZEXDOC/ZEXALL continuam NOT RUN até ROMs locais v0.21 com SHA-1 confirmado. A matriz não declara Z80 integralmente validado, runtime SMS, gameplay ou compatibilidade comercial. E8/ZEXDOC/ZEXALL permanecem NOT RUN até ROMs locais autorizadas e SHA-1 confirmado.
