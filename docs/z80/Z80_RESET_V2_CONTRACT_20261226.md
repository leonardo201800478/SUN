# Z80 RESET V2 Contract — 26/12/2026

**Status:** IMPLEMENTED IN PR #2146 — CI and merge pending.
**Scope:** CPU RESET input for the admitted `SMS1_NTSC_JAPAN` software profile. This is distinct from desktop `reset_session`, which rebuilds the complete runtime session.

## Evidence classification

### FACT — ZiLOG Z80 CPU User Manual (UM0080)

The RESET input is active low and must be held for at least three full clock cycles. During reset, the address/data buses are high impedance and control outputs are inactive. The documented CPU reset values are:

- PC = `0000h`
- I = `00h`
- R = `00h`
- IFF1/IFF2 cleared
- interrupt mode = IM 0

Reference: [ZiLOG Z80 CPU User Manual, UM0080](https://www.zilog.com/docs/z80/um0080.pdf), RESET input and interrupt-control sections.

The manual does not establish reset values for the general/alternate/index/stack registers, F, WZ/MEMPTR, Q, or every internal interrupt latch.

### OBSERVATION — historical SUN V1 behavior

V1's reset routine preserved general, alternate, index and stack registers, including AF/F; cleared HALT, EI inhibition and pending NMI state; and assigned zero to WZ/Q. This is compatibility evidence only, not a universal physical-chip guarantee.

### UNKNOWN

Physical reset contents for unspecified registers and undocumented WZ/Q state remain UNKNOWN. V2 deliberately does not promote V1's WZ/Q zeroing to a physical fact.

## SMS1_NTSC_JAPAN software-compatibility policy

The admitted software profile applies the following deterministic contract:

| State | Reset behavior | Classification |
|---|---|---|
| PC, I, R | Set to zero | FACT |
| IFF1, IFF2 | Clear | FACT |
| Interrupt mode | IM 0 | FACT |
| HALT, EI delay, accepted INT state | Clear | OBSERVATION / compatibility |
| Pending NMI edge latch | Clear; preserve external NMI level | OBSERVATION / compatibility |
| External INT level | Preserve | External input, not reset-owned |
| General, alternate, index and SP registers | Preserve | OBSERVATION / compatibility |
| F | Preserve | OBSERVATION / compatibility |
| WZ, Q, Q-previous | Set to `None` (UNKNOWN) | Explicit V2 policy |

The profile policy is separate from the physical device identity. It does not claim that every Z80 revision or SMS board has identical unspecified reset contents.

## Execution and temporal contract

1. Reset is asserted at the current CHRONOS common-time boundary.
2. CPU and bus-adapter generations advance together. Transaction IDs and grant IDs remain monotonic.
3. A pending adapter transaction is cancelled only if the bus-core ledger still permits cancellation. A sampled/irreversible transaction fails closed.
4. A pending device endpoint blocks reset. The caller must resolve that endpoint before retrying; reset never discards an authorization that may already be at an irreversible boundary.
5. Any cancellable pending grant/plan is invalidated. CHRONOS time is not rewound.
6. The CPU emits exactly three CPU-local reset-hold T-states with no bus transaction. The next normal instruction admission is possible only after the third hold T-state.
7. Machine memory/mapper, VDP, PSG, controller inputs and raster progress are preserved. Machine-owned pending WAIT/device authorizations and the active instruction continuation are cleared.
8. Reset does not reset the CHRONOS clock domain or peripheral state. Full session reconstruction remains a separate desktop operation.

## API surface

- `Z80::begin_reset(new_generation, policy)`: core transition; direct callers must also fence their bus adapter.
- `Z80ChronosBridge::reset_cpu(policy)`: integrated CPU/adapter/CHRONOS transition, with atomic staging and fail-closed endpoint/cancellation handling.
- `SmsMachine::reset_cpu(&mut context_authority)`: admitted SMS1 profile entry point; advances the context authority and clears machine-owned pending CPU/device authorizations.
- `SmsRuntime::reset_cpu()`: production runtime entry point. The default profile session retains the originating authority; runtimes composed without one fail closed with `ContextAuthorityUnavailable`.

The reset receipt records old/new generations, reset timestamp, cancelled transaction key, cancelled grant ID and the three-T-state hold duration.

## Snapshot compatibility

- Z80 snapshot schema: **v48**, including resumable `ResetHold { remaining_tstates }`.
- Z80 CHRONOS bridge snapshot schema: **v2**.
- Restore validates reset-hold count and documented reset-state invariants. Older schema versions are rejected rather than silently migrated.

## Discriminating validation

- Core: documented register/interrupt reset values, preservation of unspecified programmer-visible state, WZ/Q UNKNOWN policy, exactly three reset T-states, invalid-generation atomicity and mid-hold snapshot/restore.
- Adapter: owner-bound generation advance, pending transaction cancellation, stale-key fencing and non-cancellable ledger failure.
- Bridge: pending grant/transaction fencing, CHRONOS time preservation and pending-endpoint fail-closed behavior.
- SMS machine/runtime: context-authority advancement, pending machine authorization cleanup, peripheral-state preservation, three reset-hold T-states and runtime fail-closed behavior without authority.
- ROM/BIOS execution is intentionally excluded until the Z80 completion gates authorize it.
