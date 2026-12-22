# Plano de reorganização estrutural do repositório — 2026-12-22

**Status:** em execução controlada; este documento não autoriza merge nem alteração funcional do emulador.

## Objetivo

Tornar a raiz do repositório a única raiz operacional do SUN V2 e isolar integralmente o SUN V1 em `legacy/v1/`. A reorganização é estrutural: não altera semântica de hardware, timing, CHRONOS, Z80, VDP, PSG, gates ou escopo de compatibilidade.

## Estrutura de destino

- `Cargo.toml` e `Cargo.lock`: workspace Rust V2 único na raiz.
- `apps/`, `crates/`, `benchmarks/`, `tests/`, `tools/`, `verification/`: conteúdo ativo promovido de `SUN-V2/`.
- `docs/`: documentação V2 promovida de `SUN-V2/docs/`.
- `README.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, `WORK_STATE.md`, `OPERATIONAL_STATE_*.md`, `CONTRIBUTING.md` e licença V2: promovidos à raiz.
- `legacy/v1/`: código, documentação, manifests, scripts, workflows, ferramentas, testes, artefatos e licenças exclusivamente V1.
- `.github/`: somente automação ativa V2 e ferramentas de governança compartilhadas. Workflows V1 serão arquivados sob `legacy/v1/workflows/`.
- `dats/`: manter na raiz somente o DAT SMS efetivamente incluído pelo crate V2; arquivar os demais DATs V1 em `legacy/v1/data/`.

## Inventário inicial

Na baseline `main` consultada em 2026-12-22:

- A árvore continha 1.520 entradas.
- O workspace V2 estava em `SUN-V2/Cargo.toml`, com lockfile próprio.
- A V2 já possuía `apps/desktop`, crates, benchmarks, testes, ferramentas, verification e documentação.
- A raiz ainda continha as árvores V1 `native/`, `rust/`, `docs/`, `scripts/`, `tests/`, `tools/`, além de `artifact/`, `third_party/`, `vendor/` e material de pesquisa Z80.
- `dats/Sega - Master System - Mark III (Parent-Clone) (20261013-064924).dat` é dependência compilada de `sms-memory` e deve permanecer acessível na raiz; os outros DATs não são dependências V2 identificadas.
- `.github/workflows/ci.yml` é a CI V2 ativa, mas contém filtros e comandos ancorados em `SUN-V2/`; a promoção exige atualização integral desses caminhos.
- As PRs #1964 e #1965 permanecem independentes e não serão descartadas nem incorporadas silenciosamente. A reorganização será baseada em `main` e conflitos de caminhos serão reconciliados após validar seus HEADs.

## Mapeamento de legado

- `native/` → `legacy/v1/source/native/`
- `rust/` → `legacy/v1/source/rust/`
- `scripts/` → `legacy/v1/source/scripts/`
- `tests/` → `legacy/v1/source/tests/`
- `tools/` → `legacy/v1/source/tools/`
- `docs/` da raiz atual → `legacy/v1/docs/historical-root/`
- `artifact/` → `legacy/v1/artifacts/`
- `third_party/` → `legacy/v1/third_party/`
- `vendor/` → `legacy/v1/vendor/`
- `z80-q-scf-ccf-mainline/` → `legacy/v1/research/z80-q-scf-ccf-mainline/`
- `.vscode/`, changelog e licença V1 → `legacy/v1/config/` e `legacy/v1/`, respectivamente.

Os arquivos já existentes em `legacy/v1/` serão preservados. Nenhuma colisão será resolvida por sobrescrita.

## Fases e critérios de saída

1. **Inventário e baseline:** registrar árvore, dependências, workflows e PRs abertas; confirmar que a branch de migração parte do SHA exato de `main`.
2. **Promoção V2:** mover conteúdo V2 para a raiz, preservar modos/SHAs e ajustar referências de workspace e documentação.
3. **Isolamento V1:** mover fontes e documentação históricas para `legacy/v1/`; manter proveniência e remover apenas artefatos comprovadamente gerados ou proibidos, com registro explícito.
4. **Automação:** corrigir path filters, comandos, caches, manifests e workflows; assegurar que arquivos em `legacy/v1/` não acionem build/teste de produção V2.
5. **Referências e higiene:** revisar links Markdown, `include_str!`, scripts, instruções de agentes, caminhos de IDE e regras de ignore.
6. **Validação:** `cargo fmt --all -- --check`, Clippy com `-D warnings`, testes do workspace, Release, verificações documentais/CI, `git diff --check` e testes direcionados. Checks condicionais SKIPPED não contam como PASS.
7. **PR e integração:** PR dedicada, draft/HOLD até revisão estrutural e checks aplicáveis PASS no HEAD exato. Não fazer merge automático.

## Invariantes

- Não alterar código funcional do emulador durante a migração.
- Não misturar correções de #1964/#1965 com a reorganização.
- Não permitir dependência de crate V2 para `legacy/v1/`.
- Não versionar ROMs, BIOS ou firmware proprietário.
- Preservar CHRONOS como autoridade temporal, execução serial, `BlockUnresolved` e UNKNOWNs.
- A mudança de caminhos não promove gates nem transforma shell em runtime SMS completo.
