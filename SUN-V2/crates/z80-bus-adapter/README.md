# SUN V2 — Z80 bus transaction adapter

Primeira camada de integração entre as intenções do `sun-z80-core` e o ledger de `sun-bus-core`.

## Responsabilidade

- Admite ações M1, leitura/escrita de memória e I/O read/write.
- Cria e mantém um único `PendingBusTransaction` por M-cycle; T-states repetidos reutilizam a mesma chave. O refresh T4 do M1 permanece sob a identidade do fetch, embora o endereço de refresh mude.
- Emite `WaitObservation`, `BusSample` e `CommitReceipt` por meio do ledger.
- Registra o TW automático obrigatório de I/O separadamente das amostras de WAIT externo/fixture.
- `IoRead` usa sample plan `IoReadT3Inference`; `IoWrite` exige `CommitPlan` `DeviceSpecific` fornecido pelo proprietário do periférico.
- Mantém WAIT externo/fixture separado de TW automático.
- Suporta complete/cancel e snapshot/restore do ledger pendente.
- Preserva `terminal_through`, um high-water mark de IDs monotônicos por owner/generation: depois de complete/cancel, nenhum ID já consumido pode ser admitido novamente. O marcador faz parte do snapshot/restore, impedindo que restore reabra uma identidade terminal.

## Fora do escopo

Este crate não é o barramento SMS completo. Não implementa mapa/decode de memória, cartridge, RAM, decode de portas SMS, dispositivos, clock, agenda, scheduler ou avanço CHRONOS. O chamador fornece o efeito do dispositivo em `commit_write`; a closure precisa ser atômica em caso de erro. O chamador também deve compor o snapshot do adapter com o snapshot da CPU e restaurar ambos no mesmo corte.

A camada não decide quando o CHRONOS concede tempo. Ela apenas preserva a identidade e os marcos causais de cada transação.

## Integração

O chamador obtém `Z80Action` via `Z80::next_action`, chama `admit_action` para obter a chave, registra WAIT/sample/commit nos pontos declarados e entrega os tokens ao Z80 por `Z80TStateInput`. Depois que a CPU consome o resultado e avança, o chamador chama `complete` para encerrar o ledger anterior. IDs terminais são rejeitados com `TransactionAlreadyTerminal`; a API do adapter não reabre nem reaplica a mesma identidade. IDs do Z80 devem permanecer monotônicos dentro da geração.

Esta é uma camada transacional candidata, não uma alegação de compatibilidade SMS ou de integração completa CHRONOS.


## I/O M-cycles

O contrato executável de `IN A,(n)` e `OUT (n),A` está em [Z80_IO_001.md](../../docs/z80/Z80_IO_001.md). A bridge registra o TW automático antes da amostra WAIT no TW; a escrita só pode ser comprometida no T3 grant boundary suportado nesta fatia. Isso não equivale a decode/integração do VDP SMS.