# Z80 E4D — DD/FD register-only LD com IXH/IXL/IYH/IYL

**Status:** IMPLEMENTED no branch `feat/z80-indexed-half-registers-e4d-e4e-20261226`; CI PENDING; MERGED=PENDING.

## Escopo desta entrega

- 24 formas register-only `LD r,r'` por prefixo DD e FD, total de 48 encodings.
- Campos de registrador 4/5 selecionam IXH/IXL sob DD e IYH/IYL sob FD.
- Os demais campos válidos selecionam B/C/D/E/A.
- HALT (76) não pertence à matriz.
- Formas com campo 6 (memória) não pertencem a este executor; permanecem nos caminhos próprios, especialmente E4A para `(IX/IY+d)`.

## Execução V2

- O prefixo e o opcode terminal são dois M1 independentes, cada um com 4 T-states; total nominal de 8T/2 M-cycles.
- A transferência é executada no fechamento do M1 terminal. Não há leitura/escrita de memória nem T-state interno adicional.
- Prefixos DD/FD repetidos ou alternados mantêm a seleção do último prefixo.
- WAIT externo continua pertencendo ao M1 e é contabilizado pelo ledger/barramento; a CPU não cria relógio local.
- O estado de prefixo e a fronteira de instrução usam os snapshots M1/PrefixedInstructionBoundary existentes; não há novo schema nem migração.

## Semântica e limites de evidência

- As 48 formas preservam F e o HL convencional; apenas o byte IXH/IXL ou IYH/IYL selecionado é alterado quando destino.
- O outro byte do par IX/IY é preservado.
- A classificação de substituição DD/FD e as exceções H/L são coerentes com a matriz e com a referência V1. Isso é OBSERVATION de compatibilidade de software; não constitui prova de comportamento físico de silício.
- As exceções indexadas de memória DD/FD 66, 6E, 74 e 75 continuam usando H/L convencionais no caminho E4A. Não as redirecionar para IXH/IXL ou IYH/IYL.
- Não altera flags, Q/WZ, contratos de barramento ou autoridade temporal CHRONOS.

## Testes discriminantes

- `dd_fd_indexed_half_register_ld_e4d_covers_all_48_register_only_encodings`: percorre as 24 formas por DD/FD, verificando destino/fonte, preservação do outro índice, HL convencional, F, PC/R, fronteira e restore.
- `dd_fd_indexed_half_register_ld_e4d_waits_and_last_prefix_wins`: WAIT em prefixos repetidos/alternados, seleção do último índice e snapshot/restore.
- A matriz de opcodes registra 48 linhas como implemented; o teste de inventário valida 230 encodings implementados por espaço DD/FD neste HEAD candidato.

## Trabalho restante da família IXH/IXL/IYH/IYL

O inventário de 92 encodings permanece maior que este lote:
- E4D register-only LD: 48 encodings — este lote.
- F-028 INC/DEC e LD imediato das metades indexadas: 12 encodings — pendente de port V2.
- E4E ALU A,IXH/IXL/IYH/IYL: 32 encodings — pendente de port V2.

Não marcar a família completa até os três grupos estarem integrados e validados. E7 permanece aberto; E8/ZEXDOC/ZEXALL permanece bloqueado até o fechamento E7.
