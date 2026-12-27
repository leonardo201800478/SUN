# Z80-07B — contrato de aceitação de interrupção mascarável INT

**Estado:** IMPLEMENTED, VALIDATED e MERGED pela PR #2138.  
**Limite de autorização:** core genérico suporta IM0/IM1/IM2; o perfil de software SMS1 permanece IM1-only.

## Separação de responsabilidades

1. O dispositivo mantém o nível externo INT.
2. A CPU amostra a condição de aceitação na fronteira de instrução.
3. A decisão aceita é persistida em `int_accept_pending`.
4. O ciclo INTACK consome a decisão; não é um fetch normal de opcode.
5. O serviço de interrupção executa a sequência correspondente ao modo autorizado.

## Regra de aceitação

INT é aceito em uma fronteira normal quando `int_level && iff1 && !ei_delay` e não há NMI pendente. NMI tem prioridade. A aceitação limpa IFF1/IFF2 e encerra HALT, mas não altera a propriedade da linha INT externa. A desasserção posterior da linha não cancela uma decisão já aceita.

- EI posterga aceitação até a instrução completa seguinte.
- DI limpa ambos IFFs e o atraso.
- HALT amostra INT no boundary do M1 repetido.
- A decisão aceita sobrevive a snapshot/restore e não aloca transaction ID antes do início do INTACK real.

## Integração posterior já concluída

- 07C INTACK: ciclo dedicado com M1+IORQ, WAIT e T4 refresh tail; não é OpcodeFetch, IoRead ou MemoryRead.
- 07D IM1/IM2: serviço genérico integrado; IM1 usa restart 0038h; IM2 executa push e leitura da tabela de vetores.
- 07E IM0: opcode injetado pelo dispositivo continua pelo decoder comum; operandos/prefixos posteriores são buscados normalmente.
- RESET V2 limpa estado de aceitação pendente segundo o contrato de reset.

## Perfil SMS1_NTSC_JAPAN

A autorização de software SMS1 continua IM1-only. A implementação genérica de IM0/IM2 não concede capability ao VDP nem a outro dispositivo. Efeitos de dispositivo no INTACK permanecem os definidos no contrato específico; não inferir da CPU.

## Snapshot e validação

O estado de linhas INT/NMI, borda NMI e decisão INT aceita faz parte do estado arquitetural Z80. O snapshot atual do core é v48. Testes de aceitação cobrem IFF, EI/DI, NMI prioritária, HALT e persistência da decisão aceita; testes INTACK e IM0 cobrem a continuação, WAIT e restore.
