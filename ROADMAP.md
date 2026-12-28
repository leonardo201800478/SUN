# SUN V2 — roadmap operacional

**Atualizado:** 28/12/2026
**Main de referência:** `2b718d1291eda38d10a45f7ddcce94108a75cc7b`

## Sprint ativa — SUN-Z80-DIRECT-01 (28/12/2026)

O plano `SMS-FUNCTIONAL-01` foi substituído por `docs/sprints/Z80_DIRECT_EXECUTION_01_20261228.md`. A migração segue com executor direto no crate existente `crates/z80-core`, preservando CHRONOS, bus transactions, WAIT, SAMPLE/COMMIT, interrupções, snapshots e replay. Não criar outro crate Z80 de produção.

Main após PR #2200: `2b718d1291eda38d10a45f7ddcce94108a75cc7b`; PRs #2199/#2200 MERGED; CI pós-merge #52376311951 SUCCESS. PR #2200 valida as 512 probes DDCB/FDCB no sequenciador atual.

F1 IN PROGRESS — PR #2199 MERGED; CI pós-merge #52372057433 SUCCESS. O lote interno CHRONOS/SMS/PSG está integrado, mas o executor direto completo ainda não existe. A branch `feat/z80-cb-dispatch-module-01` inicia a extração do dispatch CB para módulo especializado; validação pendente.
## Cobertura Z80 atual — 28/12/2026

- BASE: 252 encodings implementados; quatro classificações de prefixo parciais.
- CB: 256 implementados.
- ED: 78 implementados; 178 reserved/undefined fail-closed.
- DD/FD: 253 implementados cada; três prefix classifications parciais por espaço.
- DDCB/FDCB: 256 implementados cada; 512 workload probes PASS após PR #2200.
- Prefix sequences: 92/92 VALIDATED.
- O novo executor direto por instrução permanece incompleto; probes do sequenciador atual não são prova de equivalência do executor futuro.

---

**Histórico:** 27/12/2026
**Main de referência:** `c6ad9a8278167fe0df247804b9468a4cfa3046cb` (PR #2164 e CI pós-merge #52159910663 SUCCESS)

## Estado Z80

PRs #2157 e #2158 MERGED; CI pós-merge #52146266748 SUCCESS. A matriz de prefixos tem 92/92 sequências VALIDATED e o inventário exige zero PENDING. Os sete espaços têm 1.792 linhas de opcode; BASE 252, CB 256, ED 78, DD/FD 252 cada, DDCB/FDCB 256 cada. ED mantém 178 reservados EXPECTED_UNSUPPORTED. As probes de workload DDCB/FDCB permanecem PENDING; não confundir encodings implementados com validação diferencial completa. E8 harness MERGED, execução ZEXDOC/ZEXALL NOT RUN até ROMs locais verificadas.

## Histórico de prioridade anterior — primeira sessão SMS1 NTSC Japan com PSG

PR #2159 MERGED: escritas PSG autorizadas do perfil SMS1 em `$40-$7F`. PR #2161 corrigiu readiness; PR #2162 conectou PAUSE dedicado à NMI; PR #2163 integrou teclado às portas `$DC/$DD`; PR #2164 conectou firmware catalogado validado ao boot, mantendo bypass explícito. CI pós-merge #52159910663 SUCCESS. A sessão ainda não foi demonstrada com gameplay real.

Sequência de produção:
1. Input configurável: PR #2165 implementa mapeamento persistente das seis ações do teclado P1, validação de duplicatas, transições pressionar/soltar e liberação na perda de foco. Estado: candidate em revisão/CI.
2. Gamepad real: auditar e integrar SDL3 ou solução compatível com hotplug, desconexão, direcional, botões e PAUSE→NMI. Não assumir SDL3 integrado; exigir gate próprio.
3. Áudio host: substituir o host WASAPI específico por CPAL 0.18.2 através de um adapter PcmSink com ring SPSC sem alocação/lock no callback; preservar DSP/resampler e CHRONOS.
4. VDP/IRQ: manter raster por fronteiras CHRONOS e INT já propagado; completar validação end-to-end. `$BF` status read e H/V counters permanecem bloqueados até contrato/evidência específicos.
5. Apresentação: garantir frame completo/atômico, RGBA, presenter Slint/WGPU e encerramento coordenado de worker/áudio.
6. Teste manual local com firmware/ROM autorizados; não versionar ROMs/BIOS. Só declarar sessão jogável após Z80, VDP, mapper, input, PSG e áudio reais funcionando juntos.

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
