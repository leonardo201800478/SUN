# SUN V2

> **GOVERNANÇA VIGENTE — 07/12/2026:** R0 APROVADO; R1 v0.3.21 é o baseline contratual de trabalho, ainda NÃO APROVADO no Gate R1; R2 publicado na `main` pela PR #1580. A auditoria independente Manus no SHA `1518fea3c79a88bea6762c90ce60cb87bdf36b3e` concluiu **B — BLOCKED**: AUD-001 FAIL no oracle primário; AUD-002 FAIL somente em R2-B; AUD-003 PASS focalizado; AUD-004/AUD-006 tiveram interpretações ratificadas pelo responsável; as correções AUD-004/AUD-006 e a precedência temporal foram consolidadas na PR #1605 contra `main`; CI final pendente e reauditoria independente ainda necessária; AUD-005 bloqueia a comparação diferencial de snapshot R2-B; AUD-007 PASS focalizado; AUD-008 reconciliada documentalmente pela PR #1599 (CI #47895689967 SUCCESS), reauditoria pendente. AUD-001 foi parcialmente corrigido pela PR #1593 (merge SHA `66bb3560c2f45bdd0a88cd4f2da346224e8c95ae`; CI #47893017695 SUCCESS), mas a revisão integral identificou uma validação de conversão ainda anterior à guarda; o complemento foi integrado pela PR #1598 (merge SHA `a87403b79ee0a2e81b6086d787c42f539a99b175`; CI #47894698682 SUCCESS). AUD-002/R2-B foi corrigido pela PR #1596 (merge SHA `1787a176010d065e4b89e71dc6b7238eb2c81e4f`; CI #47893990469 SUCCESS). R2 permanece BLOCKED / NÃO APROVADO; R3–R5 e produção continuam bloqueados. R1 v0.3.21 permanece imutável.**

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Continuidade operacional:** [WORK_STATE.md](WORK_STATE.md) registra tarefas ativas, SHA validados, evidências de CI, limites e próximo passo.

**Fase atual:** R0 aprovado; R1 v0.3.21 permanece sem alteração, mas o Gate R1 ainda NÃO está aprovado; R2 publicado na `main`, mas **BLOCKED / NÃO APROVADO** após auditoria Manus B no SHA `1518fea3c79a88bea6762c90ce60cb87bdf36b3e`. Correção integral AUD-001 integrada por #1593 e #1598 (CI #47894698682 SUCCESS); reauditoria independente ainda pendente. Correção candidate-local AUD-002 #1596 integrada após CI PASS. PR #1605 reúne os follow-ups AUD-004/AUD-006 e as correções de precedência; CI final e reauditoria independente ainda pendentes, sem aprovação formal; AUD-005 continua bloqueando equivalência diferencial de snapshots R2-B. A auditoria não executou CI integral nem campanha completa de mutação; não transferir PASS histórico para o SHA auditado. R3–R5 e a primeira fatia vertical SMS permanecem bloqueados. Consulte [correções R2 07/12](docs/temporal-core/R2_AUDIT_2026-12-07_CORRECTIONS.md), [PROJECT_INSTRUCTIONS.md](PROJECT_INSTRUCTIONS.md), [ROADMAP.md](ROADMAP.md) e [WORK_STATE.md](WORK_STATE.md).

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **EM ELABORAÇÃO — v0.3.21 como baseline de trabalho; Gate R1 NÃO APROVADO.** O registro de aprovação de 05/12/2026 (PR #1572/CI #47516641020) é histórico e está supersedido pelo reset vigente de 07/12/2026. O contrato R1 não foi alterado nesta atividade. Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) e o [registro histórico](docs/temporal-core/S1_R1_V0_3_21_CLOSEOUT_REVIEW.md).
- **R2:** **PUBLICADO NA MAIN — BLOCKED / NÃO APROVADO.** PR #1580 (merge SHA `ff187dd4b59b93593282bd7698078c4faf8df3ea`); CI pós-merge #47833816043 SUCCESS no predecessor executável. As implementações iniciais de AUD-001, AUD-003, AUD-004, AUD-005/006 e AUD-007 foram integradas nas PRs [#1582](https://github.com/leonardo201800478/SUN/pull/1582), [#1584](https://github.com/leonardo201800478/SUN/pull/1584), [#1585](https://github.com/leonardo201800478/SUN/pull/1585), [#1586](https://github.com/leonardo201800478/SUN/pull/1586) e [#1587](https://github.com/leonardo201800478/SUN/pull/1587). AUD-002 foi integrado pela [#1583](https://github.com/leonardo201800478/SUN/pull/1583) (397/397 testes; 58/58 mutantes KILLED). AUD-008 foi integrado pela [#1588](https://github.com/leonardo201800478/SUN/pull/1588), merge SHA `516d5c8737d3d03a1ff2aebd08647698d3785183`, CI #47870554968 SUCCESS. Auditoria independente, closeout e aprovação explícita continuam pendentes. Consulte [correções R2 07/12](docs/temporal-core/R2_AUDIT_2026-12-07_CORRECTIONS.md), [R2_TRACEABILITY.md](docs/temporal-core/R2_TRACEABILITY.md) e [R2_REFERENCE_MODEL.md](docs/temporal-core/R2_REFERENCE_MODEL.md).
- **R3:** **NÃO APROVADO** na sequência atual. O pacote anterior READY FOR R4 / NO CANDIDATE SELECTED é histórico; limitações W05/W06/W07/W09 permanecem registradas e devem ser reavaliadas após R1/R2 vigentes. Evidência histórica em [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md).
- **R4:** **NÃO APROVADO** na sequência atual. O relatório anterior, waivers e limitações aceitas permanecem históricos; nova revisão depende da sequência R1–R3 vigente. Consulte [R4_ADVERSARIAL_REVIEW.md](docs/temporal-core/R4_ADVERSARIAL_REVIEW.md).
- **R5:** **NÃO APROVADO** na sequência atual. ADR-0004/0005 e o dossiê R5 anterior permanecem históricos. A baseline proposta do CHRONOS híbrido conservador está em [CHRONOS_IMPLEMENTATION_BASELINE.md](docs/temporal-core/CHRONOS_IMPLEMENTATION_BASELINE.md), publicada pela PR #1569 para deliberação R5; não autoriza produção.
- **Produção:** nenhum novo código CHRONOS/V2 está autorizado antes de R5 vigente. A PR #1368 e demais componentes já publicados permanecem preservados como baseline histórica; não são removidos automaticamente. A máquina SMS integrada continua incompleta: faltam integração coordenada, agenda/dispatcher operacional, admission/watermark global, mapa/decode SMS, snapshot composto, VDP e PSG.
- **PRs legadas:** PRs abertas anteriores ao V2 foram encerradas sem merge, preservando histórico e branches. O trabalho legado não será incorporado automaticamente à V2.

A política de revisão externa e validação sem hardware físico está em [VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md): Gemini é o revisor externo padrão quando solicitado, e emuladores de referência são acionados seletivamente em impasses semânticos/técnicos, bugs e incompatibilidades de jogos; consoles físicos e equipamentos de captura não são pré-requisitos.

A baseline V1 foi congelada no commit `207ccc4cebbc4f8c0aed45c68262eae963491689` (23/11/2026). O inventário foi reconfirmado contra código e documentação desse SHA; drift documental, limites e incertezas estão registrados na matriz de evidências.

A arquitetura CHRONOS **híbrida mínima permanece uma proposta histórica em revalidação**, não uma decisão arquitetural vigente após o reset de 04/12/2026. P-F não foi construído/medido; a composição e a arquitetura temporal devem ser reavaliadas nos gates atuais.

O benchmark S0 da V1 foi encerrado como **não executado** e está fora dos gates do V2. Não procurar ROM OutRun, executar ou corrigir `perf-baseline-s0.ps1`, repetir medições ou criar benchmarks substitutos para preencher essa lacuna.

## Instruções permanentes

As regras oficiais de arquitetura, escopo, pesquisa, gates, Git/PR, CI, testes, agentes, desempenho e validação estão em [PROJECT_INSTRUCTIONS.md](PROJECT_INSTRUCTIONS.md). Em caso de conflito, prevalecem o estado vigente registrado em `ROADMAP.md` e as aprovações atuais dos gates; registros históricos não substituem decisões vigentes.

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
- CHRONOS: arquitetura híbrida mínima permanece proposta para R5; R1 está em elaboração e não aprovado. Avanço limitado, sincronização sob demanda, agenda seletiva, codificação temporal e integração de produção dependem da aprovação sequencial dos gates R1–R5 e, para produção, de R5.

## Roadmap e decisões

- [Roadmap SUN V2](ROADMAP.md) — fases, prioridades, primeira fatia vertical mínima, critérios de validação e política de uso da V1.
- [Política de validação e revisão externa](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md) — revisão Gemini, publicação em main, ZIP por SHA, ausência de hardware físico e uso seletivo de emuladores.
- [ADR-0003 — fatia vertical mínima](docs/decisions/ADR-0003-minimal-vertical-slice.md) — decisão de integrar CPU, barramento, VDP e PSG desde o primeiro protótipo.
- [Inventário V1 → V2](docs/architecture/V1_TO_V2_INVENTORY.md) — inventário reconfirmado no SHA congelado.
- [Matriz de evidências da baseline V1](docs/architecture/V1_BASELINE_EVIDENCE_MATRIX.md) — fatos, fontes primárias, confiança, divergências, riscos e testes discriminantes.
- [Boundaries observáveis do VDP SMS](docs/architecture/VDP_OBSERVABLE_BOUNDARIES.md) — granularidade temporal, limites conhecidos, testes e prioridades por impacto em jogos.
- [Observabilidade e diagnóstico de falhas](docs/architecture/OBSERVABILITY_AND_FAILURE_DIAGNOSTICS.md) — trace essencial RAM-only, persistência pontual em falha/encerramento, limites de panic e integração futura com host/HUD.

## Documentos do Temporal Core

- [Proposta arquitetural do híbrido mínimo](docs/temporal-core/CHRONOS_MINIMAL_HYBRID_SPEC.md) — responsabilidades, mecanismos, invariantes, prototipagem e gates.
- [Avaliação arquitetural](docs/temporal-core/CHRONOS_ARCHITECTURE_EVALUATION.md) — comparação dos modelos e análise técnica.
- [Avaliação estratégica](docs/temporal-core/CHRONOS_STRATEGIC_ASSESSMENT.md) — SWOT, stakeholders, riscos e roadmap.
- [Plano de pesquisa e especificação](docs/temporal-core/RESEARCH_AND_DESIGN_PLAN.md) — perguntas, entregáveis, provas e gates.
- [Fechamento R0](docs/temporal-core/R0_CLOSEOUT.md) — evidências, incertezas e limites da aprovação documental.
- [Fechamento da implementação R2](docs/temporal-core/R2_CLOSEOUT.md) — matriz de critérios de saída, limitações e estado do gate.
- [Rastreabilidade R2 T01–T15](docs/temporal-core/R2_TRACEABILITY.md) — ligação entre propriedades, seções/contratos R1 e testes.
- [Contratos temporais R1](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) — v0.3.21 APROVADA em 05/12/2026; PR #1572, merge SHA `8315d78acb2105be9b02a005d5a2eebb12e2b81a`; issue #1270 encerrada. A aprovação é documental e não autoriza produção antes de R5.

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


> **Registro histórico:** o closeout formal R5 de 30/11/2026 substituiu, à época, o estado R5 BLOCKED registrado em addenda anteriores. O reset de governança de 04/12/2026 supersede esse status para a sequência atual; o closeout e a PR #1364 permanecem apenas como histórico e não autorizam produção.


## R5 — deliberação arquitetural histórica (30/11/2026)

Na sequência anterior, R5 foi registrado como **CLOSED — APPROVED WITH ACCEPTED IMPLEMENTATION LIMITATIONS** em 30/11/2026 e publicado pela PR #1364 (merge SHA `5e709d472044e2555cc4c15644f725314437e3d3`). ADR-0004 e ADR-0005 foram aceitos naquela data. P-F não foi prototipado/medido; essa ausência foi registrada como risco residual para validação da primeira máquina SMS integrada. **Este registro não é aprovação vigente após 04/12/2026.**

## Implementação V2 publicada — 01/12/2026

A PR [#1368](https://github.com/leonardo201800478/SUN/pull/1368) foi merged em `main` pelo merge commit `df79727ae3b55ad375567b198df72c950d3e15e1`.

Escopo publicado:
- workspace Cargo independente em `SUN-V2/` e crates `sun-chronos-time`, `sun-z80-core`, `sun-bus-core` e `sun-z80-bus-adapter`;
- conversões de tempo exatas com resto/fase, preview/commit e restore validado;
- Z80 temporal com M1, NOP, LD A,n e LD (HL),A;
- ledger transacional com WAIT tipado, sample e commit exactly-once;
- 96 vetores diferenciais CHRONOS/R2 e integração no workspace CI.

**CI da PR:** run [#46552335496](https://github.com/leonardo201800478/SUN/actions/runs/46552335496), HEAD validado `97a87c2c67935b7c12fca75fc104720013c060fc`. Rust workspace regression, Rust quality, workflow validation, R2 independente Linux, R2 Python Windows, change impact e higiene documental = PASS. Os jobs de VDP, PSG, YM2413, R3, frame pacing, desktop e Z80 focused legado ficaram SKIPPED e não contam como PASS. CI pós-merge [#46561137759](https://github.com/leonardo201800478/SUN/actions/runs/46561137759), executada no merge SHA `df79727ae3b55ad375567b198df72c950d3e15e1`, = SUCCESS nos jobs aplicáveis; jobs de VDP/PSG/YM2413/R3/frame pacing/desktop/input e Z80 focused legado = SKIPPED.

Esta publicação é uma fatia técnica CHRONOS/Z80, **não** a máquina SMS integrada e não conclui F2. Não há declaração de compatibilidade geral SMS, precisão elétrica, performance ou frame pacing.

Próximos marcos: coordenador CHRONOS + máquina SMS; decode/memória/cartucho; snapshot composto CPU+adapter+CHRONOS; VDP SMS1; PSG SN76489; testes integrados e benchmark antes de congelar representação numérica/agenda.

## Consolidação de Pull Requests

- **#1364:** R5 aprovado e merged em `5e709d472044e2555cc4c15644f725314437e3d3`.
- **#1366 e #1367:** fechadas por consolidação em #1368; conteúdo e commits preservados.
- **#1368:** CHRONOS/Z80 merged em `df79727ae3b55ad375567b198df72c950d3e15e1`; CI pré-merge #46552335496 e CI pós-merge #46561137759 SUCCESS nos jobs aplicáveis.
- **#1369:** atualização documental merged em `d5eef73673c9698b8f1817abd89e1fc987068cd4`.
- **#1334:** fechada por consolidação; os casos S8 CANCELLED/ready_marker/wait_source estão cobertos pelo teste vigente em `test_r4_011_disposition_policy.py`.
- **#1362 e #1363:** fechadas como DEFERRED; GUI/assets e CLI permanecem preservadas em suas branches para fases futuras de host.
- **Estado auditado:** nenhuma PR aberta após a consolidação; branches históricas não foram apagadas.


## CHRONOS coordinator — primeira fundação

A branch `feat/sun-v2-chronos-coordinator-foundation` inicia o crate `sun-chronos-coordinator`, dependente apenas de `sun-chronos-time`. A fatia implementa seleção do limite conservador de avanço e validação dos resultados `Reached`, `StoppedAt`, `Blocked` e `Failed`.

A implementação registra limites simultâneos como conjunto, preserva identidade owner/ID/generation dos limites selecionados e não inventa precedência física. Ela **não** implementa agenda, dispatch, microsteps, avanço de dispositivos, integração SMS nem snapshot composto; portanto não conclui CHRONOS nem F2. Ver [CHRONOS_COORDINATOR_FOUNDATION.md](docs/temporal-core/CHRONOS_COORDINATOR_FOUNDATION.md).


## CHRONOS coordinator — cross-check R2

A PR [#1372](https://github.com/leonardo201800478/SUN/pull/1372) foi merged por squash em `8d5546f3215376378f587d7be835b1f710e63e6c`. A fatia adiciona 12 cenários determinísticos compartilhados entre o oráculo Python R2 e o teste de integração Rust. O escopo é somente a interseção R2-A/R2-T04: target, horizonte seguro inclusivo, obrigações causais e endpoints. Não valida lifecycle de deadlines, conversões de clocks, WAIT, IRQ/NMI, transações completas, snapshots, replay, microsteps ou performance.

A validação de resultados também exige rejeitar `Reached(T)` quando um deadline, boundary externo ou limite causal ainda está pendente exatamente em T. Um horizonte seguro inclusivo isolado não impede `Reached(T)` quando todas as obrigações foram resolvidas. A fundação do coordenador continua sem agenda, dispatch, orquestração de participantes ou integração com a máquina SMS; F2 permanece NOT RUN/BLOCKED.


## Workspace ativo e isolamento da V1

`SUN-V2/Cargo.toml` é o **único workspace Cargo ativo do repositório**, e `SUN-V2/Cargo.lock` é o único lockfile de compilação ativo. A raiz intencionalmente não contém `Cargo.toml` nem `Cargo.lock`; portanto, comandos Cargo sem `--manifest-path SUN-V2/Cargo.toml` devem falhar em vez de descobrir o workspace legado.

Comandos oficiais executados a partir da raiz:

```powershell
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path SUN-V2/Cargo.toml --release --workspace --locked
```

Os fontes V1 continuam nos caminhos históricos `native/` e `rust/` e são preservados para consulta. Manifests e lockfiles V1 que poderiam criar workspaces autônomos foram arquivados/desativados; workflows que compilavam V1 foram retirados de `.github/workflows/` e preservados em `legacy/v1/workflows/`. Nenhum pacote local resolvido pelo workspace V2 pode apontar para fora de `SUN-V2/`.

O índice de arquivos, scripts, workflows e regras de consulta da V1 está em [legacy/v1/README.md](../legacy/v1/README.md). O diretório `docs/` da raiz é documentação histórica V1; documentação normativa ativa fica neste diretório.


## Plataforma e otimização JIT

Windows x64/MSVC é a plataforma primária e exclusiva para testes de runtime, compatibilidade e benchmarks executáveis. A matriz Linux foi retirada dos testes futuros. A adoção de LLVM ORC JIT depende de ganho líquido mensurável contra o interpretador Rust otimizado e de equivalência funcional/temporal. Consulte [política de adoção JIT](docs/performance/JIT_ADOPTION_POLICY.md) e [instruções permanentes](PROJECT_INSTRUCTIONS.md#12-plataforma-primária-e-política-de-adoção-de-jit-decisão-do-responsável--2026-12-01).
