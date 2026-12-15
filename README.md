# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento.** O projeto está na fase de decisão arquitetural R5. R0, R1 v0.3.22, R2 v0.3.22, R3 e R4 estão encerrados nos escopos e limitações registrados; **R5 permanece IN PROGRESS — NOT APPROVED**. Nenhum novo código de produção CHRONOS/V2 está autorizado antes da aprovação formal de R5.

## Estado atual do projeto

- **Sistema prioritário:** Sega Master System (SMS). SG-1000 somente após estabilização do SMS; demais sistemas são fases futuras.
- **R4:** aprovado com limitações aceitas em 14/12/2026. A aceitação N02 cobre somente as sequências software-visíveis de PSG/VDP efetivamente testadas; não representa prova elétrica ou cobertura universal.
- **R5:** em andamento, não aprovado. Nenhum candidato temporal foi selecionado.
- **Gaps confirmados:** BUS-A01 e BUS-A04 permanecem reproduzidos e não corrigidos. Operações/perfis dependentes continuam em `BlockUnresolved` até cumprir os critérios da matriz R5.
- **Implementação existente:** há uma fatia técnica CHRONOS/Z80 e um core digital PSG local ao dispositivo. Isso não equivale a uma máquina SMS integrada, não conclui o Gate F2 e não autoriza ampliar a implementação de produção antes de R5.
- **V1:** congelada como legado e mantida apenas para consulta, evidência e comparação. Não integra builds, testes, dependências ou CI ativos da V2.

O estado técnico detalhado, os closeouts e as limitações estão no **[README da SUN V2](SUN-V2/README.md)** e no [WORK_STATE.md](SUN-V2/WORK_STATE.md). O [roadmap](SUN-V2/ROADMAP.md) descreve a sequência de gates e o plano pós-R5.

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
