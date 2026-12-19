> **ESTADO OPERACIONAL VIGENTE — 19/12/2026:** baseline de `main` = `c5f5615e14ae3d6bdb9191fe913cef2308f8821b`. PR #1884 (matriz SWL-00..SWL-09) e PR #1885 (fixture SWL-00) foram integradas por squash. PR #1885: HEAD validado `50aace381b7a71b08119ec9c704346870fd10753`; CI #15206 SUCCESS no HEAD exato; CI pós-merge #15207 / run `50533333860` SUCCESS no merge SHA exato. Checks aplicáveis: V2 classification, Linux A08-5, Windows Rust workspace (fmt/Clippy/testes/Release), documentação, R3 exact-source e quality aggregate SUCCESS. Jobs condicionais SKIPPED não são PASS.
>
> **SWL-00:** `swl_00_identical_inputs_produce_identical_execution_state` compara duas instâncias sintéticas independentes de `SmsMachine`, relatórios, snapshots CPU/adapter, tempo, RAM e snapshots VDP/PSG até horizonte sintético de 64 ticks. É evidência de replay determinístico apenas para o cenário coberto; não demonstra gameplay, ROM comercial, compatibilidade geral nem clocks VDP/PSG.
>
> **Limites atuais:** CHRONOS continua autoridade temporal única e a execução é serial. Production `IoRead`/`IoWrite` continuam `BlockUnresolved`; registries BUS-A07 vazios; nove dimensões de identidade obrigatórias; máscara de sete dimensões da PR #1802 rejeitada. N02 mantém somente a sequência software-visible `9F,00,9F,05,9F,0A` nos aliases completos `0x9F7E/0x9F7F`, com 12 T-states sintéticos entre OUT starts; `CompletedIoWriteOperation` não é edge física. VDP/PSG não avançam clocks na composição SMS.
>
> **Gates:** G0 PASS; G1 DEFERRED até runtime SMS executável; G2 PARTIAL/OPEN; G3 IN PROGRESS, sem runtime SMS executável; G4–G7 NOT RUN. Nenhum dos merges #1884/#1885 promoveu gate. SG-1000 somente após estabilização SMS; ROM/BIOS nunca versionadas.
>
> Estado operacional consolidado, evidências, restrições e sequência SWL-01: [SUN V2 — Operational State 2026-12-19](SUN-V2/OPERATIONAL_STATE_20261219.md).
>
> **REGISTRO HISTÓRICO — snapshots anteriores:** os banners e estados abaixo foram mantidos como histórico. Seus baselines e decisões antigas estão supersedidos pelo estado operacional vigente acima. Em particular, qualquer texto abaixo que descreva PR #1802 como proposta pendente está obsoleto: a máscara de sete dimensões foi rejeitada; nove dimensões permanecem obrigatórias.
>
> ---

# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento.** R5 foi aprovado e publicado pela PR #1711: Modelo F e execução serial para a primeira fatia. A produção segue os gates pós-R5 G0–G7; aprovação arquitetural não habilita operações ainda em BlockUnresolved.

## Estado atual do projeto

- **Sistema prioritário:** Sega Master System (SMS). SG-1000 somente após estabilização do SMS.
- **Baseline de código revisado:** `c5f5615e14ae3d6bdb9191fe913cef2308f8821b` (PR #1885). PRs #1884 e #1885 estão integradas; SWL-00 é a primeira fixture determinística da matriz SWL-00..SWL-09.
- **G0:** PASS; **G1:** DEFERRED até runtime SMS executável; **G2:** PARTIAL/OPEN; **G3:** IN PROGRESS, ainda sem runtime SMS executável; **G4–G7:** NOT RUN.
- **Z80/SMS:** manter cobertura documentada por workload. SWL-00 não declara CPU completa, runtime SMS executável nem compatibilidade de gameplay. SWL-01 é o próximo workload a revisar, não uma autorização automática de implementação.
- **BUS-A07/N02:** nove dimensões de `SmsHardwareProfileIdentity` obrigatórias; registries de produção vazios; `IoRead`/`IoWrite` permanecem `BlockUnresolved`. PR #1802 foi rejeitada.
- **VDP/PSG:** cores locais existem, mas não avançam clocks sob a composição SMS. Não presumir clock ratio, fase, epoch, edge ou microtiming.
- **V1:** congelada como legado e mantida isolada para consulta/evidência; não copiar implementação automaticamente para V2.

O estado técnico detalhado, os closeouts e as limitações estão no **[README da SUN V2](SUN-V2/README.md)**, [estado operacional consolidado](SUN-V2/OPERATIONAL_STATE_20261219.md), [WORK_STATE.md](SUN-V2/WORK_STATE.md), [PROJECT_INSTRUCTIONS.md](SUN-V2/PROJECT_INSTRUCTIONS.md) e [ROADMAP.md](SUN-V2/ROADMAP.md).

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
- **[Estado operacional consolidado — baseline pós-SWL-00](SUN-V2/OPERATIONAL_STATE_20261219.md)**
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
