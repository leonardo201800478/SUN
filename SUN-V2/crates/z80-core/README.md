# SUN V2 — Z80 Core

Primeira fatia executável: fetch M1, NOP e leitura imediata de memória para LD A,n, como participante temporal conduzido externamente.

## Ownership temporal

O crate não possui relógio, scheduler, agenda, domínio de clock nem API para avançar o tempo comum. O coordenador CHRONOS concede um T-state local por chamada a `complete_m1_tstate` ou `complete_memory_read_tstate`. A CPU expõe sua próxima obrigação por `next_action` e só progride após a concessão externa.

A CPU retém a identidade lógica da operação (`transaction_id`) e a fase da microsequência. A chave completa de barramento é `TransactionKey { owner, id, generation }`, obtida por `transaction_key(id)`. O ledger e o adaptador do barramento permanecem fora do estado da CPU.

## Integração com sun-bus-core

`Z80TStateInput` não aceita mais um booleano WAIT nem um byte cru. Ele consome:

- `WaitObservation`: token imutável emitido por `PendingBusTransaction::record_wait_sample`, com chave, sequência, origem (External/Fixture) e fronteira (T2/Tw falling).
- `BusSample`: token imutável emitido por `PendingBusTransaction::sample`, com chave, marker, fronteira e valor capturado.
- `CommitReceipt`: token imutável emitido por `commit_with` após o efeito do dispositivo ser aplicado no marco declarado; retry idempotente devolve o mesmo receipt sem reaplicar o efeito.

Os campos dos tokens são privados; o consumidor usa getters. O Z80 valida owner/ID/generation, marker e fronteira esperada antes de alterar o estado arquitetural. TW automático não pode ser enviado como WAIT externo. A CPU não mantém contador de WAIT: sequência, origem e histórico de amostras pertencem ao ledger do barramento e são preservados no snapshot desse ledger. Para escrita, o ledger aplica o efeito exactly-once em WR deactivation e emite `CommitReceipt`; a CPU só encerra o M-cycle ao consumir esse receipt.

O harness dos testes cria um `PendingBusTransaction`, registra a observação/amostra no ledger e só então entrega o token à CPU. O Z80 não constrói nem possui o ledger. O chamador do runtime deverá manter o ledger por transação e compor seu snapshot com o snapshot da CPU.

## Escopo implementado

- Fetch M1 T1/T2/Tw/T3/T4, refresh I:R' e incremento de R.
- Opcode amostrado no ponto T3 por token de barramento.
- NOP (0x00).
- LD A,n (0x3E), com ciclo separado de leitura de memória T1/T2/Tw/T3 e amostragem do imediato em T3.
- IDs M1/operando reservados antes do primeiro grant; WAIT suspensível; snapshot/restore da continuação CPU.
- Fronteira de instrução explícita após execução.

## Limitações

- Implementa somente o ciclo de escrita necessário a LD (HL),A; não implementa outros writes, I/O, ciclos internos, demais opcodes, HALT, IRQ/NMI ou barramento SMS completo.
- A fronteira T3 de leitura padrão não-M1 está classificada como INFERENCE no R1; ainda não declara compatibilidade de perfil SMS.
- Não possui coordenador CHRONOS nem agenda; recebe concessões do coordenador futuro.
- Ainda não existe adaptador integrado que crie/gerencie os ledgers, faça decode de endereço e componha snapshots CPU+barramento.
- Não declara compatibilidade geral Z80/SMS, precisão elétrica, performance ou frame pacing.

Este é um corte incremental da primeira fatia vertical, não uma CPU completa.

## Contrato do adaptador

O contrato de ownership, WAIT, amostragem, commit e snapshot está em [Z80_BUS_ADAPTER_CONTRACT.md](../../docs/z80/Z80_BUS_ADAPTER_CONTRACT.md). O próximo incremento é implementar o adaptador runtime que mantém os ledgers fora do Z80, faz decode de endereço e compõe snapshots CPU+barramento.