# Z80-07C — contrato do ciclo Interrupt Acknowledge (INTACK)

**Estado:** IMPLEMENTED, VALIDATED e MERGED pela PR #2138; serviço genérico IM0/IM1/IM2 integrado posteriormente.  
**SMS1_NTSC_JAPAN:** IM1-only. A implementação genérica IM0/IM2 não concede autorização ao dispositivo SMS1.

## Fontes

ZiLOG *Z80 CPU User Manual* UM008011-0816, Figure 9, pp. 12–13; WAIT rule e CPU response. Fontes complementares SMS Official Docs e UM0081 são evidência de software/dispositivo, não prova universal de silício.

## Propriedade e sequência

- A CPU decide aceitação INT em uma fronteira e persiste `int_accept_pending`.
- O INTACK é um ciclo M1 especial com IORQ; não é fetch de opcode em memória nem leitura I/O comum.
- O ciclo é retomável e mantém identidade de transação, WAIT e sample/commit no ledger.
- A sequência de software validada possui T1, T2, TW1, TW2, T3 e T4 (refresh tail). O T4 atualiza R/refresh e fecha o ledger.
- O efeito de dispositivo depende de capability opaca vinculada a profile/device/operação. No perfil SMS1 adotado, `device_effect = NONE`; leitura do status VDP no port BF é a operação de software documentada para limpar a solicitação, não um efeito atribuído ao INTACK.

## Serviço posterior

- **IM1:** após INTACK, T5 interno e push do PC (high/low) em transações de memória independentes; PC passa a 0038h.
- **IM2:** serviço genérico com push e leitura da tabela de vetores, com WAIT/snapshot.
- **IM0:** byte de opcode amostrado no acknowledge é injetado no decoder comum; PC não avança pelo opcode injetado e operandos subsequentes são buscados em memória.
- SMS1 continua IM1-only; não conceder capability IM0/IM2 por existir suporte no core.

## Estado e validação

- O snapshot CPU atual é v48; o snapshot da bridge Z80/CHRONOS é v2.
- Testes cobrem INTACK por T-state, WAIT automático, refresh/R, serviço IM1/IM2, IM0 injetado, prefixos e restore/partição.
- O contrato não declara refresh físico sub-T-state modelado nem microtiming elétrico além das evidências ZiLOG explicitadas.
- WZ/Q e efeitos de dispositivos não documentados permanecem UNKNOWN; chamadas sem autorização falham fechadas.
