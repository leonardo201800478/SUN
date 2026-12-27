# Z80 RESET V2 Contract — 27/12/2026

**Status:** IMPLEMENTED, VALIDATED and MERGED (PRs #2146/#2147).  
**Scope:** CPU RESET input for the admitted `SMS1_NTSC_JAPAN` software profile. This is distinct from desktop `reset_session`, which rebuilds the complete runtime session.

## Evidence classification

### FACT — ZiLOG Z80 CPU User Manual (UM0080)

The RESET input is active low and must be held for at least three full clock cycles. During reset, the address/data buses are high impedance and control outputs are inactive. The documented CPU reset values are PC=`0000h`, I=`00h`, R=`00h`, IFF1/IFF2 cleared and interrupt mode IM 0.

Reference: [ZiLOG Z80 CPU User Manual, UM0080](https://www.zilog.com/docs/z80/um0080.pdf), RESET input and interrupt-control sections.

The manual does not establish reset values for general/alternate/index/stack registers, F, WZ/MEMPTR, Q or every internal interrupt latch.

### OBSERVATION — historical SUN V1 behavior

V1 preserved general, alternate, index and stack registers including AF/F; cleared HALT, EI inhibition and pending NMI state; and assigned zero to WZ/Q. This is compatibility evidence only, not a universal physical-chip guarantee.

### UNKNOWN

Physical reset contents for unspecified registers and undocumented WZ/Q state remain UNKNOWN. V2 does not promote V1's WZ/Q zeroing to a physical fact.

## SMS1_NTSC_JAPAN software-compatibility policy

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

The profile policy is separate from physical device identity.

## Execution and temporal contract

1. Reset is asserted at the current CHRONOS common-time boundary.
2. CPU and bus-adapter generations advance together; transaction and grant IDs remain monotonic.
3. A pending adapter transaction is cancelled only if the bus-core ledger permits cancellation. Sampled/irreversible transactions fail closed.
4. A pending device endpoint blocks reset; reset never discards an authorization that may already be at an irreversible boundary.
5. Cancellable pending grants/plans are invalidated. CHRONOS time is not rewound.
6. CPU emits exactly three CPU-local reset-hold T-states with no bus transaction.
7. Machine memory/mapper, VDP, PSG, controller inputs and raster progress are preserved. Machine-owned pending WAIT/device authorizations and active instruction continuation are cleared.
8. Reset does not reset the CHRONOS clock domain or peripheral state. Full session reconstruction is separate.

## API and snapshot compatibility

- `Z80::begin_reset(new_generation, policy)`: core transition; direct callers must also fence their adapter.
- `Z80ChronosBridge::reset_cpu(policy)`: integrated CPU/adapter/CHRONOS transition.
- `SmsMachine::reset_cpu(&mut context_authority)`: admitted SMS1 profile entry point.
- `SmsRuntime::reset_cpu()`: runtime entry point; runtimes without authority fail closed.
- CPU snapshot schema: **v48**, including resumable `ResetHold { remaining_tstates }`.
- Z80 CHRONOS bridge snapshot schema: **v2**.

## Discriminating validation

Core reset values, preserved unspecified state, WZ/Q UNKNOWN policy, three T-states, invalid-generation atomicity and mid-hold snapshot/restore; adapter generation fencing/cancellation; bridge pending grant/endpoint handling; machine/runtime authority advancement and peripheral preservation. CI and merge are recorded in the PR history; this contract does not authorize ROM/BIOS execution.
