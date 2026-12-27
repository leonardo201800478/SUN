# Z80-INT-002A — auditoria histórica de causalidade e deadlines

**Status:** HISTÓRICO / SUPERSEDED. Auditoria documental do baseline de novembro de 2026; não é checklist operacional atual.

A auditoria comparava o contrato R1 e as APIs iniciais do coordinator/bridge. As conclusões de implementação parcial ou ausente descrevem somente aquele baseline. O desenvolvimento posterior integrou a bridge, o adapter, os ciclos de interrupção, WAIT, snapshot bridge-owned e o snapshot composto SMS machine/runtime.

Para estado atual, limites e contratos vigentes, consulte:
- [Contrato CHRONOS Z80](Z80_CHRONOS_INTEGRATION_CONTRACT.md)
- [Contrato do bus adapter](Z80_BUS_ADAPTER_CONTRACT.md)
- [Contrato INTACK](Z80_INTACK_004_BUS_CONTRACT.md)
- [Plano consolidado Z80](Z80_COMPLETION_TRACKING_PLAN_20261226.md)
- [Snapshot composto SMS machine](../sms/SMS_MACHINE_SNAPSHOT_V1.md)

A existência do snapshot composto não significa que o coordenador CHRONOS global, seus deadlines/watermarks, filas externas ou replay persistente estejam serializados. G5 permanece PARTIAL/OPEN. Preservar UNKNOWN e fail-closed fora das operações autorizadas.
