# Z80 — matriz histórica do workload P0.1 (22/12/2026)

**Status:** HISTÓRICO / SUPERSEDED como inventário de cobertura atual.  
**Fonte vigente:** [`docs/z80/Z80_OPCODE_MATRIX_20261225.tsv`](../z80/Z80_OPCODE_MATRIX_20261225.tsv) e [`Z80_COMPLETION_TRACKING_PLAN_20261226.md`](../z80/Z80_COMPLETION_TRACKING_PLAN_20261226.md).

Este arquivo preserva somente a proveniência do harness `crates/z80-core/tests/workload_fixture.rs` introduzido pela PR #1987. Seus números BASE/ED/CB (212/21/217 implemented no snapshot de 22/12) foram supersedidos por implementações posteriores e não devem ser usados como estado de `main`.

O harness P0.1 sondava cada byte BASE e cada segundo byte ED com operandos sintéticos, classificando `Implemented`, `Unsupported` ou `OtherError`. Não exercitava WAIT externo, IRQ/NMI, CHRONOS, jogos comerciais ou todas as condições/operandos. O status `Implemented` era evidência de conclusão no fixture, não prova de correção semântica completa.

Para o estado atual, consulte a matriz de sete espaços, que registra 1.792 encodings e separa IMPLEMENTED, parcial, ausente, undefined/reserved e probes pendentes. Não reutilizar as tabelas históricas deste arquivo para decisões de produção.
