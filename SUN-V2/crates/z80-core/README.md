# SUN V2 — Z80 Core

Primeira fatia executável: fetch M1, NOP e leitura imediata de memória para LD A,n, como participante temporal conduzido externamente.

## Ownership temporal

O crate não possui relógio, scheduler, agenda, domínio de clock nem API para avançar o tempo comum. O coordenador CHRONOS concede um T-state local por chamada a `complete_m1_tstate` ou `complete_memory_read_tstate`. A CPU expõe sua próxima obrigação por `next_action` e só progride após a concessão externa.

O adaptador de barramento mantém a identidade `transaction_id` de cada operação. WAIT é fornecido somente nos pontos indicados por `wait_sample`; opcode e dado de memória são amostrados somente nos respectivos pontos T3. A CPU valida identidade e fase antes de aceitar a amostra. O crate não interpreta WAIT de fixture como sinal físico. O coordenador deve consultar `next_action` antes de cada grant. Se uma chamada de conclusão retornar erro depois de um grant, o erro é terminal para aquela execução: o intervalo comum já avançou e não pode ser concedido novamente.

## Escopo implementado

- Fetch M1 T1/T2/Tw/T3/T4, refresh I:R' e incremento de R.
- Opcode amostrado no ponto T3.
- NOP (0x00).
- LD A,n (0x3E), com ciclo separado de leitura de memória T1/T2/Tw/T3 e amostragem do imediato em T3.
- Identidade estável por transação (IDs M1/operando reservados antes do primeiro grant), WAIT suspensível e snapshot/restore da continuação M1/leitura.
- Fronteira de instrução explícita após execução.

## Limitações

- Não implementa escrita de memória, I/O, ciclos internos, demais opcodes, HALT, IRQ/NMI ou barramento SMS completo.
- A fronteira T3 de leitura padrão não-M1 está classificada como INFERENCE no R1; ainda não declara compatibilidade de perfil SMS.
- Não possui coordenador CHRONOS nem agenda; recebe concessões do coordenador futuro.
- Não declara compatibilidade geral Z80/SMS, precisão elétrica, performance ou frame pacing.

Este é um corte incremental da primeira fatia vertical, não uma CPU completa.

## Contrato do adaptador

O próximo limite de integração está definido em [Z80_BUS_ADAPTER_CONTRACT.md](../../docs/z80/Z80_BUS_ADAPTER_CONTRACT.md). A API atual que injeta WAIT/dados diretamente em Z80TStateInput é apenas harness da fatia; antes do barramento de produção, o ledger pendente, origem de WAIT, amostragem e commits devem pertencer ao adaptador/barramento.

## Bus transaction ledger

O crate primitivo `sun-bus-core` está em `../bus-core`. Ele ainda não está ligado ao Z80: o harness M1/LD A,n continua recebendo WAIT e dados diretamente. A integração deve transferir o ledger de transação, a origem WAIT e os marcadores de sample/commit para o adaptador sem dar ao barramento autoridade temporal.
