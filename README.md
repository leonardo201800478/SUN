> **ESTADO OPERACIONAL VIGENTE — 20/12/2026:** baseline de código integrado pela PR #1898 = `46320d7b106accf15fd7f473ea8d6eac4d09d730`.
>
> **PR #1897 — reconciliação documental:** MERGED por squash no SHA `6a9f1151ceaa30b0f3a45187a85fbd47a38ccdc8`; CI pós-merge #15253 / run `50584688299` SUCCESS no merge SHA.
>
> **PR #1898 — Z80-T1:** MERGED por squash no merge SHA `46320d7b106accf15fd7f473ea8d6eac4d09d730`; HEAD final revisado `fe376465d254187fd12ce747f4c679512e06dc25`. CI pré-merge #15256 / run `50585129905` SUCCESS; R4 bus adversarial probes #300 / run `50585129897` SUCCESS; CI pós-merge #15257 / run `50585281383` SUCCESS no merge SHA exato. Checks aplicáveis PASS; jobs condicionais SKIPPED não foram contados como PASS.
>
> **PR #1899 — reconciliação final dos cabeçalhos operacionais:** MERGED por squash no SHA `79df4b2811dac77ab87744ab68b69e3617cfa53e`; CI pós-merge #15260 / run `50585757792` SUCCESS no merge SHA. Alteração exclusivamente documental.
>
> > **PR #1901 — avanço digital PSG/CHRONOS — MERGED:** squash merge SHA `5d2d117a0ad731d398630fc547b7587e92e61b3e`; HEAD da PR `22ccd7c46eae11f0fc60e2e9ccd22f8f07c966da`. CI pré-merge #50629725074 SUCCESS no HEAD exato; CI pós-merge #50629978561 SUCCESS no merge SHA exato. Windows Rust workspace: fmt, Clippy `-D warnings`, 481 testes e Release PASS; Linux A08-5, R3 exact-source, higiene documental, change-impact e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. O caminho parcial `run_sms_until`/`step_sms_tstate` avança o PSG por ciclos Z80 efetivamente transcorridos, com fase inicial explícita. Nenhum gate promovido.
>
> **PR #1903 — SMS1 Mode 4 background scanline renderer — MERGED:** PR HEAD `f04afec5bed5992e5c6b04fb9a9aab42438217de`; squash merge SHA `a80212e7540c6bcd86ee596c33898b92b3590d3a`. CI pré-merge #50632526431 SUCCESS no HEAD exato; CI pós-merge #50632787558 SUCCESS no merge SHA exato. fmt, Clippy `-D warnings`, 495 testes workspace, Release, Linux A08-5, V2 change-impact, `git diff --check`, higiene documental, R3 exact-source e quality aggregate PASS. 14 novos testes VDP. O renderer produz pixels de background Mode 4 em scanlines SMS1 de 192 linhas, com palette indices, prioridade e backdrop; VScroll latched é entrada explícita. Não implementa sprites, timing raster, writes mid-scanline, frame ou RGB. Nenhum gate promovido.
>
> **PR #1904 — SMS1 Mode 4 sprite scanline renderer — MERGED:** PR HEAD `d9c127186a41f698b3433429c4c17f8c4017fa09`; squash merge SHA `4f3ef234c05038fcb9df8c52fe6295b6f4e27a06`. CI pré-merge #15305 / run `50636803215` e CI pós-merge #15306 / run `50637002665` SUCCESS nos SHAs exatos. fmt, Clippy `-D warnings`, testes workspace, Release, Linux A08-5, V2 change-impact, higiene documental, R3 exact-source e quality aggregate PASS. Jobs condicionais SKIPPED não foram contados como PASS. Adiciona renderer puro de sprites e compositor background/sprites SMS1 Mode 4/192 linhas, com 16 testes sintéticos. Não avança clocks nem modifica status/snapshot; raster timing, H/V counters, writes mid-scanline, frame, RGB e gameplay continuam fora de escopo. Nenhum gate promovido.
>
> **Z80-T1 — integração do caminho de dados absoluto:** os quatro opcodes `LD (nn),HL` (0x22), `LD HL,(nn)` (0x2A), `LD A,(nn)` (0x3A) e `LD (nn),A` (0x32) já existiam no `z80-core`; a PR não duplicou decoder nem alterou semântica. Os testes percorrem esses caminhos por `SmsMachine`/CHRONOS com alvos C000–C002 na RAM de sistema habilitada, validam ordem little-endian, estado CPU/memória, WAIT/identidade da transação e snapshots CPU-local. O fixture agregado soma 68 T-states sintéticos em clock 1:1; isso é OBSERVATION de software, não timing físico, perfil de clock, compatibilidade de jogos ou gameplay. Não existe snapshot/replay composto da máquina.
>
> **Limites preservados:** CHRONOS continua autoridade temporal única e execução serial. Production `IoRead`/`IoWrite` permanecem `BlockUnresolved`; registries BUS-A07 vazios; nove dimensões de identidade obrigatórias. O VDP possui renderers puros de background e sprites SMS1 Mode 4/192 linhas, com composição por scanline e sem avanço de clocks; o PSG avança digitalmente apenas pelo caminho parcial explícito `step_sms_tstate`/`run_sms_until`, sem I/O de produção. `step_tstate`/`run_cpu_until` permanecem CPU-only. Mapper, IRQ runtime, frame/PCM e gameplay não estão habilitados. SG-1000 somente após estabilização SMS. ROM/BIOS nunca versionadas.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS, ainda sem runtime SMS executável; G4–G7 NOT RUN. Nenhuma das PRs #1897–#1904 promoveu gate.
>
> **Próxima seleção Z80:** NOT SELECTED. SWL-10 fecha apenas a integração dos quatro caminhos absolutos existentes. A matriz não fornece demanda real de software; não selecionar outra família/instrução até existir workload permitido/trace aceito e contrato completo. Critérios na seção 6 da [matriz SWL](SUN-V2/docs/z80/SMS_Z80_SYNTHETIC_WORKLOAD_MATRIX_20261219.md).
>
> Estado operacional detalhado: [SUN V2 — Operational State 2026-12-20](SUN-V2/OPERATIONAL_STATE_20261220.md).
>
---

> **REGISTRO HISTÓRICO — snapshots anteriores:** os banners e estados abaixo foram mantidos como histórico. Seus baselines e decisões antigas estão supersedidos pelo estado operacional vigente acima. Em particular, qualquer texto abaixo que descreva PR #1802 como proposta pendente está obsoleto: a máscara de sete dimensões foi rejeitada; nove dimensões permanecem obrigatórias.
>
> ---

# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento.** R5 foi aprovado e publicado pela PR #1711: Modelo F e execução serial para a primeira fatia. A produção segue os gates pós-R5 G0–G7; aprovação arquitetural não habilita operações ainda em BlockUnresolved.

## Estado atual do projeto

- **Sistema prioritário:** Sega Master System (SMS). SG-1000 somente após estabilização do SMS.
- **HEAD de `main` após PR #1903:** `a80212e7540c6bcd86ee596c33898b92b3590d3a`. **Baseline de código Z80-T1:** `46320d7b106accf15fd7f473ea8d6eac4d09d730` (PR #1898). PRs #1897–#1903 estão integradas; a matriz cobre SWL-00..SWL-10, com Z80-T1 como integração sintética dos quatro caminhos absolutos já existentes.
- **G0:** PASS; **G1:** DEFERRED até runtime SMS executável; **G2:** PARTIAL/OPEN; **G3:** IN PROGRESS, ainda sem runtime SMS executável; **G4–G7:** NOT RUN.
- **Z80/SMS:** SWL-01 e SWL-10 estão integrados em testes sintéticos. Z80-T1 não declara CPU completa, runtime SMS executável nem compatibilidade de gameplay. Nenhuma próxima família Z80 foi selecionada; exige workload de software permitido/trace aceito e contrato completo.
- **BUS-A07/N02:** nove dimensões de `SmsHardwareProfileIdentity` obrigatórias; registries de produção vazios; `IoRead`/`IoWrite` permanecem `BlockUnresolved`. PR #1802 foi rejeitada.
- **VDP/PSG:** VDP tem renderer puro de background SMS1 Mode 4/192 linhas, sem avanço de clocks sob CHRONOS; sprites, raster timing e composição ainda estão em evolução. PSG avança digitalmente apenas pelo caminho parcial explícito `step_sms_tstate`/`run_sms_until`. Não presumir clock ratio, fase, epoch, edge ou microtiming.
- **V1:** congelada como legado e mantida isolada para consulta/evidência; não copiar implementação automaticamente para V2.

O estado técnico detalhado, os closeouts e as limitações estão no **[README da SUN V2](SUN-V2/README.md)**, [estado operacional consolidado](SUN-V2/OPERATIONAL_STATE_20261220.md), [WORK_STATE.md](SUN-V2/WORK_STATE.md), [PROJECT_INSTRUCTIONS.md](SUN-V2/PROJECT_INSTRUCTIONS.md) e [ROADMAP.md](SUN-V2/ROADMAP.md).

## Arquitetura e princípios

- Backend 100% Rust: CPU, barramentos, memória, mappers, VDP, áudio, interrupções, snapshots/replay e autoridade temporal.
- GUI/hosts limitados a apresentação, configuração, biblioteca, logs, telemetria, input e integração com o sistema operacional.
- CHRONOS é a autoridade do tempo virtual. Áudio, vídeo, VSync e SO não avançam nem corrigem o tempo emulado.
- Determinismo e causalidade: mesma ROM, perfil, estado inicial e sequência de inputs devem produzir estados e saídas idênticos.
- Evidência classificada como `FACT`, `OBSERVATION`, `HYPOTHESIS/INFERENCE` ou `UNKNOWN`; divergências e limites não são ocultados.
- Compatibilidade de gameplay primeiro. Precisão temporal adicional somente quando sustentada por evidência e impacto observável.
- Compilar não significa concluir: testes, compatibilidade e desempenho são critérios separados.
- Toda mudança segue branch, PR, validação no SHA exato e auto-revisão técnica pelo único implementador. O projeto opera em modelo SOLO: não solicitar nem exigir revisão de terceiros. Não versionar ROMs comerciais ou BIOS proprietárias.

## Documentação oficial

- **[SUN V2 — estado técnico e governança](SUN-V2/README.md)**
- **[Estado operacional consolidado — baseline pós-Z80-T1](SUN-V2/OPERATIONAL_STATE_20261220.md)**
- [Instruções permanentes de arquitetura e processo](SUN-V2/PROJECT_INSTRUCTIONS.md)
- [Roadmap e gates R0–R5](SUN-V2/ROADMAP.md)
- [Estado operacional, tarefas e SHAs](SUN-V2/WORK_STATE.md)
- [Closeout R4](SUN-V2/docs/temporal-core/R4_CLOSEOUT_CANDIDATE_20261213.md)
- [Disposição N02 de compatibilidade de software](SUN-V2/docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md)
- [Precondições e critérios de R5](SUN-V2/docs/temporal-core/R4_R5_PRECONDITIONS_MATRIX_20261214.md)

## Workspace e comandos oficiais

O único workspace ativo é `SUN-V2/Cargo.toml`, com lockfile próprio em `SUN-V2/Cargo.lock`. **Não existe workspace Cargo na raiz.** A partir da raiz do repositório:

```powershell
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path SUN-V2/Cargo.toml --release --workspace --locked
```

No Windows, também podem ser usados os wrappers mantidos em `scripts/compile-fast.ps1` e `scripts/project.ps1`. A execução desses comandos valida o workspace aplicável, mas não substitui os gates de compatibilidade, integração ou frame pacing.

## Código-fonte da produção SUN V2

**A implementação Rust do SUN V2 está em `SUN-V2/crates/`, dentro do workspace `SUN-V2/Cargo.toml`.** Esse é o local do código-fonte dos componentes V2; a raiz `native/` e `rust/` contém o legado V1 e não é o runtime de produção V2.

Navegação direta:
- [Todos os crates V2](SUN-V2/crates/)
- [CHRONOS — coordenador](SUN-V2/crates/chronos-coordinator/)
- [CHRONOS — tempo](SUN-V2/crates/chronos-time/)
- [CPU Z80](SUN-V2/crates/z80-core/)
- [Adaptador Z80/barramento](SUN-V2/crates/z80-bus-adapter/)
- [Ponte Z80/CHRONOS](SUN-V2/crates/z80-chronos-bridge/)
- [Barramento](SUN-V2/crates/bus-core/)
- [Memória SMS](SUN-V2/crates/sms-memory/)
- [VDP SMS](SUN-V2/crates/sms-vdp/)
- [PSG SMS](SUN-V2/crates/sms-psg/)
- [Observabilidade](SUN-V2/crates/observability/)

O código Rust de cada componente fica em seu respectivo `src/`. **Localizar o código de produção não significa que a máquina SMS esteja integrada ou liberada para gameplay:** a composição CHRONOS + Z80 + barramento/memória + VDP + PSG e os gates de execução continuam sendo acompanhados no [README técnico da SUN V2](SUN-V2/README.md), no [ROADMAP](SUN-V2/ROADMAP.md) e no [estado operacional](SUN-V2/WORK_STATE.md).

## Legado V1 — preservado e isolado

O código V1 permanece nos caminhos históricos `native/` e `rust/`; testes, ferramentas e documentos antigos continuam consultáveis. Consulte [legacy/v1/README.md](legacy/v1/README.md). Nenhum crate V2 pode depender de código V1 por `path`, import ou cópia automática. Qualquer comportamento reaproveitado deve ser criticado, rastreado e reimplementado de forma independente.

## Licensing status

SUN V2 is distributed prospectively under the source-available **SUN Community Non-Commercial Rights License (SUN-CNR) 1.0**, effective 2026-12-15. It permits study, execution, modification, forks and free redistribution only for Non-Commercial Use; all Commercial Use requires prior, express written authorization from the Licensor. See [`SUN-V2/LICENSE`](SUN-V2/LICENSE) and the [licensing transition record](SUN-V2/docs/legal/LICENSING_TRANSITION_AND_COMPATIBILITY.md).

The Licensor named in the operative text is Leonardo da Silva Paiva; the selected venue is Volta Redonda, Rio de Janeiro, Brazil. The owner confirms third-party review under Brazilian law. The root `LICENSE` remains MIT for legacy V1 and other materials outside the SUN V2 Covered Materials. Rights already granted under MIT for earlier releases and copies remain in force; this change is not retroactive. Third-party materials remain governed by their own licenses.
