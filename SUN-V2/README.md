> **CANDIDATO DE PRODUÇÃO — 19/12/2026 — PUSH/POP rr:** branch feat/z80-push-pop-rr-20261219 implementa somente os oito encodings base PUSH BC/DE/HL/AF (C5/D5/E5/F5) e POP BC/DE/HL/AF (C1/D1/E1/F1), como continuação direta do fechamento CALL/RET. FACT documental ZiLOG: PUSH 11T (5,3,3), POP 10T (4,3,3), high-first no PUSH e low-first no POP. INFERENCE de software: PUSH M1+T5 CPU-local CHRONOS+duas escritas; POP M1+duas leituras. Nenhuma edge elétrica/sub-T-state é inferida. PUSH AF/POP AF preservam o byte F integralmente.
>
> Snapshot Z80 passa a v13, sem migração das versões 1–12. Testes core cobrem os oito encodings, ordenação, duração, AF e retomada por snapshots; teste SMS machine integra round-trip pela RAM de sistema sob CHRONOS (21 ticks sem WAIT). Documentação da fatia: docs/z80/Z80_EXEC_BASE_PUSH_POP_RR_SLICE.md. **Candidato ainda não aprovado:** fmt, Clippy, testes de crates/workspace, Release, change-impact, R3 exact-source, probes R4 aplicáveis e revisão final ainda precisam PASS no HEAD exato da PR. SKIPPED != PASS. Não fazer merge antes disso.
>
> Escopo fechado: não inclui IX/IY, RST, interrupções, CALL/RET condicionais, I/O, mapper, VDP/PSG ou clock mapping. RAM fora da janela permitida e operações não autorizadas continuam BlockUnresolved; reversibilidade das escritas permanece UNKNOWN. R5/Modelo F, execução serial e CHRONOS como autoridade temporal única permanecem inalterados. G1 DEFERRED; G2 PARTIAL/OPEN; G3 ainda sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 19/12/2026, pós-PR #1863:** `main` = `532e44277b66a1603d4f1b9441f942b395567c01`. PR #1862 (integração de testes `JR cc`/ `DJNZ` no stepper SMS) MERGED no SHA `bdaa969570b26c66c2f00d203068514cce1cad23`; CI pós-merge #50443937277 SUCCESS. PR #1863 (CALL nn/RET) MERGED no SHA atual; CI pós-merge #50445752631 SUCCESS. Na PR #1863, fmt, Clippy `-D warnings`, workspace tests, Release, Linux A08-5, R3 exact-source, documentação/diff hygiene, change-impact, quality aggregate e R4 bus probes PASS no HEAD exato. SKIPPED não foi contado como PASS.
>
> **Z80 — cobertura integrada atual:** `JR e` (0x18), `JR cc` (0x20/0x28/0x30/0x38), `DJNZ e` (0x10), `CALL nn` (0xCD) e `RET` (0xC9). CALL = 17T / M-cycles 4,3,4,3,3; RET = 10T / 4,3,3. Stack CALL high→low; RET low→high. Snapshot v12; versões v1–v11 rejeitadas, sem migração. CALL M3 T4 sem bus e commits de SP/PC são convenções determinísticas do modelo, não afirmações de edges/pinos físicos. WZ/MEMPTR e interrupções durante essas continuações permanecem UNKNOWN. CALL cc/RET cc, PUSH/POP, RST, HALT e demais famílias não estão implementados.
>
> **SMS machine — integração comprovada, escopo limitado:** `sms-machine` executa testes de `JR cc` e `DJNZ` pelo stepper, bridge CHRONOS, adapter e memória. CALL→RET foi exercitado em round-trip usando RAM de sistema `CFFF/CFFE`. Isso valida somente esses caminhos de CPU/memória; não constitui runtime SMS completo nem gameplay. O stepper ainda **não avança os clocks do VDP/PSG**.
>
> **Limites de hardware e gates:** R5/Modelo F; execução serial; CHRONOS como autoridade temporal; `BlockUnresolved` e UNKNOWNs preservados. `PRODUCTION_READ_REGISTRY` e `PRODUCTION_WRITE_REGISTRY` continuam vazios; nenhum decoder SMS nem I/O de produção foi habilitado. VDP data/status, counters, controllers e FM permanecem bloqueados conforme contratos vigentes. PR #1802 (PSG N02 operation-local matrix) continua PROPOSED / NOT ACCEPTED; máscara efetiva não mudou. Não inferir clock ratio, fase, epoch, latch ou edge. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS.
>
> **Próximo trabalho permitido:** concluir a auditoria das evidências N02, dos efeitos de `MemoryWrite` e dos contratos de clock dos dispositivos; selecionar uma única operação VDP/PSG somente quando houver evidência suficiente e decisão explícita do responsável. Não alterar máscaras, autorizações ou clocks por inferência. A próxima família Z80 também deve ser escolhida por workload/contrato documentado, não presumida. Este bloco supersede os snapshots operacionais anteriores; os registros abaixo permanecem como histórico.
>
> ---
>
> **ATUALIZAÇÃO OPERACIONAL — 19/12/2026, após PR #1860:** PR #1860 (`DJNZ e`, opcode `0x10`) MERGED por squash no SHA `8debd398806d441474eba1053991b24af64159ca`. CI pós-merge #50442908147 = SUCCESS no SHA exato; status agregado `success`. Antes do merge, no HEAD final da PR, Rustfmt, Clippy `-D warnings`, testes workspace, Release, documentation patch hygiene, R3 exact-source, Linux A08-5, R4 bus probes e quality aggregate = PASS. Jobs condicionais SKIPPED não foram contados como PASS.
>
> **Z80 — cobertura integrada:** `JR e` (0x18), `JR cc` (0x20/0x28/0x30/0x38) e `DJNZ e` (0x10) implementados no `z80-core`. DJNZ decrementa B com wrapping, preserva F, usa M1=5T/M2=3T e M3=5T apenas quando tomado; snapshots v11. A implementação comita B e PC sequencial em M2 T1 conforme OBSERVATION do traço de netlist; não afirma edge elétrica universal. Isso não declara CPU completa nem compatibilidade de gameplay.
>
> **Limites e gates preservados:** R5/Modelo F; execução serial; CHRONOS como única autoridade temporal; `BlockUnresolved` e UNKNOWNs intactos; nenhuma autorização nova de I/O, decode SMS ou gameplay. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS. Este bloco supersede os snapshots operacionais anteriores; os registros abaixo permanecem como histórico.
>
---

> **ATUALIZAÇÃO OPERACIONAL — 19/12/2026, pós-PR #1858:** baseline de `main` = `e1de84635271dc811e20330915ef2abb22022f4a`. PR #1858 (`JR cc`: JR NZ/Z/NC/C, opcodes 20/28/30/38) MERGED por squash nesse SHA. CI pós-merge #50390339398 = SUCCESS no SHA exato; status agregado `success`. Windows x64 quality/workspace (fmt, Clippy `-D warnings`, testes e Release), Linux A08-5 canonical tests e change-impact classification PASS. Jobs condicionais SKIPPED não foram contados como PASS. Auto-revisão técnica SOLO registrada na PR.
>
> **Z80 — cobertura atualizada:** `JR e` (0x18) e `JR cc` (0x20/0x28/0x30/0x38) implementados no `z80-core`, com displacement assinado, PC com wrapping, flags preservadas, WAIT na leitura do operando e continuação/snapshot/restore. `JR cc` não tomado termina após M1 + leitura do displacement (7T nominais); tomado mantém cinco T-states internos adicionais (12T nominais). Isso não declara CPU completa nem compatibilidade de gameplay.
>
> **Próxima fatia em avaliação:** `DJNZ e` (0x10), ainda NÃO implementado. Referência [ZiLOG UM008001-1000, seção DJNZ,e](https://www.zilog.com/docs/z80/z80cpu_um.pdf): B decrementa em ambos os resultados, flags não são afetadas; 8T quando B=0 e 13T quando B!=0. A implementação deve modelar a microsequência específica documentada: M1 de 5T + M2 de leitura do displacement (3T) totalizam 8T; quando B!=0, M3 acrescenta 5T, totalizando 13T. O decremento de B e a decisão de branch devem ser posicionados no modelo sem inventar uma edge física de latch. Snapshot, WAIT, wraparound e restore exigem testes dedicados.
>
> **Limites e gates preservados:** R5/Modelo F; execução serial; CHRONOS como única autoridade temporal; `BlockUnresolved` e UNKNOWNs intactos; nenhuma autorização nova de I/O, decode SMS ou gameplay. G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento sem runtime SMS integrado/executável; G4–G7 NOT RUN. SG-1000 permanece posterior à estabilização SMS. Não versionar ROM/BIOS. Esta atualização supersede os snapshots operacionais anteriores neste arquivo; os registros abaixo permanecem como histórico.
>
---

> **BASELINE DE CÓDIGO — 18/12/2026:** PR #1842 (`JR e`, opcode `0x18`) MERGED; code merge SHA `49642c229a9d491113b249c4f0c95170ceb428e7`. HEAD validado `72b9edaa5cc97c054a1e917ba53c6a53a2543e6d`; SUN V2 CI #50320437420, R4 bus probes #50320437433 e pós-merge CI #50320822937 SUCCESS. PR #1843 reconciliou a documentação operacional e também foi MERGED.
>
> **IoRead estrutural — etapas concluídas:** PR #1812 MERGED (`IoReadAuthorization` opaca e registry privado vazio em `sun-device-contracts`); PR #1823 MERGED (enforcement em `bus-core`, adapter e CHRONOS bridge). A bridge faz preflight antes de `plan_advance`, clock preview/commit, grant ID e publicação de endpoint/plan; `sample_read_with` é bloqueado para IoRead; stateful read exige staged sample. O guard da SMS machine continua bloqueando antes do decode. `PRODUCTION_READ_REGISTRY` permanece vazio; nenhuma leitura de produção é autorizada.
>
> **Limites de IoRead:** VDP data/status, counters, controllers e FM continuam `BlockUnresolved`. `IoReadT3Inference` permanece INFERENCE. Semantic known bits, electrical drive mask e bus resolution continuam separados; nenhum bit undriven, open-bus, keeper ou pull-up é inventado. Nenhum decoder SMS foi habilitado.
>
> **PR #1802 — PSG N02 operation-local matrix:** OPEN, documental e PROPOSED / NOT ACCEPTED. Revisão técnica COMMENT no HEAD `5f1c829b2131962747a57a2922856d3ce2e53141`: sem blocker para manter a matriz como proposta, mas não é aceitação do responsável nem autorização de código. A máscara efetiva não mudou. A branch continua baseada na baseline antiga `3119520f...` e não está mergeable; precisa ser recriada/retargeted para o main atual e passar os checks documentais no HEAD final. Qualquer mudança de máscara exige decisão explícita do responsável.
>
> **Gates:** R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN. BUS-A07 authority/capability e enforcement fail-closed foram implementados (#1793/#1794/#1812/#1823), mas o registry de produção continua vazio. BUS-A08 A08-1 a A08-4 estão integrados; A08-4 permanece preflight read-only/diagnóstico sobre DeadlineBook. A08-5 foi aceita e implementada na PR #1850 (encoder canônico v1 + SHA-256); [SUN V2 CI #50359795808](https://github.com/leonardo201800478/SUN/actions/runs/50359795808) PASS no HEAD exato `bcb65cfe8aac189b27960c73cc738dfe5e7a703d`: Windows x64 fmt/Clippy/workspace tests/Release, Linux x64 A08-5 canonical tests, workflow validation, V1 isolation, docs hygiene, R3 exact-source, change-impact e quality-gate agregado (incluindo dependência obrigatória do job Linux). Jobs SMS/CHRONOS/R4 não aplicáveis ficaram SKIPPED e não foram contados como PASS. PR permanece aberta para auto-revisão/validação, não mergeada; sem reviewers de terceiros. A08-6 (ledger/publication) permanece DEFERRED. Não existe issuer real, digest de produção, ledger ou publicação de W. BUS-A06/G5 (snapshot composto) permanece separado; gaps de marker capacity, irreversibilidade e INT acknowledge continuam independentes. G3 em andamento, sem runtime SMS executável; G4–G7 NOT RUN.
>
> **Próximo trabalho permitido:** concluir a revisão técnica e obter aprovação do responsável para a PR #1850; não iniciar A08-6 até A08-5 mergeada e closures reais. W permanece ausente/UNKNOWN; não publicar W. Manter PR #1802 como proposta não aceita até decisão explícita do responsável; sua branch precisa ser recriada/retargeted antes de merge. A próxima fatia Z80 não está pré-selecionada; escolher por workload/contrato documentado. Não habilitar I/O, decoder, clocks ou gameplay por inferência.
>
> ---
>
>
>
>
>
>
> **ATUALIZAÇÃO OPERACIONAL — 17/12/2026, pós-merge PR #1830:** `main` = `205efc301672a8dbfb83a580c72ede748f9f8df3` (merge commit de #1830). A implementação ALU-8 com fonte `(HL)` foi integrada após CI aplicável e R4 bus probes SUCCESS no HEAD exato `70562dca1ecd5b946479f673ec02105d41dc9577`. Não declarar CI pós-merge PASS sem workflow executado no merge SHA.
>
> **PR #1830 — MERGED:** branch `feat/z80-alu8-hl-source-20261217`, HEAD integrado `70562dca1ecd5b946479f673ec02105d41dc9577`, merge SHA `205efc301672a8dbfb83a580c72ede748f9f8df3`. Implementa ADD/ADC/SUB/SBC/AND/XOR/OR/CP com fonte `(HL)` (`86/8E/96/9E/A6/AE/B6/BE`) usando M1 + MemoryRead existente; A/F mudam somente no sample T3. Caminho nominal 7T; WAIT reutiliza o contrato atual. Snapshot v3 rejeita v1/v2. `MemoryReadT3` permanece INFERENCE. INC/DEC `(HL)` continua bloqueado para fatia read-modify-write separada.
>
> **PR #1831 — follow-up de cobertura:** aberta e em Draft, branch `review/z80-alu8-hl-findings-20261217`, agora baseada em `main` no merge SHA `205efc301672a8dbfb83a580c72ede748f9f8df3`; HEAD de código antes desta reconciliação documental `04aae05e3e25a43439bf3014172b1c065e6eae5a`. Acrescenta 15 vetores explícitos, preservação F3/F5 para os oito opcodes, WAIT com múltiplos Tw e rejeição de identidade transacional estrangeira. A revisão independente foi favorável, sem findings adicionais. CI `50178521264` concluiu SUCCESS nesse HEAD antes do retarget; a validação após a mudança de base ainda precisa ser executada no HEAD final. `SKIPPED` não é PASS. O status GitHub COMMENTED não invalida o parecer independente.
>
>
> **Limites e gates preservados:** nenhum código CHRONOS, adapter, SMS machine, VDP, PSG ou I/O de produção alterado; `BlockUnresolved` intacto; UNKNOWNs não promovidos; ROM/BIOS não versionadas. R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 em andamento, sem runtime SMS jogável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> ---
>
> **REGISTRO HISTÓRICO — 17/12/2026 (supersedido pelo estado de 18/12/2026):** `main` = `14fa2550af5512098e05889204f4e17da749632d`. Esta nota supersede snapshots operacionais anteriores abaixo; os registros antigos permanecem como histórico. A fonte operacional detalhada é [WORK_STATE.md](WORK_STATE.md).
>
> **PRs recentes:** #1793 (ADR BUS-A07) e #1794 (vínculo contextual owner/generation) estão MERGED, assim como #1798–#1801. PR #1804 (CI fail-closed) está MERGED em `097ddb27d88494b00970d52b8a0ae4febad455e3`; CI #14789 passou no HEAD exato `f7d608fa0bcc78f5d6b41e50ba195c6942b6c9eb`. PR #1807 (teste estrutural de bloqueio IoRead) está MERGED em `14fa2550af5512098e05889204f4e17da749632d`; CI #14806 passou no HEAD exato `b9575e07f9061c4ef9868b655424c4363baa23d8`. PR #1805 foi encerrada como supersedida por #1807. PR #1802 continua OPEN como proposta documental operation-local PSG N02. PR #1808 é esta reconciliação documental. PR #1806 continua OPEN com o ADR de autorização de leitura em revisão técnica; nenhuma leitura de produção foi autorizada.
>
> **CI #1804:** change impact classification, V1 isolation, workflow validation, Windows Rust workspace (fmt, Clippy `-D warnings`, workspace tests e Release), R3 exact-source package e quality aggregate = PASS. Jobs condicionais SKIPPED não são PASS.
>
> **CI #1807:** change impact classification, Windows Rust workspace (fmt, Clippy `-D warnings`, workspace tests e Release) e quality aggregate = PASS. Jobs documentais, CHRONOS, V1, PowerShell e ROM generators foram SKIPPED por escopo; não são PASS.
>
> **Limites de produção:** BUS-A07 production registry permanece vazio; production `IoRead` e `IoWrite` continuam `BlockUnresolved`. PSG N02 permanece test-only; VDP separado. Nenhuma edge física, fase, clock ratio, WAIT ou microtiming foi inferida. Nenhuma ROM/BIOS é versionada.
>
> **Gates:** R5 / Modelo F aprovado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. A primeira fatia continua SMS; SG-1000 somente após estabilização SMS.
>

> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026, baseline de código revisado:** `main` = `0c99c1b6b0e29795db175dc63ff3e2d63b4486c4`. PR #1788 (Z80 `ED OUT (C),r`) e PR #1789 (replay test-only do N02) estão MERGED. PR #1788: HEAD exato `2af01facfeb5e0b10091fd0fb77de20d6ef663ea`, CI #14699 SUCCESS, pós-merge #14700 SUCCESS. PR #1789: HEAD exato `d99d936537a773a654f30226ab30c13b22984655`, CI #14705 SUCCESS, pós-merge #14706 / run [49933790071](https://github.com/leonardo201800478/SUN/actions/runs/49933790071) SUCCESS. SKIPPED nunca é contado como PASS.
>
> **Z80:** sete encodings documentados `ED 41/49/51/59/61/69/79` (`OUT (C),B/C/D/E/H/L/A`) implementados. Prefixo e subopcode usam dois M1; R incrementa em cada fetch; BC fornece o endereço I/O completo; payload é capturado do registrador selecionado. Ciclo I/O nominal de 4T, total 12T sem WAIT externo. `ED 71` permanece não suportado.
>
> **PSG N02 — integração de máquina somente em testes:** PR #1789 substitui o harness sintético `OUT (n),A` pela sequência de instruções do fast-burst N02: `LD BC,$9F7E/$9F7F`, `LD DE,$009F`, `LD HL,$059F`, `LD A,$0A`, depois `OUT (C),B/D/E/H/L/A`. Exercita ambos os aliases e bytes `9F,00,9F,05,9F,0A`, com atenuações `15,0,15,5,15,10` e 12 T-states sintéticos entre os inícios. Tokens fixture são de uso único; ausência/mismatch, data sem latch e stepper read-only continuam bloqueados. O teste reproduz a sequência de instruções, não a ROM binária completa nem gameplay.
>
> **Limites de produção:** o caminho de PSG permanece `cfg(test)`; BUS-A07 production registry segue vazio; `IoRead` e `IoWrite` de produção permanecem `BlockUnresolved`. VDP/PSG não avançam clocks sob CHRONOS. `CpuBridgeCompletion` é somente rendezvous de receipt, não edge física. Latch PSG, `/WR`, clock ratio/fase e scheduling físico VDP continuam UNKNOWN; reversibilidade do efeito continua UNKNOWN. Não generalizar os dois aliases testados para a matriz completa.
>
> **Gates:** R5 aprovado/publicado; G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento, ainda sem runtime SMS executável; G4–G7 NOT RUN. SG-1000 somente após estabilização SMS.
>
> **Próximo gate:** fechar evidência/contrato do resolver BUS-A07 no contexto ativo e os contratos temporais específicos de dispositivos antes de qualquer I/O de produção. Não inferir edges, ratios, fases, epochs ou microtiming; não versionar ROM/BIOS.
>
> ---
>
> **ESTADO OPERACIONAL VIGENTE — 16/12/2026:** `main` base da PR documental #1774 = `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d`. PRs #1767–#1773 MERGED. [PR #1773](https://github.com/leonardo201800478/SUN/pull/1773) (BUS-A07 ledger integration) teve HEAD revisado `1e87198e839459aa66b7a9e973e71ad69cda48a8`, merge SHA `59f0f84fdc7bb5f0d20a70b8d30b2bb0ae4b0d4d` e CI exata #14621 / run `49890309497` SUCCESS. Consulte o link da PR para histórico e checks; não reutilize SHAs intermediários como validação final.
>
> **BUS-A07 — autorização tipada de I/O:** PR #1772 (contrato neutro) e PR #1773 (integração ledger/adapter/bridge) estão MERGED. `IoWrite` exige exatamente um marker 0, boundary `IoWriteOperationCompletion` e `IoCommitAuthorization` opaco vinculado a profile/device/operation/port/evidence/owner. O bridge valida owner/port antes de avançar MachineTime; bus-core revalida; descriptor/retry/terminal snapshot/restore preservam o mesmo token; Z80 aceita somente o receipt operation-local. `CpuBridgeCompletion` é rendezvous interno, não edge física T3/WR nem sub-T-state. CI #14621 passou fmt, Clippy, testes, Release, isolamento V1, PowerShell, hygiene documental, R3 exact-source e quality/unit; R4 bus probes #117, PSG microbench #121 e temporal benchmark #169 também SUCCESS. Jobs CHRONOS R2/R4-N02 e ROM generators VDP/PSG foram SKIPPED e não são contados como PASS. Registry de produção continua vazio; o coordinator ainda não resolve tokens a partir de `VerifiedAdmissionProfile` nem valida profile/device ativos na máquina SMS composta. Nenhuma entrada VDP/PSG ou operação SMS de produção foi habilitada. `test-fixtures` é não-default e restrita a testes. UNKNOWN permanece `BlockUnresolved`. Gaps independentes de capacidade de markers, irreversibilidade e INT acknowledge continuam separados.
> **BUS-A08:** A08-1, A08-2, A08-3 e A08-4 integrados. A08-4 expõe `WatermarkClosurePreflightReport::inspect(&WatermarkClosureCandidate, &DeadlineBook)`, reutiliza `DeadlineBook::closure_blockers_through(target)` e permanece estritamente read-only/diagnóstico. A matriz sintética cobre os cinco estados bloqueadores em D<T, D=T e D>T, estados terminais, arbitragem de cancelamento, causalidade indeterminada, ordenação determinística e imutabilidade. Não autentica locators, não prova fechamento causal global, não cria issuer/registry real, digest, ledger, publisher ou W de produção. Naquele snapshot de 16/12/2026, A08-5 e A08-6 permaneciam DEFERRED. Esse estado foi supersedido em 18/12/2026 pela implementação de A08-5 na PR #1850; A08-6 continua DEFERRED. BUS-A06/G5 continua independente. Issue #1445 permanece OPEN; W de produção ausente/UNKNOWN.
>
> **Gates:** G0 PASS conforme evidência local registrada na issue #1712. G1 DEFERRED até existir runtime SMS executável; ROM/gameplay/capturas externas continuam proibidos antes desse marco. G2 PARTIAL/OPEN; G3 sem máquina SMS integrada; G4–G7 NOT RUN. Operações sem contrato/evidência suficiente continuam `BlockUnresolved`.
>
> **SMS / próximo foco:** SMS continua primeiro; SG-1000 somente após estabilização SMS. Issue #1506 permanece OPEN: não há decoder SMS I/O de produção nem integração de escrita VDP/PSG autorizada; edge de aceitação VDP e latch PSG permanecem UNKNOWN. Preparar e validar a fatia vertical com os caminhos já sustentados por evidência; não inventar decode, bus drive mask, commit edge, clocks, fases ou microtiming.
>
> **Regra operacional:** toda mudança em branch/PR dedicada, revisão técnica final registrada e checks aplicáveis PASS no HEAD exato. `SKIPPED` nunca equivale a PASS. Preservar determinismo, UNKNOWNs e `BlockUnresolved`; ROMs/BIOS não são versionadas.
>
> **Evidência:** [PR #1767](https://github.com/leonardo201800478/SUN/pull/1767) · [PR #1769](https://github.com/leonardo201800478/SUN/pull/1769) · [CI #14588](https://github.com/leonardo201800478/SUN/actions/runs/49871810265) · [PR #1770](https://github.com/leonardo201800478/SUN/pull/1770) · [CI #14590](https://github.com/leonardo201800478/SUN/actions/runs/49874817405) · [PR #1772](https://github.com/leonardo201800478/SUN/pull/1772) · [CI #14611](https://github.com/leonardo201800478/SUN/actions/runs/49887208163) · [PR #1773](https://github.com/leonardo201800478/SUN/pull/1773) · [CI #14621](https://github.com/leonardo201800478/SUN/actions/runs/49890309497) · [R4 bus probes #117](https://github.com/leonardo201800478/SUN/actions/runs/49890309516) · [PSG microbench #121](https://github.com/leonardo201800478/SUN/actions/runs/49890309494) · [temporal benchmark #169](https://github.com/leonardo201800478/SUN/actions/runs/49890309501) · [PR #1774](https://github.com/leonardo201800478/SUN/pull/1774).

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `e3af9d79e885d62379f2edf36a3608ba20e5fc47`; CI pós-merge #49652338187 SUCCESS (escopo documental). PR #1749 integrada; PRs #1745–#1748 integradas anteriormente. **G0 permanece IN PROGRESS** e bloqueia novo código de produção até confirmação local do clone Windows, Rust 1.100.1 e rollback/disable path. G1 ainda não libera gameplay; G2 segue parcial; G3 ainda não tem máquina SMS integrada. Esta nota supersede os snapshots de estado anteriores.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `430c47373b9fe986f278d88336e00bf948ee59b3`; CI pós-merge #49651669053 SUCCESS. PRs #1745–#1748 integradas. **G0 permanece IN PROGRESS** e bloqueia novo código de produção até confirmação local do clone Windows, Rust 1.100.1 e rollback/disable path pelo responsável. G1 ainda não libera gameplay; G2 permanece parcial (BUS-A06/A07/A08 abertos); G3 ainda não tem máquina SMS integrada. SG-1000 somente após SMS estabilizado. Esta nota supersede os snapshots de estado anteriores.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `b2e0fe950f5edc5a14207e8c7417d96bf7d8b895`; CI pós-merge #49650321471 SUCCESS. PRs #1745, #1746 e #1747 integradas. PR #1748 restringe a emissão de tokens de admissão à camada interna e remove a publicação bruta como API pública. G2 segue parcial; G3 ainda não tem máquina SMS integrada. G0 local-clone UNKNOWN; ROM/gameplay só após runtime SMS executável; SG-1000 posterior à estabilização SMS. Esta nota supersede os snapshots de estado anteriores.

> **ESTADO OPERACIONAL ATUALIZADO — 15/12/2026:** main `b7e220039855b63f3a92efe05e3f63d7c25ba962`; CI pós-merge #49648244039 SUCCESS. PR #1745 (`LD (nn),HL`) e PR #1746 (cálculo puro A(E)) integradas. PR #1747 integra o proof de admissão A(E) para cancelamento/substituição; merge condicionado à revisão final e aos checks aplicáveis PASS no HEAD exato. G2 segue parcial; G3 ainda não tem máquina SMS integrada. G0 local-clone UNKNOWN; ROM/gameplay só após runtime SMS executável; SG-1000 posterior à estabilização do SMS. Esta nota supersede os snapshots de estado anteriores.

# SUN V2

> **R5 APROVADO E PUBLICADO — 14/12/2026:** o responsável aprovou o Modelo F e a execução serial inicial; PR #1711 integrada. O closeout vigente é [R5_CLOSEOUT_20261214.md](docs/temporal-core/R5_CLOSEOUT_20261214.md). Essa aprovação autoriza somente a primeira fatia controlada, não habilita operações cujos contratos permanecem BlockUnresolved.

> **ESTADO OPERACIONAL — 15/12/2026:** main `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; CI pós-merge #49570510212 SUCCESS. PRs #1724–#1737 integradas. BUS-A01/A04 corrigidos (#1724), BUS-A02/A03/A05 implementados (#1725), Z80 ampliado até `LD r,(HL)` (#1737). G0 local-clone UNKNOWN; G1 ROM/gameplay adiado até runtime SMS executável; G2 parcial (BUS-A06/A07/A08 pendentes); G3 em andamento apenas por componentes, sem máquina SMS composta; G4–G7 NOT RUN.

SUN V2 é uma reconstrução independente do emulador SUN, iniciada com o Sega Master System (SMS).

## Estado atual

**Continuidade operacional:** [WORK_STATE.md](WORK_STATE.md) registra tarefas ativas, SHAs validados, evidências de CI, limites e próximo passo.

**Fase atual:** primeira fatia vertical SMS, com A08-4 integrada. G0 PASS conforme issue #1712; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em progresso, sem máquina SMS executável; G4–G7 NOT RUN. `sun-sms-machine` compõe contexto, Z80/bridge CHRONOS, memória, VDP e PSG; stepping cobre M1/MemoryRead e escrita limitada de RAM C000–FFFB. O Z80 inclui `LD r,n`, `LD rr,nn`, `LD (HL),n`, `LD (HL),r`, `LD r,(HL)` e os sete `ED OUT (C),r` documentados. PR #1789 reproduz o fast-burst PSG N02 somente em testes. Isso ainda não é runtime SMS executável: BUS-A07 production registry vazio, `IoRead`/`IoWrite` de produção `BlockUnresolved`, VDP/PSG sem clock integrado sob CHRONOS, A08-5 aceita e implementada na PR #1850 (encoding binário canônico v1 + SHA-256); A08-6 (ledger/publication) permanece DEFERRED e W de produção UNKNOWN. Issue #1506 OPEN; não promover edges, decode ou clock mapping sem evidência.

- **R0:** aprovado no escopo documental em 24/11/2026. Consulte o [parecer R0](docs/temporal-core/R0_CLOSEOUT.md) e a [issue #1267 encerrada](https://github.com/leonardo201800478/SUN/issues/1267).
- **R1:** **APROVADO — v0.3.22.** Consulte [R1_TEMPORAL_CONTRACTS.md](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) e [R1_V0_3_22_CLOSEOUT.md](docs/temporal-core/R1_V0_3_22_CLOSEOUT.md).
- **R2:** **APROVADO — v0.3.22**, no escopo do oracle independente SMS-NTSC. Closeout [R2_CLOSEOUT_V0_3_22_20261209.md](docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md), base auditada `ddfb19b7688f45e47aaed84d0968a998b202c231`, CI [#48209502800](https://github.com/leonardo201800478/SUN/actions/runs/48209502800) SUCCESS e PR #1629 merge SHA `fae7501cb2b56149211ad9f525e7b98f1ff09e41`. R2-B é derivado e não é segundo oracle; não reivindica equivalência diferencial integral de snapshot/replay.
- **R3:** **APROVADO COM LIMITAÇÕES ACEITAS** no snapshot main `96facb4635fd0b4a7f014df153633d1a9df88de1`. CI #48930902013 no HEAD validado `1dce14e...`: 540/540 testes R3 PASS e C16 com 96 pontos pareados P-A/P-D. FUP-01 PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 CANDIDATE-LOCAL; NO CANDIDATE SELECTED. Ver [R3_CLOSEOUT.md](docs/temporal-core/R3_CLOSEOUT.md) e [R3_C16_RESOURCE_AUDIT.md](docs/temporal-core/R3_C16_RESOURCE_AUDIT.md).
- **R4:** **APROVADO COM LIMITAÇÕES ACEITAS** por decisão do responsável em 14/12/2026. N02 aceita somente as sequências documentadas/testadas de PSG/VDP; UNKNOWNs e `BlockUnresolved` permanecem. BUS-A01/A04 são gaps reproduzidos e não corrigidos, com critérios obrigatórios na matriz R5.
- **R5:** **APROVADO E PUBLICADO** pela PR #1711; Modelo F e execução serial inicial aceitos. A execução de produção é pós-R5 e segue G0–G7, com gates por operação/perfil.
- **Produção:** R5 aprovado; G0 PASS, G1 DEFERRED, G2 PARTIAL/OPEN e G3 sem máquina SMS integrada. A08-4 read-only está integrada; A08-5 aceita e implementada na PR #1850; A08-6 permanece DEFERRED. Issue #1506 mantém decoder I/O e integração de escritas VDP/PSG bloqueados até evidência discriminante. Snapshot/replay composto, gameplay e desempenho integrado seguem em gates próprios.
- **PRs legadas:** PRs abertas anteriores ao V2 foram encerradas sem merge, preservando histórico e branches. O trabalho legado não será incorporado automaticamente à V2.

A política de governança proporcional ao risco está em [RISK_PROPORTIONAL_GOVERNANCE.md](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md). A política de validação e auto-revisão em modelo SOLO está em [VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md): o único implementador realiza revisão adversarial interna; revisões de terceiros não são solicitadas nem exigidas. Emuladores de referência são fontes de observação comparativa seletiva, não revisores ou aprovadores; consoles físicos e equipamentos de captura não são pré-requisitos.

A baseline V1 foi congelada no commit `207ccc4cebbc4f8c0aed45c68262eae963491689` (23/11/2026). O inventário foi reconfirmado contra código e documentação desse SHA; drift documental, limites e incertezas estão registrados na matriz de evidências.

A arquitetura CHRONOS **híbrida mínima F é a decisão vigente aprovada em R5 e publicada pela PR #1711**. P-F não foi prototipado/medido; não há alegação de superioridade de desempenho. A composição integrada será validada na primeira fatia vertical SMS sob G3; tipos concretos e estrutura física de agenda permanecem adiados conforme as ADRs aprovadas.

O benchmark S0 da V1 foi encerrado como **não executado** e está fora dos gates do V2. Não procurar ROM OutRun, executar ou corrigir `perf-baseline-s0.ps1`, repetir medições ou criar benchmarks substitutos para preencher essa lacuna.

## Estratégia de produto e compatibilidade

A direção do produto, os critérios de priorização e o uso de referências comparativas estão formalizados em:
- [Estratégia de produto, desempenho e compatibilidade](docs/product/PRODUCT_AND_COMPATIBILITY_STRATEGY.md).
- [Política e matriz de emuladores de referência](docs/research/REFERENCE_EMULATOR_RESEARCH_POLICY.md).
- [Auditoria técnica Genesis Plus GX](docs/research/GENESIS_PLUS_GX_TECHNICAL_AUDIT.md).
- [Matriz de compatibilidade de jogos](docs/testing/GAME_COMPATIBILITY_MATRIX.md).

Esses documentos ampliam a estratégia de pesquisa e validação, sem alterar a prioridade SMS-first, os gates R0–R5 ou a proibição de produção antes de R5.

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
- CHRONOS: arquitetura híbrida mínima permanece proposta para deliberação R5; R1 e R2 v0.3.22 estão aprovados. O trabalho atual segue R3 → R4 → R5. Avanço limitado, sincronização sob demanda, agenda seletiva, codificação temporal e integração de produção só podem ser congelados/autorizados conforme decisão vigente de R5.

## Roadmap e decisões

- [Governança proporcional ao risco](docs/governance/RISK_PROPORTIONAL_GOVERNANCE.md) — evidência suficiente, classificação de risco, testes e critérios de parada.
- [Roadmap SUN V2](ROADMAP.md) — fases, prioridades, primeira fatia vertical mínima, critérios de validação e política de uso da V1.
- [Política de validação e auto-revisão SOLO](docs/validation/VALIDATION_AND_EXTERNAL_REVIEW_POLICY.md) — auto-revisão interna, validação por CI no SHA exato, ausência de hardware físico e uso seletivo de emuladores como referências.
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
- [Fechamento R2 v0.3.22](docs/temporal-core/R2_CLOSEOUT_V0_3_22_20261209.md) — closeout vigente do oracle independente e suas limitações.
- [Rastreabilidade R2 T01–T15](docs/temporal-core/R2_TRACEABILITY.md) — ligação entre propriedades, seções/contratos R1 e testes.
- [Precheck da reauditoria R2 — 08/12/2026](docs/temporal-core/R2_REAUDIT_PRECHECK_2026-12-08.md) — evidência, ratificação AUD-005 e findings preliminares ainda abertos.
- [Brief de auditoria independente R2](verification/r2_reference/ANTIGRAVITY_AUDIT_BRIEF.md) — escopo e método de revisão adversarial.
- [Prompt Manus — resolução das lacunas R2](verification/r2_reference/MANUS_R2_GAP_RESOLUTION_PROMPT.md) — instrução operacional para confirmar/refutar R2-RA-001, tratar R2-RA-006 e entregar PR isolada.
- [Contratos temporais R1](docs/temporal-core/R1_TEMPORAL_CONTRACTS.md) — contrato vigente v0.3.22, aprovado no closeout [R1_V0_3_22_CLOSEOUT.md](docs/temporal-core/R1_V0_3_22_CLOSEOUT.md).

## Localização do código de produção

**O código-fonte Rust do SUN V2 está em `SUN-V2/crates/`.** Esse é o diretório dos crates que compõem a implementação V2; não confundir com o código legado/V1 existente fora de `SUN-V2/`. O workspace Cargo que reúne esses crates está em `SUN-V2/Cargo.toml`.

Crates atualmente presentes no workspace:

- `SUN-V2/crates/chronos-time/`: tipos e operações fundamentais de tempo virtual.
- `SUN-V2/crates/chronos-coordinator/`: coordenação CHRONOS e contratos de admissão/fechamento temporal.
- `SUN-V2/crates/z80-core/`: núcleo e estado arquitetural do Z80.
- `SUN-V2/crates/z80-bus-adapter/` e `SUN-V2/crates/z80-chronos-bridge/`: integração temporal e de barramento do Z80.
- `SUN-V2/crates/bus-core/`: abstrações do barramento.
- `SUN-V2/crates/sms-memory/`: memória do Master System.
- `SUN-V2/crates/sms-vdp/`: Video Display Processor do SMS.
- `SUN-V2/crates/sms-psg/`: áudio PSG do SMS.
- `SUN-V2/crates/observability/`: observabilidade e diagnóstico.

O código de cada crate fica em seu subdiretório `src/`; seus testes unitários ficam junto ao código (módulos `#[cfg(test)]`) e/ou nos diretórios de teste definidos pelo próprio crate. A documentação técnica e os registros de decisão ficam em `SUN-V2/docs/`; testes de integração e ferramentas específicas ficam nos diretórios próprios do workspace.

**Estado de integração:** a presença desses crates não significa que exista uma máquina SMS completa ou runtime de gameplay validado. A integração CHRONOS + Z80 + barramento/memória + VDP + PSG continua sujeita aos gates e à validação descritos neste README, no `ROADMAP.md` e no `WORK_STATE.md`. Não trate componentes isolados como emulador SMS pronto.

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


## Licensing status — SUN-CNR 1.0 active

SUN V2 Covered Materials are distributed prospectively under [SUN-CNR 1.0](LICENSE), effective 2026-12-15. The Licensor named in the operative text is Leonardo da Silva Paiva; the selected venue is Volta Redonda, State of Rio de Janeiro, Brazil. The owner confirms that third parties reviewed the text under Brazilian legal requirements.

The license permits non-commercial study, execution, modification, forks and free redistribution. All Commercial Use is prohibited without prior, express written authorization. The root repository `LICENSE` remains MIT for legacy V1 and materials outside the V2 scope. Earlier MIT grants are preserved and are not revoked retroactively. Third-party materials remain under their own terms. See [the licensing ADR](docs/legal/SUN_CNR_LICENSE_ADR_20261214.md) and [transition record](docs/legal/LICENSING_TRANSITION_AND_COMPATIBILITY.md).


### Estado atual da integração SMS — 17/12/2026

Naquele snapshot de 17/12/2026, A08-5/A08-6 continuavam DEFERRED e não bloqueavam componentes que não publicassem W; A08-5 foi implementada posteriormente na PR #1850, enquanto A08-6 continua DEFERRED. A ADR BUS-A07 de autoridade contextual foi aceita e integrada pela PR #1793; `sun-device-contracts` é a autoridade única de admissão I/O e `sun-sms-machine` vincula a capability ao contexto ativo. A implementação contextual foi integrada pela [PR #1794](https://github.com/leonardo201800478/SUN/pull/1794), merge SHA `008d05f97e0582dff84cb5329dc7371fbe156c17`; checks aplicáveis no HEAD da PR e CI pós-merge PASS. Jobs SKIPPED não foram contados como PASS.

G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 em andamento: existe composition root `sun-sms-machine`, mas ainda não há runtime SMS executável; G4–G7 NOT RUN. O registry de produção BUS-A07 permanece vazio e production `IoRead`/`IoWrite` continuam `BlockUnresolved`. PSG N02 permanece test-only; VDP separado. UNKNOWNs de hardware, edges físicas, clocks, ratios, fases, epochs e microtiming não são promovidos. ROMs/BIOS permanecem locais; SG-1000 somente após estabilização SMS.
