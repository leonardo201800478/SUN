# Z80 E4E — ALU com IXH/IXL/IYH/IYL

**Status:** IMPLEMENTED na branch nova `feat/z80-e4e-indexed-half-alu-20261226`; validação CI pendente.

## Escopo

- 16 operações ALU sob DD e 16 sob FD: ADD, ADC, SUB, SBC, AND, XOR, OR e CP, cada uma com metade alta/baixa do índice.
- DD seleciona IXH/IXL; FD seleciona IYH/IYL, respeitando o último prefixo.
- Operando fonte é lido do byte indexado; A e F seguem o contrato ALU8 comum.
- Total: 32 encodings. Nenhuma leitura/escrita de memória ou T-state interno adicional.

## Temporalidade e snapshots

- Cada instrução consome dois M1 nominais: prefixo e opcode terminal, 8T/2 M-cycles.
- WAIT é contabilizado pelo M1/ledger; a CPU não avança CHRONOS por conta própria.
- A fronteira prefixed existente é aceita pelo restore para os opcodes E4E.
- Prefixos repetidos/alternados usam o último DD/FD; snapshot/restore é testado.

## Semântica e evidência

- O cálculo usa `apply_accumulator`, compartilhado com a família ALU8 BASE.
- CP não altera A; todas as operações atualizam F conforme o contrato ALU8 existente.
- A substituição DD/FD é OBSERVATION de compatibilidade de software referenciada na V1 e no manual ZiLOG; não é prova de comportamento físico de silício.
- H/L em instruções com operandos de memória indexada continuam no caminho E4A e não são reinterpretados como IXH/IXL.

## Testes

- `dd_fd_indexed_half_register_alu_e4e_covers_all_32_encodings`: percorre os 32 encodings e verifica resultado, flags, preservação de IX/IY, PC/R, fronteira e restore.
- `dd_fd_indexed_half_register_alu_e4e_waits_and_last_prefix_wins`: WAIT em prefixos alternados, último prefixo, snapshot/restore.
- Inventário TSV e matriz de sequências repetidas atualizados na mesma PR.
