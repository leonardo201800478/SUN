# Z80-07E — rastreabilidade direta V1 → V2 (IM0)

**Estado:** IMPLEMENTED, VALIDATED e MERGED (PR #2139; continuidade integrada na sequência de interrupções).  
**Perfil SMS1:** permanece IM1-only; a implementação IM0 do core genérico não concede capability ao dispositivo SMS1.

## Correspondência V1 → V2

| Comportamento | Referência V1 | Implementação V2 |
|---|---|---|
| Opcode inicial vem do dispositivo | Byte de INTACK entregue ao decoder sem fetch de memória | INTACK captura o byte bruto e inicia continuação M1 sintética |
| PC não avança pelo opcode injetado | `advance_pc=false` | Endereço sintético PC-1; PC permanece no primeiro byte após acknowledge |
| R incrementa pelo INTACK | Decoder não incrementa refresh novamente | Refresh atualizado no T4 do INTACK |
| Operand fetch subsequente | Decoder busca bytes posteriores em PC | Decoder V2 solicita M1/MemoryRead normais |
| Prefixos CB/ED/DD/FD | Sequenciador V1 | Decoder V2 comum e classificadores DD/FD |
| Prefixos repetidos/mistos | Último DD/FD seleciona IX/IY | Coberto por testes IM0 de continuação |
| WAIT/suspensão | Handshake retomável V1 | Ledger V2, snapshots CPU-local e bridge CHRONOS |

## Limites de evidência

- V1 é referência comportamental e fonte de vetores, não prova isolada de silício.
- Nenhum módulo V1 é compilado, importado ou adicionado como dependência.
- Divergências entre os caminhos síncrono e microsequenciado da V1 são OBSERVATION de software; não justificam T-state adicional sem evidência ZiLOG.
- SMS1 continua IM1-only por contrato de software/dispositivo. O core genérico suportar IM0 não altera essa autorização.
- Prefixos/opcodes não suportados continuam fail-closed.

## Testes discriminantes integrados

- Opcode injetado e operandos posteriores buscados em PC.
- NOP, LD A,n, ED, CB, DD/FD, prefixos repetidos/alternados e DD→ED.
- RST, JP nn, DDCB/FDCB, WAIT e restore em estados suspensos.
- Execução contínua versus particionada/restaurada em cada T-state coberto.
- O caso `im0_injected_fd_prefix_continues_through_memory_fetched_indexed_cb` valida FD injetado, CB/displacement/subopcode da memória, IY+d e write-back.

A matriz de opcodes não ganha encodings adicionais por IM0: o opcode injetado é uma forma de entrada no decoder, não uma nova instrução.
