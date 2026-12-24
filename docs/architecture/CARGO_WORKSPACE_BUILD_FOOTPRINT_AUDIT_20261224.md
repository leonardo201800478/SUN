# Auditoria de Cargo, dependências e footprint de build — 24/12/2026

**Baseline auditada:** `main` em `1f0c4a98c6ca72f1e145d84f804ea4462d3c1bee` (após PR #2069).

**Escopo:** workspace Cargo V2, manifests ativos, Cargo.lock, referências de uso, perfis de compilação e workflows de CI.

**Regra:** nenhuma dependência ou gate foi removido apenas por contagem, tamanho ou ausência de consumidor imediato.

## 1. Resultado executivo

- **FACT:** o workspace é virtual, tem 21 membros e usa resolver 3.
- **FACT:** não havia `default-members`. Em workspace virtual, comandos Cargo executados na raiz sem `-p` ou `--workspace` selecionam todos os membros. Portanto, um `cargo build` ou `cargo test` simples na raiz operava como build/test do workspace inteiro.
- **FACT:** `Cargo.lock` contém 563 entradas de pacote, 517 nomes distintos e 39 nomes com mais de uma versão. Isso inclui dependências transitivas, build/dev dependencies e variantes específicas de plataformas; não significa que 563 crates sejam compiladas em cada build Windows.
- **FACT:** foram identificadas 11 dependências externas diretas nos manifests ativos. Todas têm referência de uso no código ou são parte explícita de um adaptador host planejado/implementado. Nenhuma foi classificada como seguramente removível.
- **FACT:** dois workflows dedicados repetiam validações já executadas pelo CI central; o workflow de Release também repetia fmt/Clippy/testes do desktop antes de compilar Release.
- **UNKNOWN:** não há medição versionada do tamanho de `target/` por perfil, pacote e etapa, nem medição de bytes transferidos por workflow. Portanto, esta auditoria não atribui uma economia exata em GB ou minutos.

## 2. Dependências externas diretas

| Dependência | Manifesto | Uso encontrado | Disposição |
|---|---|---|---|
| `crc32fast` | `sms-memory` | CRC-32 da imagem de cartucho | KEEP |
| `quick-xml` | `sms-memory` | Parser do DAT No-Intro | KEEP |
| `sha1` | `sms-memory` | Identidade compatível com DAT/No-Intro | KEEP |
| `sha2` | `sms-memory`, `sms-firmware`, `chronos-coordinator` | SHA-256 de ROM/firmware e digest canônico CHRONOS | KEEP |
| `rfd` | `apps/desktop` | Diálogo nativo para selecionar ROM | KEEP |
| `slint` | `apps/desktop` | GUI/host de apresentação | KEEP |
| `slint-build` | `apps/desktop` | Compilação dos arquivos declarativos `.slint` | KEEP |
| `wgpu` | `host-wgpu` | Upload/apresentação de frames | KEEP |
| `pollster` | `host-wgpu` | Ponte síncrona para inicialização assíncrona WGPU | KEEP |
| `wasapi` | `host-wasapi`, somente Windows | Worker nativo de saída de áudio | KEEP |
| `rtrb` | `host-wasapi`, somente Windows | Fila SPSC limitada entre produtor e worker WASAPI | KEEP |

**FACT:** `chronos-time`, Z80, barramento, contratos, VDP e PSG não declaram dependências externas diretas; `chronos-coordinator` usa `sha2` para o digest canônico.

**FACT:** não foram encontradas dependências `path` ativas para `legacy/v1/`.

### Dependências que parecem suspeitas, mas não devem ser removidas

- `wasapi` e `rtrb`: o worker ainda não está conectado ao runtime/desktop porque não há produtor PCM, mas `SMS_AUDIO_HOST_OUTPUT_001.md` seleciona explicitamente WASAPI e documenta o worker implementado. É um componente host isolado, não uma dependência acidental.
- `sun-sms-audio-dsp`: ainda não publica PCM no runtime, mas implementa transferência, mistura e resampling planejados para a saída de áudio.
- `sun-sms-firmware`: o catálogo existe, mas ainda não está ligado à admissão/boot de `SmsMachine`.
- `sun-observability` e `sun-performance`: infraestrutura auxiliar; não devem ser excluídas por não participarem do caminho de gameplay atual.
- `benchmarks/temporal` e `benchmarks/vdp`: ferramentas de medição, não dependências de runtime.

Esses pacotes permanecem membros do workspace para resolução, manutenção e validação explícita, mas não precisam ser incluídos no conjunto padrão de cada iteração local.

## 3. Cargo.lock e duplicações

**FACT:** 563 entradas representam 517 nomes; 39 nomes aparecem em mais de uma versão. Exemplos incluem `windows-sys`, `windows-targets`, `syn`, `thiserror`, `hashbrown`, `objc2` e componentes de Wayland/DRM.

**INTERPRETAÇÃO:** essas duplicações são predominantemente consequências da árvore transitiva de Slint/Winit/FemtoVG/WGPU, dependências de build e dependências específicas de sistemas operacionais. O lockfile não informa que cada versão seja compilada no alvo Windows x64. Não é correto remover ou editar entradas manualmente; o Cargo deve recalcular o lockfile a partir de manifests e features.

**FACT (análise estática das arestas registradas no lockfile):** a closure de dependências do pacote `sun-desktop` alcança 553 das 563 entradas do `Cargo.lock`, considerando arestas transitivas e todas as variantes de target registradas. Isso confirma que a pilha desktop (Slint/Winit/FemtoVG/WGPU e suas build dependencies) domina a resolução do lockfile. **Não** significa que 553 pacotes sejam compilados ou baixados em cada build Windows: o lockfile também registra dependências condicionais de outros sistemas e features.

### Features Slint

O desktop habilita:
- `backend-winit`;
- `renderer-femtovg-wgpu` + `unstable-wgpu-30`;
- `renderer-femtovg`.

A feature OpenGL não é duplicação comprovadamente inútil: `apps/desktop/README.md` documenta OpenGL como fallback automático quando Vulkan/WGPU falha. Removê-la alteraria uma capacidade de compatibilidade do desktop. A feature WGPU é necessária ao caminho Vulkan compartilhado com `sun-host-wgpu`.

**DECISÃO:** preservar as features atuais até uma alteração explícita do contrato de fallback gráfico e validação física.

## 3.1 Divergência de stack que permanece em aberto

**FACT:** o manifest ativo fixa Slint `=1.19.1` (com `compat-1-18`), enquanto `AGENTS.md` ainda descrevia Slint 1.18.x e CPAL 0.18.2. O lockfile ativo não contém CPAL; o crate `sun-host-wasapi` usa `wasapi = 0.28.0` e `rtrb = 0.4.1`. A documentação atual `SMS_AUDIO_HOST_OUTPUT_001.md` seleciona WASAPI como worker Windows, mas deixa explícito que ele ainda não está conectado ao runtime/desktop. O desktop também mantém Vulkan/WGPU com OpenGL como fallback documentado.

**DECISÃO DESTA AUDITORIA:** não trocar Slint, não introduzir CPAL e não remover WASAPI. A auditoria arquitetural `AUDIT_SUN_V2_20261222.md` já registra o alinhamento da stack como decisão pendente que exige ADR/validação própria. Uma auditoria de footprint não deve resolver silenciosamente essa divergência.

## 4. Workspace: ajuste de seleção padrão

**Problema FACT:** como o workspace é virtual e não definia `default-members`, comandos simples na raiz selecionavam os 21 membros. Isso inclui ferramentas independentes que não fazem parte da cadeia de dependências do executável desktop.

**Correção aplicada nesta PR:**
- `default-members = ["apps/desktop"]`.

Efeito esperado:
- `cargo build`, `cargo test` e comandos equivalentes sem seleção explícita na raiz trabalham no executável desktop e em suas dependências;
- `cargo test -p sun-sms-vdp` continua selecionando um subsistema específico;
- `cargo test --workspace`, `cargo clippy --workspace` e `cargo build --release --workspace` continuam incluindo todos os membros. Nenhum gate integral foi reduzido.

A análise da closure de dependências do pacote desktop no lockfile identificou sete membros internos fora dessa closure: `sun-chronos-bench`, `sun-host-wasapi`, `sun-observability`, `sun-performance`, `sun-sms-audio-dsp`, `sun-sms-firmware` e `sun-vdp-bench`. Eles deixam de ser compilados por padrão, mas permanecem no workspace e nos gates completos.

## 5. Perfis e diretório target

**FACT:** o root manifest não definia perfis. Os defaults Cargo para `dev`/`test` mantêm debug information completa; `dev` também usa compilação incremental por padrão. A combinação pode aumentar substancialmente `target/debug` e `target/debug/incremental` em um workspace com Slint/WGPU e macros/build scripts.

**Correção aplicada nesta PR:**
- `[profile.dev] debug = 1`;
- `[profile.test] debug = 1`.

Isso mantém line tables úteis para depuração, reduzindo informação de debug em relação ao nível completo. A compilação incremental local permanece habilitada para não sacrificar a velocidade das iterações.

**CI:** os jobs Rust centrais passam a usar `CARGO_PROFILE_DEV_DEBUG=0` e `CARGO_PROFILE_TEST_DEBUG=0`. O GitHub Actions define `CI=true`, e o Cargo já desativa incremental por padrão nesse ambiente; não adicionamos `CARGO_INCREMENTAL=0` redundante. Localmente, incremental permanece habilitado para acelerar recompilações. O perfil Release não é alterado.

**UNKNOWN:** redução exata do diretório `target` depende de medições reais antes/depois no mesmo runner, SHA, toolchain, target e conjunto de comandos. Não há número de economia presumido nesta PR.

## 6. CI: redundâncias encontradas e removidas

| Workflow/job anterior | Sobreposição | Ajuste |
|---|---|---|
| `sun-v2-sms-audio-dsp.yml` em PR | `crates/sms-audio-dsp` já cai no classificador fail-closed e aciona workspace Clippy/testes | Mantido para `workflow_dispatch`; removido disparo automático de PR |
| `sun-v2-wgpu.yml` em PR | WGPU/desktop já são incluídos no workspace Clippy/testes; desktop também é incluído no Release | Mantido para `workflow_dispatch`; removido disparo automático de PR |
| `windows-release-build` | Repetia fmt, Clippy e testes do desktop que o job workspace já executa | Removidas as três etapas repetidas; build Release integral permanece |
| `windows-sms-component-regression` | Também era disparado por qualquer mudança em workflow (`ci=true`), mesmo quando o job workspace completo já era exigido | Agora executa em dispatch ou mudanças nos componentes SMS/Z80 cobertos; o agregado usa a mesma regra |

**Gates preservados:**
- workspace Windows: fmt, Clippy `-D warnings`, testes unitários e de integração de todos os membros;
- Release Windows: `cargo build --release --workspace --locked`;
- A08-5 Linux;
- quality aggregate e classificação fail-closed, com `SKIPPED` não contado como PASS;
- regressões direcionadas de componentes.

As validações de áudio DSP e WGPU continuam disponíveis manualmente e permanecem cobertas automaticamente pelo workspace central em mudanças de código Rust.

## 7. Alterações desta PR

1. Define o desktop como `default-member` para comandos locais sem seleção.
2. Define debug info nível 1 para perfis locais `dev` e `test`.
3. Reduz debug info e desativa incremental somente nos jobs Rust centrais do CI.
4. Remove a repetição de fmt/Clippy/testes desktop do job Release.
5. Desativa gatilhos automáticos duplicados dos workflows WGPU e áudio DSP, preservando execução manual.
6. Evita disparar regressão de componentes em mudanças apenas de workflow; mudanças Rust continuam exigindo workspace completo.
7. Cancela execuções CI supersedidas pelo HEAD mais recente do mesmo PR/branch.
8. Documenta o novo comportamento padrão em `AGENTS.md`.

**Não foram removidas dependências externas, crates, testes de subsistema, gates de Release, benchmarks ou artefatos de evidência.** `Cargo.lock` não foi editado manualmente.

## 8. Limites da auditoria e próximos dados

Esta etapa combinou inspeção dos manifests, lockfile, referências de código, documentos de arquitetura e workflows. O ambiente desta auditoria não ofereceu checkout local executável do repositório; portanto, `cargo tree -e features`, `cargo tree -d` e `cargo build --timings` não foram executados localmente.

Para fechar a medição quantitativa depois do merge, registrar no mesmo runner:
1. tamanho de `target/debug`, `target/debug/incremental` e `target/release` antes/depois;
2. `cargo tree --target x86_64-pc-windows-msvc -e features` para desktop, WGPU e WASAPI;
3. `cargo tree --duplicates` com identificação da cadeia que exige cada versão;
4. duração e bytes de cache/download por job nos workflows comparáveis.

Até esses dados existirem, o número de pacotes do lockfile não deve ser usado como proxy de dependências compiladas, e nenhuma dependência transitiva deve ser removida por dedução.
