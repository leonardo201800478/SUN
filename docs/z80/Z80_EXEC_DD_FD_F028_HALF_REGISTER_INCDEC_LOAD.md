# Z80 F-028 — INC/DEC e LD imediato de IXH/IXL/IYH/IYL

**Status:** IMPLEMENTED; VALIDATED=PASS no HEAD `adf014c2f4be8b855bab366d3ffbbdc8b716d5da` (CI #16921; R4 #678); MERGED=PENDING. Esta PR é encadeada sobre Z80-10A/E4E (#2132).

## Escopo

- 8 encodings INC/DEC: DD 24/25/2C/2D e FD 24/25/2C/2D.
- 4 encodings LD imediato: DD 26/2E e FD 26/2E.
- DD seleciona IXH/IXL; FD seleciona IYH/IYL.
- INC/DEC preserva carry conforme o contrato ALU8; LD imediato preserva F.
- Total: 12 encodings, sem acesso de memória para INC/DEC e uma leitura de operando para LD imediato.

## Temporalidade e snapshots

- INC/DEC: dois M1 nominais, 8T/2 M-cycles; resultado confirmado no fechamento do M1 terminal.
- LD imediato: dois M1 mais um ciclo de leitura de memória, 11T/3 M-cycles nominais.
- WAIT externo permanece contabilizado no ledger; CHRONOS segue como autoridade temporal.
- Novo estado `LoadIndexHalfImmediate` é serializável no snapshot CPU-local e validado durante restore; commit do byte ocorre após a amostragem do ciclo de leitura.
- Schema CPU-local avança de v40 para v41; snapshots v1–v40 são rejeitados (sem migração implícita).
- Prefixos DD/FD repetidos ou alternados selecionam o último prefixo.

## Testes

- `dd_fd_indexed_half_register_f028_inc_dec_covers_all_8_encodings`
- `dd_fd_indexed_half_register_f028_immediate_load_covers_all_4_encodings_with_wait_and_restore`
- `dd_fd_indexed_half_register_f028_repeated_prefixes_use_last_index`
- Matriz executável, matriz de sequências repetidas e inventário atualizados na mesma PR.

## Evidência e limites

A substituição de IXH/IXL/IYH/IYL é OBSERVATION de compatibilidade de software, apoiada na referência V1 e no manual ZiLOG; não constitui medição de silício. Exceções H/L em instruções com memória indexada permanecem no caminho E4A. E7 permanece OPEN; E8/ZEXDOC/ZEXALL seguem BLOCKED.
