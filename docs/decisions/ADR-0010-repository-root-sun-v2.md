# ADR-0010 — SUN V2 como raiz operacional do repositório

- **Status:** Aceito pelo responsável em 22/12/2026.
- **Escopo:** organização física do repositório, workspace, documentação e automação.
- **Não altera:** arquitetura de emulação, contratos temporais, gates, comportamento de hardware ou critérios de compatibilidade.

## Contexto

O SUN V2 foi criado sob `SUN-V2/` para manter separação explícita em relação ao SUN V1. A implementação V2 cresceu até conter o workspace Cargo, crates, desktop, ferramentas, testes, benchmarks, verification e documentação normativa. Ao mesmo tempo, a raiz continuou contendo grandes árvores de código e documentação V1.

Essa disposição criou dois níveis de raiz e tornou ambíguos o README, as instruções de agentes, os comandos Cargo, os filtros de CI e os caminhos de ferramentas. A separação lógica entre gerações é necessária, mas o aninhamento completo da única linha ativa não agrega isolamento técnico.

## Decisão

1. A raiz do repositório é a raiz operacional exclusiva do SUN V2.
2. O único workspace Cargo de produção é `Cargo.toml` na raiz, com seu `Cargo.lock`.
3. `apps/`, `crates/`, `benchmarks/`, `tests/`, `tools/`, `verification/` e `docs/` na raiz são conteúdo SUN V2 ativo.
4. O SUN V1, incluindo fontes, documentação, scripts, testes, ferramentas, manifests, artefatos e materiais de pesquisa, permanece em `legacy/v1/`.
5. Nenhum crate V2 pode depender de código sob `legacy/v1/`. O material V1 é exclusivamente histórico, de consulta ou comparação; qualquer reimplementação exige proveniência e validação próprias.
6. A CI deve executar apenas os workspaces e ferramentas V2 aplicáveis. Mudanças em `legacy/v1/` devem acionar somente o guard de isolamento/documentação correspondente, nunca uma compilação V1.
7. Dados compartilhados só permanecem na raiz quando existe dependência V2 concreta e verificável. No momento, o DAT SMS incluído pelo crate `sms-memory` permanece em `dats/`; os DATs restantes foram arquivados.
8. O adaptador YM2413 de referência permanece em `tools/ym2413-nuked-oracle/` como ferramenta de pesquisa V2 isolada, sem dependência de runtime ou crate de produção.

## Consequências e migração

- `README.md`, `AGENTS.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, documentação normativa e workflows passam a descrever caminhos relativos à raiz.
- `include_str!`, filtros de path, working directories, caches e comandos CI devem acompanhar os novos caminhos.
- Os ADRs 0001 e 0003 continuam válidos quanto à independência arquitetural V1/V2; suas referências ao diretório físico `SUN-V2/` ficam supersedidas por esta decisão.
- A mudança estrutural não promove G1–G7, não declara runtime SMS funcional e não altera `BlockUnresolved`, UNKNOWNs ou a autoridade temporal CHRONOS.
- A reorganização deve ocorrer em branch/PR própria, com checks aplicáveis PASS no HEAD exato. SKIPPED não é PASS.

## Validação exigida

- Workspace Cargo root: fmt, Clippy `-D warnings`, testes e Release.
- Compilação do crate `sms-memory` confirma a resolução do DAT SMS.
- Workflow lint e change-impact classifier confirmam os novos caminhos.
- Guard de isolamento confirma ausência de manifests ativos em `legacy/v1/`.
- Pesquisa de referências ativas confirma ausência de dependências/caminhos de produção apontando para o antigo `SUN-V2/` ou para código V1.
