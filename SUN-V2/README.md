# SUN V2

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Fase atual: R4 — revisão adversarial em andamento, NÃO APROVADA.** R3 foi fechado como `READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED`. A revisão preliminar foi registrada e integrada pela PR #1299 (merge `6b4e3a5dbfc09527bc8f9594d0a24a228f68fc2f`), mas não substitui revisão independente formal. R4-001/BLOCKER (revisão independente) e R4-010/P1 (semântica COMMIT/irreversibilidade) permanecem abertos. R4-011 teve correção parcial no protótipo descartável R3 pela PR #1303, mas a reprodução S10 posterior (PR #1306; CI #46282428349) demonstrou resíduo P1/OPEN em ordem dos ledgers, validação de recovery e monotonicidade de `progress_common`. A auditoria foi integrada pela PR #1314 (merge `ea068848baa179088573cb5dd127d4deb0841211`). R5 está bloqueado; nenhum código de produção CHRONOS/V2 antes de R5.

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **APROVADO** em 24/11/2026. Conteúdo normativo v0.3.18 aprovado no SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, publicado pela [PR #1281](https://github.com/leonardo201800478/SUN/pull/1281), merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`; issue [#1270](https://github.com/leonardo201800478/SUN/issues/1270) encerrada. Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md).
- **R2:** gate **APROVADO E MERGED** pela PR #1283; merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. CI #10798 validou 256/256 Linux e Windows, mutation checks PASS, Actionlint, higiene documental e worktree CLEAN. Os 11 findings P2 conhecidos foram respondidos e resolvidos. Consulte [issue #1282](https://github.com/leonardo201800478/SUN/issues/1282), [PR #1283](https://github.com/leonardo201800478/SUN/pull/1283), [R2_CLOSEOUT.md](docs/temporal-core/R2_CLOSEOUT.md), [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md) e [R2_REFERENCE_MODEL.md](docs/temporal-core/R2_REFERENCE_MODEL.md).
- **R3:** **READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.** Evidência e limites atuais em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md); benchmarks são Python sintético, sem prova de hardware, runtime Rust ou frame pacing. W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W05/W08/W09 têm cobertura parcial/não comparável explicitada.
- **R4:** IN PROGRESS — NOT APPROVED. Auditoria preliminar [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md), integrada pela [PR #1299](https://github.com/leonardo201800478/SUN/pull/1299). R4-001/BLOCKER e R4-010/P1 permanecem abertos. R4-011/P1 teve correção parcial pela PR #1303, mas S10 (PR #1306; CI #46282428349) reproduz ledger fora de ordem, recovery sem preflight e regressão de progresso. PR #1314 integrou a auditoria residual e a sincronização documental (merge `ea068848baa179088573cb5dd127d4deb0841211`). R4-011 permanece OPEN até correção autorizada e revisão independente.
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


---

## Addendum de status — 29/11/2026 (após PR #1322)

Este addendum atualiza o snapshot de status acima, sem apagar o histórico das auditorias anteriores. Baseline documental observada nesta rodada: main em 90a631fe244e104adeeab3811b6bb36c3d2990ed.

- R0: APROVADO.
- R1: APROVADO, v0.3.18; conteúdo normativo preservado.
- R2: APROVADO; referência independente não alterada.
- R3: READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.
- R4: IN PROGRESS — NOT APPROVED.
- R5: BLOCKED.

**Atualização de R4-011/S10:** a regressão histórica do ledger/progresso descrita pela PR #1306 foi corrigida no protótipo R3 pela PR #1322. CI #11560 / run 46291210349, SHA de teste 54075ed0973bcee3bac6e894947903412d2e18e9: R2/R3 Linux/Windows e corpora aplicáveis PASS. A fronteira pending.at_common == progress_common continua válida; pending.at_common < progress_common é rejeitada. Portanto, não descrever S10 como ainda reproduzindo no R3 atual.

R4-011 permanece OPEN para disposições formais de S8/S9 e preflight global; isso não reabre a correção S10 nem converte caracterização em requisito normativo.

- R4-001/BLOCKER: revisão independente formal no SHA final ainda ausente.
- R4-010/P1: COMMIT false é aceito, mas cancelamento pós-COMMIT aplicado é bloqueado; sem decisão A/B/C.
- R4-012/P2: limite candidate-local de snapshot é rastreado na issue #1336; disposição formal pendente.
- W06 permanece UNKNOWN; W07 UNKNOWN/BLOCKED.
- Nenhum código de produção CHRONOS/V2 é autorizado antes de R5.

PRs de testes #1333, #1334 e #1335 continuam em branches separadas e não devem ser tratadas como integradas à main até merge explícito. Seus resultados de CI são vinculados aos SHAs próprios.


---

## Addendum de governança — candidato consolidado R4 (2026-11-30)

Baseline documental da branch candidata `r4/consolidated-candidate-20261130`; PR de consolidação #1353. Este registro preserva os snapshots históricos acima e sincroniza o estado atual sem promover o gate.

- **R0:** APROVADO.
- **R1:** APROVADO, v0.3.18; contrato imutável nesta fase.
- **R2:** APROVADO; referência independente imutável.
- **R3:** candidato consolidado selecionado para revisão adversarial R4; protótipos continuam descartáveis.
- **R4:** IN PROGRESS — NOT APPROVED.
- **R5:** BLOCKED.

### Findings/disposições atuais

- **R4-001 — BLOCKER:** falta parecer independente formal vinculado ao SHA final do candidato consolidado #1353.
- **R4-010 / issue #1318:** alternativa C autorizada em 2026-11-29; efeito SAMPLE/COMMIT e fronteira de irreversibilidade são descritores/ledgers distintos. Implementação candidate-local consolidada em #1353; revisão independente pendente.
- **R4-011 / issue #1311:** disposição S8/S9/preflight autorizada em 2026-11-30. S8 limpa fronteiras WAIT/READY em CANCELLED; S9 preserva failure como diagnóstico histórico, com lifecycle governado por state; preflight global restrito a submit/reach_next_marker/recover/capture/restore, demais mutadores target-local. S10 histórico permanece corrigido pela PR #1322 e coberto por regressões.
- **R4-012 / issue #1336:** P-D/P-E são snapshots candidate-local, não snapshot integral SMS. Canonicalização W09 e restore semântico têm testes no candidato #1353. Isso não satisfaz R1 C11 nem a validação end-to-end de snapshot de máquina, que permanece para integração posterior a R5.
- **R4-GOV-001:** sincronização documental registrada por este addendum; confirmar novamente no SHA final e no closeout.
- **R4-ENV-000:** limitação do ambiente do relatório externo Gemini, não blocker do projeto.

### Incertezas e limites preservados

- W06: UNKNOWN.
- W07: UNKNOWN / BLOCKED.
- Simultaneidade sem relação causal explícita: UNKNOWN; não inferir precedência física pela ordem do descritor.
- P-A/P-D/P-E e benchmarks Python: evidência sintética/candidate-local; não demonstram hardware SMS, 60 FPS Rust, frame pacing ou input-to-photon.
- Jobs CI SKIPPED/NOT RUN não são PASS.
- Nenhuma alteração em R1/R2 ou código de produção CHRONOS/V2.

A CI do candidato consolidado e o parecer independente devem ser vinculados ao SHA exato após a última alteração. Nenhum resultado de branch/PR anterior é transferido para esse SHA. Não marcar R4 aprovado, não liberar R5 e não iniciar produção antes do closeout formal.


---

## Registro de validação do candidato R3 consolidado — CI #46341490676

**SHA validado:** `d9bb30520904c6fec32a428e2d2acd0fd0dabeaf`  
**Resultado:** SUCCESS — [GitHub Actions #46341490676](https://github.com/leonardo201800478/SUN/actions/runs/46341490676).

- R3: 482 testes PASS em Linux e 482 em Windows.
- P-A canonical/replayable corpus generation: 211 testes PASS em cada plataforma.
- W05 crosswalk: 7 testes PASS em cada plataforma.
- R2 independente Linux: 256 testes, 0 falhas, 0 erros, mutation_status PASS.
- R2 Python Windows: 256 testes, 0 falhas, 0 erros, mutation_status PASS.
- Canonical: 177 fixtures / 1.610 cuts; trace digest `fa81d7ad7a533fe88c2d17bdd8ccda77e960811297abaef5307381c880f2e32c`.
- Replayable: 30 fixtures / 143 operações/cuts; corpus digest `ed039c1985d1a0d1dee518a33bfcbbefd3713368e040e113f4b8d856c255e215`.
- W05: 87 fixtures / 116 cuts; trace digest `6ab6e5118e8aeaf74186d361b1bd4b75bc8c156cf014c5e9fc494acdbc66c3fb`.
- Job de equivalência confirmou byte-identidade Linux/Windows: canonical file SHA-256 `1aa9f5c40eccb0ca09fe77f071fd9dd40b53e489df0f07b6996668b3800d74df`; replayable `43ea38fe2478721cb068197699de40a8cb0195f759569c8ea8a06bd890a80a34`; W05 `314f04672c8f741cd24f8b659c66275d42d30b1c337a05b94a732aef9c50fcc4`.
- Change impact, documentation patch hygiene e Rust quality/unit-regression meta-gate: PASS.
- W06–W09 funcionais PASS. CPU-time Windows `SKIPPED_COARSE_RESOLUTION`; não há comparação de performance cross-platform.
- P-A/P-D/P-E são experimentos sintéticos candidate-local. Não validam hardware SMS, 60 FPS Rust, frame pacing ou input-to-photon.
- Rust workspace regression, Z80, SMS/VDP, PSG, YM2413, SDL3, CPAL, Slint/WGPU e scheduler/frame-pacing de hardware foram SKIPPED por path applicability. SKIPPED não é PASS.

Esta validação está vinculada exclusivamente ao SHA acima. Qualquer delta posterior, inclusive documental, requer CI própria no novo SHA. R4-001 continua BLOCKER; R4 NOT APPROVED; R5 BLOCKED.
