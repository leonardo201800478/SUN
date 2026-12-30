# sun-z80-core — núcleo Z80 V2

O crate implementa o sequenciador retomável da CPU Z80. CHRONOS concede T-states; o core emite ações tipadas de M1, leitura/escrita de memória, I/O, WAIT e acknowledge. O core não avança tempo global nem acessa dispositivos diretamente.

## Organização

- architectural_state.rs: estado arquitetural, latches de interrupção, reset policy e versão de snapshot.
- alu8.rs: operações ALU de 8 bits e flags.
- base_decode.rs / cb_decode.rs / ed_decode.rs: classificadores e helpers de famílias.
- index_prefix.rs: classificadores DD/FD e operações IX/IY.
- base.rs / base_decode.rs: dispatch especializado e classificadores puros BASE, incluindo ALU, transferências entre registradores, loads imediatos, preparação de aritmética de pares e transferências indiretas do acumulador via BC/DE; o sequenciador retém transações, T-states internos e fronteiras temporais.
- execute/cb.rs: dispatch estático da família CB após o SAMPLE autorizado do segundo M1; operações de registrador são CPU-local e operações em (HL) criam continuação tipada de memória.
- execute/mod.rs: módulos especializados do caminho de execução.
- lib.rs: sequenciador, estados suspensos, transações, WAIT, snapshots e integração dos decoders.

## Cobertura — estado da implementação nesta revisão

| Espaço | Implemented | Parcial / ausente |
|---|---:|---|
| BASE | 254 | 2 partial-prefix (DD, FD) |
| CB | 256 | — |
| ED | 256 | — (78 documentados/aliases + 178 reservados executados como NOP de 8 T-states) |
| DD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) |
| FD | 253 | 3 partial-prefix (repeated DD/FD and ignored ED) |
| DDCB | 256 | 256 workload probes PASS |
| FDCB | 256 | 256 workload probes PASS |

A matriz de opcodes possui 1.792 linhas (256 por espaço). Os 178 encodings ED reservados são identificados separadamente dos 78 documentados/aliases: o comportamento implementado nesta revisão é NOP de 8 T-states (dois M1), sem alterações de registradores/flags, memória ou I/O. A classificação de implementação e o resultado de probe não transformam esses bytes em instruções documentadas pela ZiLOG.

BASE registra 254 encodings concluídos e dois prefixos parciais (DD/FD); o byte ED é prefixo e não uma instrução BASE ordinária. DD/FD possuem 253 encodings implementados cada, com repetição de prefixos e fallback ED explicitamente classificados. DDCB/FDCB possuem 512 probes PASS: modelo de referência test-only independente dos helpers de produção, estado/flags/WZ/R/PC, leituras/escritas, timing, WAIT, snapshot/restore, replay e prefix replacement. Isso valida a política de software V2, não o silício físico.

## Caminho direto sem WAIT

A otimização implementa caminhos diretos para M1 opcode fetch, memory read e memory write ininterruptos sem WAIT. Os caminhos preservam chave/geração da transação, observação WAIT, SAMPLE/COMMIT, receipt e snapshot terminal. O caminho retomável existente continua responsável por operações com WAIT e demais ciclos que exigem suspensão/continuação.

CHRONOS continua concedendo o tempo virtual e mantendo a coordenação serial. O caminho direto elimina transições intermediárias de estado em ciclos elegíveis; não elimina T-states, não cria um executor temporal paralelo e não autoriza o Z80 a avançar o tempo global.

## Execução direta BASE — escopo

O dispatcher BASE especializado seleciona um subconjunto de instruções em fronteiras já existentes do M1. Operações que exigem barramento, leitura/escrita, I/O ou T-states internos continuam vinculadas às continuações e transações do sequenciador. A otimização de dispatch rejeita rapidamente opcodes fora do subconjunto direto e mantém o caminho estabelecido para os demais.

Não interpretar benchmarks de fixture sintético CPU/bus como FPS de gameplay, compatibilidade geral de ROM ou prova de timing físico.

## Prefixos combinados

A matriz de sequências prefixadas possui 92 sequências VALIDATED no baseline documental anterior. IMPLEMENTED permanece distinto de VALIDATED e MERGED; qualquer nova alegação de cobertura deve apontar para os testes e o SHA efetivamente executados.

## E8 — harness externo

Os testes ignored ZEXDOC/ZEXALL v0.21, SHA-1 e 79 grupos CRC permanecem CPU-only. Execução com ROMs locais externas depende das condições operacionais de teste; não constitui validação do runtime SMS.

## Contratos e limites

ZiLOG UM008011-0816 é a autoridade para instruções documentadas e timing. V1 é referência comportamental apenas; sua arquitetura não é importada nem compilada. E7 CLOSED somente para `SMS1_NTSC_JAPAN`. IM0/IM1/IM2 existem no core genérico; SMS1 permanece IM1-only. WAIT, sample/commit, owner/generation, snapshot e replay pertencem ao backend. Sem JIT, timing hacks ou ciclos controlados pela GUI.
