# SUN V2 — Operational State — 27/12/2026

**Main:** bfd76da3e8d66e6ec0c7e144baae9d6671f02a5a.
**CI pós-merge PR #2156:** #52131835798 — SUCCESS no SHA exato.

## PRs de produção integradas

- #2153 — snapshot composto SMS Machine + Runtime; MERGED.
- #2155 — classificação fail-closed dos 178 ED reservados; MERGED/VALIDATED.
- #2156 — harness E8 CPU-only ZEXDOC/ZEXALL v0.21; MERGED. Execução NOT RUN até ROMs locais SHA-1 verificadas.

## Z80

E7 CLOSED somente para o perfil de software SMS1_NTSC_JAPAN. Contagem: BASE 252, CB 256, ED 78, DD 252, FD 252, DDCB 256, FDCB 256. Os 178 ED restantes são undefined/reserved e EXPECTED_UNSUPPORTED; não são backlog de instruções.

A matriz de prefixos mantém 92 sequências. PR #2157 adiciona 12 regressões diretas para prefixos repetidos com operandos, fallback DD/FD→ED, EX DE,HL ignorado, HALT prefixado e NOP após prefixos repetidos. Estado: IMPLEMENTED + VALIDATED no CI #52132931593; merge pendente.

## E8

Harness em crates/z80-core/tests/workload_fixture.rs. Testes ignored exigem Release, arquivos externos de 64 KiB e SHA-1 oficial: ZEXDOC 23e895db089b03d11ea7b448e3f61c4b427279b1; ZEXALL 3cdb58bfe62d5374fd8d7cd3df35c2b4f806924c. Captura SDSC Debug Console e verifica 79 grupos CRC/SCF/CCF. CPU-only: não valida VDP, mapper, BIOS, barramento SMS completo, CHRONOS de produção, runtime ou áudio. Não versionar ROMs.

## Snapshot e gates

SmsMachineSnapshotV1 e SmsRuntimeSnapshotV1 são process-local/in-memory. Não incluem codec persistente, rewind, snapshot global completo do coordenador CHRONOS, filas externas, PCM/CPAL, WGPU/Slint ou estado do SO. G5 PARTIAL/OPEN.

## Próxima sequência

1. Fechar CI/merge da PR #2157 e confirmar CI pós-merge.
2. Reconciliar cobertura diferencial dos sete espaços sem duplicar testes.
3. Desbloquear runtime SMS no perfil autorizado e avançar para a primeira sessão executável com PSG.
4. Integrar input, VDP/IRQ, áudio, frames, presenter, firmware e GUI.

## Restrições

CHRONOS é autoridade temporal única; execução serial/determinística. Sem JIT, frame skipping, timing hacks ou clocks independentes. Preservar UNKNOWNs e BlockUnresolved seletivamente. PR #2050 HOLD; YM2413 não bloqueia PSG. Não executar ROM comercial antes do marco manual autorizado.
