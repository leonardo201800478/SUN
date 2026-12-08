# SUN V2 — CHRONOS R1 v0.3.22 — Closeout formal

**Estado:** R1 CLOSED — APPROVED
**Data da decisão:** 08/12/2026
**Responsável pela decisão:** responsável do projeto SUN V2 (aprovação explícita registrada na conversa e na issue #1270)
**Contrato aprovado:** `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
**Versão:** R1 v0.3.22
**Blob SHA-1 aprovado:** `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`
**Commit de referência auditado:** `75259a747b1b23f9535c5680cd625a6f464c973b`

## 1. Base da decisão

A aprovação foi concedida após a revisão independente complementar da versão corrigida. O relatório recebido identificou exatamente o commit e o blob acima e concluiu **PASS — correção confirmada, sem bloqueadores**.

| Critério de saída | Resultado independente | Disposição |
|---|---|---|
| R1-EXIT-01 — consistência temporal e erros | PASS | Aceito |
| R1-EXIT-02 — classificação normativa e rastreabilidade | PASS | Aceito |
| R1-EXIT-03 — transações e fronteiras de observação | PASS | Aceito |
| Gate R1 global | PASS | **APROVADO / CLOSED** |

Nenhum problema normativo, finding, severidade ou correção adicional foi registrado na revisão complementar.

## 2. Correção C16 e histórico de auditoria

A revisão independente anterior examinou R1 v0.3.21 no commit `29b1667801a9c7130c354c2cfa11e7295f35ceea`, blob `98a010371a13edd8d66f2650044d2d52f3b09b5a`, e identificou `TRACE-C16-R2-MAPPING` como blocker de R1-EXIT-02. A correção foi integrada pela PR #1613 (merge SHA `909a3d2934278ed53f432e3faacb7ff1a47e0113`): §16.15.5 restringiu a exigência de propriedade R2 aos requisitos cuja validação executável pertence a R2; §16.17 separou C16 de C14/C15 e direcionou C16 a benchmarks R3/F6.

A revisão complementar da v0.3.22 confirmou que §§14, 16.15.5, 16.17 e 17.1 são consistentes quanto à rastreabilidade C16. O parecer anterior BLOCKED permanece correto para o objeto v0.3.21 então auditado; não é reclassificado retroativamente.

## 3. Escopo e limitações da aprovação

Esta decisão aprova **o contrato normativo documental R1 v0.3.22**, no blob exato identificado acima. Não declara:
- validação de comportamento físico/elétrico do hardware;
- execução ou aprovação das propriedades executáveis do modelo R2;
- aprovação de R2, R3, R4 ou R5;
- aprovação de runtime Rust, integração SMS, compatibilidade de ROM ou frame pacing;
- autorização para iniciar ou ampliar código de produção CHRONOS/V2 antes da aprovação vigente de R5.

As fronteiras classificadas como `UNKNOWN` no contrato permanecem UNKNOWN e mantêm as limitações de escopo, perfil, operação e compatibilidade que o próprio contrato define. Resultados CI `SKIPPED` não são promovidos a PASS.

## 4. Transição de gate

- R0: APROVADO.
- R1 v0.3.22: **APROVADO / CLOSED**.
- R2: próximo gate permitido pela sequência, mas continua **BLOCKED / NÃO APROVADO** AUD-005 está OWNER-RATIFIED dentro dos limites registrados; reauditoria independente aplicável, closeout e aprovação formal de R2 continuam pendentes.
- R3–R5: seguem bloqueados pela sequência mandatória e devem ser avaliados sobre os artefatos vigentes.
- A aprovação R1 não autoriza produção CHRONOS/V2; permanece obrigatória a aprovação vigente de R5 antes de qualquer novo código de produção.

## 5. Rastreabilidade

- Issue de governança: [#1270 — contratos temporais R1](https://github.com/leonardo201800478/SUN/issues/1270).
- Correção C16: [PR #1613](https://github.com/leonardo201800478/SUN/pull/1613).
- Registro da revisão inicial v0.3.21: [R1_GEMINI_INDEPENDENT_REVIEW_2026-12-08.md](R1_GEMINI_INDEPENDENT_REVIEW_2026-12-08.md).
- Contrato aprovado: [R1_TEMPORAL_CONTRACTS.md](R1_TEMPORAL_CONTRACTS.md).
- Revisão independente complementar: relatório recebido em 08/12/2026, alvo commit `75259a747b1b23f9535c5680cd625a6f464c973b` / blob `f9e9ed6fa65051cd76844fb0e5a5b631a78111bc`.

**Decisão final:** Gate R1 formalmente aprovado pelo responsável em 08/12/2026, exclusivamente para R1 v0.3.22 e seu blob SHA-1 exato.
