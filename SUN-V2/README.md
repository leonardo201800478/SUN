# SUN V2

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Fase atual: R4 — revisão adversarial em andamento, NÃO APROVADA.** R3 está fechado como `READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED`. A PR #1353 consolida as disposições R4-010/C, R4-011 e R4-012 no candidato R3 descartável `a00ef5ef62e0f39a237d8dff5f513f9a6bc1d611`; CI #46341991551 SUCCESS (482/482 R3 Linux/Windows; R2 independente e R2 Python Windows 256/256; corpora canônico/replayable/W05 byte-idênticos). A PR permanece Draft/não mesclada no estado consultado; esse SHA não é ainda o SHA final publicado em `main`. R4-001/BLOCKER aguarda revisão externa Gemini no ZIP do SHA publicado em `main`; Codex review falhou por limite de uso e não produziu parecer. R4-010/P1 tem alternativa C autorizada e implementação candidate-local; R4-011/P1 tem S8/S9 e preflight formalmente dispostos e implementados no candidato; R4-012/P2 cobre canonicalização W09 com snapshots candidate-local. R4-003 permanece PARTIAL; R4-006 permanece limitado a snapshot candidate-local; W06 UNKNOWN e W07 UNKNOWN/BLOCKED. R5 permanece bloqueado; nenhum código de produção CHRONOS/V2 antes de R5.

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **APROVADO** em 24/11/2026. Conteúdo normativo v0.3.18 aprovado no SHA `ac912f342ff303b3fdc554b90d00e85b23d86c76`, publicado pela [PR #1281](https://github.com/leonardo201800478/SUN/pull/1281), merge SHA `88e105d6495f7f5105502e53666a7b0d29f77572`; issue [#1270](https://github.com/leonardo201800478/SUN/issues/1270) encerrada. Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md).
- **R2:** gate **APROVADO E MERGED** pela PR #1283; merge SHA `18b4352e16cf6ab275c4923a30acc3124754a1b0`. CI #10798 validou 256/256 Linux e Windows, mutation checks PASS, Actionlint, higiene documental e worktree CLEAN. Os 11 findings P2 conhecidos foram respondidos e resolvidos. Consulte [issue #1282](https://github.com/leonardo201800478/SUN/issues/1282), [PR #1283](https://github.com/leonardo201800478/SUN/pull/1283), [R2_CLOSEOUT.md](docs/temporal-core/R2_CLOSEOUT.md), [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md) e [R2_REFERENCE_MODEL.md](docs/temporal-core/R2_REFERENCE_MODEL.md).
- **R3:** **READY FOR R4 ADVERSARIAL REVIEW — NO CANDIDATE SELECTED.** Evidência e limites atuais em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md); benchmarks são Python sintético, sem prova de hardware, runtime Rust ou frame pacing. W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W05/W08/W09 têm cobertura parcial/não comparável explicitada.
- **R4:** IN PROGRESS — NOT APPROVED. A auditoria histórica está em [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md); o addendum de 30/11/2026 registra o candidato consolidado PR #1353, CI #46341991551, as disposições R4-010/C, R4-011 e R4-012 e os limites residuais. R4-001/BLOCKER continua aberto até revisão externa Gemini vinculada ao SHA completo publicado em `main`. R4-010/011/012 permanecem OPEN até revisão e aceitação formal. W05 permanece PARTIAL, snapshots W09 são candidate-local, W06 UNKNOWN e W07 UNKNOWN/BLOCKED. R5 continua BLOCKED; nenhum código de produção CHRONOS/V2 é autorizado.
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

## Escopo de plataformas e controles

O objetivo de produto do SUN é chegar ao **Sega 32X**, contemplando SMS, SG-1000, Game Gear, Mega Drive/Genesis, Sega CD e 32X. **Saturn não integra o escopo comprometido**; poderá ser avaliado somente ao final do projeto, se os resultados justificarem.

Na primeira etapa de modelagem, a baseline V1 será consultada para acelerar o entendimento e a cobertura de **SMS, SG-1000 e Game Gear**, sem dependência de runtime, cópia automática ou transferência cega de decisões. SMS permanece a prioridade de estabilização; SG-1000 e GG serão generalizações subsequentes, respeitando os gates e as evidências de cada perfil. Mega Drive, Sega CD e 32X são fases previstas do projeto, não plataformas descartadas.

A camada de entrada/host deverá considerar controles digitais e analógicos, rumble/haptics, giroscópio e acelerômetro, além de detecção de capacidades, USB/Bluetooth, hot-plug, perfis e remapeamento. Esses recursos são capacidades de dispositivos/host: não devem ser simulados como hardware de um console quando o hardware original não os possui. A amostragem de entrada deverá produzir registros determinísticos, com timestamps e reprodução verificável; nenhum dispositivo de entrada, efeito háptico ou sensor poderá comandar o tempo virtual.

## Roadmap e decisões

- [Roadmap SUN V2](ROADMAP.md) — fases, prioridades, primeira fatia vertical mínima, critérios de validação e política de uso da V1.
- [Política de validação e revisão externa](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md) — revisão Gemini, publicação em main, ZIP por SHA, ausência de hardware físico e uso seletivo de emuladores.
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
