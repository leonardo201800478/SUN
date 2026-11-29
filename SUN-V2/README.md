# SUN V2

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Fase atual: R4 — revisão adversarial em andamento, NÃO APROVADA.** R3 foi fechado como `READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED`. A revisão preliminar foi registrada e integrada pela PR #1299 (merge `6b4e3a5dbfc09527bc8f9594d0a24a228f68fc2f`), mas não substitui revisão independente formal. R4-001/BLOCKER (revisão independente) e R4-010/P1 (semântica COMMIT/irreversibilidade) permanecem abertos. R4-011 foi corrigido no protótipo descartável R3 pela PR #1303 (merge `a637c0b6c7fb7af3be14b8155f845abdbb52421f`); CI #11491 SUCCESS, 410/410 testes R3 em Linux e Windows. A confirmação independente da correção ainda está pendente. R5 está bloqueado; nenhum código de produção CHRONOS/V2 antes de R5.

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **APROVADO** em 24/11/2026. Conteúdo normativo v0.3.18 aprovado no SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, publicado pela [PR #1281](https://github.com/leonardo201800478/SUN/pull/1281), merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`; issue [#1270](https://github.com/leonardo201800478/SUN/issues/1270) encerrada. Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md).
- **R2:** gate **APROVADO E MERGED** pela PR #1283; merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. CI #10798 validou 256/256 Linux e Windows, mutation checks PASS, Actionlint, higiene documental e worktree CLEAN. Os 11 findings P2 conhecidos foram respondidos e resolvidos. Consulte [issue #1282](https://github.com/leonardo201800478/SUN/issues/1282), [PR #1283](https://github.com/leonardo201800478/SUN/pull/1283), [R2_CLOSEOUT.md](docs/temporal-core/R2_CLOSEOUT.md), [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md) e [R2_REFERENCE_MODEL.md](docs/temporal-core/R2_REFERENCE_MODEL.md).
- **R3:** **READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.** Evidência e limites atuais em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md); benchmarks são Python sintético, sem prova de hardware, runtime Rust ou frame pacing. W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W05/W08/W09 têm cobertura parcial/não comparável explicitada.
- **R4:** IN PROGRESS — NOT APPROVED. Auditoria preliminar [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md), integrada pela [PR #1299](https://github.com/leonardo201800478/SUN/pull/1299). R4-001/BLOCKER e R4-010/P1 permanecem abertos. R4-011/P1 foi corrigido no protótipo descartável R3 pela PR #1303 (merge `a637c0b6c7fb7af3be14b8155f845abdbb52421f`); CI #11491 SUCCESS com 410/410 testes R3 em Linux e Windows, R2 independente/R2 Python Windows e equivalência de corpora SUCCESS. Revisão independente formal ainda pendente.
- **Produção:** nenhum código de produção CHRONOS/V2 está autorizado antes da aprovação R5.
- **PRs legadas:** PRs abertas anteriores ao V2 foram encerradas sem merge, preservando histórico e branches. O trabalho legado não será incorporado automaticamente à V2.

A baseline V1 foi congelada no commit `207ccc4cebbc4f8c0aed45c68262eae963491689` (23/11/2026). O inventário foi reconfirmado contra código e documentação desse SHA; drift documental, limites e incertezas estão registrados na matriz de evidências.

A direção recomendada para o CHRONOS está documentada como **híbrido mínimo**, ainda sujeita a contratos, modelo de referência, protótipos descartáveis, revisão independente e aprovação arquitetural. A proposta não é autorização de implementação.

O benchmark S0 da V1 foi encerrado como **não executado** e está fora dos gates do V2. Não procurar ROM OutRun, executar ou corrigir `perf-baseline-s0.ps1`, repetir medições ou criar benchmarks substitutos para preencher essa lacuna.

## Instruções permanentes

As regras oficiais de arquitetura, escopo, pesquisa, gates, Git/PR, CI, testes, agentes, desempenho e validação estão em [PROJECT_INSTRUCTIONS.md](PROJECT_INSTRUCTIONS.md). Em caso de conflito com instruções legadas da V1, prevalece a governança V2 aprovada mais recente.

## Princípios

- O código legado permanece intacto e fora da árvore de dependências do V2.
- A V1 é fonte auxiliar de consulta e comparação, nunca dependência de runtime ou build.
- Código, testes, benchmarks e documentação do V2 ficam dentro de `SUN-V2/`.
- O Temporal Core/CHRONOS é a autoridade do tempo virtual, dos limites seguros de avanço e da coordenação causal.
- Cada dispositivo mantém a propriedade do próprio estado.
- A execução temporal deve ser determinística; paralelismo é seletivo e orientado por evidência.
- Otimizações devem provar equivalência funcional/temporal e ganho líquido no caminho real.
- O objetivo é executar jogos com compatibilidade, fluidez, baixa latência e áudio/vídeo estáveis.

## Decisões iniciais

- Primeiro sistema: Sega Master System.
- SG-1000: segundo piloto de generalização, somente após SMS estável.
- Estratégia de paralelismo: seletiva; não existe obrigação de uma thread por dispositivo ou núcleo.
- Prioridade de produto: equilíbrio entre compatibilidade de gameplay, frame pacing, latência de entrada e qualidade/continuidade de áudio.
- Stack de host prevista: Slint 1.18.x, WGPU 30.x, Vulkan inicialmente no Windows x64 e CPAL 0.18.2. SDL3 permanece sujeito a auditoria.
- CHRONOS: proposta de híbrido mínimo com avanço limitado, sincronização sob demanda e agenda seletiva de deadlines autônomos. A proposta não é aprovação de implementação.

## Roadmap e decisões

- [Roadmap SUN V2](ROADMAP.md) — fases, prioridades, primeira fatia vertical mínima, critérios de validação e política de uso da V1.
- [ADR-0003 — fatia vertical mínima](docs/decisions/ADR-0003-minimal-vertical-slice.md) — decisão de integrar CPU, barramento, VDP e PSG desde o primeiro protótipo.
- [Inventário V1 → V2](docs/architecture/V1_TO_V2_INVENTORY.md) — inventário reconfirmado no SHA congelado.
- [Matriz de evidências da baseline V1](docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md) — fatos, fontes primárias, confiança, divergências, riscos e testes discriminantes.
- [Boundaries observáveis do VDP SMS](docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md) — granularidade temporal, limites conhecidos, testes e prioridades por impacto em jogos.

## Documentos do Temporal Core
- [R4 — matriz de reprodução dos findings](docs/temporal-core/R4_FINDINGS_REPRODUCTION_MATRIX.md) — inspeção direta de R1/R2/R3, testes S8–S10, W09, CIs, leads Gemini e governança R4-001.

- [Proposta arquitetural do híbrido mínimo](docs/temporal-core/CHRONOS_MINIMAL_HYBRID_SPEC.md) — responsabilidades, mecanismos, invariantes, prototipagem e gates.
- [Avaliação arquitetural](docs/temporal-core/CHRONOS_ARCHITECTURE_EVALUATION.md) — comparação dos modelos e análise técnica.
- [Avaliação estratégica](docs/temporal-core/CHRONOS_STRATEGIC_ASSESSMENT.md) — SWOT, stakeholders, riscos e roadmap.
- [Plano de pesquisa e especificação](docs/temporal-core/RESEARCH_AND_DESIGN_PLAN.md) — perguntas, entregáveis, provas e gates.
- [Fechamento R0](docs/temporal-core/R0_CLOSEOUT.md) — evidências, incertezas e limites da aprovação documental.
- [Fechamento da implementação R2](docs/temporal-core/R2_CLOSEOUT.md) — matriz de critérios de saída, limitações e estado do gate.
- [Rastreabilidade R2 T01–T15](docs/temporal-core/R2_TRACEABILITY.md) — ligação entre propriedades, seções/contratos R1 e testes.
- [Contratos temporais R1](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) — conteúdo normativo v0.3.18 aprovado em 24/11/2026 no SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, publicado pela PR #1281 (merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`); issue #1270 encerrada. A aprovação é documental e não autoriza produção antes de R5.

## Estrutura

- `docs/architecture/`: princípios, inventário e arquitetura.
- `docs/temporal-core/`: pesquisa, especificação e decisões do núcleo temporal.
- `docs/quality/`: política de testes, revisão e desempenho.
- `crates/`: crates independentes do V2, criados após aprovação das especificações.
- `tests/`: testes exclusivos do V2.
- `benchmarks/`: benchmarks exclusivos do V2.

A estrutura poderá evoluir por ADR. Não criar abstrações ou crates antecipadamente sem necessidade demonstrada.

## Regra de independência

O workspace V2 não deve adicionar dependências de path para crates do legado. Se uma ideia for reutilizada, sua origem deve ser registrada, criticada e reimplementada com testes próprios.

### Atualização de evidências R4 — 29/11/2026

Esta atualização complementa os registros históricos acima; não altera contratos R1/R2 nem promove gate.

- **R4-010/P1:** permanece OPEN. A PR [#1308](https://github.com/leonardo201800478/SUN/pull/1308) documenta a ambiguidade entre COMMIT aplicado, cancelamento e `irreversible`; CI #46234425142 SUCCESS no SHA `3f27ea6c15663297effca9ebe2e20b6b11d5075d`. É uma proposta de interpretação, não decisão normativa.
- **R4-011/P1:** além da correção-base #1303, a PR [#1306](https://github.com/leonardo201800478/SUN/pull/1306) caracteriza S8/S9/S10. CI #46233738063 SUCCESS no SHA `325e12833d3575bb53746557e97de24a22942a92`, R3 413/413 Linux e Windows, R2 independente 256/256. S9 ampliado passou 414/414 em Linux/Windows na CI #46279433851. S10 foi reproduzido: snapshot com ledger fora de ordem é aceito e recovery/retomada regride progresso de 2 para 1; CI #46279648294 SUCCESS, R3 415/415 Linux/Windows, R2 independente e R2 Python Windows SUCCESS. A lacuna candidate-local permanece aberta, sem correção de protótipo nesta fase.
- **R4-012/P2:** finding candidate-local W09 registrado pela PR [#1309](https://github.com/leonardo201800478/SUN/pull/1309). CI #46235656852 SUCCESS no SHA `a6e8a30bce666c132b74c14226cafc861e1e7faa`. O decoder aceita racional equivalente não reduzido com JSON canônico e digest recalculado; a reserialização produz bytes diferentes. Não é finding de autenticação, violação física ou violação R1 demonstrada.
- **Proposta consolidada:** PR [#1307](https://github.com/leonardo201800478/SUN/pull/1307), draft/open, consolida proposta e pacote de revisão. CI #46271597292 SUCCESS no SHA `5b3fd065ca1a384e196e10a9ed734235face790e`, somente para jobs documentais/aplicáveis; R2/R3, hardware/runtime e workspace foram SKIPPED.
- **R4-001/BLOCKER:** permanece aberto. Pareceres automatizados ou multi-IA, comentários e CIs não equivalem a review formal independente APPROVED nem substituem a decisão explícita de governança.

**Estado inalterado:** R4 IN PROGRESS — NOT APPROVED; R5 BLOCKED; NO CANDIDATE SELECTED; nenhum código de produção CHRONOS/V2 autorizado antes de R5.
