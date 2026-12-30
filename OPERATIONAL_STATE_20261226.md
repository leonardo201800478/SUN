> **SNAPSHOT HISTÓRICO — 20261226.** Este arquivo registra o estado da main no corte indicado. Foi supersedido pelo [OPERATIONAL_STATE_20261230.md](OPERATIONAL_STATE_20261230.md); preservar os registros e SHAs abaixo como evidência histórica, não como status atual.

---

# SUN V2 — Operational State — 27/12/2026 (SmsMemory snapshot v1 validated; merge pending)

**Current main:** `afc763499af639ee0b6d4b0f4bf9fad7e996f6d3`
**Current production branch:** `feat/sms-memory-snapshot-v1-20261227`
**Current PR:** #2152 — snapshot/restore versionado de `SmsMemory` (OPEN; CI #52063506289 SUCCESS no HEAD `789f9b2c56479cb3d6222d95183cbcccc74174b1`).
**Main workflow:** `52061086717` — SUCCESS no SHA `afc763499af639ee0b6d4b0f4bf9fad7e996f6d3`.

## Última integração Z80

PR #2151 foi squash-merged em `afc763499af639ee0b6d4b0f4bf9fad7e996f6d3`. O CI pós-merge #52061086717 terminou SUCCESS: change-impact, documentation hygiene, Linux A08-5, Windows Rust workspace, Windows Release, R3 exact-source, SMS component regression e Rust quality/unit regression PASS. Jobs condicionais SKIPPED não são contabilizados como PASS.

## Snapshot de memória SMS v1 — estado desta branch

- **IMPLEMENTED:** `SmsMemorySnapshot` tipado e versionado, schema v1.
- **IMPLEMENTED:** RAM, MemoryControl, SlotArbitration, estado efetivo dos mappers BIOS/cartucho e geração de escrita capturados.
- **IMPLEMENTED:** BIOS/cartucho permanecem imagens imutáveis externas ao snapshot; identidade SHA-256 + tamanho + tipo/revisão de mapeamento.
- **IMPLEMENTED:** restore valida versão, presença/identidade das imagens e compatibilidade de mapeamento antes de mutar.
- **IMPLEMENTED:** fencing monotônico: nova geração é `max(geração atual, geração salva) + 1`; overflow rejeita atomicamente e invalida autorizações pendentes.
- **TESTS ADDED:** round-trip RAM/MemoryControl, Sega Standard, BankShift512K, BIOS/cartucho independentes, incompatibilidade de imagem/revisão, autorização stale, overflow e leituras antes/depois.
- **VALIDATED:** PASS — workflow #52063506289 SUCCESS no HEAD exato `789f9b2c56479cb3d6222d95183cbcccc74174b1`; change classification, docs hygiene, Linux A08-5, R3 exact-source, Windows workspace fmt/Clippy/tests, targeted SMS component regression e Windows Release build PASS.
- **MERGED:** PENDING — squash merge da PR #2152 e confirmação do CI pós-merge.

Contrato detalhado: [SMS_MEMORY_SNAPSHOT_V1.md](docs/sms/SMS_MEMORY_SNAPSHOT_V1.md).

## Próxima sequência

1. Fazer squash merge da PR #2152 e confirmar CI pós-merge no SHA resultante.
2. Implementar snapshot composto Z80/SMS e fechar Z80-08A apenas após safe points, atomicidade, replay e partições equivalentes.
3. Desbloquear somente operações autorizadas do runtime SMS1 NTSC Japan.
4. Conectar teclado/controles pelo worker determinístico.
5. Consumir firmware selecionado apenas após validação do catálogo.
6. Consolidar GUI/runtime, áudio/vídeo e sessão SMS executável.

## Limites preservados

- CHRONOS continua como autoridade temporal única; execução serial.
- Perfil de software `SMS1_NTSC_JAPAN` separado da identidade física.
- UNKNOWNs físicos e operações sem autorização continuam fail-closed.
- Não versionar nem executar ROM/BIOS em testes automatizados.
- PR #2050 permanece HOLD; PR #2134 YM2413 permanece fora do caminho crítico.

---

# SUN V2 — Operational State — 26/12/2026

**Current main:** `a25ac9e99ba2dbd016648072c7f5c75dac4b4921`
**Current production branch:** `feat/z80-reset-v2-sms1-ntsc-20261226`
**Current PR:** #2146 — Z80 RESET V2 (candidate; CI/merge pending).

# SUN V2 — Operational State — 27/12/2026

**Current main:** `e5096cf178988a0d4aa779ed065393e4c5164168`
**Current production branch:** `refactor/z80-index-prefix-decode-20261227`
**Current PR:** #2151 — DD/FD index-prefix decode modularization (implementation in progress).

## Latest confirmed integrations

| PR | Scope | Merge SHA | Post-merge CI |
|---|---|---|---|
| #2148 | CB decode module | `f5a5893abf4afcbae8772f0cd3d9472004fe6011` | `52051781356` SUCCESS |
| #2149 | ED decode module | `0296a01f1370798e1213a8386c5119f860a48da2` | `52055381096` SUCCESS |
| #2150 | BASE decode module | `e5096cf178988a0d4aa779ed065393e4c5164168` | `52056890715` SUCCESS |

PR #2150 validated HEAD `1b68523e897905e73a31b23b06e187ababfd72d7`; pre-merge CI `52056540567` and R4 probes `52056540560` SUCCESS. Post-merge CI ran on the exact main SHA. Workspace regression, SMS component regression, A08-5, documentation hygiene, R3 and release build PASS. Conditional SKIPPED jobs are not counted as PASS.

## Confirmed integrations

| PR | Scope | Merge SHA | Post-merge CI |
|---|---|---|---|
| #2143 | E7.4 — WZ in 16-bit arithmetic | `7735a27fb5df9328e92e4a1331ab3f2e79bc4934` | run `52022496104` SUCCESS |
| #2144 | E7.5 — WZ in immediate/BC I/O | `e573f3acaed62819c13b03584c4515260df41d23` | run `52023953241` SUCCESS |
| #2145 | E7.6 — Q/previous-Q and flag writers | `a25ac9e99ba2dbd016648072c7f5c75dac4b4921` | run `52026439316` SUCCESS |

PR #2145 pre-merge CI run `52026064836` and R4 run `52026064826` both completed SUCCESS. Workspace fmt, Clippy, tests, Windows Release and applicable quality gates passed. SKIPPED jobs are not counted as PASS.

## Z80 gate state

- **E7: CLOSED** for the admitted `SMS1_NTSC_JAPAN` software-compatibility profile. WZ/MEMPTR transitions from E7.2–E7.5 and global Q/flag-writer behavior from E7.6 are integrated.
- F-023/V1-derived WZ behavior remains **OBSERVATION**, not universal physical silicon evidence. Unspecified WZ/Q values remain `None` / **UNKNOWN**.
- E8/ZEXDOC/ZEXALL are not started. They remain sequenced after RESET V2 and remaining Z80 modularization/integration.
- Seven-space opcode reconciliation, complete SMS machine snapshot/replay, BUSREQ/BUSACK and final Z80 audit remain pending. IM0 service was integrated by PR #2139 (07E closed).

## Current production — PR #2146 RESET V2

Candidate implementation includes:

- Z80 reset state transition with documented PC/I/R, IFF1/IFF2 and IM0 values.
- Exactly three resumable reset-hold T-states with no bus transaction.
- CPU snapshot schema v48 and Z80-CHRONOS bridge snapshot schema v2.
- Owner-authorized adapter generation advance; pending transactions are cancelled only when bus-core permits it.
- Bridge reset preserves CHRONOS time and grant monotonicity, fences pending grants, and blocks at a pending device endpoint.
- SMS machine/runtime reset entry point for `SMS1_NTSC_JAPAN`; the default runtime retains the context authority, advances it on reset, and clears machine-owned pending authorizations while memory/mapper, VDP, PSG, controller and raster state remain preserved. Runtime compositions without the authority fail closed.
- Reset compatibility contract: `docs/z80/Z80_RESET_V2_CONTRACT_20261226.md`.

**Candidate validation is pending.** Do not mark PR #2146 VALIDATED or MERGED until CI passes on its exact HEAD and post-merge CI is confirmed.

## Constraints

- Rust backend only; CHRONOS remains the sole temporal authority and execution remains serial/deterministic.
- No JIT, frame skipping, timing hacks or GUI-owned emulation cycles.
- No ROM/BIOS execution or versioning.
- PR #2050 remains HOLD.
- PR #2134 YM2413 remains outside the Z80 critical path.
- No manual ROM/BIOS testing before Z80 completion and explicit authorization.
