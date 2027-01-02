# Regra arquitetural normativa — ADR-0015 (02/01/2027)

O SUN é a plataforma; SMS, SG-1000, Game Gear e Mega Drive são sistemas pares. Nenhum sistema pode ser a fundação de outro. Universal Core não importa crates de sistemas; sistemas não importam runtime/machine de outro sistema; componentes de hardware compartilhados são identificados pelo chip. Frame, input, áudio, lifecycle, snapshots/replay, transporte, buffer recycling e políticas de execução são contratos universais. Modelos/revisões físicas e perfis de software permanecem distintos. VDP SMS e TMS9918A não são fundidos. O Mega Drive está bloqueado até os gates do ADR-0015 passarem. Ver docs/decisions/ADR-0015-universal-system-model-host-hierarchy.md e docs/architecture/SYSTEM_HIERARCHY.md.

# Nota de atualização documental — 31/12/2026

- Estado operacional corrente: [OPERATIONAL_STATE_20261231.md](OPERATIONAL_STATE_20261231.md).
- Baseline: `8e50c392ed78e49b7ceae006bdf6014259a6f0aa` (main após PR #2263; SUN 0.4.0).
- Plataformas integradas: SG-1000 dedicado; SMS1/SMS2; variante regional Samsung Gam*Boy e mappers coreanos, incluindo 11 variantes de multicart.
- Game Gear possui máquina dedicada integrada; manter a distinção entre runtime integrado e compatibilidade validada por jogo.
- PR #2263 refinou a Light Phaser (pulso TH por scanline, calibração X/Y, alcance do giroscópio, mira e trigger) e adicionou modos adaptativos R2 do DualSense; validar por dispositivo sem generalizar suporte.
- Preservar as instruções normativas abaixo, exceto quando contradisserem a prioridade atual descrita neste cabeçalho e no ROADMAP. Checkpoints antigos são históricos.

---

# Instruções para agentes — SUN V2

## Fonte de verdade e linha ativa

- SUN V2 é a única linha ativa e seu workspace Cargo está na raiz: `Cargo.toml` e `Cargo.lock`.
- Todo o código e a documentação histórica V1 ficam em `legacy/v1/`; não podem ser compilados, testados, importados ou usados como dependência de produção.
- Em caso de divergência, prevalecem `README.md`, `PROJECT_INSTRUCTIONS.md`, `ROADMAP.md`, o estado operacional vigente e os ADRs/gates aprovados em `docs/`.

## Arquitetura

- Backend de emulação: 100% Rust.
- GUI: Slint 1.19.1 (manifesto `apps/desktop/Cargo.toml`; `compat-1-18` é feature de compatibilidade, não a versão do crate).
- Vídeo: WGPU 30.x, Vulkan no Windows x64.
- Áudio físico: CPAL 0.18.2.
- Input SDL3 somente após auditoria.
- egui/eframe estão descontinuados; não introduzir.
- Hardware, CPU, ALU, registradores, memória, barramentos, mappers, VDP, PSG/FM, IRQs, snapshots, replay e autoridade temporal pertencem ao backend.
- GUI/host cuida somente de launcher, biblioteca, configuração, input, logs, telemetria, apresentação e integração com o SO.
- Integração coarse-grained: `start()`, `pause()`, `stop()`, `reset()`, `load_rom()`, `step_frame()`. Nunca callbacks por instrução.
- Política global de áudio: todo sistema/runtime deve consumir `sun-audio-policy::AudioProcessingMode`; `Enabled` é o padrão e `Disabled` elimina clocks de síntese e todo o caminho de captura/DSP/PCM/endpoint, sem alterar CPU, CHRONOS, barramento, I/O observável ou vídeo. Não criar flags ou mecanismos específicos por console. Aplicar a política na construção da sessão e manter o modo imutável durante sua execução. Ver ADR-0014.

## CHRONOS e determinismo

- CHRONOS/Temporal Core é a autoridade única do tempo virtual e da coordenação causal.
- Preservar conversões exatas, resto/fase, horizonte seguro, deadlines com identidade/geração, simultaneidade sem precedência inventada e transações retomáveis com sample/commit exactly-once quando distintos no hardware.
- Distinguir TW automático do Z80, WAIT externo e WAIT de fixture.
- IRQ/NMI/acknowledge devem ocorrer nos pontos de observação definidos.
- Snapshot/restore/replay preservam eventos e transações pendentes.
- Áudio, vídeo, CPAL, WGPU, VSync e SO nunca alteram o tempo virtual.
- Não inventar fases físicas, WAIT interno ou microtiming sem evidência.
- Não assumir que MachineScheduler V1 é autoridade da V2.

## Escopo e fidelidade

- Plataformas integradas: SG-1000 dedicado, família SMS (SMS1/SMS2, regiões e variantes coreanas) e Game Gear dedicado. Não converter integração de runtime em compatibilidade universal.
- Implementar hardware e comportamentos exigidos por jogos e testes de compatibilidade.
- Classificar evidências como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- Emuladores de referência são comparação, não prova isolada.
- Não copiar código V1 automaticamente. A V1 pode orientar pesquisa, vetores e comparação; qualquer reimplementação deve ter proveniência e testes próprios.
- Game Gear é a próxima fase autorizada; implementar com contratos próprios e gates específicos. Mega Drive, Sega CD e 32X continuam fora da fase atual.

## Gates e estado

R0, R1, R2, R4 e R5 permanecem conforme seus documentos normativos; R3 foi encerrado sem candidato selecionado. A PR #2223 integrou a primeira fatia executável Z80/CHRONOS/Bus/SMS, e PRs #2240/#2243/#2244 ampliaram compatibilidade SMS1, VDP/regiões/mappers/SMS2 e áudio PSG/DSP. F1 é uma fatia limitada concluída; F2/cobertura ampliada e gameplay representativo permanecem separados. Não usar checkpoints anteriores como status atual.

Nenhum código de produção deve ignorar os contratos e gates aprovados. Consulte os documentos normativos antes de alterar CHRONOS.

## Observabilidade e Diagnósticos

- Usar `sun-observability` como infraestrutura compartilhada de logs. Os níveis disponíveis são `full`, `basic` (padrão) e `zero` (somente panic/erro fatal).
- Preservar coleta RAM-first e persistência por worker assíncrono; nunca fazer I/O síncrono ou formatação pesada no caminho crítico de CHRONOS/Z80.
- O panic hook precisa continuar ativo em `zero`; não confundir ausência de telemetria operacional com ausência de relatório fatal.
- Manter retenção limitada, backpressure observável e limpeza restrita aos arquivos de log pertencentes ao SUN.

## Build e validação

O workspace virtual usa `apps/desktop` como `default-member` para comandos locais sem seleção explícita de pacote. Isso evita compilar ferramentas e crates ainda não conectados ao executável em cada iteração. Os gates completos abaixo continuam usando `--workspace` e validam todos os membros ativos.

Execute da raiz:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo build --release --workspace --locked
```

Antes de PR:
- `cargo fmt` V2;
- Clippy V2 sem warnings;
- testes pertinentes V2;
- `git diff --check`;
- workflows aplicáveis no SHA exato.
- Classificar PASS, FAIL, BLOCKED ou NOT RUN; SKIPPED nunca é PASS.

## Git e segurança

- Trabalhar em branch e abrir PR para `main`; nunca commitar diretamente em `main`.
- Não declarar sucesso antes da confirmação das ferramentas/CI.
- Não versionar ROMs, BIOS ou dumps protegidos.
- Não executar benchmarks ou suites V1 arquivados em `legacy/v1/`.
