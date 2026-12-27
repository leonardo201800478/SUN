# SUN V2 — roadmap operacional

**Atualizado:** 27/12/2026
**Main de referência:** `d787a7c0aca3f62e2011e077dcb38645357dbeb9` (CI pós-merge #52146266748 SUCCESS)

## Estado Z80

PRs #2157 e #2158 MERGED; CI pós-merge #52146266748 SUCCESS. A matriz de prefixos tem 92/92 sequências VALIDATED e o inventário exige zero PENDING. Os sete espaços têm 1.792 linhas de opcode; BASE 252, CB 256, ED 78, DD/FD 252 cada, DDCB/FDCB 256 cada. ED mantém 178 reservados EXPECTED_UNSUPPORTED. As probes de workload DDCB/FDCB permanecem PENDING; não confundir encodings implementados com validação diferencial completa. E8 harness MERGED, execução ZEXDOC/ZEXALL NOT RUN até ROMs locais verificadas.

## Prioridade de produção — primeira sessão SMS1 NTSC Japan com PSG

PR #2159 MERGED: escritas PSG autorizadas do perfil SMS1 em `$40-$7F`, mantendo N02 físico separado e commit CHRONOS exactly-once. A frente corrente é corrigir o ciclo de vida de readiness da GUI: a sessão só fica pronta após o worker emitir `WorkerStatus::Info`, depois de criar runtime e áudio. Isso não declara gameplay.

Sequência de produção:
1. Input real: enviar snapshot de teclado da GUI ao worker; integrar estado ativo-baixo e reads de controles $DC/$DD no backend, com snapshot/restore.
2. Firmware: conectar a seleção explícita da GUI à composição da sessão e preservar o bypass direto apenas como opção explícita.
3. Áudio host: reconciliar o host WASAPI atualmente existente com o alvo CPAL 0.18.2; preservar DSP/resampler/SPSC e a autoridade CHRONOS.
4. VDP/IRQ: manter raster por fronteiras CHRONOS e INT já propagado; completar validação end-to-end. $BF status read e H/V counters permanecem bloqueados até contrato/evidência específicos.
5. Apresentação: garantir frame completo/atômico, RGBA, presenter Slint/WGPU e encerramento coordenado de worker/áudio.
6. Teste manual local com firmware/ROM autorizados; não versionar ROMs/BIOS. Só declarar sessão jogável após Z80, VDP, input, PSG e áudio reais funcionando juntos.

YM2413/FM não bloqueia a primeira sessão PSG. SG-1000 e outros sistemas somente após estabilizar SMS.

## Contratos inegociáveis

- Backend Rust contém toda a emulação; GUI apenas interface, input e apresentação.
- CHRONOS é a autoridade temporal única; execução serial e determinística.
- Sem JIT, frame skipping, timing hacks, floats no núcleo temporal ou clocks independentes.
- Perfil de software separado da identidade física; UNKNOWNs e BlockUnresolved preservados seletivamente.
- Snapshot composto atual é process-local; G5 PARTIAL/OPEN até completar snapshot/replay global.

## Fluxo Git e validação

Uma PR de produção por vez: confirmar main e PRs abertas, branch, implementação/testes discriminantes/documentação, CI no SHA exato, squash merge e CI pós-merge. Gates aplicáveis: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo test --workspace --all-targets --locked`; `cargo build --release --workspace --locked`; `git diff --check`. SKIPPED nunca é PASS.

## Restrições

PR #2050 HOLD. Não versionar ROMs/BIOS. Não executar ROMs comerciais antes da etapa manual autorizada. Não importar nem compilar a arquitetura `legacy/v1/`.
