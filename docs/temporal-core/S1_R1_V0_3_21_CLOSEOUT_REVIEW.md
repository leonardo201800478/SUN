# SUN V2 — Sprint S1 — revisão de fechamento R1 v0.3.21

**Data:** 2026-12-05
**Resultado técnico desta revisão:** PASS — sem blockers identificados nos critérios EXIT-01/02/03
**Status do gate:** R1 APROVADO em 05/12/2026 por autoridade técnica delegada pelo responsável do projeto.
**Escopo:** revisão documental direcionada das correções R1-S1-001 e R1-S1-002, mais rechecagem dos critérios de saída e contratos críticos herdados da auditoria v0.3.20.

## 1. Identificação imutável

- Repositório: `leonardo201800478/SUN`
- Versão: R1 v0.3.21 — ainda candidata, não aprovada.
- Branch: `fix/s1-r1-v0.3.21-close-findings`
- Commit da atualização do contrato: `87d8453977ad08ea974623c050083ae38443706b`
- Blob SHA do contrato: `052187cb417d51fd9c3a3b91541a66621f19156e`
- Arquivo: `SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`
- Candidata anterior: v0.3.20, blob `e61f10ff0a6bcf7d5d99154bdebbc762ca1f0c27`.
- Relatório anterior v0.3.20: PR #1571 foi fechado sem merge porque o job documental detectou trailing whitespace no próprio relatório. Nenhum contrato ou código foi perdido; os achados foram transportados e corrigidos nesta candidata.

## 2. Correção R1-S1-001 — C06 / W ausente

**Resultado: PASS — finding resolvido.**

A seção 16.1, item 15, já definia que `D=P_owner` sem microstep explícito resulta em `IndeterminateCausalOrder` quando `W` está ausente ou `W<D`. A matriz §17.1, C06, não reproduzia a alternativa de `W) ausente.

A v0.3.21 atualiza a condição de erro da C06 para:

`D=P_owner` sem microstep e (`W` ausente ou `W<D`) → `IndeterminateCausalOrder`.

A regra de precedência permanece preservada: se `W` existe e `D<=W`, o resultado é `LateInput`, sem exceção por microstep. A matriz agora corresponde à regra normativa detalhada, sem alterar a semântica do contrato.

## 3. Correção R1-S1-002 — observação e aceitação de NMI

**Resultado: PASS — finding resolvido.**

A matriz §7.5 agora contém uma linha própria para NMI, separando entrada externa e transação de barramento:

- NMI é entrada ativa baixa e disparada por borda negativa.
- A CPU amostra NMI no mesmo ponto de INT e a reconhece ao final da instrução corrente.
- Quando aceita, a resposta NMI é semelhante a uma leitura de memória; o dado do barramento é ignorado e o PC é salvo antes do reinício em `0066h`.
- A linha é classificada como fronteira de observação/aceitação da CPU, não como transação de barramento.
- A seção 7.5 e R1-EXIT-03 distinguem explicitamente fronteiras de barramento de fronteiras de observação/aceitação da CPU para entradas externas que não constituem transações de barramento.

**Fonte primária:** Zilog, *Z80 CPU User Manual*, UM008011-0816, revisão 11 (2016):
- p. 5: NMI input, negative-edge-triggered e reconhecimento ao final da instrução.
- p. 12–13: amostragem de NMI no mesmo ponto da entrada INT e resposta NMI.
- URL oficial: https://www.zilog.com/docs/z80/um0080.pdf

A documentação não inventa uma fase elétrica adicional nem transforma NMI em ciclo de acknowledge INT. UNKNOWN permanece onde a fonte não define uma coordenada mais específica.

## 4. Matriz de saída R1

| Critério | Resultado | Fundamentação |
|---|---|---|
| R1-EXIT-01 — Taxonomia temporal | **PASS** | C01, §12.1 e §16.12 mantêm LateInput para entrada externa retroativa, InvariantViolation para regressão interna e InvalidInput para defeitos estruturais/de domínio. |
| R1-EXIT-02 — Classificação e rastreabilidade | **PASS** | C01–C16 classificados, com proprietários, pré/pós-condições, erros, proveniência e destinos de validação. C06 agora representa W ausente e W<D de forma consistente com §16.1.15. |
| R1-EXIT-03 — Ciclo transacional e fronteiras | **PASS** | Estados, transições, amostragem, commit, falha, cancelamento e restore estão definidos; §7.5 cobre fronteiras de barramento e observação de CPU, incluindo NMI. UNKNOWN continua explícito. |

## 5. Rechecagem de contratos críticos da v0.3.20

Os pontos já auditados e não modificados pela v0.3.21 permanecem consistentes no texto revisado:

- `accept_batch()`: pré-validação integral, identidade/retry do lote completo, publicação única e rejeição sem mutação.
- `input_cursor`: contagem zero-based do prefixo consumido do log one-based, alinhada ao ledger/digest/corte.
- Ledger, digest, identidade de replay e linha causal: composição normativa e fencing definidos.
- Snapshot/restore: cortes suportados exactly-once; cortes ambíguos retornam `UnsupportedSnapshot` sem artefato ou mutação.
- INT acknowledge: amostragem do vetor e commit de efeitos por dispositivo permanecem separados; `NONE` exige evidência.
- WAIT/TW: TW automático, WAIT externo e WAIT de fixture permanecem distintos.
- Deadline/cancelamento: W fechado não é reaberto; igualdade e microstep não criam precedência física.

As lacunas AUD-015–019 continuam atribuídas à validação/composição executável do oracle R2. Não foram promovidas a decisões normativas pendentes de R1 nem declaradas PASS de R2.

## 6. CI e validação

- CI da candidata v0.3.20 (#47505811865): SUCCESS nos checks aplicáveis; R2/R3/PSG SKIPPED não foram tratados como PASS.
- CI do relatório anterior PR #1571 (#47516341963): FAILURE exclusivamente em `git diff --check`, por trailing whitespace no relatório; Rust, Clippy, testes e build passaram. PR #1571 foi fechada sem merge.
- CI da candidata v0.3.21: workflow #47516641020 — SUCCESS no HEAD `c0b35a1846385767becf0b53a0bd3c2cd6c0fb12`; fmt, Clippy, testes do workspace, build Release Windows x64, PowerShell, isolamento V1, change-impact, documentação e quality/unit regression: SUCCESS. R2/R3/PSG/workflow validation: SKIPPED, não tratados como PASS.
- Nenhum teste semântico R2 foi executado nesta etapa; isso é deliberado, pois R2 só inicia após aprovação explícita de R1.
- Nenhum código de produção CHRONOS/V2 foi alterado.

## 7. Disposição do gate

**Resultado da revisão técnica:** R1-EXIT-01/02/03 = PASS na candidata v0.3.21; R1-S1-001 e R1-S1-002 = RESOLVED.

**Estado formal:** R1 APROVADO em 05/12/2026 sobre a versão exata v0.3.21, após EXIT-01/02/03 = PASS, findings R1-S1-001/R1-S1-002 resolvidos e CI aplicável SUCCESS. O responsável delegou nesta conversa autoridade técnica para executar e registrar as decisões necessárias; a aprovação foi registrada sob essa delegação.

**Próximo gate permitido:** R2. R2 não foi iniciado nesta etapa. R3 continua dependente de R1 e R2 aprovados. Nenhum código de produção CHRONOS/V2 antes de R5.

Esta revisão não aprova R2, R3, R4 ou R5 e não autoriza produção antecipada.
