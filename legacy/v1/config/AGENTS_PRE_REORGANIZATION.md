# Instruções para agentes — SUN V2

## Fonte de verdade e linha ativa

- A única linha ativa é **SUN V2**, localizada em `SUN-V2/`.
- O único workspace Cargo ativo é `SUN-V2/Cargo.toml`; o único lockfile ativo é `SUN-V2/Cargo.lock`.
- Não recriar `Cargo.toml` ou `Cargo.lock` na raiz.
- Não compilar, testar, executar Clippy ou formatar workspaces V1.
- A V1 permanece consultável nos caminhos históricos `native/`, `rust/`, `tests/`, `tools/` e em `legacy/v1/`; é somente referência histórica.
- Em caso de divergência, prevalecem `SUN-V2/README.md`, `SUN-V2/PROJECT_INSTRUCTIONS.md`, `SUN-V2/ROADMAP.md` e os closeouts/ADRs vigentes da V2.

## Arquitetura

- Backend de emulação: 100% Rust.
- GUI: Slint 1.18.x.
- Vídeo: WGPU 30.x, Vulkan no Windows x64.
- Áudio físico: CPAL 0.18.2.
- Input SDL3 somente após auditoria.
- egui/eframe estão descontinuados; não introduzir.
- Hardware, CPU, ALU, registradores, memória, barramentos, mappers, VDP, PSG/FM, IRQs, snapshots, replay e autoridade temporal pertencem ao backend.
- GUI/host cuida somente de launcher, biblioteca, configuração, input, logs, telemetria, apresentação e integração com o SO.
- Integração coarse-grained: `start()`, `pause()`, `stop()`, `reset()`, `load_rom()`, `step_frame()`. Nunca callbacks por instrução.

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

- Prioridade: Sega Master System. SG-1000 somente após estabilização do SMS.
- Implementar hardware e comportamentos exigidos por jogos e testes de compatibilidade.
- Classificar evidências como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- Emuladores de referência são comparação, não prova isolada.
- Não copiar código V1 automaticamente. A V1 pode orientar pesquisa, vetores e comparação; qualquer reimplementação deve ter proveniência e testes próprios.
- Não antecipar sistemas futuros (Game Gear, Mega Drive, Sega CD, 32X) sem gate e evidência.

## Gates e estado

R0, R1, R2, R4 e R5 estão aprovados/encerrados conforme seus documentos; R3 foi encerrado sem candidato selecionado. As limitações residuais aceitas permanecem registradas. A primeira fatia técnica CHRONOS/Z80 não equivale à máquina SMS integrada; F2 permanece pendente até CPU, barramento/memória/cartucho, VDP, PSG e CHRONOS operarem integrados e validados.

Nenhum código de produção deve ignorar os contratos e gates aprovados. Consulte os documentos normativos antes de alterar CHRONOS.

## Build e validação

Execute da raiz usando sempre o manifest explícito V2:

```powershell
cargo fmt --manifest-path SUN-V2/Cargo.toml --all -- --check
cargo clippy --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path SUN-V2/Cargo.toml --workspace --all-targets --locked
cargo build --manifest-path SUN-V2/Cargo.toml --release --workspace --locked
```

Antes de PR:
- `cargo fmt` V2;
- Clippy V2 sem warnings;
- testes pertinentes V2;
- `git diff --check`;
- workflows aplicáveis no SHA exato.
- Classificar PASS, FAIL, BLOCKED ou NOT RUN; SKIPPED nunca é PASS.

## Git e segurança

- Trabalhar em branch e abrir PR para `main`; nunca commitar diretamente em `main` sem autorização.
- Não declarar sucesso antes da confirmação das ferramentas/CI.
- Não versionar ROMs, BIOS ou dumps protegidos.
- Não executar o benchmark S0/OutRun da V1; ele permanece NOT RUN e fora dos gates.
