# SUN V2 — roadmap operacional

**Atualizado:** 27/12/2026
**Main de referência:** `56d01c8449292afe9fab9938c84480c05d8376df` (CI pós-merge #52156537615 SUCCESS)

## Estado Z80

PRs #2157 e #2158 MERGED; CI pós-merge #52146266748 SUCCESS. A matriz de prefixos tem 92/92 sequências VALIDATED e o inventário exige zero PENDING. Os sete espaços têm 1.792 linhas de opcode; BASE 252, CB 256, ED 78, DD/FD 252 cada, DDCB/FDCB 256 cada. ED mantém 178 reservados EXPECTED_UNSUPPORTED. As probes de workload DDCB/FDCB permanecem PENDING; não confundir encodings implementados com validação diferencial completa. E8 harness MERGED, execução ZEXDOC/ZEXALL NOT RUN até ROMs locais verificadas.

## Prioridade de produção — primeira sessão SMS1 NTSC Japan com PSG

PR #2159 MERGED: escritas PSG autorizadas do perfil SMS1 em `$40-$7F`, mantendo N02 físico separado e commit CHRONOS exactly-once. PR #2163 MERGED: teclado → worker → sessão → runtime → máquina → reads Z80 de `$DC/$DD`, com estado ativo-baixo e snapshot V2. Isso não declara gameplay; gamepad e remapeamento continuam pendentes.

Sequência de produção:
1. Input de teclado: IMPLEMENTED/MERGED na PR #2163. Gamepad físico, hotplug e remapeamento permanecem pendentes.
2. Firmware: branch `feat/sms-firmware-boot-integration-20261227` implementa boot com firmware catalogado, validação novamente no worker/reset e bypass direto como escolha explícita. Estado: IMPLEMENTED candidate; VALIDATED PENDING; MERGED PENDING.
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
