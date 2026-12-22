# Z80 EXEC BASE — ADD HL,ss

**Status:** MERGED na PR #1834 por Squash. HEAD revisado e validado: `832fec02d7caea40c781fc1fcc75868410e55cea`.

## Escopo

Implementa somente os quatro opcodes não prefixados:

| Opcode | Operando ss |
|---|---|
| 09 | BC |
| 19 | DE |
| 29 | HL |
| 39 | SP |

Operação: `HL ← HL + ss`, com resultado de 16 bits e wraparound. O destino é sempre HL; quando ss=HL, os dois operandos são capturados antes da continuação interna.

## Evidência e classificação

**FACT — ZiLOG Z80 Family CPU User Manual UM008001-1000, seção “ADD HL, ss”, pp. 179–180:**

- Encoding: `00ss1001`; ss seleciona BC, DE, HL ou SP.
- 3 M-cycles e 11 T-states, distribuídos como `(4,4,3)`.
- S e Z não são afetadas.
- H é set/reset pelo carry out do bit 11.
- P/V não é afetada.
- N é resetado.
- C é set/reset pelo carry out do bit 15.

Referência primária: https://www.zilog.com/docs/z80/z80cpu_um.pdf

**INFERENCE — decomposição executável:** o modelo preserva o M1 existente de 4T e agenda sete obrigações CPU-locais, T5–T11, para completar os 11 T-states documentados. Essas ações não publicam pinos, WAIT samples ou transações no bus adapter. A divisão em ações internas é uma representação do software; não afirma níveis de pinos, edges físicas, subfases elétricas ou o instante físico em que HL é escrito.

**UNKNOWN:**

- F3/F5 não são especificadas pela seção usada como evidência. O modelo preserva os bits armazenados deterministicamente; isso não é uma afirmação sobre silício.
- Pinos externos e edges durante os M-cycles internos não são modelados nem inferidos.
- Microtiming físico da escrita de HL e variações dependentes de revisão permanecem UNKNOWN.

## Flags

O novo F é calculado sem alterar S/Z/PV, com H e C derivados da soma e N resetado. Os bits F3/F5 são preservados verbatim como UNKNOWN. Nenhuma flag é calculada por overflow assinado de 16 bits; P/V não muda nesta instrução.

## Integração temporal e snapshot

- CHRONOS concede cada T-state; o Z80 não avança o relógio por conta própria.
- T5–T11 são ações CPU-local sem admissão, abertura, conclusão ou receipt de transação no bus adapter.
- A máquina SMS avança 11 ticks no total para a instrução sem leitura/escrita de memória ou I/O.
- Snapshot v6 inclui fase, opcode, par-fonte, HL original, valor-fonte capturado, resultado e F anterior/resultado. Restore valida esses valores contra o estado arquitetural e rejeita combinações inconsistentes.
- Snapshots v1–v5 são rejeitados; não existe migração implícita.
- WAIT continua aplicável ao M1 por meio do contrato existente; não é inventada amostragem WAIT para as obrigações CPU-locais.

## Validação realizada

- Matriz dos quatro opcodes e pares BC/DE/HL/SP.
- Half-carry no bit 11, carry no bit 15, wraparound e operandos ss=HL.
- Preservação de S/Z/PV/F3/F5 e reset de N.
- Snapshot/restore em cada fase T5–T11 e rejeição de snapshot adulterado.
- Teste integrado SMS/CHRONOS: 11 ticks, PC/R corretos, HL/F finais e nenhuma transação pendente/terminal no bus adapter durante T5–T11.
- SUN V2 CI [#50307100560](https://github.com/leonardo201800478/SUN/actions/runs/50307100560): fmt, Clippy `-D warnings`, testes workspace, Release Windows x64, change-impact, higiene documental, pacote R3 e quality aggregate = PASS no HEAD exato.
- R4 bus probes [#50307100585](https://github.com/leonardo201800478/SUN/actions/runs/50307100585): probes descartáveis, Clippy do harness, formatação e diff whitespace = PASS no HEAD exato.
- CI pós-merge [#50307590612](https://github.com/leonardo201800478/SUN/actions/runs/50307590612): SUCCESS no merge SHA `938ac7cb9e7ea673368953d8932d0a51d131b628`.
- Jobs condicionais SKIPPED não foram contados como PASS.

## Fora de escopo

ADC HL,ss; SBC HL,ss; ADD IX/IY,pp; semântica DD/FD; branches/calls/stack; interrupções; HALT/EI/DI; novos ciclos de memória/I/O; mapa de memória SMS; habilitação de operação em produção; runtime de gameplay; ROM/BIOS.

Esta fatia não fecha G1–G7, não declara Z80 completa e não altera o status de `BlockUnresolved`.
