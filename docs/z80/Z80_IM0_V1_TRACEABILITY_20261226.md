# Z80-07E — rastreabilidade direta V1 → V2 (IM0)

**Escopo:** fechar a continuação do opcode injetado em IM0 usando a implementação V1 do SUN como referência direta de comportamento, sem importar sua arquitetura ou criar dependência de runtime.\n\n**Estado:** IMPLEMENTED + VALIDATED no HEAD `76dcd632b860431be6701fccc9305407c0fde82a`; MERGED permanece PENDING.

## Fontes V1 consultadas

| Fonte | Blob SHA | Uso |
|---|---|---|
| `legacy/v1/source/native/sms_core/src/cpu.rs` | `4653c96007c207f1c194f45f7cedf45f64ada008` | Testes semânticos de IM0/IM1/IM2 e instrução CALL cujo opcode vem do dispositivo e operandos vêm da memória em PC. |
| `legacy/v1/source/native/z80_cpu/src/sequencer.rs` | `59734821b9bf32cbf22cc2ba55a77f756e7bde04` | Decoder reutilizável `decode_opcode_fetch(opcode, waits, advance_pc, increment_refresh)`, transições de prefixo, continuação retomável e operand fetches. |
| `legacy/v1/source/native/z80_cpu/src/prefix.rs` | `177a52e55ed3d22ef34d6325222372240fffe960` | Resolução de prefixos DD/FD, CB/ED, prefixos repetidos e seleção do último índice. |
| `legacy/v1/source/native/z80_cpu/src/cpu.rs` | `53b14327aaa84fa4f32289aa1cc373755b98a1e0` | Testes de compatibilidade do core V1, incluindo RST injetado e modos de interrupção. |

## Correspondência V1 → V2

| Comportamento | Referência V1 | Implementação V2 |
|---|---|---|
| Opcode inicial vem do dispositivo | Byte amostrado no INTACK e entregue ao decoder sem fetch de memória | `complete_interrupt_acknowledge_tstate` captura o byte bruto; caminho IM0 cria a continuação M1 sintética e chama `complete_m1_t4(..., false)` |
| PC não avança pelo opcode injetado | `decode_opcode_fetch(..., advance_pc=false, ...)` | O endereço sintético da continuação é PC-1; PC permanece no primeiro byte posterior ao acknowledge |
| R incrementa pelo INTACK, não duas vezes | `decode_opcode_fetch(..., ..., increment_refresh=false)` | Refresh é atualizado no T4 do INTACK; o decoder recebe a continuação já contabilizada |
| Operand fetch subsequente | Decoder solicita leitura em PC e avança PC quando o byte é consumido | O mesmo decoder V2 gera M1/MemoryRead normais para os bytes posteriores |
| Prefixos CB/ED/DD/FD | `Z80PrefixState::transition` e `decode_opcode_fetch` | Decoder V2 existente e `classify_index_opcode`; sem decoder paralelo para IM0 |
| Prefixos repetidos/mistos | Última transição DD/FD seleciona IX/IY; ED substitui a seleção indexada | Exercitado pelos testes IM0 já existentes; FDCB passa a ter caso explícito nesta PR |
| WAIT e suspensão | Handshake V1 mantém requisição e estado retomável | WAIT do ledger V2, snapshots CPU-local e CHRONOS bridge permanecem donos do progresso |

## Divergência interna da V1 que não deve ser copiada cegamente

A V1 contém dois caminhos com granularidades diferentes: o core síncrono `sms_core::cpu` e o microsequenciador retomável `z80_cpu::sequencer`. O primeiro contém testes semânticos que esperam 13 T-states para IM0 com RST e 19 T-states para IM0 com CALL; o segundo representa um estágio `InterruptModeDispatchInternal` antes de chamar o decoder com `advance_pc=false` e `increment_refresh=false`.

**Classificação:** OBSERVATION de duas implementações de software V1. Essa diferença interna não é prova de um T-state físico adicional. O V2 preserva o ciclo INTACK próprio e usa o decoder comum; não se adiciona um T-state extra apenas por copiar a fase intermediária do microsequenciador V1. Qualquer alteração temporal deve ser sustentada pelo manual ZiLOG e por testes discriminantes, não por contagem isolada de uma implementação legada.

## Testes V2 desta fatia

- A função auxiliar `complete_im0_acknowledge` agora executa round-trip de snapshot também depois do T4 que publica `InterruptAcknowledgeComplete`; assim, todos os testes que a usam verificam a restauração do handoff IM0.
- Novo teste `im0_injected_fd_prefix_continues_through_memory_fetched_indexed_cb`: opcode FD injetado, CB/displacement/subopcode obtidos da memória em PC, operação FDCB sobre IY+d, WAIT/snapshot nos ciclos de leitura, write-back e verificação de PC/R/WZ.
- Os testes IM0 já presentes cobrem NOP, LD A,n, ED, CB, DD/FD, prefixos DD/FD repetidos/alternados, DD→ED, DDCB, RST, JP nn, WAIT e restauração em estados suspensos.
- Novo teste `im0_injected_jp_nn_partitioned_restore_matches_uninterrupted_execution` compara a execução contínua com a restauração em cada T-state do INTACK e dos operand fetches, incluindo WAIT no INTACK e no primeiro operando; snapshots e estado final devem ser idênticos.

## Limites

- A V1 é fonte direta de comportamento de software e vetores de comparação; não é prova isolada de silício.
- Nenhum módulo V1 é compilado, importado ou adicionado como dependência.
- SMS1 continua IM1-only. Esta entrega não concede capability IM0 ao VDP/SMS1 nem altera a autorização de dispositivo.
- Sequências ou opcodes não suportados pelo decoder V2 continuam fail-closed; não são promovidos a compatíveis por analogia.
- O código IM0 no SHA `76dcd632b860431be6701fccc9305407c0fde82a` passou SUN V2 CI run `52012811258` e R4 bus adversarial probes run `52012811257`; ambos SUCCESS. No HEAD posterior `05cd214d75a432df12c867cef9fba46a18f37ed7`, 210 testes unitários Z80 passaram, mas o teste de inventário da matriz detectou que o validador não reconhecia a nova sequência IM0. O validador foi corrigido em `crates/z80-core/tests/opcode_matrix_inventory.rs` para reconhecer explicitamente `IM0: FD CB d 00`; o HEAD com essa correção ainda precisa de CI PASS. Format/Clippy seletivos e release build ficaram SKIPPED, não PASS.
