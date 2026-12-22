# Registro de aceitação dos limites residuais — CHRONOS R3

**Data:** 09/12/2026
**Gate:** R3 v0.3.22
**PR:** [#1634](https://github.com/leonardo201800478/SUN/pull/1634)
**Issue:** [#1631](https://github.com/leonardo201800478/SUN/issues/1631)
**Branch:** `research/r3-r1-v0322-c16-20261209c`
**SHA de referência da decisão:** `97311cb443ef8def4606f040c5a8ccf05e212872`
**CI de referência:** [#48334246635](https://github.com/leonardo201800478/SUN/actions/runs/48334246635) — SUCCESS no SHA acima.

## 1. Decisão do responsável

Após a solicitação explícita de confirmação sobre a aceitação dos limites FUP-01 e C16, o responsável respondeu **“prossiga”**. Nesta sequência conversacional, essa resposta é registrada como aceitação dos limites residuais descritos neste documento e autorização para preparar o encerramento técnico de R3 com ressalvas.

Esta decisão é uma aceitação de limitações e de escopo documental. **Não equivale à aprovação formal do Gate R3.**

## 2. Limites aceitos e preservados

- FUP-01 global permanece **PARTIAL**.
- `NOT COMPARABLE` permanece sem equivalência inventada.
- `CANDIDATE-LOCAL` permanece restrito ao modelo/protótipo que o define.
- W06: relação/fase física **UNKNOWN**.
- W07: relação física B/C **UNKNOWN / BLOCKED**; não inferir precedência física pela ordem de inserção.
- W09: projeções, snapshots e ledgers sem identidade/owner/effect individual demonstrados permanecem candidate-local; não equivalem a snapshot integral da máquina SMS.
- C16 permanece evidência experimental Python sintética. Não mede heap nativo Rust, RSS ou churn total; CPU-time Windows foi `SKIPPED_COARSE_RESOLUTION` por resolução de timer de 15.625.000 ns; `tracemalloc` não substitui medição de memória nativa; `schedule_microstep()` não possui benchmark pareado.
- C16 não demonstra desempenho do runtime Rust, hardware SMS, frame pacing, input-to-photon ou 60 FPS.
- A variabilidade entre campanhas permanece observação sem causa isolada; nenhum protótipo P-A/P-D/P-E foi selecionado.

## 3. Evidência de validação no SHA de referência

CI [#48334246635](https://github.com/leonardo201800478/SUN/actions/runs/48334246635) — SUCCESS:

- R3: 537/537 PASS em Linux e Windows.
- R2 independente: 419/419 PASS em Linux e Windows; mutation checks PASS.
- R2-B derivado: 411/411 PASS em Linux e Windows; mutation checks PASS.
- Equivalência byte a byte dos corpora Linux/Windows: PASS.
- Documentation patch hygiene, workflow validation, V1 isolation e change impact: PASS.
- 10 verificações PASS; Rust workspace regression, PowerShell tooling e SMS1 PSG diagnostic generator SKIPPED por aplicabilidade; nenhum FAIL.

Os resultados acima demonstram a execução dos testes aplicáveis no SHA informado. Não removem os limites de escopo enumerados neste documento, nem transformam SKIPPED em PASS.

## 4. Disposição técnica recomendada

O pacote documental e experimental R3 pode ser considerado **tecnicamente consolidado com ressalvas aceitas**, no escopo dos protótipos descartáveis e das evidências sintéticas disponíveis. A recomendação é manter a decisão de arquitetura **NO CANDIDATE SELECTED**.

O FUP-01 não deve ser rotulado como completo. Os casos UNKNOWN, BLOCKED, NOT COMPARABLE e CANDIDATE-LOCAL permanecem explicitamente abertos/limitados conforme sua classificação. Não há base para alegar equivalência física, snapshot integral de máquina ou vencedor de desempenho.

## 5. Barreiras de governança que permanecem

- **R3:** HOLD / NÃO APROVADO até decisão formal separada do responsável sobre o gate no SHA exato.
- **R4:** NÃO INICIADO.
- **R5:** NÃO APROVADO.
- Nenhum código de produção CHRONOS/V2 está autorizado.
- Nenhuma alteração de contrato R1 ou oracle R2 é autorizada por este registro.
- Nenhum merge ou fechamento da PR #1634 ou Issue #1631 é autorizado por este registro.
- A PR deve permanecer OPEN / DRAFT e a issue OPEN até nova instrução explícita.

Este registro formaliza a aceitação dos limites e a recomendação técnica; não antecipa nem substitui a aprovação do gate R3.


## 6. Complemento C16 — paired lifecycle/microstep evidence (12/12/2026)

The earlier accepted limitation that `schedule_microstep()` had no paired performance benchmark is superseded by the 96-point P-A/P-D Windows x64 synthetic campaign in CI #48930902013, exact code HEAD `1dce14e51407ff74855a020784a139cd29817b9b`, merged tree SHA `96facb4635fd0b4a7f014df153633d1a9df88de1`. The artifact and exact ratios are recorded in `R3_C16_RESOURCE_AUDIT.md` §14.

This closes the missing *synthetic paired cost observation* only. It does not change the accepted limitations: W07 physical B/C relation remains UNKNOWN/BLOCKED; CPU-time remains SKIPPED_COARSE_RESOLUTION; tracemalloc is not total churn/native heap/RSS; runtime Rust, hardware SMS, frame pacing and 60 FPS remain unvalidated; FUP-01 remains PARTIAL; NO CANDIDATE SELECTED. No R1/R2 contract or oracle was modified.


## 7. Supersessão do estado de HOLD — closeout R3 (12/12/2026)

A seção 5 registra o estado anterior ao closeout e fica supersedida, somente quanto ao status de gate e à continuidade, pela decisão formal em `R3_CLOSEOUT.md` §14. R3 foi APROVADO COM LIMITAÇÕES ACEITAS no snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`; R4 foi iniciado conforme a delegação de autoridade do responsável. Permanecem válidos os limites técnicos aceitos: FUP-01 PARTIAL, W06 UNKNOWN, W07 UNKNOWN/BLOCKED, W09 CANDIDATE-LOCAL, C16 SYNTHETIC_EXPERIMENT, CPU-time SKIPPED_COARSE_RESOLUTION e NO CANDIDATE SELECTED. R5 continua NÃO APROVADO e nenhuma produção CHRONOS/V2 está autorizada antes de R5.
