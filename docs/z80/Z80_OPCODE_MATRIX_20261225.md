# Z80 V2 — matriz consolidada de opcodes

**Estado verificado:** 27/12/2026
**Main:** `5aef182489e864d27f76adc52d8a214417870a7b`
**Inventário:** 7 espaços × 256 bytes = 1.792 encodings.

A fonte tabular é [`Z80_OPCODE_MATRIX_20261225.tsv`](Z80_OPCODE_MATRIX_20261225.tsv); cadeias e exceções de prefixo estão em [`Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv`](Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv). O teste `crates/z80-core/tests/opcode_matrix_inventory.rs` valida unicidade, contagens e metadados da matriz.

## Estado por espaço

| Espaço | IMPLEMENTED | Parcial / ausente | Não implementado |
|---|---:|---:|---:|
| BASE | 252 | 2 partial-prefix + 2 missing-prefix | — |
| CB | 256 | 0 | 0 |
| ED | 78 | 0 | 178 undefined/reserved — EXPECTED_UNSUPPORTED |
| DD | 252 | 3 partial-prefix + 1 missing | — |
| FD | 252 | 3 partial-prefix + 1 missing | — |
| DDCB | 256 | 0 | 0 |
| FDCB | 256 | 0 | 0 |

**Atenção:** DD/FD incluem encodings que fazem fallback para BASE; os totais não representam novas operações semânticas independentes. IMPLEMENTED no inventário não significa que cada encoding tenha teste diferencial individual nem compatibilidade de gameplay.

## ED — interpretação correta

- **78 implementados:** todos os encodings listados no TSV foram observados como concluídos pelo probe e possuem referências de teste associadas.
- **178 undefined/reserved:** a matriz agora usa `EXPECTED_UNSUPPORTED`; o teste `ed_reserved_opcodes_fail_closed_without_device_side_effects` percorre o complemento exato e exige `UnsupportedOpcode`, sem efeitos de memória/I/O, sem fronteira de instrução e com a falha latched.
- O probe de 256 bytes exige o conjunto positivo exato de 78, o complemento de 178 e `ed_other` vazio. Isso fecha a classificação ED; não implementa semântica não documentada.
- ED70/ED71, aliases NEG/RETN/RETI/IM, e flags/WZ/Q derivados da V1 são OBSERVATION de compatibilidade, não FACT de silício.

## Cadeias de prefixo

A matriz de sequências possui 92 casos classificados como IMPLEMENTED. Doze ainda têm regressão direta combinada marcada PENDING: prefixos repetidos com operandos, fallback DD/FD→ED, EX DE,HL com prefixo ignorado, HALT prefixado e fallback NOP após prefixos repetidos. IMPLEMENTED aqui descreve a rota/classificação; não elimina a pendência de teste composto.

## Evidência e limites

- ZiLOG UM008011-0816 é a fonte para instruções e temporização documentadas.
- V1 fornece vetores e rastreabilidade comportamental; sua arquitetura não é importada, compilada ou usada como dependência.
- WZ/MEMPTR, Q/previous-Q e bits não documentados permanecem UNKNOWN fora das famílias explicitamente fechadas em E7 para `SMS1_NTSC_JAPAN`.
- DDCB/FDCB têm 256 encodings classificados como IMPLEMENTED; probes diferenciais adicionais continuam identificados separadamente na coluna de status.
- A matriz não declara Z80 completo, E8 aprovado, runtime SMS funcional ou compatibilidade comercial.

## Manutenção

Cada lote deve atualizar TSV, prefix matrix quando aplicável, teste de inventário, rastreabilidade e este resumo na mesma PR. Manter estados IMPLEMENTED, VALIDATED, MERGED, PENDING e BLOCKED distintos.
