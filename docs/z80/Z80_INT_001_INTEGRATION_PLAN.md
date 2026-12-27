# Z80-INT-001 — plano histórico de integração Z80/CHRONOS/adapter

**Status:** SUPERSEDED — plano de interface de 2026-11; não é estado operacional vigente.  
**Implementação atual:** bridge/adapter, aceitação INT, INTACK, serviço IM0/IM1/IM2 genérico, RESET V2 e snapshots integrados.

Este documento registrava o plano inicial de integração M1/NOP, LD A,n e LD (HL),A. Seu escopo e status foram supersedidos pelas implementações posteriores e pelos contratos atuais:

- [Contrato CHRONOS Z80](Z80_CHRONOS_INTEGRATION_CONTRACT.md)
- [Contrato do bus adapter](Z80_BUS_ADAPTER_CONTRACT.md)
- [Contrato de aceitação INT](Z80_INT_003_ACCEPTANCE_CONTRACT.md)
- [Contrato INTACK](Z80_INTACK_004_BUS_CONTRACT.md)
- [Contrato RESET V2](Z80_RESET_V2_CONTRACT_20261226.md)
- [Estado consolidado e matriz](Z80_COMPLETION_TRACKING_PLAN_20261226.md)

O documento é mantido somente como proveniência da proposta inicial. Nenhum status NOT IMPLEMENTED/PENDING deste plano deve ser interpretado como estado atual.
