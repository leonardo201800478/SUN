# SUN Emulator V2

<p align="center">
  <strong>Emulação Sega 8-bit em Rust — SMS, SG-1000 e plataformas regionais.</strong><br>
  Precisão temporal, arquitetura modular e experiência desktop nativa.
</p>

<p align="center">
  <a href="https://github.com/leonardo201800478/SUN/releases"><img src="https://img.shields.io/badge/version-0.4.0-blue" alt="SUN 0.4.0"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/backend-Rust-orange?logo=rust" alt="Backend Rust"></a>
  <a href="https://github.com/leonardo201800478/SUN/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-SUN--CNR%201.0-lightgrey" alt="Licença SUN-CNR 1.0"></a>
  <a href="https://github.com/leonardo201800478/SUN/releases"><img src="https://img.shields.io/badge/status-public%20beta-yellow" alt="Public beta"></a>
</p>

**SUN** (*Strife Uranus Neptune*) é um projeto independente de emulação da família Sega 8-bit. A linha V2 utiliza um backend modular em Rust, execução temporal coordenada pelo CHRONOS e uma aplicação desktop nativa.

> **Estado do projeto:** versão beta em desenvolvimento ativo. A versão 0.4.0 consolida a família SMS (SMS1/SMS2 e variantes regionais), SG-1000 e Game Gear, amplia os periféricos SMS e aprimora a calibração da Light Phaser e a integração com controles DualSense. A compatibilidade de catálogo continua sendo validada por jogo, perfil, mapper e revisão; não há promessa de compatibilidade universal.

<p align="center">
  <a href="https://github.com/leonardo201800478/SUN/releases">Baixar versões</a> ·
  <a href="https://github.com/leonardo201800478/SUN/issues">Reportar problema</a> ·
  <a href="https://github.com/leonardo201800478/SUN/discussions">Discussões</a>
</p>

---

## Plataformas

### Sega Master System — SMS1 e SMS2

- Perfis SMS1/SMS2 e variantes regionais integrados ao fluxo desktop.
- Caminhos VDP para os modelos suportados, incluindo modos de 192, 224 e 240 linhas conforme o perfil.
- BIOS/firmware, boot por firmware e caminhos de compatibilidade sem BIOS conforme a política do perfil.
- Mappers Sega Standard, Sega Extended, Codemasters, Korean, MSX/Zemina, Nemesis, Janggun, 4PAK e famílias multicart coreanas.
- PSG SN76489, pipeline de áudio e integração FM YM2413 conforme a configuração e o perfil admitido.

### Samsung Gam*Boy — variante coreana da família SMS

O Gam*Boy coreano é tratado como uma plataforma regional/variante da família Master System, não como Nintendo Game Boy nem como um core independente de 8-bit.

O trabalho de compatibilidade de cartuchos coreanos inclui:
- mapper Korean convencional com seleção de banco;
- famílias MSX/Zemina, Nemesis e Janggun;
- **11 variantes de Korean multi-cartridge**, com regras de paginação e registradores próprias;
- identificação por catálogo CRC-32 e heurísticas de software documentadas, sem confundir classificação de ROM com identidade física da placa.

A existência de um mapper ou de uma entrada de catálogo não certifica automaticamente todos os dumps, revisões ou jogos coreanos. Consulte a documentação de memória e a matriz de compatibilidade.

### Sega SG-1000

- Máquina dedicada `sun-sg1000-machine`, integrada ao workspace e ao desktop.
- Z80 compartilhado, CHRONOS, memória/mapper SG-1000, VDP TMS9918A e PSG SN76489.
- Padrões de vídeo NTSC 60 Hz e PAL 50 Hz.
- Carregamento de ROM e suporte a arquivos ZIP no desktop.
- Sessão com snapshots, apresentação de frames, entrada e pipeline PSG.

### Sega Game Gear

- Máquina dedicada `sun-gg-machine`, integrada ao workspace e ao runtime desktop (PR #2259).
- VDP/LCD próprio com viewport 160×144, CRAM de 12 bits (64 bytes) e portas de I/O próprias.
- PSG SN76489 com roteamento estéreo real e controle por registrador de estéreo.
- BIOS opcional de 1 KiB; o uso depende do perfil/configuração, não é requisito universal para iniciar jogos.
- Regiões e proporções de pixel (PAR) próprias, com runtime, snapshots e entrada integrados.

A integração da máquina não equivale a compatibilidade universal do catálogo; valide por jogo, revisão e perfil.

---

## Recursos da aplicação

- **CPU Z80:** execução integrada ao scheduler temporal, com caminhos especializados.
- **Vídeo:** seleção de backend gráfico Vulkan, Direct3D 12 ou OpenGL. Antes de iniciar, o SUN consulta a disponibilidade da API no ambiente e considera apenas backends suportados; shaders NTSC/CRT em duas etapas, controles de imagem e HDR.
- **Áudio:** opções de som e processamento DSP variam conforme os recursos de cada sistema; PSG SN76489, YM2413 nos perfis SMS compatíveis e saída host.
- **Controles:** teclado e gamepads SDL3, com configuração por máquina, comandos, atalhos e Rapid Fire.
- **Periféricos SMS:** SegaScope 3-D com seleção Automático/Esquerdo/Direito; Light Phaser com leitura óptica sincronizada ao raster e entradas por mouse, teclado, analógico ou giroscópio.
- **DualSense:** efeitos adaptativos no gatilho R2 da Light Phaser com modos Weapon, Continuous, Vibration e Bow, além de ajuste de resistência (1–8).
- **Recursos de sessão:** save states, avanço rápido, rewind e run-ahead.
- **RetroAchievements:** integração com conquistas e HUD. O SUN bloqueia Save State, avanço rápido e rewind no modo Hardcore. **Pendente:** cadastrar o User-Agent do SUN com RAdmin e, separadamente, solicitar aprovação Hardcore. Observação: pelas regras oficiais, criar Save States e usar fast-forward são permitidos; carregar Save States e usar rewind são proibidos. O bloqueio de fast-forward é uma restrição adicional do SUN.
- **SRAM:** persistência de memória de cartucho para identidades e mappers admitidos.
- **Menus por máquina:** opções e organização da interface são adaptadas ao sistema em execução, evitando expor configurações que não pertencem àquela máquina.
- **HUD em jogo:** exibição de FPS e notificações/estado de conquistas RetroAchievements, integrada à apresentação do jogo.
- **Diagnósticos e logs:** painel dedicado com monitoramento `full`, `basic` (padrão) e `zero` (somente eventos fatais/panic), buffer em RAM, persistência assíncrona, diretório configurável e limpeza de logs do SUN.
- **Experiência desktop:** interface Slint, ROMs recentes, diretórios configuráveis e preferências persistentes.
- **ROMs compactadas:** carregamento de ROM em ZIP no fluxo desktop.

Recursos integrados não significam que toda combinação de jogo, firmware, mapper, região ou dispositivo tenha sido validada.

## Arquitetura

A hierarquia do SUN é independente da ordem em que os consoles foram integrados. SMS, SG-1000, Game Gear e Mega Drive são implementações de sistemas; nenhum deles é a fundação dos demais. A arquitetura normativa e o mapa de migração estão em [ADR-0015](docs/decisions/ADR-0015-universal-system-model-host-hierarchy.md) e [SYSTEM_HIERARCHY.md](docs/architecture/SYSTEM_HIERARCHY.md).

| Domínio | Responsabilidade |
|---|---|
| SUN Universal Core | CHRONOS, contratos de barramento, lifecycle, input abstrato, áudio, vídeo/frame, transporte, snapshots/replay, rewind/fast-forward/run-ahead, observabilidade e telemetria |
| Hardware reutilizável | Chips identificados por dispositivo, como Z80 e SN76489; sem dependência de console |
| Sistemas | Composição própria de CPU, memória, mappers, VDP, áudio, I/O, periféricos e runtime |
| Modelos e perfis | Identidade física/revisão, região/configuração e compatibilidade de software mantidas separadas |
| Host / Presentation | GUI, SO, GPU, endpoints de áudio e dispositivos físicos; sem autoridade temporal |

| Sistema | Implementação de hardware |
|---|---|
| SMS | VDP SMS, mappers, I/O e periféricos SMS; YM2413 apenas nos perfis admitidos |
| SG-1000 | TMS9918A, memória/mappers e I/O SG-1000 |
| Game Gear | LCD/VDP Game Gear, CRAM, I/O e memória/cartucho próprios |
| Mega Drive | Implementação independente futura, consumindo os contratos universais |

Componentes com identidade física diferente não são fundidos por conveniência: o VDP SMS e o TMS9918A são dispositivos distintos. Tipos genéricos de frame, input e captura de áudio não podem permanecer nomeados ou alojados no runtime SMS apenas porque o SMS foi o primeiro sistema.

### Princípios técnicos

- Execução temporal serial e determinística, centralizada no CHRONOS.
- Hardware, CPU, memória, barramento, mapper, vídeo, áudio, IRQ, snapshots e replay pertencem ao backend Rust.
- A GUI cuida de interface, entrada, apresentação e integração com o sistema operacional; não emula hardware nem avança ciclos.
- Sem JIT, frame skipping ou atalhos que alterem artificialmente o tempo do hardware.
- Operações sem contrato ou evidência suficiente permanecem bloqueadas (*fail-closed*).
- `legacy/v1/` é somente referência histórica; não faz parte do workspace V2.

## Compatibilidade e limites

O SUN V2 oferece suporte de runtime às plataformas descritas acima, mas a compatibilidade de software é uma propriedade verificável por cenário. O resultado pode variar com:
- sistema e perfil regional;
- revisão de hardware/VDP representada pelo perfil;
- mapper e variante de multicart;
- identidade e presença de BIOS/firmware;
- revisão/hash da ROM e comportamento específico do jogo.

A cobertura do Z80, os diferenciais de hardware e a compatibilidade de gameplay continuam em evolução. Um teste sintético, um boot bem-sucedido ou a detecção de um mapper não equivalem à validação integral de um jogo. A matriz de compatibilidade registra os resultados reproduzíveis e seus limites.

## Download e instalação

Acesse [as versões publicadas no GitHub](https://github.com/leonardo201800478/SUN/releases) e leia as [notas da versão 0.4.0](docs/releases/0.4.0.md). O SUN permanece em desenvolvimento ativo; mantenha cópias de segurança dos saves e das configurações.

ROMs, BIOS e firmware protegidos não são fornecidos pelo repositório. Utilize apenas arquivos obtidos legalmente.

## Compilar a partir do código-fonte

### Para executar uma versão publicada

- Windows x64 é a plataforma desktop de referência atual.
- Driver gráfico atualizado com suporte a pelo menos um backend selecionável pelo SUN (Vulkan, Direct3D 12 ou OpenGL, conforme disponibilidade do sistema).
- Dispositivo de áudio funcional e periférico de entrada compatível (teclado; gamepad conforme suporte do sistema).
- ROMs e, quando aplicável ao perfil escolhido, BIOS/firmware obtidos legalmente pelo usuário. BIOS não é requisito universal para todos os sistemas/perfis.
- Baixe o pacote correspondente em [GitHub Releases](https://github.com/leonardo201800478/SUN/releases) e consulte as notas da versão. Não há, nesta documentação, uma exigência confirmada de instalação separada do Rust para executar o pacote publicado.

### Para compilar a partir do código-fonte

- Rust toolchain compatível com `Cargo.toml`/`Cargo.lock` (edition 2024; use a versão estável indicada pelo projeto/CI).
- Toolchain C/C++ e linker nativos da plataforma. No Windows x64, use Visual Studio Build Tools com componentes de compilação C++ e Windows SDK compatíveis com os crates nativos do workspace.
- Dependências de sistema exigidas pelo Slint, WGPU, SDL3 e backend gráfico selecionado. Os requisitos variam por plataforma e backend; consulte a documentação das dependências e os erros de build do alvo utilizado.
- Windows x64 é a plataforma desktop de referência atual. O suporte em outras plataformas depende dos backends e dependências disponíveis e deve ser validado no ambiente-alvo.

### Executar

Na raiz do repositório:

```powershell
cargo run --release --locked --manifest-path apps/desktop/Cargo.toml
```

### Validar o workspace

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo build --release --workspace --locked
git diff --check
```

## Documentação

- [Instruções do projeto](PROJECT_INSTRUCTIONS.md) — arquitetura, regras permanentes e governança.
- [Roadmap](ROADMAP.md) — prioridades e etapas atuais das plataformas integradas.
- [Estado operacional](OPERATIONAL_STATE_20261231.md) — baseline da versão 0.4.0, incluindo as PRs #2257, #2259, #2260 e #2263.
- [Notas de versão 0.4.0](docs/releases/0.4.0.md) — novidades, alterações e limites conhecidos.
- [Índice documental](docs/PROJECT_DOCUMENTATION_INDEX.md) — hierarquia e catálogo.
- [Arquitetura regional e plataforma coreana](docs/architecture/SMS_REGIONAL_SYSTEMS_AND_KOREAN_PLATFORM_PLAN_20261226.md).
- [Memória e mappers SMS](crates/sms-memory/README.md).
- [Matriz de compatibilidade](docs/testing/GAME_COMPATIBILITY_MATRIX.md).
- [ADRs e decisões](docs/decisions/) e [verificação](verification/).

## Reportar bugs e contribuir

Abra uma [issue](https://github.com/leonardo201800478/SUN/issues) e informe, sempre que possível:
1. Versão do SUN e sistema operacional.
2. Sistema, modelo/região, mapper e configuração de vídeo/áudio.
3. Nome e revisão do jogo — não anexe ROMs ou BIOS.
4. Passos para reproduzir o problema.
5. Logs, capturas e comportamento esperado versus observado.

## Licença

O projeto utiliza a licença **SUN-CNR 1.0**. Leia [LICENSE](LICENSE) antes de copiar, modificar ou redistribuir o software.

---

<p align="center">
  Desenvolvido por <strong>Leo Strife</strong> · <a href="https://github.com/leonardo201800478">GitHub</a>
</p>
