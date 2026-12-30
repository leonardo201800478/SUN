> **ARQUIVO HISTÓRICO — 14/12/2026.** Este workflow descreve a organização de produção e os gates no baseline de dezembro. As regras permanentes foram atualizadas desde então em PROJECT_INSTRUCTIONS.md e AGENTS.md; o estado operacional atual está em OPERATIONAL_STATE_20261230.md. Não usar os SHAs, estados de PR ou gates listados abaixo como status atual.

---

> **CURRENT OPERATIONAL STATE — 19/12/2026:** `main` = `0e0482bb79ddb36ddd1ccd1f0674213abccc7e6e`. PR #1882 (consolidated SMS CPU execution drivers) MERGED by squash. Exact PR HEAD `41ab6c08194dd6e2cd0647a09d5f66195e58a20e`; pre-merge CI #15192 and post-merge CI #15193 both SUCCESS on their exact SHAs. Windows fmt/Clippy/workspace tests/Release, Linux A08-5, R3 exact-source, documentation hygiene, change-impact and quality aggregate PASS; SKIPPED jobs are not PASS. PRs #1880/#1881 were closed without merge as superseded. The production workflow is serial: one focused work package, one branch and one active PR; complete review, exact-HEAD applicable checks, merge, and post-merge CI before opening the next production PR. G0 PASS; G1 DEFERRED; G2 PARTIAL/OPEN; G3 IN PROGRESS; G4–G7 NOT RUN. The merged API advances only CPU through CHRONOS and authorized memory; it does not advance VDP/PSG clocks or enable production I/O. Do not begin VDP/PSG clock integration until target profile, frequency/tolerance, ratio, phase/epoch and reset semantics have accepted evidence. Preserve UNKNOWNs and `BlockUnresolved`.

> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026 (prevalece sobre snapshots históricos abaixo):** main `02e2c240ca3e4828dfd37b90aa25d9afcc6f98a0`; PR #1752 (registry/proveniência tipada) e PR #1753 (VerifiedParticipantProgress) MERGED por squash. CI PR #14487 SUCCESS no HEAD `049d189b2e521223c0f197b930b4230a48ce4b3e`; CI PR #14497 SUCCESS no HEAD `8c3ef2f9055cd24c4225cf8e81199ff9972de06e`; checks aplicáveis de fmt, Clippy, workspace tests, release build, documentation hygiene, R3 source package e quality gate SUCCESS; SKIPPED não contado. CI pós-merge #14498 está em execução. G0 PASS. G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN (A06/A08 abertos; A07 parcial); G3 em componentes, sem máquina SMS composta; G4–G7 NOT RUN. A próxima implementação está na branch `production/bus-a07-ae-routing-20261216`, baseada no merge SHA acima. Registry de produção permanece vazio; classes sem evidência continuam `BlockUnresolved`. Nenhum participante, revisão de hardware, clock, razão, conversão, fase ou edge SMS foi inferido.

> **ATUALIZAÇÃO OPERACIONAL — 16/12/2026 (prevalece sobre snapshots históricos abaixo):** main `50a0a9aace3bc7fe32df5e8fac1d34c698f48c76`; PR #1751 (design BUS-A07) e PR #1750 (baseline documental) MERGED; CI pós-merge #49682482073 SUCCESS. G0 PASS — responsável confirmou no clone Windows: main sincronizada no SHA 50a0a9aace3bc7fe32df5e8fac1d34c698f48c76, worktree limpa, diff --check PASS; rustc/cargo 1.100.1; fmt --check, Clippy workspace/all-targets --locked -D warnings e testes workspace/all-targets --locked PASS. CI pós-merge #49682482073 SUCCESS no mesmo SHA; SKIPPED não contado como PASS. G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN (A06, A07 e A08 abertos); G3 em componentes, sem máquina SMS composta; G4–G7 NOT RUN. A branch de trabalho é `production/bus-a07-provenance-20261216`, criada a partir do SHA acima; BUS-A07 implementation em andamento, ainda não integrada. O registry de produção permanece vazio e todas as classes sem evidência continuam `BlockUnresolved`. Nenhum participante, revisão de hardware, clock, conversão, fase ou edge SMS foi inferido.

# SUN V2 — production workflow / SMS first vertical slice

**Updated:** 2026-12-15
**Status:** incremental production implementation is active after PRs #1724–#1737. Main `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; post-merge CI #49570510212 SUCCESS. G0 local-clone UNKNOWN; G1 ROM/gameplay deferred until an executable SMS runtime exists; G2 PARTIAL (BUS-A01..A05 implemented in recorded scopes; A06/A07/A08 open); G3 IN PROGRESS at component-increment level only; no composed SMS machine.
**Canonical tracker:** [Issue #1712](https://github.com/leonardo201800478/SUN/issues/1712)
**R5 publication:** [PR #1711](https://github.com/leonardo201800478/SUN/pull/1711)
**Main baseline atual:** `2c3e922e635cfe86ddcab584b11d8a3ea6c39866` (PR #1737 merge; CI pós-merge #49570510212 SUCCESS).
**Preparation branch:** `production/sms-first-slice-20261215` é histórica e não deve ser reutilizada; toda nova branch parte do HEAD atual de `main`.

## 1. Current authorization and boundaries

R5 / Model F was approved by the owner and published to `main` by PR #1711. The first implementation slice is serial and deterministic. This permits the project to begin the post-R5 preparation and implementation sequence; it does not approve every device operation or convert UNKNOWN into supported behavior.

The owner has now directed repository hygiene and production workflow preparation. This document records that direction, not a new hardware finding or an independent review verdict.

**Review traceability:** PR #1711 records an independent static review PASS for its reviewed head SHA `5f12c87f7a62a64b395453149304dce2893674b4`, plus the applicable CI checks; the PR was merged as `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`. No formal GitHub review submission was recorded, and the complementary comment is not itself a formal review. This does not block G0 preparation. Because SUN is a solo project, no third-party approval is required. Each production PR receives a documented technical self-review by the owner/assistant and all applicable checks must PASS on its exact HEAD before merge; do not count SKIPPED as PASS.

The following remain binding:
- BUS-A01/A04 were corrected by PR #1724 in the tested scopes; this does not close G2 globally.
- BUS-A02/A03/A05 were implemented by PR #1725 in the tested scopes.
- BUS-A06/A07/A08 remain open; dependent operations remain `BlockUnresolved`.
- W05 is PARTIAL; W06 UNKNOWN; W07 UNKNOWN/BLOCKED; W09 candidate-local.
- R2-T11/T12/R2-B and snapshot/replay composition gaps remain open; G5 is separate.
- P-F was not prototyped/measured. Synthetic C16 is not runtime or performance evidence.
- YM2413 is deferred until PSG and the audio contract are stable. SG-1000 follows SMS stabilization.
- No ROM/BIOS is committed. Host audio/video/OS never controls virtual time.

## 2. Ordered execution gates

| Gate | State at this update | Work / exit condition |
|---|---|---|
| G0 — baseline, branch, rollback | UNKNOWN locally | GitHub confirms remote main and CI; local Windows worktree cleanliness/toolchain cannot be verified remotely. |
| G1 — ROM/gameplay validation | DEFERRED | Per owner directive, do not run ROM/gameplay/captures until an executable SMS runtime exists. Synthetic subsystem tests remain allowed. |
| G2 — bus/adapter | PARTIAL | BUS-A01/A04 corrected (#1724), BUS-A02/A03/A05 implemented (#1725); BUS-A06/A07/A08 remain open. |
| G3 — vertical SMS slice | IN PROGRESS (components only) | Z80 and memory/bus increments exist; CHRONOS, Z80, bus/memory, VDP and PSG are not yet composed into an executable SMS machine. |
| G4 — differential compatibility | NOT RUN | Compare exact pinned software references; no majority voting or extrapolation. |
| G5 — snapshot/replay | NOT RUN | Compose a real causal cut and prove atomic restore plus continuous-vs-restored equivalence. |
| G6 — integrated performance | NOT RUN | A/B exact workload/build/environment; p50/p95/p99, allocations, memory, throughput, frame pacing and host/audio metrics separated. |
| G7 — host/release | NOT RUN | Validate Slint/WGPU/CPAL/SDL3 host lifecycle, coarse-grained API, rollback and release. |

G2 is an enabling gate for every dependent operation. G3 may be developed incrementally, but no operation may be enabled while its contract remains `BlockUnresolved`. Snapshot/replay is not a prerequisite for ordinary execution unless a chosen scenario requires it; it cannot be advertised as supported before G5.

## 3. G1 — ROM/gameplay validation (deferred)

Per the owner's 15/12/2026 directive, do not execute ROM/gameplay tests, external captures, or prepare new ROM manifests before the SMS runtime is functional and executable. Existing identity data below is retained as historical planning context only; it is not a current gate or permission to access the ROM.

The selected gameplay target recorded in the R5 dossier is Kenseiden (Japan). The local ROM identity recorded there is:
- Size: 262,144 bytes.
- SHA-256: `7a9c056edfb1b973482430a41074b0b0a076ee4591d5df8f19007e7058cadc93`.

The profile must be explicitly confirmed from the local manifest; do not infer SMS1/NTSC or board revision from the title or region string. Record the exact initial state, reset/boot procedure, frame-indexed inputs, checkpoints and the operation × device × profile × boundary matrix. Do not invent input offsets. ROM remains local.

## 4. Existing issue routing

The issue index is [#1712](https://github.com/leonardo201800478/SUN/issues/1712). Existing issues are preserved and routed; they are not bulk-closed.

- Bus/I/O decode and VDP commit boundary: #1506.
- PSG digital contract and unresolved device-local behavior: #1509.
- PSG integration, digital benchmark and later YM2413 sequence: #1525.
- Gain staging/mixer after source contracts: #1523.
- Snapshot/replay hardening: #1435, #1439, #1445, #1456, #1460, #1461, #1463, #1624, #1625.
- VDP/cartridge/SRAM compatibility: #545, #641, #855, #862, #897, #898.
- CPAL/audio-host revalidation: #640, #659.
- Input and desktop: #309, #335, #756, #864, #1112.
- Observability and release metadata: #1412, #311.
- Later product capabilities: #1031 (YM2413), #1619 (RetroAchievements).

Comments were added to the key bus/PSG/audio and snapshot issues to supersede obsolete pre-R5 status text without deleting their historical evidence.

## 5. Pull-request hygiene disposition

At the time of review, the repository had seven open PRs; all were Draft and research-only. They were closed without merge as part of the transition:
- #1709 — Mesen2/Kenseiden PSG+FM audiovisual experiment.
- #1680 — paired headless benchmark; exact-head benchmark run had a failure and was not accepted.
- #1679 — Genesis Plus GX research audit/capture.
- #1678 — Mesen2 PCM implementation capture.
- #1677 — ares/Gearsystem PCM implementation capture.
- #1676 — PSG address/write-protocol differential.
- #1682 — disposable Gearsystem instrumentation identity fix.

All seven branches remain preserved. Their comments record why they were archived and the evidence limits. Their results are not production validation and must not be merged automatically.

## 6. CI and PR policy

The existing `.github/workflows/ci.yml` already classifies documentation, Rust workspace, Windows tooling, V1 isolation, R2/R3 and diagnostic-tool paths. Rust workspace changes are selected by `**/*.rs`, Cargo manifests/lockfile and build files; workflow changes select the workflow-validation/isolation paths. Keep path filters accurate as the first production PRs reveal actual dependencies; do not force every research harness to run for every code change.

For every production PR:
1. One focused work package and one branch, based on current `main`; keep only one active production PR at a time. Finish review, exact-HEAD checks, merge and post-merge CI before opening the next production PR.
2. Run `cargo fmt`, `cargo clippy`, `git diff --check` and tests for the affected subsystem.
3. Validate the exact PR HEAD SHA; record every workflow/job as PASS, FAIL, BLOCKED, NOT RUN or SKIPPED. SKIPPED is never PASS.
4. Record ROM/fixture SHA, profile, initial state, inputs, environment, toolchain, command, artifacts and limitations.
5. Merge only after the documented technical review and all applicable checks pass on the exact HEAD. No direct commits to `main`.
6. Do not rewrite validated subsystems without a reproducible defect/regression and causal evidence.

## 7. G0 — baseline, rollback and disable path

### Evidência já confirmada no GitHub

- **Main baseline inicial:** `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`. Após o merge #1714, a main avançou para `27ee346c5182a2f7c5357f76e453c917dfc68a06`.
- **Preparation branch:** `production/sms-first-slice-20261214`, criada a partir da baseline anterior `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`. Esta PR permanece documental; não contém código de produção.
- **R5 publication:** PR #1711 merged no SHA acima.
- **Rollback de mudanças futuras:** reverter a PR/merge que introduziu a mudança, em PR própria, preservando histórico. Para merge commit, usar revert com o parent principal correto (`git revert -m 1 <merge_sha>`); para squash/commit simples, `git revert <commit_sha>`. Em sequência de dependências, reverter na ordem inversa. Não usar reset destrutivo nem force-push em `main`.
- **Disable/fail-closed:** nenhuma operação `BlockUnresolved` pode ser despachada. Enquanto não existir um mecanismo de habilitação/desabilitação por operação implementado e testado, a via de desativação é não expor/não chamar a operação e manter o resultado bloqueado; não presumir feature flag global ou bypass implícito. A PR que habilitar cada operação deverá incluir seu próprio caminho de disable e teste de regressão.
- **Toolchain em main:** PR #1714 foi integrada por squash no commit `27ee346c5182a2f7c5357f76e453c917dfc68a06`; `rust-toolchain.toml` e workflows agora fixam Rust **1.100.1**. No HEAD da PR `ae602b48552bb20d4888b5c693223513a2a9177b`, os quatro workflows aplicáveis concluíram `SUCCESS`: SUN V2 CI, R4 bus adversarial probes, PSG microbenchmarks e temporal benchmarks. Sete jobs no CI principal foram SKIPPED por não aplicabilidade; não são PASS.
- **Worktree local:** CLEAN **CONFIRMADO pelo responsável** no clone Windows x64, em `main` no SHA `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`. Esta confirmação é evidência local informada pelo responsável, não uma inspeção remota do filesystem.

### Estado de saída G0

G0 permanece **IN PROGRESS**. Baseline, branch e estratégia conservadora de rollback/disable estão documentados. A toolchain 1.100.1 está integrada na `main`; os binários `rustc`, `cargo`, `rustfmt` e `clippy` foram instalados lado a lado no Windows x64 e verificados, mas isso não representa execução local de fmt/Clippy/testes/build. O clone Windows ainda precisa avançar de `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3` para `27ee346c5182a2f7c5357f76e453c917dfc68a06` por fast-forward e confirmar a toolchain efetiva. Não iniciar código de produção antes de fechar esse item e os demais critérios de saída G0.

## 8. Current handoff

- Production orchestration issue: #1712.
- Preparation branch: `production/sms-first-slice-20261214`, criada a partir da baseline anterior `7eb1357ce1e5098bf522f1d1b00fe6fb12510de3`; não confundir com a nova baseline `main` após #1714.
- G0 remains IN PROGRESS: rollback/disable policy documented; Rust 1.100.1 merged into main; Windows x64 clone must fast-forward to `27ee346c5182a2f7c5357f76e453c917dfc68a06` and verify the effective toolchain. No third-party review is required for this solo project.
- G1 has not run: local ROM/profile/input manifest is still required.
- No production Rust implementation was performed during repository hygiene.
- The user's updated project instructions should be reconciled with this workflow before the first implementation PR.


## 9. Addendum — current baseline and execution handoff (2026-12-15)

This addendum supersedes earlier baseline/branch references above where they conflict.

- **Current main:** b70f99139d9afb482537f77b72faca6094d4902a (PR #1720 merge).
- **CI on exact main SHA:** SUN V2 CI run #49444331647 = success; PSG microbenchmarks run #49444331797 = success; combined status Rust quality and unit regression = success. These are repository checks, not G0 local-clone evidence or SMS gameplay validation.
- **Toolchain:** Rust 1.100.1 is pinned in rust-toolchain.toml.
- **Canonical production branch:** production/sms-first-slice-20261215, created directly from the exact main SHA above. The older production/sms-first-slice-20261214 branch is historical and must not receive new production commits.
- **G0 remains IN PROGRESS:** remote baseline, branch, rollback and toolchain pin are established. The Windows clone still needs a clean fast-forward to the current main SHA and local verification of rustc, cargo, rustfmt, and clippy. Remote GitHub access cannot prove the local worktree state.
- **G1 remains NOT RUN:** local Kenseiden ROM identity, effective SMS hardware profile, reset/initial state, frame-indexed input sequence, checkpoints and operation map remain to be confirmed. The recorded ROM size/hash are expected identity values, not a fresh local verification.
- **G2 remains BLOCKED / NOT RUN:** BUS-A01/A04 are not fixed in the production Rust adapter. Keep dependent operations BlockUnresolved.
- **G3–G7 remain NOT RUN.** No production emulation code has been added by this documentation update.

Next action: complete the Windows local verification and G1 ROM/profile manifest before enabling implementation work. No ROM/BIOS is to be committed.


## 10. Addendum — post-PR #1721 baseline and G1 handoff (2026-12-15)

This addendum supersedes earlier current-baseline and branch statements above.

- **Current main:** ece8cc1ea43cdef8602fd980f53865e2d9c49cee.
- **Post-merge CI:** SUN V2 CI run #49445571541 = success on this exact SHA. Windows x64 quality/unit regression, R3 audit source package, Documentation patch hygiene and V2 change impact = PASS. Other jobs were SKIPPED and are not PASS.
- **Preparation branch:** production/sms-first-slice-20261215, based on b70f99139d9afb482537f77b72faca6094d4902a. It contains the G1 draft manifest only; because main advanced via #1721, do not use this branch for production implementation. Create a fresh implementation branch from current main after G0/G1.
- **G0:** IN PROGRESS until the Windows clone fast-forwards to ece8cc1ea43cdef8602fd980f53865e2d9c49cee and confirms a clean worktree plus rustc/cargo/rustfmt/clippy 1.100.1.
- **G1:** NOT RUN. Draft manifest is PR #1722. ROM identity was already fixed and owner-confirmed in the R5 decision record; effective profile, reference capture, frame-indexed inputs, checkpoints and operation map remain pending.
- **G2:** BLOCKED / NOT RUN. BUS-A01/A04 remain unfixed in the production Rust adapter; dependent operations stay BlockUnresolved.
- **G3–G7:** NOT RUN. No production implementation or gameplay/performance claim is made by this documentation work.

Next action: complete the Windows local verification and G1 capture; then create the first production implementation branch from current main. Do not version ROM/BIOS.

## 11. Diretivas e estado operacional — 15/12/2026

Este adendo supersede qualquer instrução anterior neste documento que exija manifesto, captura ou teste com ROM para iniciar a implementação do emulador.

### Política de ROM

O responsável determinou que testes com ROM só serão executados depois que o SUN V2 possuir uma implementação SMS funcional e executável, capaz de iniciar e executar jogos. Até lá, não executar compatibilidade/gameplay com ROM, capturas em emuladores externos, campanhas Kenseiden nem preparação de manifests como pré-requisito. Testes permitidos durante a implementação: unitários, integração de subsistemas e fixtures sintéticas. Nenhuma ROM/BIOS será versionada.

Portanto, a parte de ROM do antigo G1 fica **ADIADA** até o runtime SMS estar executável; ela não bloqueia a codificação de produção. UNKNOWNs permanecem UNKNOWN e operações dependentes permanecem `BlockUnresolved`.

### Correção BUS-A01 / BUS-A04

- PR [#1724](https://github.com/leonardo201800478/SUN/pull/1724), branch `production/sms-first-slice-20261215-r1`.
- Base main: `98723e2db1564de9608ec38a43d0552a951055d2`.
- Código validado: `631e908d96e963d5e5dadd16122c0877b53ee295`.
- BUS-A01: prefixos ordenados independentes para SAMPLE e COMMIT; rejeição antes de closure/efeito; restore rejeita lacunas e preserva prefixo/sufixo.
- BUS-A04: registro terminal limitado à última transação terminal; retry idêntico retorna a identidade e expõe o resultado via `terminal_snapshot`; descritor divergente para o mesmo ID retorna `InvalidInput`; identidade/resultado sobrevivem a snapshot/restore. IDs antigos cobertos pelo watermark continuam bloqueados sem reexecução.
- R4 bus probes #49529607420: SUCCESS (formatação, probes de conformidade, Clippy e diff-check).
- SUN V2 CI #49529607137: SUCCESS; no Windows x64, fmt, Clippy, testes do workspace e build release PASS; quality gate PASS. Os jobs não aplicáveis ficaram SKIPPED, não PASS.
- Nenhum teste com ROM, gameplay, benchmark ou captura externa foi executado.

A correção desses dois findings não fecha G2 inteiro: BUS-A02/A03/A05/A06/A07/A08 e as integrações correspondentes continuam separados e não podem ser marcados PASS por inferência. Não liberar operações que ainda dependam desses contratos.
## 12. Implementação BUS-A02 / BUS-A03 / BUS-A05 — 15/12/2026

PR [#1725](https://github.com/leonardo201800478/SUN/pull/1725), branch `production/bus-effects-recovery-20261215-r1`, avança os contratos de efeitos e recuperação no Rust de produção.

### BUS-A02 — atomicidade e falha ambígua

- `sample_staged` e `commit_staged` transformam clone do estado do dispositivo; o estado original e o registro do marcador são publicados somente após sucesso.
- Erro/panic durante staging mantém o estado original intacto, registra Failed e exige recuperação explícita do owner.
- `commit_infallible` / `commit_write_infallible` explicitam o contrato de um efeito único, infalível e indivisível. Panic continua ambíguo.
- Os caminhos caller-owned genéricos não alegam atomicidade: Err/panic registra efeito ambíguo e bloqueia retry/recovery automático.
- O caminho de escrita de `sms-memory` usa a API infallible. Dispositivos com múltiplos efeitos ou sem transformação staged segura permanecem `BlockUnresolved` até contrato específico.

### BUS-A03 — política por marcador

- Cada marcador SAMPLE/COMMIT pode declarar `Reversible`, `Irreversible` ou `Unknown`; a configuração deve cobrir exatamente os marcadores do descritor.
- Cancelamento local após efeitos reversíveis é permitido; efeito irreversível retorna `LateInput`; UNKNOWN retorna `Blocked`.
- Descritores legados não inferem irreversibilidade de todo COMMIT: commits sem política explícita permanecem UNKNOWN.
- Esta política é local ao efeito. A(E) global e a composição de participantes ainda são responsabilidade do coordenador; BUS-A08 permanece aberto. Não liberar cancelamento de máquina sem essa autorização.

### BUS-A05 — falha e recovery

- Adapter e bridge expõem comandos distintos de falha e recovery, ambos owner-authorized.
- Falha conhecida preserva o prefixo aplicado e o sufixo pendente. Retry idêntico não equivale a recovery.
- Recovery apenas reabre o controle; o owner precisa submeter o próximo marcador pendente.
- Falha com efeito ambíguo bloqueia recovery automático, inclusive após snapshot/restore.

### Evidência e limites

Testes sintéticos unitários, integração da bridge e probes adversariais cobrem atomicidade staged, resultado ambíguo, políticas de reversibilidade, autorização do owner e retomada do sufixo. Nenhum teste com ROM, captura externa, benchmark ou microtiming foi executado.

BUS-A02/A03/A05 foram implementados e integrados pela PR #1725 nos escopos e contratos descritos acima; os checks aplicáveis passaram no HEAD validado. BUS-A06/A07/A08 continuam abertos, portanto G2 permanece parcial e `BlockUnresolved` continua obrigatório onde aplicável.


## 12. Estado de construção após PR #1729 — 2026-12-15

Este adendo supersede estados operacionais anteriores e referências a baselines antigas neste documento.

- **Main atual:** `f17b6700e70867c26683955b737ee6727d665776`; CI pós-merge #49559621055 SUCCESS.
- **BUS:** #1724 corrigiu BUS-A01/A04; #1725 implementou BUS-A02/A03/A05. BUS-A06/A07/A08 permanecem abertos; G2 está PARCIAL, não fechado.
- **Z80:** #1726–#1729 acrescentaram `LD A,(HL)`, `LD A,(BC)`, `LD A,(DE)`, `LD (BC),A` e `LD (DE),A`. O core continua subconjunto e sem CPU completa.
- **Validação:** nos HEADs exatos, os checks aplicáveis de fmt, Clippy, testes Windows, build Release e R4 bus probes passaram para as PRs de produção citadas. Jobs não aplicáveis ficaram SKIPPED e não contam como PASS.
- **G0:** UNKNOWN para o estado atual do clone Windows; a consulta remota do GitHub não comprova sincronização ou limpeza local.
- **G1:** testes com ROM, gameplay e capturas externas ficam adiados até existir runtime SMS funcional e executável. Até lá, somente testes unitários, integração de subsistemas e fixtures sintéticas.
- **G3:** em andamento por componentes; não há máquina SMS integrada nem evidência de gameplay. G4–G7 permanecem NOT RUN.
- **Próxima unidade naquele snapshot:** `LD r,n`, concluída pela PR #1731; consulte a seção 13 para o estado vigente. Não inferir microtiming adicional.


## 13. Incremento Z80 — PR #1731 (2026-12-15)

- PR [#1731](https://github.com/leonardo201800478/SUN/pull/1731), HEAD validado `59be31e60e552539bf10a3b4909be96fe594ec96`, merge SHA `4a072548576083e8724387de3990eba691e3a389`.
- Implementados `LD r,n`: A/B/C/D/E/H/L; o byte irmão dos pares BC/DE/HL permanece inalterado.
- O ciclo imediato usa leitura M1 + leitura padrão de memória existente; commit do destino em T3 do operando. Não foram adicionados ciclos internos.
- Testes: cobertura unitária dos sete opcodes, snapshot/restore e rejeição de snapshot adulterado; integração com cartucho SMS sintético.
- CI da PR #1731: SUN V2 CI #49565054268 SUCCESS; R4 bus adversarial probes #49565054463 SUCCESS. Checks aplicáveis fmt, Clippy, testes Windows, Release, change-impact, documentation hygiene, R3 source package e quality/unit meta-gate SUCCESS. Jobs não aplicáveis SKIPPED.
- CI pós-merge #49565391727 concluiu SUCCESS no SHA de merge `4a072548576083e8724387de3990eba691e3a389`.
- Próximo incremento: `LD (HL),n` (0x36), com leitura do imediato seguida de escrita via transação própria; snapshot/restore e fixtures sintéticas.


## 14. Incrementos Z80 — PRs #1734–#1737 (2026-12-15)

- #1734 `LD (HL),n` (0x36): M1 + leitura imediata + escrita de memória, IDs monotônicos distintos, commit exactly-once; 10 T-states (4+3+3) conforme ZiLOG p.89.
- #1735 `LD BC,nn` / `LD DE,nn` / `LD HL,nn` (0x01/0x11/0x21): leitura low/high little-endian, commit do par no sample do byte alto; SP não implementado.
- #1736 `LD (HL),B/C/D/E/H/L` (0x70–0x75): escrita no endereço HL usando o ciclo de escrita existente; 7 T-states (4+3) conforme ZiLOG p.86.
- #1737 `LD B/C/D/E/H/L,(HL)` (0x46/4E/56/5E/66/6E): leitura no endereço HL usando o ciclo existente. A tabela ZiLOG p.83 imprime `7 (4,6)`, inconsistente; total temporal permanece UNKNOWN e nenhum estado extra foi inventado.
- PRs revisadas nos HEADs exatos com fmt, Clippy, testes Windows, Release, documentação, R3 package, change-impact, R4 probes e quality/unit meta-gate SUCCESS. SKIPPED não conta como PASS.
- Main `2c3e922e635cfe86ddcab584b11d8a3ea6c39866`; CI pós-merge #49570510212 SUCCESS no momento do registro.
- Próxima unidade: `LD r,r'` entre A/B/C/D/E/H/L, sem operandos (HL) e sem HALT 0x76; manter o fetch M1 existente e não inferir estados temporais adicionais.
