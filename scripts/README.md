# Scripts do SUN

Os scripts de manutenção ativos neste diretório são exclusivamente V2:

- `compile-fast.ps1`: executa `cargo check` somente no manifest `SUN-V2/Cargo.toml` e falha se encontrar qualquer manifest Cargo fora da V2.
- `project.ps1`: audita o isolamento, o grafo de dependências local e executa fmt/Clippy/testes/build somente na V2.
- `common.ps1`: funções auxiliares compartilhadas pelos wrappers.

Scripts de benchmark/build específicos da V1 foram arquivados em `legacy/v1/scripts/`. Não os restaurar como ferramentas ativas. O benchmark S0/OutRun permanece NOT RUN e fora dos gates; não executá-lo nem criar substituto.

Consulte [SUN V2](../SUN-V2/README.md).
