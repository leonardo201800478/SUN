# V1 — acervo legado preservado

A V1 foi congelada. Este diretório reúne artefatos que precisaram sair dos pontos ativos de descoberta (workspace Cargo, CI e scripts de manutenção), sem apagar seu conteúdo.

## Regra operacional

- **Não compilar nem executar a V1.**
- Não restaurar `Cargo.toml` ou `Cargo.lock` na raiz.
- Não restaurar o workspace independente de `native/audio_output`.
- Não reativar workflows arquivados.
- Não adicionar dependências V1 ao workspace V2.
- A V1 serve somente para consulta, auditoria de proveniência e comparação técnica.
- O único workspace ativo fica na raiz. O conteúdo desta pasta é histórico e não participa do build V2.

## Localização do código-fonte histórico

Para preservar o histórico e evitar uma movimentação massiva de caminhos que quebraria referências documentais, os fontes V1 permanecem em seus diretórios históricos:

- `source/native/`: crates de hardware, scheduler, áudio, vídeo, input, observabilidade e host desktop V1.
- `source/rust/`: runtimes SMS/SG-1000 V1.
- `source/tests/` e `vendor/`: testes/fixtures históricos V1, fora da CI V2. `source/tools/` contém utilitários históricos V1. O adaptador de oráculo externo YM2413 foi preservado em `../../tools/ym2413-nuked-oracle/` como ferramenta de pesquisa isolada, não runtime nem dependência Cargo; consultar licença e proveniência antes de reutilizar.
- `docs/`: documentação, ADRs, auditorias e evidências históricas V1. As versões anteriores do README raiz, índice `docs/README.md` e `rust/README.md` também foram preservadas aqui. A documentação normativa atual está em `../../docs/`.

Os diretórios `source/native/` e `source/rust/` contêm marcadores README explicando seu estado legado.

## Artefatos arquivados aqui

- `build-system/`: manifests/lockfiles raiz e o workspace CPAL independente, preservados com extensão `.legacy`.
- `manifests/`: os manifests Cargo dos crates em `source/native/` e `source/rust/`, preservados como `Cargo.toml.legacy`; o workspace independente `native/audio_output` foi preservado em `build-system/`. Os diretórios de código não contêm mais manifests ativos.
- `workflows/`: workflows GitHub Actions que compilavam ou testavam V1; removidos de `.github/workflows/`. O CI original foi preservado como `ci.yml.legacy`.
- `scripts/`: scripts de benchmark/build V1 retirados da área de execução ativa, incluindo as versões originais de `compile-fast.ps1` e `project.ps1`.

## Histórico e evidência

Os caminhos originais e o conteúdo integral continuam disponíveis no histórico Git. Não interpretar um teste antigo como evidência da V2: qualquer resultado deve permanecer vinculado ao SHA, ambiente, perfil e escopo originais.

O benchmark S0/OutRun da V1 permanece **NOT RUN** e fora dos gates. Não procurar ROM, não executar `perf-baseline-s0.ps1` e não criar substituto.
