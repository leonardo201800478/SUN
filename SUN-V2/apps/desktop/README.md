# SUN V2 Desktop

Aplicação desktop nativa em Rust + Slint. Este pacote é o host de apresentação e entrada; não implementa emulação.

## Estado atual

- Shell Slint modular, sem UI monolítica inline.
- Navegação: Biblioteca, Controles, Configurações e Diagnóstico.
- Menus Arquivo, Sistema, Exibir e Ajuda.
- Diálogo nativo para selecionar arquivos `.sms` e `.bin`.
- Validação de arquivo regular, extensão suportada e tamanho não zero.
- Histórico recente e preferência de proporção persistidos localmente. O indicador de FPS fica desabilitado até o backend publicar métricas reais.
- Entrada de teclado observada pelo host: setas, Z e X; perda de foco limpa todas as teclas. Os estados ainda não são enviados a uma sessão emulada.
- Proporções reais da superfície de apresentação 4:3, 1:1 e 16:9; tela cheia por F11.
- Comandos de transporte desabilitados enquanto o backend SMS não declarar uma sessão executável.
- SG-1000, saída de áudio, frames e gamepads permanecem indisponíveis nesta primeira fatia.

**Selecionar uma ROM não carrega nem executa o cartucho.** A seleção apenas registra o arquivo no host. Não há adapter fictício para SUN V2.

## Executar

A partir da raiz do repositório:

```powershell
cargo run --release --locked --manifest-path SUN-V2/apps/desktop/Cargo.toml
```

O build usa Slint 1.19.1 e rfd 0.18.0, com versões fixadas no manifesto e no lockfile do workspace.

## Organização

- `ui/components`: menu, navegação, transporte e status.
- `ui/pages`: biblioteca, controles, configurações e diagnóstico.
- `src/commands.rs`: IDs estáveis e catálogo de comandos aceitos.
- `src/media.rs`: inspeção de mídia selecionada.
- `src/preferences.rs`: preferências locais e histórico.
- `src/input.rs`: snapshot semântico de teclado e liberação por perda de foco.
- `src/backend.rs`: capacidades declaradas do backend; atualmente fail-closed.
- `src/main.rs`: composição do host e callbacks finos.

A GUI não acessa CPU, CHRONOS, Scheduler, barramento, memória, VDP ou PSG. A futura integração será por uma API de sessão coarse-grained e snapshots/eventos imutáveis, quando o runtime SMS real existir.

## Atalhos atuais

| Tecla | Ação |
|---|---|
| Setas | Direções do controle |
| Z | Botão 1 |
| X | Botão 2 |
| F11 | Alternar tela cheia |
| Esc | Fechar menu contextual |

## Validação

```powershell
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path SUN-V2/Cargo.toml --release --workspace --locked
```

A validação física em Windows x64 continua necessária para diálogos nativos, navegação, teclado, tela cheia, proporções da superfície, escala de janela e encerramento. CI não substitui o aceite físico. A seleção de mídia apenas inspeciona metadados; não valida identidade de ROM, mapper, perfil de hardware nem executa o conteúdo.
