# SUN V2 — roadmap operacional

**Atualizado:** 27/12/2026
**Main de referência:** bfd76da3e8d66e6ec0c7e144baae9d6671f02a5a

## Prioridade imediata — fechar Z80

1. PR #2157: as 12 regressões combinadas DD/FD foram VALIDATED no CI #52132931593; confirmar os gates do HEAD documental atualizado e então fazer squash merge.
2. Manter E8 como harness IMPLEMENTED/MERGED; execução ZEXDOC primeiro e ZEXALL depois permanece BLOCKED/NOT RUN até ROMs locais v0.21 e SHA-1 confirmado. A ausência das ROMs não bloqueia as outras tarefas de produção.
3. Reconciliar cobertura diferencial dos sete espaços BASE, CB, ED, DD, FD, DDCB e FDCB; preservar os 178 ED reservados como EXPECTED_UNSUPPORTED.
4. Atualizar matriz, rastreabilidade V1→V2, gates e documentos no mesmo PR que alterar código.

## Próxima prioridade — primeira sessão SMS1 NTSC Japan com PSG

Após fechar os requisitos Z80, avançar em unidades verticais executáveis:
1. Desbloqueio seletivo do runtime SMS no perfil autorizado.
2. Integração de controles e teclado.
3. VDP no fluxo real de execução, contadores e IRQ.
4. PSG SN76489 e entrega de áudio preservando sms-audio-session, sms-audio-host, DSP, resampler, sink e SPSC.
5. Produção atômica de frames e presenter.
6. Firmware autorizado e GUI Slint.
7. Primeira sessão executável SMS1 NTSC Japan; somente depois preparar aceitação com ROM comercial local.

YM2413/FM não é bloqueio para a primeira sessão PSG. SG-1000 e outros sistemas ficam para depois da estabilização SMS.

## Contratos inegociáveis

- Backend Rust contém toda a emulação; GUI apenas interface, input e apresentação.
- CHRONOS é a única autoridade temporal; execução serial e determinística.
- Sem JIT, frame skipping, timing hacks, floats no núcleo temporal ou clocks independentes.
- Perfil de software separado da identidade física; UNKNOWNs e BlockUnresolved preservados seletivamente.
- Snapshot composto atual é process-local; G5 PARTIAL/OPEN até completar snapshot/replay global.

## Fluxo Git e validação

Uma PR de produção por vez: confirmar main e PRs abertas, branch, implementação/testes discriminantes/documentação, CI no SHA exato, squash merge e CI pós-merge. Gates aplicáveis: cargo fmt --all -- --check; cargo clippy --workspace --all-targets --locked -- -D warnings; cargo test --workspace --all-targets --locked; cargo build --release --workspace --locked; git diff --check. SKIPPED nunca é PASS.

## Restrições

PR #2050 HOLD. Não versionar ROMs/BIOS. Não executar ROMs comerciais antes do fechamento dos requisitos e da etapa manual autorizada. Não importar nem compilar a arquitetura legacy/v1.
