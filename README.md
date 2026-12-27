# SUN V2 — Strife Uranus Neptune

SUN V2 é um emulador Sega Master System em Rust, com CHRONOS como autoridade temporal única. O workspace ativo está na raiz do repositório; `legacy/v1/` é apenas referência histórica e não participa da compilação nem da arquitetura V2.

## Estado atual — 27/12/2026

- Main de referência após PR #2163: `56d01c8449292afe9fab9938c84480c05d8376df`.
- CI pós-merge #52156537615: SUCCESS no SHA exato.
- PRs #2153, #2155, #2156, #2157, #2158 e #2159: MERGED.
- PR #2163 MERGED: teclado da GUI chega ao Z80 pelas portas `$DC/$DD`, com estado ativo-baixo e snapshot V2. Gamepad físico ainda não integrado.
- Z80: E7 CLOSED somente para `SMS1_NTSC_JAPAN`; E8 harness CPU-only IMPLEMENTED/MERGED, execução ZEXDOC/ZEXALL NOT RUN até ROMs locais v0.21 com SHA-1 confirmado.
- ED: 78 encodings implementados; 178 undefined/reserved classificados EXPECTED_UNSUPPORTED e fail-closed.
- Matriz de prefixos: 92/92 VALIDATED; inventário exige zero sequências PENDING.
- Matriz de opcodes: sete espaços, 256 encodings cada. DDCB/FDCB estão implementados, mas suas probes diferenciais de workload continuam PENDING.

## Cobertura Z80

| Espaço | Implementados | Estado adicional |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | implementado |
| ED | 78 | 178 undefined/reserved fail-closed |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | probes de workload pendentes |
| FDCB | 256 | probes de workload pendentes |

IMPLEMENTED, VALIDATED e MERGED são estados distintos; nenhum deles, isoladamente, declara gameplay compatível.

## Arquitetura

- CPU, memória, barramentos, mapper, VDP, PSG/FM, IRQ, snapshots, replay e tempo virtual pertencem ao backend Rust.
- CHRONOS mantém execução serial, determinística e sem ponto flutuante no núcleo temporal.
- GUI Slint cuida de interface, entrada e apresentação; não emula nem avança ciclos.
- Sem JIT, frame skipping ou timing hacks.
- Evidências: FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- Perfil de compatibilidade de software não substitui identidade física do hardware.

## Estado do SMS

A composição de sessão/worker, raster por CHRONOS, captura de frames/PSG, DSP/PCM e presenter Slint/WGPU está integrada; as escritas PSG autorizadas do perfil SMS1 foram integradas na PR #2159. PR #2163 conectou teclado às portas `$DC/$DD`, com estado ativo-baixo e preservação em snapshot V2; gamepad físico e remapeamento permanecem pendentes. Noise rate 3 (clock Tone 2) continua `BlockUnresolved` até evidência da relação de fase; os demais writes PSG seguem autorizados. VDP INT é propagado ao Z80, mas leituras `$BF` e H/V counters continuam bloqueadas. O host atualmente integrado é WASAPI; CPAL 0.18.2 ainda precisa ser reconciliado. A readiness confirma composição runtime/áudio, não gameplay. A seleção de firmware ainda não está integrada à `main`; a branch corrente implementa boot com firmware catalogado validado e bypass explícito, pendente de CI/merge. G5 permanece PARTIAL/OPEN: snapshot process-local, não persistência nem replay global.

## Governança

- Uma PR de produção por vez; nunca commitar diretamente em `main`.
- Validar workflows no SHA exato; distinguir PASS, FAIL, BLOCKED e NOT RUN. SKIPPED nunca é PASS.
- PR #2050 permanece HOLD.
- Não versionar ROMs ou BIOS; testes manuais somente no marco autorizado.

## Licença

SUN-CNR 1.0. Consulte o arquivo de licença distribuído com o repositório.
