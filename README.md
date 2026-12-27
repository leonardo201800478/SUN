# SUN V2 — Strife Uranus Neptune

SUN V2 é um emulador Sega Master System em Rust, com CHRONOS como autoridade temporal única. O workspace ativo está na raiz do repositório; legacy/v1/ é apenas referência histórica e não participa da compilação nem da arquitetura V2.

## Estado atual — 27/12/2026

- Main após PR #2156: bfd76da3e8d66e6ec0c7e144baae9d6671f02a5a.
- CI pós-merge #52131835798: SUCCESS no SHA exato.
- PRs #2153, #2155 e #2156: MERGED.
- Z80: E7 CLOSED somente para SMS1_NTSC_JAPAN; E8 harness CPU-only IMPLEMENTED/MERGED, mas ZEXDOC/ZEXALL NOT RUN até ROMs locais v0.21 com SHA-1 confirmado.
- ED: 78 encodings implementados; 178 undefined/reserved classificados EXPECTED_UNSUPPORTED e fail-closed.
- PR #2157: as 12 regressões combinadas de prefixo estão VALIDATED no CI #52132931593; merge pendente.

## Cobertura Z80

| Espaço | Implementados | Estado adicional |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | incluindo RMW (HL) |
| ED | 78 | 178 undefined/reserved fail-closed |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | probes diferenciais adicionais pendentes |
| FDCB | 256 | probes diferenciais adicionais pendentes |

A matriz de prefixos contém 92 sequências. As 12 regressões compostas estão sendo validadas na PR #2157. IMPLEMENTED, VALIDATED e MERGED são estados distintos; nenhum deles, isoladamente, declara gameplay compatível.

**Documentação Z80:** estado/plano, matriz de opcodes, TSV de opcodes e matriz TSV de prefixos em docs/z80/.

## Arquitetura

- CPU, memória, barramentos, mapper, VDP, PSG/FM, IRQ, snapshots, replay e tempo virtual pertencem ao backend Rust.
- CHRONOS mantém execução serial, determinística e sem ponto flutuante no núcleo temporal.
- GUI Slint cuida de interface, entrada e apresentação; não emula nem avança ciclos.
- Sem JIT, frame skipping ou timing hacks.
- Evidências: FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- Perfil de compatibilidade de software não substitui identidade física do hardware.

## Estado do SMS

O snapshot composto integrado é in-memory/process-local, não é persistência, rewind nem snapshot completo do coordenador CHRONOS. G5 permanece PARTIAL/OPEN. A prioridade é a primeira sessão SMS1 NTSC Japan com PSG; YM2413 não bloqueia essa fatia.

## Governança

- Uma PR de produção por vez; nunca commitar diretamente em main.
- Validar workflows no SHA exato; distinguir PASS, FAIL, BLOCKED e NOT RUN. SKIPPED nunca é PASS.
- PR #2050 permanece HOLD.
- Não versionar ROMs ou BIOS; testes manuais somente no marco autorizado.

## Licença

SUN-CNR 1.0. Consulte o arquivo de licença distribuído com o repositório.
