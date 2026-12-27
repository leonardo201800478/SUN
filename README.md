# SUN V2 — Strife Uranus Neptune

SUN V2 é um emulador Sega Master System em Rust, com CHRONOS como autoridade temporal única. O workspace ativo está na raiz do repositório; `legacy/v1/` é apenas referência histórica e não participa da compilação nem da arquitetura V2.

## Estado atual — 27/12/2026

- **Base main desta etapa:** `e1030e03e6dd2dfafdeced818a3749520014881c`.
- **PR #2153:** snapshot composto SMS machine/runtime integrado por squash.
- **CI pós-merge #52097172726:** SUCCESS no SHA exato.
- **Z80:** marco de implementação básica integrado; E7 fechado somente para o perfil de software `SMS1_NTSC_JAPAN`.
- **ED:** 78 encodings implementados; 178 undefined/reserved têm classificação `EXPECTED_UNSUPPORTED`. A regressão exata foi IMPLEMENTED na PR #2155; validação CI pendente. Não interpretar os 178 como backlog de instruções.
- **E8:** harness CPU-only ZEXDOC/ZEXALL IMPLEMENTED na PR #2156; execução NOT RUN até fornecer ROMs v0.21 e confirmar SHA-1. Depois, fechar as 12 regressões combinadas de prefixo.

## Cobertura Z80

| Espaço | Implementados | Estado adicional |
|---|---:|---|
| BASE | 252 | 2 partial-prefix; 2 missing-prefix |
| CB | 256 | incluindo RMW `(HL)` |
| ED | 78 | 178 undefined/reserved |
| DD | 252 | 3 partial-prefix; 1 missing |
| FD | 252 | 3 partial-prefix; 1 missing |
| DDCB | 256 | probes diferenciais pendentes |
| FDCB | 256 | probes diferenciais pendentes |

A contagem é de encodings, não de instruções semânticas distintas. DD/FD incluem fallbacks BASE. A matriz de sequências contém 92 casos, com 12 regressões compostas ainda PENDING. IMPLEMENTED não significa gameplay validado nem aprovação ZEXDOC/ZEXALL.

**Documentação Z80:** [estado e plano](docs/z80/Z80_COMPLETION_TRACKING_PLAN_20261226.md) · [matriz](docs/z80/Z80_OPCODE_MATRIX_20261225.md) · [TSV](docs/z80/Z80_OPCODE_MATRIX_20261225.tsv) · [prefixos](docs/z80/Z80_PREFIX_SEQUENCE_MATRIX_20261225.tsv).

## Arquitetura

- CPU, memória, barramentos, mapper, VDP, PSG/FM, IRQ, snapshots, replay e tempo virtual pertencem ao backend Rust.
- CHRONOS mantém execução serial, determinística e sem ponto flutuante no núcleo temporal.
- GUI Slint cuida de interface, entrada e apresentação; não emula nem avança ciclos.
- Sem JIT, frame skipping ou timing hacks.
- Evidências são classificadas como FACT, OBSERVATION, HYPOTHESIS/INFERENCE ou UNKNOWN.
- O perfil de compatibilidade de software não substitui identidade física do hardware.

## Estado do SMS

O snapshot composto integrado é in-memory/process-local. Não é persistência em disco, codec, rewind nem snapshot completo do coordenador CHRONOS. G5 permanece PARTIAL/OPEN. A prioridade seguinte é desbloquear seletivamente o runtime autorizado e alcançar a primeira sessão SMS1 NTSC Japan com PSG.

## Governança

- Uma PR de produção por vez; nunca commitar diretamente em `main`.
- Validar workflows no SHA exato e distinguir PASS, FAIL, BLOCKED e NOT RUN. SKIPPED nunca é PASS.
- PR #2050 permanece HOLD; YM2413 não bloqueia a primeira sessão SMS com PSG.
- Não versionar ROMs ou BIOS; testes manuais com mídia local somente no marco autorizado.

## Licença

SUN-CNR 1.0. Consulte o arquivo de licença distribuído com o repositório.
