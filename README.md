# SUN Emulator V2

<p align="center">
  <strong>Um emulador Sega 8-bit construído em Rust.</strong><br>
  Precisão temporal, arquitetura modular e uma experiência desktop moderna.
</p>

<p align="center">
  <a href="https://github.com/leonardo201800478/SUN/releases"><img src="https://img.shields.io/badge/version-0.2.0--beta-blue" alt="SUN 0.2.0 Beta"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/backend-Rust-orange?logo=rust" alt="Backend Rust"></a>
  <a href="https://github.com/leonardo201800478/SUN/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-SUN--CNR%201.0-lightgrey" alt="Licença SUN-CNR 1.0"></a>
  <a href="https://github.com/leonardo201800478/SUN/releases"><img src="https://img.shields.io/badge/status-public%20beta-yellow" alt="Public beta"></a>
</p>

**SUN** (*Strife Uranus Neptune*) é um projeto independente de emulação da família Sega 8-bit. A versão **0.2.0 Beta** marca a primeira distribuição pública da nova geração do emulador: um backend em Rust, um runtime SMS integrado e uma interface desktop nativa.

> **Estado do projeto:** software beta em desenvolvimento ativo. Recursos, compatibilidade e comportamento podem mudar entre versões. A compatibilidade não é universal e ainda existem limites de hardware, perfis e jogos em validação.

<p align="center">
  <a href="https://github.com/leonardo201800478/SUN/releases">Baixar versões</a> ·
  <a href="https://github.com/leonardo201800478/SUN/issues">Reportar problema</a> ·
  <a href="https://github.com/leonardo201800478/SUN/discussions">Discussões</a>
</p>

---

## Visão geral

O SUN V2 está sendo desenvolvido com foco inicial no **Sega Master System**. A arquitetura separa a emulação do hardware da interface gráfica: CPU, memória, barramentos, VDP, áudio e tempo virtual são responsabilidade do backend Rust; a aplicação desktop cuida de entrada, configuração e apresentação.

### Destaques da versão 0.2.0 Beta

- **Emulação SMS:** runtime integrado com seleção de perfis de sistema/região, boot por firmware e suporte a diferentes famílias de mapper.
- **CPU Z80:** execução integrada ao scheduler temporal, com caminhos especializados e preservação dos contratos de barramento.
- **Vídeo:** modos de apresentação e shaders em duas etapas, com opções NTSC e CRT, controles de imagem e ajuste de HDR.
- **Renderização:** seleção de backend gráfico Vulkan, Direct3D 12 ou OpenGL, conforme suporte do ambiente.
- **Áudio:** PSG SN76489 e integração do sintetizador FM YM2413, com modos de operação e controles de processamento.
- **Controles:** teclado e gamepads, com configuração de comandos e combinações de teclas.
- **Recursos de sessão:** save states, avanço rápido, rewind e run-ahead.
- **RetroAchievements:** integração com conquistas e acompanhamento de progresso.
- **SRAM:** persistência de memória de cartucho para identidades de software suportadas.
- **Experiência desktop:** interface Slint, lista de ROMs recentes, diretórios configuráveis e preferências persistentes.

Os itens acima descrevem funcionalidades integradas ao projeto; isso não significa que todos os jogos, perfis de hardware ou dispositivos tenham validação completa.

## Capturas de tela

As imagens da interface serão adicionadas aqui nas próximas atualizações. Enquanto isso, veja o histórico de versões e as alterações recentes:

- [Releases](https://github.com/leonardo201800478/SUN/releases)
- [Histórico de alterações](https://github.com/leonardo201800478/SUN/commits/main)

## Sistemas e compatibilidade

O foco de desenvolvimento e validação desta versão é o **Sega Master System**. O projeto inclui caminhos para SMS1/SMS2, perfis NTSC/PAL/PAL-M, firmware e diferentes mappers, mas a seleção de um perfil não deve ser interpretada como certificação de compatibilidade integral daquele modelo ou região.

Algumas operações e combinações ainda podem permanecer bloqueadas quando não há contrato ou evidência suficiente. A compatibilidade deve ser avaliada por jogo, revisão, mapper, firmware e perfil utilizado.

### Limites conhecidos

- A versão é beta: podem ocorrer falhas, incompatibilidades e regressões.
- A cobertura do Z80 continua em evolução; não há alegação de certificação integral por suites externas.
- A compatibilidade de gameplay ainda não cobre todo o catálogo do Master System.
- A validação de perfis SMS2 e regionais, incluindo isolamento de contexto de I/O e clocks, continua sendo uma frente técnica importante.
- O suporte a recursos como SRAM depende da identidade de software e do perfil admitidos.
- Não distribua ROMs, BIOS ou firmware protegidos junto com o SUN. O usuário deve obter e utilizar seus próprios arquivos de forma legal.

## Arquitetura

| Camada | Tecnologia / responsabilidade |
|---|---|
| Backend | Rust, workspace modular |
| CPU | Z80 |
| Tempo virtual | CHRONOS — autoridade temporal única |
| Vídeo | VDP SMS, renderização e publicação de frames |
| Áudio | PSG SN76489, YM2413, DSP e saída host |
| Interface | Slint |
| Renderização host | WGPU e backends gráficos disponíveis |
| Entrada | Teclado e SDL3/gamepads |
| Conquistas | Integração RetroAchievements |

### Princípios técnicos

- Execução temporal serial e determinística, centralizada no CHRONOS.
- A interface não emula hardware nem avança ciclos.
- Sem JIT, frame skipping ou atalhos que alterem artificialmente o tempo do hardware.
- Operações sem contrato ou evidência suficiente permanecem bloqueadas (*fail-closed*).
- A pasta `legacy/v1/` é somente referência histórica; não faz parte do workspace V2.

## Download e instalação

Acesse a página de versões para consultar os pacotes publicados:

**[Abrir downloads do SUN no GitHub](https://github.com/leonardo201800478/SUN/releases)**

Escolha o pacote compatível com seu sistema operacional e leia as notas da versão antes de executar. Como esta é uma versão beta, recomenda-se manter cópias de segurança dos arquivos de save e das configurações importantes.

ROMs, BIOS e firmware não são fornecidos pelo repositório.

## Compilar a partir do código-fonte

### Requisitos

- Rust toolchain compatível com o workspace.
- Dependências de sistema exigidas pelo Slint, WGPU e backend gráfico da plataforma.
- Windows x64 é a plataforma desktop de referência atual.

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

A compilação local pode exigir ferramentas e bibliotecas nativas adicionais conforme o sistema operacional e o backend gráfico selecionado.

## Documentação

A documentação técnica é extensa e organizada por domínio. Estes são os principais pontos de entrada:

- [Instruções do projeto](PROJECT_INSTRUCTIONS.md) — arquitetura, regras permanentes e governança.
- [Roadmap](ROADMAP.md) — prioridades e etapas de desenvolvimento.
- [Estado operacional](OPERATIONAL_STATE_20261230.md) — snapshot técnico e limites conhecidos.
- [Índice da documentação](docs/PROJECT_DOCUMENTATION_INDEX.md) — hierarquia e catálogo dos documentos.
- [Documentação desktop](docs/desktop/) — interface, preferências e integração host.
- [ADRs e decisões](docs/decisions/) — decisões arquiteturais registradas.
- [Testes e verificação](verification/) — harnesses, fixtures e evidências técnicas.

## Reportar bugs e contribuir

Encontrou um problema? Abra uma [issue](https://github.com/leonardo201800478/SUN/issues) e inclua, sempre que possível:

1. Versão do SUN e sistema operacional.
2. Modelo/região selecionado e configuração de vídeo/áudio.
3. Nome e revisão do jogo — não anexe ROMs ou BIOS.
4. Passos para reproduzir o problema.
5. Logs, capturas de tela e comportamento esperado versus observado.

Contribuições devem respeitar os contratos de arquitetura e a governança documentados no repositório. Consulte as instruções do projeto antes de propor alterações.

## Licença

O projeto utiliza a licença **SUN-CNR 1.0**. Leia o arquivo [LICENSE](LICENSE) antes de copiar, modificar ou redistribuir o software.

---

<p align="center">
  Desenvolvido por <strong>Leo Strife</strong> · <a href="https://github.com/leonardo201800478">GitHub</a>
</p>
