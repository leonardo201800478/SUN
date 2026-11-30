# SUN V2

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Fase atual: R4 — revisão adversarial em andamento, NÃO APROVADA.** R3 está fechado como `READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED`. A PR #1353 consolida as disposições R4-010/C, R4-011 e R4-012 no candidato R3 descartável HEAD `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`; CI #46420151895 IN PROGRESS no SHA exato. A comparação com a base atual `main` (`54b67c642d60f1b4896be5f2040dc38affb5ab97`) é 139 commits à frente e 0 atrás; não há atraso de base, embora a PR continue Draft e não mesclada. R4-001: relatório Gemini recebido para `2fbfdb3412f6172902ba3cc330571ddb72ea4eab`, com veredito CONDICIONADO/NÃO APROVADO e triagem dos sete achados registrada. O relatório revisou o código anterior à alternativa C; o candidato atual contém a alternativa C, a disposição S8/S9/preflight e a correção W09. A suíte `test_r4_03_r1_axiomatic_invariants.py` adiciona sete propriedades R1 sem importar R2/P-A; a disposição `R4_003_W05_SCOPE_DISPOSITION_2026-11-30.md` mantém FUP-01 PARTIAL sem equivalência artificial. Falta revisão externa de acompanhamento do SHA `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9` e aceitação formal do gate. ADV-R4-01 mapeia para R4-010; ADV-R4-02/04/05 não reproduzidos; ADV-R4-03 risco metodológico; ADV-R4-06/07 limitação/deferimento. R4-003 permanece PARTIAL; R4-006 permanece limitado a snapshots candidate-local; W06 UNKNOWN e W07 UNKNOWN/BLOCKED. R5 permanece bloqueado; nenhum código de produção CHRONOS/V2 antes de R5.

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **APROVADO** em 24/11/2026. Conteúdo normativo v0.3.18 aprovado no SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, publicado pela [PR #1281](https://github.com/leonardo201800478/SUN/pull/1281), merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`; issue [#1270](https://github.com/leonardo201800478/SUN/issues/1270) encerrada. Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md).
- **R2:** gate **APROVADO E MERGED** pela PR #1283; merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. CI #10798 validou 256/256 Linux e Windows, mutation checks PASS, Actionlint, higiene documental e worktree CLEAN. Os 11 findings P2 conhecidos foram respondidos e resolvidos. Consulte [issue #1282](https://github.com/leonardo201800478/SUN/issues/1282), [PR #1283](https://github.com/leonardo201800478/SUN/pull/1283), [R2_CLOSEOUT.md](docs/temporal-core/R2_CLOSEOUT.md), [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md) e [R2_REFERENCE_MODEL.md](docs/temporal-core/R2_REFERENCE_MODEL.md).
- **R3:** **READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.** Evidência e limites atuais em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md); benchmarks são Python sintético, sem prova de hardware, runtime Rust ou frame pacing. W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W05/W08/W09 têm cobertura parcial/não comparável explicitada.
- **R4:** IN PROGRESS — NOT APPROVED. A auditoria histórica está em [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md); o addendum de 30/11/2026 registra o candidato consolidado PR #1353 HEAD `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`, CI #46420151895 IN PROGRESS (R3 490/490 Linux/Windows; R2 256/256 Linux/Windows; corpora equivalentes; hygiene/quality PASS), além das disposições R4-010/C, R4-011 e R4-012 e limites residuais. R4-001: relatório recebido e triado para SHA `2fbfdb3412f6172902ba3cc330571ddb72ea4eab`; a revisão de acompanhamento do candidato consolidado `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9` e a aceitação formal do gate permanecem pendentes. R4-010/011/012 têm disposições/correções candidate-local no HEAD `d2425744d1c1c10bb2f2e3c6c5110cc437d913c9`; revisão independente e aceitação formal pendentes. W05 permanece PARTIAL, snapshots W09 são candidate-local, W06 UNKNOWN e W07 UNKNOWN/BLOCKED. R5 continua BLOCKED; nenhum código de produção CHRONOS/V2 é autorizado.
- **Produção:** nenhum código de produção CHRONOS/V2 está autorizado antes da aprovação R5.
- **PRs legadas:** PRs abertas anteriores ao V2 foram encerradas sem merge, preservando histórico e branches. O trabalho legado não será incorporado automaticamente à V2.

A política de revisão externa e validação sem hardware físico está em [VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md): Gemini é o revisor externo padrão quando solicitado, e emuladores de referência são acionados seletivamente em impasses semânticos/técnicos, bugs e incompatibilidades de jogos; consoles físicos e equipamentos de captura não são pré-requisitos.

A baseline V1 foi congelada no commit `207ccc4cebbc4f8c0aed45c68262eae963491689` (23/11/2026). O inventário foi reconfirmado contra código e documentação desse SHA; drift documental, limites e incertezas estão registrados na matriz de evidências.

A direção recomendada para o CHRONOS está documentada como **híbrido mínimo**, ainda sujeita a contratos, modelo de referência, protótipos descartáveis, revisão externa Gemini e aprovação arquitetural. A proposta não é autorização de implementação.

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
- [Política de validação e revisão externa](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md) — revisão Gemini, publicação em main, ZIP por SHA, ausência de hardware físico e uso seletivo de emuladores.
- [ADR-0003 — fatia vertical mínima](docs/decisions/ADR-0003-minimal-vertical-slice.md) — decisão de integrar CPU, barramento, VDP e PSG desde o primeiro protótipo.
- [Inventário V1 → V2](docs/architecture/V1_TO_V2_INVENTORY.md) — inventário reconfirmado no SHA congelado.
- [Matriz de evidências da baseline V1](docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md) — fatos, fontes primárias, confiança, divergências, riscos e testes discriminantes.
- [Boundaries observáveis do VDP SMS](docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md) — granularidade temporal, limites conhecidos, testes e prioridades por impacto em jogos.
- [Arquitetura de input e extensões opcionais](docs/architecture/INPUT_AND_ENHANCED_ARCHITECTURE.md) — proposta revisada de controles, sensores, haptics e periféricos virtuais; não autoriza implementação antes de R5.
- [Disposição de escopo R4-003/W05](https://github.com/leonardo201800478/SUN/blob/r4/consolidated-candidate-20261130/SUN-V2/docs/temporal-core/R4_003_W05_SCOPE_DISPOSITION_2026-11-30.md) — FUP-01 PARTIAL, limites não comparáveis e critérios de aceitação.
- [Prompt Gemini de acompanhamento R4](benchmarks/r3/GEMINI_R4_FOLLOWUP_PROMPT.md) — revisão adversarial fixada ao SHA exato do candidato.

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
