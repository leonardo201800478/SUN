# SUN V2 Desktop

Aplicação desktop nativa em Rust + Slint. A GUI é somente host de apresentação, configuração e entrada; não implementa emulação nem controla ciclos.

## Escopo da interface

- Janela única e enxuta: superfície de vídeo central, painel lateral de configuração, menu superior, transporte e barra de estado; sem abas de navegação nem páginas sobrepostas.
- Janela inicial de 1440 × 900, redimensionável, com mínimo de 900 × 580; o painel mantém largura adaptativa e a superfície preserva a proporção escolhida.
- Sem biblioteca, catálogo, scraping, capas, favoritos ou scanner de jogos.
- Configurações agrupadas em Sistema, Vídeo, Áudio, Controles e Diagnóstico, dentro da mesma janela.
- Seleção de ROM por diálogo nativo para `.sms` e `.bin`; `sun-sms-runtime` carrega os bytes para memória imutável do processo e calcula SHA-256/SHA-1/CRC-32, com inspeção read-only opcional do cabeçalho TMR SEGA. Isso não escolhe mapper/BIOS nem inicia a CPU.
- Proporções de apresentação 4:3, 1:1 e 16:9 persistidas localmente.
- Vulkan é o renderer padrão; OpenGL pode ser selecionado manualmente para compatibilidade. A preferência é persistida e aplicada na próxima inicialização. Se Vulkan falhar no modo padrão, OpenGL é tentado automaticamente.
- Tela cheia por F11; menus, configuração, transporte e status são ocultados para dedicar toda a janela à superfície de vídeo. Esc restaura o layout normal.
- Teclado observado pelo host: setas, Z e X; perda de foco libera todas as teclas.
- Comandos de transporte permanecem desabilitados enquanto não houver sessão SMS executável.
- Menu Emulação expõe iniciar, pausar, parar, reset e avanço de quadro; os comandos só são habilitados quando o host recebe uma sessão SMS executável. Inspecionar uma ROM não equivale a carregá-la ou executá-la.
- Backend gráfico solicitado explicitamente: Vulkan via Slint/WGPU. Se a inicialização Vulkan falhar no modo padrão, tenta OpenGL. A interface mostra o renderer efetivamente selecionado.
- Áudio, gamepads, save states, FPS e frame-time não são anunciados como disponíveis sem integração real.

## Executar

A partir da raiz:

```powershell
cargo run --release --locked --manifest-path apps/desktop/Cargo.toml
```

Slint está fixado em 1.19.1 e rfd em 0.18.0. O build habilita Winit, FemtoVG/WGPU para Vulkan e FemtoVG/OpenGL como fallback.

## Organização

- `ui/components/menu-bar.slint`: menus de aplicação.
- `ui/components/video-surface.slint`: superfície central e preservação da proporção.
- `ui/components/configuration-panel.slint`: configuração compacta e diagnóstico.
- `ui/components/transport-bar.slint`: comandos de sessão, bloqueados sem runtime.
- `src/commands.rs`: IDs estáveis de comandos.
- `src/media.rs`: validação de extensão no host e carregamento via `SmsRuntimeMedia`.
- `src/preferences.rs`: persistência da proporção e do modo gráfico.
- `src/input.rs`: estado semântico de teclado e liberação por perda de foco.
- `src/backend.rs`: capacidades declaradas do runtime; atualmente fail-closed.
- `src/main.rs`: seleção do renderer, composição do host e callbacks.

A GUI mantém somente o handle da mídia carregada e consome APIs coarse-grained de `sun-sms-runtime`; não acessa CPU, CHRONOS, Scheduler, barramento, memória, VDP ou PSG. O boot e a execução continuam bloqueados enquanto os contratos de perfil físico, mapper, firmware, I/O e timing permanecerem unresolved.

## Atalhos

| Tecla | Ação |
|---|---|
| Setas | Direções |
| Z | Botão 1 |
| X | Botão 2 |
| Ctrl+O | Abrir diálogo de ROM |
| F11 | Alternar tela cheia |
| Esc | Sair da tela cheia ou fechar menu contextual |

## Validação

```powershell
cargo fmt --manifest-path Cargo.toml --all -- --check
cargo clippy --manifest-path Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path Cargo.toml --release --workspace --locked
```

A validação física em Windows x64 continua necessária para seleção Vulkan/OpenGL, resize, escala, fullscreen, diálogo nativo, teclado e encerramento. Alterar o modo gráfico no painel exige reiniciar a aplicação; o renderer em uso não é trocado durante uma janela já criada. CI não substitui o aceite físico. Não versionar ROMs ou BIOS.
