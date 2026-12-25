# SUN V2 — estado operacional (25/12/2026)

## Baseline confirmado

- Repositório: leonardo201800478/SUN.
- main: 69f19f7d512eac39feed47886d39026ab0e3b13c4.
- PR #2111 MERGED: Z80 ED LD A,I/R e aliases RETN/RETI.
- PR #2112 MERGED: controle limitado de system RAM por porta $3E, bit 4.
- PR #2113 MERGED: ED RRD/RLD; merge SHA 69f19f7d512eac39feed47886d39026ab0e3b13c4.
- CI pós-merge #16738 / run 51801170835: SUCCESS no SHA exato de main.

## Z80 — autorização e direção

O responsável autorizou em 25/12/2026 a retomada do port comportamental V1 → V2. ZiLOG permanece autoridade para arquitetura, instruções documentadas, flags e timing; V1 é oráculo comportamental. Não importar, compilar ou copiar arquitetura V1. Cada fatia continua em PR independente, sequencial e validada no SHA exato.

## PR #2114 — correção Q/previous-Q de RRD/RLD

- Estado: OPEN / DRAFT; não mergeada.
- Branch: fix/z80-rrd-rld-q-state-20261225.
- HEAD validado: 570cce49b72f3af6737f38252c3bcb7ba37cb022.
- Base: main 69f19f7d512eac39feed47886d39026ab0e3b13c4.
- Corrige divergência V1/V2 identificada após PR #2113: V1 copia Q de entrada para previous-Q e limpa Q na admissão da instrução; seu setter de flags grava F em Q.
- Para ED 67 RRD e ED 6F RLD, V2 captura Q anterior na admissão do opcode ED, define Q=0 e atualiza Q=F no fim dos quatro T-states internos. Estado final: Q=F e previous-Q=Q de entrada.
- WZ=HL+1, F3/F5 de A e Q/previous-Q são OBSERVATIONS da V1 para RRD/RLD; não são FACTs de silício. Outras famílias permanecem UNKNOWN.
- Snapshot CPU-local sobe para schema v28 e valida Q/previous-Q nas continuações de leitura, cauda interna e escrita.
- Testes verificam transformação exaustiva, 18T nominal, WAIT, snapshot/restore por T-state, equivalência entre execução contínua e restaurada e rejeição de snapshots adulterados.

### Validação exata — HEAD 570cce49b72f3af6737f38252c3bcb7ba37cb022

- SUN V2 CI #16739 / run 51802389983: SUCCESS.
- R4 bus adversarial probes #521 / run 51802390021: SUCCESS.
- V2 change impact classification, A08-5, targeted SMS regression, workspace regression (fmt/Clippy/tests), release build, R3 source package e documentation hygiene: SUCCESS.
- Jobs condicionais SKIPPED permanecem SKIPPED, nunca PASS.

## Próxima fatia de instruções

Após concluir #2114, a próxima fatia será LDI/LDD (ED A0/A8) — block transfer não repetitivo. LDIR/LDDR serão tratados em PR separada, com PC rewind, repeat timing e WZ próprios. CPI/CPD e block I/O também permanecem em fatias separadas.

E7 permanece OPEN. E8, ZEXDOC e ZEXALL permanecem BLOCKED até fechamento de E7. Não declarar gameplay/ROM compatibility a partir de testes sintéticos.

## Restrições preservadas

- CHRONOS é autoridade temporal única; execução serial.
- CPU/hardware/memória/bus/mapper/VDP/PSG/IRQ/snapshot/replay pertencem ao backend Rust; GUI não emula nem avança ciclos.
- Uma PR de produção por vez; branch derivada de main; gates no SHA exato; squash merge após PASS; confirmar CI pós-merge.
- Não versionar ROMs ou BIOS.
- Preservar BlockUnresolved e UNKNOWNs fora do escopo explicitamente admitido.
- SG-1000 somente após estabilização do SMS.
