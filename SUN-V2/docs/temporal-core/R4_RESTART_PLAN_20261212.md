# SUN V2 — R4 restart plan and active adversarial review

**Gate:** R4 — revisão adversarial de contratos, oráculo, protótipos, evidências, riscos e performance
**Estado:** IN PROGRESS — NOT APPROVED
**Início:** 12/12/2026
**Base de gates:** R1 v0.3.22 APPROVED; R2 v0.3.22 APPROVED; R3 APPROVED WITH ACCEPTED LIMITATIONS
**R3 evidence snapshot:** main merge `96facb4635fd0b4a7f014df153633d1a9df88de1`; validated PR HEAD `1dce14e51407ff74855a020784a139cd29817b9b`; CI #48930902013 SUCCESS.
**Autoridade:** iniciado sob a delegação de autoridade total do responsável e a autorização explícita para começar R4 imediatamente após R3.
**Produção CHRONOS/V2:** NÃO AUTORIZADA antes da aprovação vigente de R5.

## 1. Objetivo e limite

Reavaliar adversarialmente a base normativa e experimental atual, sem reabrir R1/R2 por rotina e sem promover protótipos descartáveis para produção. R4 deve descobrir contradições, lacunas que alterem a decisão arquitetural, riscos de implementação e alegações que excedam a evidência.

R4 não seleciona automaticamente P-A/P-D/P-E. R3 terminou com **NO CANDIDATE SELECTED**. R5 continua sendo o gate que decide arquitetura, representação, estrutura de agenda, interfaces e plano de integração.

## 2. Referências imutáveis de entrada

- R1: `docs/temporal-core/R1_TEMPORAL_CONTRACTS.md`, versão v0.3.22 e closeout vigente.
- R2: `docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md`, oráculo independente SMS-NTSC.
- R3: `docs/temporal-core/R3_CLOSEOUT.md`, `R3_V0_3_22_EXECUTION_PLAN.md`, `R3_C16_RESOURCE_AUDIT.md`, `R3_OWNER_ACCEPTANCE_LIMITS_20261209.md`, matrizes FUP-01/W05/W03-W04/W06-W09 e artefatos CI do SHA acima.
- Baseline proposta: `docs/temporal-core/CHRONOS_IMPLEMENTATION_BASELINE.md`. É hipótese técnica para deliberação R5, não decisão aprovada.
- Histórico R4: `docs/temporal-core/R4_ADVERSARIAL_REVIEW.md`. Findings, waivers e closeout de 30/11 são histórico; devem ser revalidados contra R1 v0.3.22/R2 v0.3.22/R3 vigente, não copiados como status atual.

## 3. Frentes de revisão adversarial

### R4-A — semântica temporal e representação

- Confrontar progresso local, horizonte seguro, watermark global, conversões exatas, resto/fase e avanço limitado.
- Verificar intervalo representável, overflow checked, comportamento de conversão e limites de perfil sem assumir que `MachineTime(u128)` já foi aprovado.
- Separar custo de conversão, comparação racional, avanço e snapshot. Microbenchmarks antigos só valem para os workloads/SHAs descritos.
- Verificar que nenhum caminho usa ponto flutuante como verdade temporal ou descarta resíduo/fase.
- Resultado esperado: hipóteses sustentadas, refutadas ou mantidas UNKNOWN; nenhuma seleção de representação por preferência.

### R4-B — deadlines, causalidade e simultaneidade

- Confrontar publicação, cancelamento, claim, dispatch e completion com R1 §16.5.
- Verificar a precedência causal entre C<D, C=D e C>D; conferir que o atraso operacional do dispatcher não reabre janela de cancelamento.
- Revalidar classes de participantes, admission frontier, watermark e atomicidade antes de mutação.
- Preservar W06 físico UNKNOWN e W07 relação B/C UNKNOWN/BLOCKED. Microstep é ordem lógica de software, não fase física.
- Nenhuma ordem de inserção, thread, dispatcher ou host pode resolver conflito físico não comutativo sem evidência.

### R4-C — transações, WAIT/TW e exactly-once

- Revisar o descritor normativo R1 §7: identidade/geração, origem, perfil, instante, marcos, progresso, WAIT, amostragem, commit e efeitos irreversíveis.
- Reavaliar a ambiguidade histórica R4-010: se/como o contrato distingue marcador COMMIT, efeito irreversível e fronteira de cancelamento; não presumir que um teste compartilhado entre R2/P-A prova a interpretação normativa.
- Distinguir TW automático do Z80, WAIT externo e WAIT de fixture.
- Verificar retomada, cancelamento, falha e recovery sem repetir/omitir efeitos.

### R4-D — snapshots, restore e replay

- Verificar identidade de máquina/perfil, cursores, lotes aceitos, ledger de efeitos e transações pendentes.
- Preservar R2 como único oracle independente; R2-B é derivado.
- P-D/P-E W09 permanece CANDIDATE-LOCAL e não representa snapshot integral SMS.
- Invalid restore/replay deve falhar atomicamente; UNKNOWN/NOT COMPARABLE não pode ser convertido em PASS.

### R4-E — desempenho, memória e evidência

- Reavaliar os artefatos C16 por SHA, ambiente, schema, cardinalidade, amostras e comparabilidade.
- O novo C16 P-A/P-D mostra maior custo p50 de P-D na maioria dos workloads sintéticos de lifecycle/microstep. Tratar como observação localizada; não selecionar candidato nem extrapolar para Rust.
- CPU-time Windows permanece SKIPPED_COARSE_RESOLUTION; tracemalloc não mede churn total, native heap ou RSS.
- Nenhum benchmark sintético prova 60 FPS, frame pacing, input-to-photon, áudio integrado ou performance de runtime.

### R4-F — isolamento e fronteiras do host

- Confirmar que CPU, barramentos, VDP, PSG, IRQ/NMI, snapshots/replay e autoridade temporal permanecem no backend Rust.
- Slint, WGPU, CPAL, SDL3, VSync e SO não controlam tempo virtual nem executam instruções.
- Integração do host permanece coarse-grained; não introduzir callbacks por instrução/ciclo.

## 4. Matriz inicial de triagem

| ID | Área | Estado inicial | Pergunta adversarial | Evidência/saída exigida |
|---|---|---|---|---|
| R4-N01 | Representação/overflow | PASS WITH LIMITATION — R5 PRECONDITION | Os limites de `MachineTime(u128)`, conversões checked e resto/fase estão demonstrados para os domínios/perfis pretendidos? | Aritmética checked e vetores extremos passaram; unidade/epoch e horizonte máximo por perfil ficam para R5 |
| R4-N02 | COMMIT/irreversibilidade | OPEN — HIGH / R5 PRECONDITION | R1 v0.3.22 permite fronteira de irreversibilidade coincidente com COMMIT ou exige strict-after? | R2/P-A tratam COMMIT como irreversível; R3 exige boundary strict-after; R5 precisa mapear por operação e testar fronteiras coincidentes/laterais |
| R4-N03 | W06/W07 | PASS WITH ACCEPTED LIMITATION | A proposta arquitetural evita depender de fase física ou precedência B/C não demonstrada? | P-D/P-E retornam Indeterminate para UNKNOWN/ciclos; W06/W07 físicos continuam UNKNOWN/BLOCKED |
| R4-N04 | W09 snapshot/replay | ACCEPTED CANDIDATE-LOCAL | Alguma proposta R5 depende indevidamente de snapshot integral ou equivalência P-D/P-E→R2? | Módulo e testes declaram P-D/P-E candidate-local; não é snapshot integral SMS |
| R4-N05 | C16/performance | OBSERVATION — SYNTHETIC | As comparações são equivalentes, reproduzíveis e não usadas para inferir runtime Rust? | 96 pontos P-A/P-D equivalentes; P-D mais lento na maioria das operações; sem extrapolação Rust |
| R4-N06 | Independência R2 | PASS WITH SCOPE | R2 permanece isolado e é o único oracle independente? | R2 usa modelo/package próprio; R2-B é derivado; hashes protegidos PASS |
| R4-N07 | Host/time isolation | PASS BY CURRENT STRUCTURAL SEPARATION | Nenhum host/renderer/audio/input altera o tempo virtual ou a execução de hardware? | Workspace V2 contém somente crates backend/benchmarks; host ainda não integrado, portanto runtime não validado |
| R4-N08 | WAIT/TW, IRQ/NMI/acknowledge | PASS WITH SCOPE — R5 PROFILE/INTEGRATION PRECONDITION | R1/R2 separam fontes de WAIT, amostragem CPU, NMI/INT e efeito do acknowledge? | R2 abstrato cobre TW/WAIT/IRQ; WAIT físico e efeito/commit SMS permanecem UNKNOWN; Z80 production integration ainda não existe |
| R4-N09 | TransactionBook lifecycle/exactly-once | PASS WITH SCOPE — R5 BUS/Z80 INTEGRATION PRECONDITION | SAMPLE/COMMIT, retries, failure/recovery e TW/WAIT preservam prefixo e identidade? | R3 shared tests cobrem lifecycle/ledger/recovery; não é Z80 real, bus físico ou global A(E) |

Os estados acima são uma triagem inicial, não findings finais. Cada finding deverá registrar severidade, arquivo/função/teste, reprodução, impacto, status e disposição.

## 5. Método e evidência

1. Fazer leitura estática dos contratos R1, implementação do oracle R2, protótipos R3, testes, fixtures, corpora, runners e artefatos.
2. Executar somente testes discriminantes que respondam a uma hipótese/finding material. Reutilizar resultados válidos do SHA exato; não repetir campanhas integrais sem mudança ou risco novo.
3. Para cada claim, classificar FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
4. Vincular PASS/FAIL/BLOCKED/NOT RUN/SKIPPED ao SHA e ambiente exatos.
5. Não modificar R1/R2 nem código de produção CHRONOS/V2 nesta fase.
6. Fazer revisão adversarial interna do próprio diff e do relatório antes do closeout.

## 6. Política de inspeção externa

Nenhuma inspeção externa será solicitada durante a execução de R4. Ao final de R4, avaliar se existe questão material cuja validação independente possa alterar a decisão do gate ou reduzir risco não coberto por CI, testes, rastreabilidade e revisão interna. Se não existir, registrar a justificativa e encerrar sem revisão externa. Se existir, publicar primeiro o pacote exato na main e só então solicitar a inspeção. Gemini permanece opção padrão quando uma revisão externa for realmente necessária.

## 7. Critérios de saída R4

- R4-A a R4-F revisados no escopo vigente.
- Findings críticos/materiais resolvidos ou aceitos formalmente com justificativa, risco residual e gatilho de reabertura.
- UNKNOWN, PARTIAL, NOT COMPARABLE, CANDIDATE-LOCAL, SKIPPED e NOT RUN preservados.
- Relatório vinculado ao SHA exato e CI aplicável.
- Decisão explícita do gate R4, com limites e decisão de candidato claramente separados.
- R5 só inicia após R4 aprovado. Nenhuma produção CHRONOS/V2 antes de R5 aprovado.

## 8. Estado inicial

**R4 IN PROGRESS — NOT APPROVED.** Disposições iniciais N01–N09 em `R4_INITIAL_FINDINGS_20261212.md`: N01 PASS WITH LIMITATION; N02 OPEN — HIGH/R5 PRECONDITION; distinguir A(E) global da boundary local; N03 PASS WITH ACCEPTED LIMITATION; N04 CANDIDATE-LOCAL; N05 SYNTHETIC OBSERVATION; N06 PASS WITH SCOPE; N07 PASS BY STRUCTURAL SEPARATION; N08 WAIT/TW/IRQ/NMI/ack PASS WITH SCOPE; N09 TransactionBook lifecycle/exactly-once PASS WITH SCOPE. R4-011/S8-S9/preflight e R4-012/canonicalização/restore foram revalidados nos limites candidate-local. Prioridade imediata: resolver R4-N02 com COMMIT reversível, boundary coincidente, boundary posterior e cancelamento no frontier; depois mapear as operações de barramento SMS e validar restore/replay de transações pendentes.


---

## 7. Checkpoint posterior ao modelo abstrato N02 — 12/12/2026

PR #1671 foi integrada por squash. O pacote `verification/r4_n02/` agora demonstra, em escopo sintético, a composição entre A(E) global e boundary local, com 27/27 testes em Windows x64 e 27/27 em Ubuntu 24.04. PR CI #48937761665 e main push CI #48937949248 passaram nos SHAs exatos registrados em `WORK_STATE.md`.

**O que avançou:** fronteira global completa, conversão racional exata, precedência de invariantes estruturais, precedência de A(E) sobre classificação local, distinção KNOWN_NONE/DECLARED/UNKNOWN, boundary coincidente atômica e cancelamento antes/no/depois da boundary.

**O que não foi resolvido:** semântica de compatibilidade software por operação/dispositivo/perfil SMS1; integração da boundary local com participantes reais de A(E); efeitos observáveis de SAMPLE/COMMIT ainda não reconciliados entre referências. Mesen2 é uma implementação comparativa, não autoridade absoluta.

### Próxima fatia obrigatória

1. Manter a matriz operation/device/profile limitada aos perfis e operações relevantes ao conjunto de jogos SMS suportado.
2. Para cada operação, registrar o comportamento software-visível de SAMPLE/COMMIT, efeitos, cancelamento e snapshot conforme documentação e implementações de referência.
3. Vincular conclusões a fontes técnicas e a versões/commits exatos de emuladores; classificar divergências e UNKNOWN sem votação por maioria.
4. Usar Mesen2, MAME, ares e Gearsystem seletivamente como referências comparativas independentes, conforme o subsistema e a questão investigada.
5. Revisar o ledger Rust contra as semânticas de compatibilidade estabelecidas, sem alterar produção antes de R5. Não exigir captura ou comparação com console físico.

R4 permanece IN PROGRESS / BLOCKED. N02 OPEN/HIGH; R5 BLOCKED. Não selecionar candidato nem iniciar implementação de produção.


---

## Addendum — matriz SMS1 publicada, inventário parcial (12/12/2026)

A primeira versão documental da matriz operation × device × profile foi publicada em [R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md](R4_SMS1_OPERATION_BOUNDARY_EVIDENCE_MATRIX_20261212.md) e vinculada a R4_N02/WORK_STATE.

**Resultado:** PARTIAL INVENTORY. A matriz separa:
- fronteiras de CPU/barramento estabelecidas pelo Zilog;
- interface software-visível documentada pelo manual Sega;
- observações de reverse engineering e fontes de emuladores;
- aceitação interna e irreversibilidade ainda UNKNOWN por dispositivo/perfil.

O PAL VA1 / 171-5534 / 315-5216 / 315-5124 (315-5204 alternative in parts inventory; population unresolved) é usado como âncora documental específica. PAL VA3, Japanese SMS1 e export NTSC permanecem perfis separados; região isolada não resolve identidade de hardware.

### Próxima ação após o inventário

Executar o protocolo PSG differential já existente, sem criar novo modelo:
- ares v148 0aafd85789215e84e1e43415c07d4c88461b7899;
- MAME master 20d278a27f121c8ef0ca561622267775fa9cab9d.

A saída só poderá ser classificada como OBSERVATION de compatibilidade entre implementações. Ela não prova o edge físico do PSG integrado. Em caso de divergência, manter integração bloqueada.

**Gate inalterado:** R4 IN PROGRESS / BLOCKED / NOT APPROVED; N02 OPEN/HIGH; R5 BLOCKED. Nenhum código de produção CHRONOS/V2 autorizado.

## 9. VDP source differential checkpoint — 13/12/2026

The PSG emulator-evidence stage is closed with explicit limitations. The next operation/device slice is the SMS1 VDP, documented in [R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md](R4_VDP_OPERATION_BOUNDARY_AUDIT_20261213.md).

The pinned Mesen2/MAME source comparison found divergent software scheduling for VDP data writes (pending available-slot processing versus synchronous data-write handler). This is a material compatibility observation, not physical evidence. The exact 315-5124 acceptance edge remains UNKNOWN; do not map it to T3, generic WR deactivation or the Mesen2 available slot.

**Next bounded work:** build disposable VDP data/control/status/read-buffer and snapshot discriminants. No production integration, R1/R2 edits or candidate selection. Once the VDP operation pass is documented, continue resumable bus transaction/exactly-once and pending-transaction restore/replay review. R4 remains IN PROGRESS — NOT APPROVED; N02 OPEN/HIGH; R5 BLOCKED.


## Closeout consolidation — 14/12/2026

O pacote de revisão foi consolidado em [R4_CLOSEOUT_CANDIDATE_20261213.md](R4_CLOSEOUT_CANDIDATE_20261213.md). Ele reúne as disposições R4-A..F, N01..N09, o inventário N02, a auditoria VDP e os achados BUS-A01..A08.

**Resultado objetivo:** R4-A/B/D/E/F têm disposições com limites explícitos; R4-C foi revisada em nível de fonte e deixou precondições de implementação para R5. O único blocker de gate permanece **N02 OPEN/HIGH**, delimitado às divergências e lacunas de compatibilidade observáveis em software. Os achados BUS-A01..A08 e os testes ainda NOT RUN não são promovidos a PASS; ficam como precondições R5, sem selecionar candidato.

**Próximo trabalho R4 já delimitado:** executar o estímulo PSG 12T existente no Mesen2 pinned e comparar com os artefatos Gearsystem 3.9.27/ares v148; em seguida executar os fixtures VDP existentes nos emuladores pinned, priorizando as sequências discriminantes de escrita consecutiva e escrita seguida de leitura/status. Registrar SHA da ROM, perfil, versão/commit, estado inicial, sequência e observáveis. Não decidir por maioria; reconciliar os resultados com as fontes e os caminhos de implementação.

`BlockUnresolved` permanece aplicável somente às operações/perfis cuja semântica de compatibilidade determinística ainda não esteja estabelecida; isso não exige desconectar operações já caracterizadas. UNKNOWN de edge interno não observável não é, por si só, finding bloqueador nem critério de R4. Não planejar captura física ou aquisição de equipamento.

R4 permanece IN PROGRESS — NOT APPROVED; R5 BLOCKED; nenhum código de produção CHRONOS/V2 autorizado.


## 10. Checkpoint — software-visible N02 differentials completed (14/12/2026)

The two bounded runtime increments named in the 14/12 closeout consolidation are now complete:

1. **PSG 12T fast-burst:** Gearsystem 3.9.27 #49196280138 = 12/12; ares v148 #49196280195 = 6/12; Mesen2 2.1.1 #49210458053 = 12/12, same ROM SHA. The ares difference is explained by its pinned generic SN76489 path and is reconciled for the tested SMS1 volume-latch DATA behavior against the SMS Power software-visible observation. No physical latch edge is claimed.
2. **VDP selected readback fixtures:** #49217162916 PASS in Mesen2 2.1.1 and ares v148 for five exact-ROM scenarios, three cold starts each. The pending-slot vs synchronous source-model difference did not produce a readback divergence in those cases. No physical 315-5124 acceptance edge is claimed.

The complete operation map, exact ROM/source/artifact hashes, residual UNKNOWNs and proposed N02 disposition are in [R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md](R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md).

**Proposed gate disposition:** N02 PASS WITH ACCEPTED LIMITATION, pending explicit owner acceptance. R4 is READY FOR OWNER REVIEW but remains NOT APPROVED. R5 remains BLOCKED. Mapper-specific writes, advanced peripherals, external WAIT, device-side INT acknowledge, active VDP status-flag clearing, exhaustive multi-byte read-ahead, physical internal edges and real-device pending-transaction restore/replay remain UNKNOWN/NOT RUN and are fenced with `BlockUnresolved` until a selected game/profile requires them.

**External review decision:** no external review is requested for this bounded closeout. R4 selects no candidate and authorizes no production code; the claims being closed are limited to reproducible software-visible observations, while physical and untested behavior remains explicitly UNKNOWN. The residual decision is owner acceptance of the stated limits, not a hidden hardware claim. Reopen for external review if a material counterexample or new profile changes the decision.

The next action is owner review/acceptance. No R1/R2 changes, no candidate selection and no production CHRONOS/V2 code.


## 11. Portability correction before N02 owner review — 14/12/2026

The initial VDP differential #49217162916 passed, but its cached ares binary was compiled with the pinned source's default `ARES_BUILD_LOCAL=ON` / `-march=native`. A later cache hit on another runner failed with SIGILL (#49217630918). This demonstrates that the old cache identity was incomplete, not a VDP semantic divergence.

Before closing N02, rebuild ares with `ARES_BUILD_LOCAL=OFF` and `ARES_ENABLE_MINIMUM_CPU=ON` (x86-64-v2), include the CPU baseline/toolchain in the cache and artifact identity, and rerun the five exact-ROM VDP fixtures. Mesen2 remains cached and reusable; its job passed. The R4 closeout candidate is provisional until the portable ares rerun and final-HEAD CI both PASS.


## 12. Portable ares rerun completed — 14/12/2026

The portability correction from section 11 is complete. ares v148 was built once with `ARES_BUILD_LOCAL=OFF`, `ARES_ENABLE_MINIMUM_CPU=ON` and x86-64-v2 baseline in run #49218216596; binary artifact #16719726694, SHA-256 `d84f19ea5da36682efcdb646373d2dbc4aabffb2412332e1280695da7e82744e`. Build identity: GCC 13.3.0, CMake 3.31.6, Ninja 1.13.2, runner CPU Intel Xeon Platinum 8573C.

Final run #49218763768 at exact HEAD `fef5cba24c9a46bf74f112b06fde2bfaa7463931` restored and validated the portable artifact, skipped compilation, migrated the cache to `cmake331-ninja113`, and passed all five VDP fixtures in Mesen2/ares with three cold starts each. Final CI #49218763789 passed the aggregate required status; Rust workspace tests were SKIPPED because no Rust files changed.

**R4 technical evidence is now ready for owner review.** N02 remains a candidate PASS WITH ACCEPTED LIMITATION pending explicit owner acceptance. The remaining physical edges and untested operations/profiles are scoped UNKNOWN/NOT RUN, not hidden PASS. R5 remains BLOCKED until R4 is formally approved.
