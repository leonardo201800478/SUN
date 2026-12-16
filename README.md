# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento.** R5 foi aprovado e publicado pela PR #1711: Modelo F e execução serial para a primeira fatia. A produção segue os gates pós-R5 G0–G7; aprovação arquitetural não habilita operações ainda em BlockUnresolved.

## Estado atual do projeto

- **Sistema prioritário:** Sega Master System (SMS). SG-1000 somente após estabilização do SMS.
- **R0–R5:** aprovados nos respectivos escopos e limitações registrados; R5 publicado pela PR #1711.
- **Baseline atual de main:** `ff446012289374a9f9a87e977571d4af80557517`. PR #1761 integrou A08-1; CI pós-merge #14548 SUCCESS. A08-2 está na PR #1762, HEAD `7042bbb39cad7b9b7fb9a45136f690aa26c80378`; CI da PR #14552 SUCCESS: fmt, Clippy, testes do workspace e Release build Windows x64, higiene documental, pacote R3 e `git diff --check` PASS. Checks condicionais SKIPPED não contam como PASS. Não há exigência de repetição local quando CI cobre o ambiente Windows e os mesmos gates.
- **G0:** PASS no SHA `86ccc3ecd1964594084d10f91b20df9042517a2d`: clone limpo/sincronizado, Rust/Cargo 1.100.1, rustfmt 1.11.0, Clippy 0.1.100, fmt, Clippy, 270 testes, Release build e diff-check PASS; CI pós-merge #14541 SUCCESS. Rollback por PR reversora; disable fail-closed por ausência de registro/chamada e `BlockUnresolved`.
- **G1:** validação com ROM/gameplay ADIADA até existir runtime SMS executável, conforme diretiva do responsável.
- **G2:** PARTIAL/OPEN — BUS-A06 permanece separado; A08-1 está integrado e A08-2 define o contrato opaco de closure attestation, ainda sem issuer de produção. Registry de produção vazio; sem candidate builder, ledger ou watermark. Operações dependentes continuam `BlockUnresolved`.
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

## Legado V1 — preservado e isolado

O código V1 permanece nos caminhos históricos `native/` e `rust/`; testes, ferramentas e documentos antigos continuam consultáveis. Consulte [legacy/v1/README.md](legacy/v1/README.md). Nenhum crate V2 pode depender de código V1 por `path`, import ou cópia automática. Qualquer comportamento reaproveitado deve ser criticado, rastreado e reimplementado de forma independente.


## Licensing status

SUN V2 is distributed prospectively under the source-available **SUN Community Non-Commercial Rights License (SUN-CNR) 1.0**, effective 2026-12-15. It permits study, execution, modification, forks and free redistribution only for Non-Commercial Use; all Commercial Use requires prior, express written authorization from the Licensor. See [`SUN-V2/LICENSE`](SUN-V2/LICENSE) and the [licensing transition record](SUN-V2/docs/legal/LICENSING_TRANSITION_AND_COMPATIBILITY.md).

The Licensor named in the operative text is Leonardo da Silva Paiva; the selected venue is Volta Redonda, Rio de Janeiro, Brazil. The owner confirms third-party review under Brazilian law. The root `LICENSE` remains MIT for legacy V1 and other materials outside the SUN V2 Covered Materials. Rights already granted under MIT for earlier releases and copies remain in force; this change is not retroactive. Third-party materials remain governed by their own licenses.
