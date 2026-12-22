# Scripts do SUN

Os scripts de manutenção ativos neste diretório são exclusivamente V2:

- `compile-fast.ps1`: executa `cargo check` somente no manifest `SUN-V2/Cargo.toml` e falha se encontrar qualquer manifest Cargo fora da V2.
- `project.ps1`: por padrão (`audit`), verifica o isolamento do workspace e o grafo de dependências locais via `cargo metadata`; `locks` executa as verificações de isolamento/lockfiles e metadata; `validate` executa também `cargo fmt --check`, Clippy, testes e build Release na V2.
- `common.ps1`: funções auxiliares compartilhadas pelos wrappers.
- `benchmark/perf-profile-s0.ps1`: guarda histórico desativado; recusa execução e não invoca harness. S0/OutRun permanece NOT RUN e fora dos gates.

Scripts de benchmark/build específicos da V1 foram arquivados em `legacy/v1/scripts/`. Não os restaurar como ferramentas ativas. O benchmark S0/OutRun permanece NOT RUN e fora dos gates; não executá-lo nem criar substituto.

Consulte [SUN V2](../SUN-V2/README.md).
