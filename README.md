# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento.** R5 foi aprovado e publicado pela PR #1711: Modelo F e execução serial para a primeira fatia. A produção segue os gates pós-R5 G0–G7; aprovação arquitetural não habilita operações ainda em BlockUnresolved.

## Estado atual do projeto

- **Sistema prioritário:** Sega Master System (SMS). SG-1000 somente após estabilização do SMS.
- **R0–R5:** aprovados nos respectivos escopos e limitações registrados; R5 publicado pela PR #1711.
- **Baseline atual de main:** `fd872a18b124d71a627054af68ebd2e75a773fd3`. PRs #1761 (A08-1), #1762 (A08-2) e #1763 (sincronização documental) integradas. PR #1764 (A08-3 candidate builder) está aberta, ainda não integrada. CI da PR #1762 #14555 SUCCESS no HEAD `50338af24cb19b78cf6cb88c679b84787435817`; CI pós-merge #14556 SUCCESS no merge SHA atual. Gates aplicáveis de fmt, Clippy, testes do workspace, Release build Windows x64, higiene documental, pacote R3, `git diff --check` e status agregado de qualidade: PASS. Jobs condicionais SKIPPED não são PASS.
- **G0:** PASS no SHA `86ccc3ecd1964594084d10f91b20df9042517a2d`: clone limpo/sincronizado, Rust/Cargo 1.100.1, rustfmt 1.11.0, Clippy 0.1.100, fmt, Clippy, 270 testes, Release build e diff-check PASS; CI pós-merge #14541 SUCCESS. Rollback por PR reversora; disable fail-closed por ausência de registro/chamada e `BlockUnresolved`.
- **G1:** validação com ROM/gameplay ADIADA até existir runtime SMS executável, conforme diretiva do responsável.
- **G2:** PARTIAL/OPEN — BUS-A06 permanece separado; A08-1 e A08-2 estão integrados. O candidate builder A08-3 está implementado somente na branch/PR #1764 e aguarda validação; não está em `main`. Não há issuer de produção, registry populado, ledger ou watermark. W de produção permanece UNKNOWN e operações dependentes continuam `BlockUnresolved`.
- **G3:** EM ANDAMENTO apenas por incrementos de componentes; não há máquina SMS integrada. O subconjunto Z80 inclui `LD r,n`, `LD rr,nn`, `LD (HL),n`, `LD (HL),r` e `LD r,(HL)` (#1731, #1735–#1737).
- **G4–G7:** NOT RUN. Não há gameplay validado, snapshot/replay integral ou desempenho integrado.
- **V1:** congelada como legado e mantida isolada para consulta/evidência; não copiar implementação automaticamente para V2.

O estado técnico detalhado, os closeouts e as limitações estão no **[README da SUN V2](SUN-V2/README.md)**, [WORK_STATE.md](SUN-V2/WORK_STATE.md), [PROJECT_INSTRUCTIONS.md](SUN-V2/PROJECT_INSTRUCTIONS.md) e [ROADMAP.md](SUN-V2/ROADMAP.md).

## Arquitetura e princípios

- Backend 100% Rust: CPU, barramentos, memória, mappers, VDP, áudio, interrupções, snapshots/replay e autoridade temporal.
- GUI/hosts limitados a apresentação, configuração, biblioteca, logs, telemetria, input e integração com o sistema operacional.
- CHRONOS é a autoridade do tempo virtual. Áudio, vídeo, VSync e SO não avançam nem corrigem o tempo emulado.
- Determinismo e causalidade: mesma ROM, perfil, estado inicial e sequência de inputs devem produzir estados e saídas idênticos.
- Evidência classificada como `FACT`, `OBSERVATION`, `HYPOTHESIS/INFERENCE` ou `UNKNOWN`; divergências e limites não são ocultados.
- Compatibilidade de gameplay primeiro. Precisão temporal adicional somente quando sustentada por evidência e impacto observável.
- Compilar não significa concluir: testes, compatibilidade e desempenho são critérios separados.
- Toda mudança segue branch, PR, validação no SHA exato e revisão. Não versionar ROMs comerciais ou BIOS proprietárias.

## Documentação oficial

- **[SUN V2 — estado técnico e governança](SUN-V2/README.md)**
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
