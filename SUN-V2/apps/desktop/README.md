# SUN V2 Desktop

Aplicação desktop nativa em Rust + Slint. Este pacote é o host de apresentação e entrada; não implementa emulação.

## Estado atual

- Shell Slint modular, sem UI monolítica inline.
- Navegação: Biblioteca, Controles, Configurações e Diagnóstico.
- Menus Arquivo, Sistema, Exibir e Ajuda.
- Diálogo nativo para selecionar `.sms`, `.bin` e `.zip`; ROMs recentes podem ser reabertas e a mídia pode ser fechada.
- ZIP é lido em memória, sem extração: exige exatamente uma entrada `.sms`/`.bin`, rejeita entradas duplicadas/sobrepostas, criptografia e caminhos inseguros.
- Limites locais de segurança: ROM descompactada até 32 MiB, arquivo ZIP até 64 MiB, no máximo 1024 entradas e até 128 MiB de tamanho expandido declarado. Esses limites são políticas do host, não limites físicos do console.
- Histórico recente e preferências de proporção/FPS persistidos localmente.
- Entrada de teclado: setas, Z e X por padrão; remapeamento por captura de tecla, validação de duplicidade, restauração dos padrões e persistência local. Perda de foco limpa todas as teclas.
- SDL3 compartilhado no Windows: gamepads mapeados, hotplug, D-pad/eixos analógicos e dois slots P1/P2. P1 combina teclado e gamepad; P2 usa o segundo gamepad. Perda de foco limpa as teclas pressionadas; polling de gamepad permanece no host e não está conectado ao runtime.
- Proporções reais de viewport 4:3, 1:1 e 16:9; overlay FPS preparado para métricas reais; tela cheia por F11 e abrir ROM por Ctrl+O.
- Comandos de transporte desabilitados enquanto o backend SMS não declarar uma sessão executável.
- SG-1000, saída de áudio PCM, frames reais e integração de input com o runtime permanecem indisponíveis.

**Selecionar uma ROM não carrega nem executa o cartucho.** A seleção apenas registra o arquivo no host. Não há adapter fictício para SUN V2.

## Executar

A partir da raiz do repositório:

```powershell
.\SUN-V2\apps\desktop\scripts\run-desktop.ps1
```

O build usa Slint 1.19.1, rfd 0.18.0, zip 9.10.0 e SDL3 0.23.0 (DLL compartilhada empacotada no Windows), com versões fixadas no manifesto e no lockfile do workspace. O build Windows com SDL3 a partir do código-fonte requer CMake e uma toolchain C/C++ disponível. O script `scripts/run-desktop.ps1` copia a DLL gerada para junto do executável; a DLL é artefato local e nunca deve ser versionada. A API SDL3 fica isolada em `src/gamepad.rs`; o wrapper Rust consultado ainda sinaliza migração/integração em andamento, por isso o uso é restrito às funções documentadas de gamepad.

## Organização

- `ui/components`: menu, navegação, transporte e status.
- `ui/pages`: biblioteca, controles, configurações e diagnóstico.
- `src/commands.rs`: IDs estáveis e catálogo de comandos aceitos.
- `src/media.rs`: inspeção de mídia selecionada.
- `src/preferences.rs`: preferências locais e histórico.
- `src/input.rs`: snapshots semânticos, composição OR teclado/gamepad e isolamento P1/P2.
- `src/gamepad.rs`: polling SDL3, hotplug, atribuição de dois slots e normalização dos controles padrão.
- `src/backend.rs`: capacidades declaradas do backend; atualmente fail-closed.
- `src/main.rs`: composição do host e callbacks finos.

A GUI não acessa CPU, CHRONOS, Scheduler, barramento, memória, VDP ou PSG. Os snapshots de input permanecem no host; não são enviados ao Scheduler nem avançam ciclos. A futura integração será por uma API de sessão coarse-grained e snapshots/eventos imutáveis, quando o runtime SMS real existir.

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

A validação física em Windows x64 continua necessária para diálogos nativos, navegação, teclado, tela cheia, escala de janela e encerramento. CI não substitui o aceite físico.
