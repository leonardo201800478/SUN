# SUN V2 — Operational State — 26/12/2026

**Current main:** `a25ac9e99ba2dbd016648072c7f5c75dac4b4921`
**Current production branch:** `feat/z80-reset-v2-sms1-ntsc-20261226`
**Current PR:** #2146 — Z80 RESET V2 (candidate; CI/merge pending).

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
- Seven-space opcode reconciliation, complete SMS machine snapshot/replay, remaining IM0 closure, BUSREQ/BUSACK and final Z80 audit remain pending.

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
