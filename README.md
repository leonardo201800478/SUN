# SUN — Strife Uranus Neptune

**SUN V2 é a única linha ativa de desenvolvimento e o único código Rust compilável do projeto.** A V1 foi congelada como legado: seu código-fonte e seus registros permanecem consultáveis, mas não fazem parte de builds, testes, dependências ou CI ativos.

## Projeto principal

- **[SUN V2 — documentação e estado atual](SUN-V2/README.md)**
- [Instruções permanentes e arquitetura](SUN-V2/PROJECT_INSTRUCTIONS.md)
- [Roadmap de execução](SUN-V2/ROADMAP.md)

O primeiro alvo é o **Sega Master System (SMS)**. A V2 utiliza Rust no backend e mantém a separação entre hardware/emulação e hosts. CHRONOS é a autoridade temporal. R0–R5 foram encerrados conforme seus closeouts, com limitações explicitamente aceitas; a primeira fatia técnica CHRONOS/Z80 já existe, mas a máquina SMS integrada e o Gate F2 continuam pendentes.

## Workspace e comandos oficiais

O único workspace ativo é `SUN-V2/Cargo.toml`, com lockfile próprio em `SUN-V2/Cargo.lock`. **Não existe workspace Cargo na raiz.** Essa ausência é intencional: executar Cargo na raiz sem informar o manifest deve falhar, em vez de descobrir e compilar código legado.

A partir da raiz do repositório:

```powershell
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path SUN-V2/Cargo.toml --release --workspace --locked
```

Ou, no Windows, use os wrappers atualizados em `scripts/compile-fast.ps1` e `scripts/project.ps1`.

## Legado V1 — preservado e isolado

O código V1 não foi apagado. Suas fontes permanecem nos caminhos históricos `native/` e `rust/`; testes, ferramentas e documentos históricos também permanecem consultáveis. O índice e as regras de isolamento estão em [legacy/v1/README.md](legacy/v1/README.md).

- Os manifests/lockfiles V1 foram retirados dos pontos de descoberta ativos e preservados como arquivos `.legacy`.
- O workspace independente legado de `native/audio_output` foi desativado.
- Workflows que compilavam ou testavam V1 foram arquivados em `legacy/v1/workflows/`.
- Scripts de benchmark/build V1 foram arquivados em `legacy/v1/scripts/`.
- Nenhum crate V2 pode depender de código V1 por `path`, import ou cópia automática.
- A V1 serve somente como fonte de evidência e comparação; qualquer comportamento reutilizado deve ser criticado, rastreado e reimplementado de forma independente na V2.

## Princípios do projeto

- Gameplay e compatibilidade do SMS antes da expansão para outros sistemas.
- Evidência classificada como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- Determinismo e causalidade sob uma única autoridade temporal.
- Compilar não significa concluir: testes, compatibilidade e desempenho são gates separados.
- Não versionar ROMs comerciais, BIOS proprietárias ou dumps protegidos.
- Toda alteração segue branch, PR, validação no SHA exato e revisão do diff.

Consulte [SUN-V2/README.md](SUN-V2/README.md) para o estado técnico vigente. Documentos em `docs/` são registros históricos da V1, salvo indicação explícita em contrário.
