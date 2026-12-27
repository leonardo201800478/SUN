# sun-z80-core — núcleo Z80 V2

O crate implementa o sequenciador retomável da CPU Z80. CHRONOS concede T-states; o core emite ações tipadas de M1, leitura/escrita de memória, I/O, WAIT e acknowledge. O core não avança tempo global nem acessa dispositivos diretamente.

## Organização

- architectural_state.rs: estado arquitetural, latches de interrupção, reset policy e versão de snapshot.
- alu8.rs: operações ALU de 8 bits e flags.
- base_decode.rs / cb_decode.rs / ed_decode.rs: classificadores e helpers de famílias.
- index_prefix.rs: classificadores DD/FD e operações IX/IY.
- lib.rs: sequenciador, estados suspensos, transações, WAIT, snapshots e integração dos decoders.

## Cobertura — 27/12/2026

| Espaço | Implemented | Parcial / ausente |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | — |
| ED | 78 | 178 undefined/reserved fail-closed |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | 256 workload probes PENDING |
| FDCB | 256 | 256 workload probes PENDING |

A matriz de opcodes possui 1.792 linhas (256 por espaço). ED: PR #2155 MERGED/VALIDATED; conjunto positivo 78, complemento 178 EXPECTED_UNSUPPORTED e `ed_other` vazio. Não inferir semântica para encodings reservados.

BASE registra 253 probes PASS e 3 FAIL correspondentes aos bytes prefix DD/ED/FD, conforme o inventário; não são três instruções BASE ordinárias falhando. DDCB/FDCB estão implementados, mas as 512 probes de workload continuam PENDING.

## Prefixos combinados

A matriz possui **92/92 sequências VALIDATED**. O inventário `opcode_matrix_inventory.rs` exige exatamente 92 sequências e zero PENDING. PR #2157 MERGED; CI pós-merge #52134070611 SUCCESS. As 12 regressões compostas verificam T-states, M1/R, PC, estado arquitetural, HALT/fallback e snapshot/restore. IMPLEMENTED permanece separado de VALIDATED e MERGED.

## E8 — harness externo

PR #2156 MERGED: testes ignored ZEXDOC/ZEXALL v0.21 em Release, SHA-1 fixado, 79 grupos CRC e SCF/CCF. CPU-only; execução NOT RUN até ROMs locais externas verificadas. Não valida runtime SMS.

## Contratos e limites

ZiLOG UM008011-0816 é autoridade para instruções documentadas e timing. V1 é referência comportamental apenas; sua arquitetura não é importada nem compilada. E7 CLOSED somente para `SMS1_NTSC_JAPAN`. IM0/IM1/IM2 existem no core genérico; SMS1 permanece IM1-only. WAIT, sample/commit, owner/generation, snapshot e replay pertencem ao backend. Sem JIT, timing hacks ou ciclos controlados pela GUI.
