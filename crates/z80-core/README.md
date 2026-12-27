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
| DDCB | 256 | probes diferenciais adicionais pendentes |
| FDCB | 256 | probes diferenciais adicionais pendentes |

ED: PR #2155 MERGED/VALIDATED; conjunto positivo 78, complemento 178 EXPECTED_UNSUPPORTED e ed_other vazio. Não inferir semântica para encodings reservados.

A matriz de prefixos possui 92 sequências. PR #2157 adiciona as 12 regressões combinadas T-state a T-state; as 92 sequências estão VALIDATED no CI #52132931593; merge pendente. A classificação IMPLEMENTED permanece separada da validação de sequência.

## E8 — harness externo

PR #2156 MERGED: testes ignored ZEXDOC/ZEXALL v0.21 em Release, SHA-1 fixado, 79 grupos CRC e SCF/CCF. CPU-only; execução NOT RUN até ROMs locais externas verificadas. Não valida runtime SMS.

## Contratos e limites

ZiLOG UM008011-0816 é autoridade para instruções documentadas e timing. V1 é referência comportamental apenas; sua arquitetura não é importada nem compilada. E7 CLOSED somente para SMS1_NTSC_JAPAN. IM0/IM1/IM2 existem no core genérico; SMS1 permanece IM1-only. WAIT, sample/commit, owner/generation, snapshot e replay pertencem ao backend. Sem JIT, timing hacks ou ciclos controlados pela GUI.
