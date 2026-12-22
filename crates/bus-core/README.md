# SUN V2 — Bus Core

Isolated transaction-lifecycle primitive for the V2 bus adapter.

## Ownership

- Does not own MachineTime, clock domains, scheduler, event agenda, memory map, or devices.
- CHRONOS decides when a declared causal boundary is reached.
- The bus adapter owns the pending transaction, WAIT observation history, sampled values, and commit ledger.
- The device adapter must apply a commit effect atomically with recording its commit marker.

## Current scope

- Stable key: owner + transaction ID + generation.
- Fixed-capacity marker plans (four sample and four commit markers); no heap allocation in marker hot paths.
- Explicit lifecycle: Created, InProgress, Waiting, Ready, Completed, Cancelled, Failed.
- Independent exactly-once sample and commit markers.
- Ledger-issued immutable `BusSample`, `WaitObservation`, and `CommitReceipt` tokens; token fields are private and exposed through read-only getters.
- `commit_with` returns the same receipt on an idempotent retry and does not reapply the device effect.
- Idempotent retries for recorded samples/commits, including after transaction completion.
- Separate external WAIT/fixture WAIT observations and CPU-generated automatic TW accounting; the selected WAIT source remains stable within one transaction.
- Snapshot/restore validation of transaction identity, markers, WAIT history, and control state.
- Boundary evidence class is mandatory. UNKNOWN/Unresolved boundaries cannot be used to create a marker plan.

## Limits

This crate is a ledger primitive, not a memory bus implementation. It does not decode addresses, schedule time, assert physical pins, model DMA, or prove a device's internal latch edge. The Z80 M1/LD A,n/LD (HL),A slice consumes ledger-issued WAIT/sample/commit tokens. The `sun-z80-bus-adapter` crate now creates and owns each `PendingBusTransaction`; it remains a transaction bridge, not an SMS runtime bus: no address map/decode, device integration, or composite CPU+adapter snapshot is implemented yet. The four-marker limit is explicit and must be expanded only with a measured requirement and corresponding snapshot tests.


## WAIT em ciclos I/O

O ledger mantém separadas a amostra de WAIT em T2, a ocorrência do TW automático e a amostra no próprio TW. O TW automático é obrigatório e satisfaz a espera solicitada em T2 quando WAIT é liberado na amostra do TW; uma amostra ativa durante o TW solicita um TW externo adicional. O estado e os marcadores são preservados em snapshot/restore. Consulte [Z80_IO_001.md](../../docs/z80/Z80_IO_001.md).