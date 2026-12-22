# Z80 EXEC BASE — JP nn

**Status:** implementado em PR #1836; integração condicionada à revisão e aos gates no HEAD final.

## Escopo

Implementa somente o salto absoluto incondicional não prefixado:

- Opcode: `C3`.
- Bytes: `C3 low high`; o endereço é little-endian.
- Operação: `PC ← nn`.
- Flags: nenhuma é afetada.

Não implementa `JP cc,nn`, `JP (HL)`, `JR`, `DJNZ`, CALL/RET ou stack.

## Evidência e classificação

**FACT — ZiLOG Z80 CPU User Manual UM008011-0816, seção “JP nn”, p. 262:**

- Opcode C3 e dois bytes de endereço; o byte baixo vem primeiro.
- PC recebe o endereço de 16 bits.
- 3 M-cycles e 10 T-states, distribuídos como `(4,3,3)`.
- Nenhum condition bit é afetado.

Referência primária: https://www.zilog.com/docs/z80/um0080.pdf

**INFERENCE — execução no modelo:** M1 de 4T seguido por duas leituras de memória de 3T (T1/T2/T3), com o primeiro byte capturado antes de iniciar a segunda transação. O contrato de sample T3/WAIT usa o caminho genérico de leitura já implementado. Não são inferidos níveis de pinos ou edges elétricas além desse contrato de software.

**UNKNOWN:** microtiming físico e pinos externos não descritos pela evidência usada; diferenças de revisão física.

## Integração temporal e snapshot

- CHRONOS concede cada T-state; o Z80 não avança o relógio por conta própria.
- M1 e cada byte de operando usam IDs de transação distintos e monotônicos.
- WAIT pode suspender cada leitura de operando; snapshot/restore preserva a fase e o byte baixo já capturado.
- O segundo byte completa a palavra little-endian e atualiza PC somente no sample T3 da leitura alta.
- Fetch de operandos usa wrapping de 16 bits em FFFF→0000.
- Snapshot v7 registra a finalidade e a fase da leitura baixa/alta; versões v1–v6 são rejeitadas sem migração.

## Validação prevista

- Teste unitário de 10 T-states nominais, opcode C3, endereço little-endian, PC/R, flags inalteradas e snapshot/restore em fases T1/T2/T3 de ambas as leituras.
- WAIT externo em ambas as leituras, com restore durante Tw e continuação idêntica.
- Wraparound de fetch de operandos em 0xFFFF→0x0000.
- Teste integrado SMS/CHRONOS de 10 ticks, duas transações de leitura distintas, sem transação pendente no boundary.
- fmt, Clippy com `-D warnings`, testes workspace, Release Windows x64, change-impact, higiene documental, pacote R3 e R4 bus probes no SHA final.

## Fora de escopo

JP cc,nn; JP (HL); JR; DJNZ; CALL; RET; PUSH/POP; flags/conditions; DD/FD; interrupções; ROM/BIOS; runtime de gameplay. Esta fatia não fecha G1–G7 nem declara CPU completa ou runtime SMS executável.
