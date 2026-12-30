> **Atualização de estado — 30/12/2026:** a composição `SmsMachineSnapshotV1` foi integrada pela PR #2152; os estados “candidate / validation pending / merge pending” abaixo são obsoletos. O snapshot continua process-local/in-memory e não representa formato persistente nem snapshot global do coordinator CHRONOS. Os contratos de snapshot dos dispositivos evoluíram independentemente; consultar código e schemas atuais antes de assumir que a versão VDP/PSG listada no texto histórico é atual.

---

# SMS Machine Snapshot v1

**Status:** IMPLEMENTED / MERGED — PR #2152; process-local in-memory machine snapshot. Not a persistent save-state or global CHRONOS snapshot.
**Base:** `371e07648a7888c4db63013f4f315a9b6adb33a4` (PR #2152 merge).
**Scope:** process-local, in-memory composition of machine-owned state. This is not a disk format or a claim that the complete SMS runtime/replay is finished.

## Contract

`SmsMachineSnapshotV1` composes the existing local snapshot contracts for:

- Z80/CHRONOS bridge-owned clock state, CPU execution continuation and bus-adapter transaction state; it does not capture a global coordinator queue, watermark ledger or caller-owned event source;
- SMS memory snapshot v1, including RAM, MemoryControl, mapper state and immutable-media identity;
- VDP snapshot v2 and PSG snapshot v1;
- machine context identity (software profile, device-model identity, physical identity descriptor, Z80 owner and generation);
- controller port 3F;
- active instruction identifier and pending WAIT sample/cursor;
- VDP raster cursor, last dispatched VDP boundary and software-modeled raster-driver state;
- pending operation-scoped I/O read/write authorizations;
- pending mapper-write intent and last mapper-write receipt.

Immutable ROM/BIOS bytes are not copied. The memory snapshot binds them by digest, size and mapping identity. The snapshot is process-local: opaque authorization values are retained as in-memory state, not encoded as portable credentials.

## Validation and restore ordering

`validate_snapshot` performs a non-mutating preflight:

1. checks schema version and exact machine context;
2. reconstructs/validates the bridge snapshot and checks CPU/adapter owner-generation identity;
3. validates memory/media compatibility;
4. checks pending mapper-write intent against the adapter transaction and the memory snapshot, including source mapper generation and the admitted Standard mapper-write shape;
5. checks pending I/O authorizations against the matching adapter transaction, operation, address and write data;
6. checks WAIT cursor against the adapter's pending transaction when a cursor exists;
7. validates raster-state presence relationships;
8. stages VDP and PSG restores before mutation.

Restore repeats preflight, stages bridge/VDP/PSG, and asks memory to restore. A pending mapper write is represented by its transaction intent; the old mapper credential is not revived. Memory advances its mapper-write generation using checked monotonic fencing and returns a fresh authorization bound to the new generation. Only after fallible staging succeeds are the machine fields committed.

## Discriminating tests currently present

- all local devices and controller-state round trip;
- incompatible context/media rejection without mutation;
- DD/IX prefix continuation across snapshot/restore and replay;
- pending Standard mapper write reauthorization and completion after restore;
- pending WAIT sample restoration and identical instruction continuation;
- WAIT sample-cursor restoration while the bus transaction remains pending;
- pending VDP I/O write authorization restoration and one completion;
- pending VDP I/O read authorization restoration and one completion;
- atomic rejection without mutation for a mismatched WAIT cursor;
- atomic rejection without mutation for a mismatched pending I/O transaction.

The candidate module now contains 10 machine snapshot tests. CI has not yet validated this branch; test presence is not a PASS. Further prefix-family and transaction-type coverage remains part of the wider Z80/snapshot validation.

## Exactly-once boundary

The candidate test `pending_mapper_write_is_reauthorized_after_restore_and_commits_once` exercises the pending Standard mapper-write transaction across restore and checks the resulting bank and receipt. This is a scoped software-contract test, not a general proof that every external side effect, host event, or replay source is exactly-once.

## Limits

- In-memory typed snapshot only; no byte codec, file persistence, save-state UI, rewind or cross-process compatibility.
- External input/event queues and replay logs are not captured.
- Host audio queues, CPAL callback state, WGPU resources, Slint state and presentation buffers are outside the snapshot.
- No new mapper operation, I/O permission, hardware identity or physical timing behavior is authorized.
- Unsupported operations remain fail-closed; `BlockUnresolved` and UNKNOWN evidence remain unchanged.
- This snapshot does not close Z80 E8/ZEXDOC/ZEXALL, seven-space opcode reconciliation, BUSREQ/BUSACK or full Z80 completion.

## Acceptance gate

Z80-08A remains PENDING until CI validates the exact PR HEAD and discriminating tests cover the pending transaction/WAIT boundaries, atomic rejection and restore/continuation equivalence. A successful compile alone is insufficient.


## Acceptance boundary — R1/G5

The snapshot captures the machine-owned bridge state: Z80 execution state, bridge-owned clock domain, bus-adapter transaction, WAIT sample/cursor, memory, VDP, PSG, machine context, I/O authorizations, mapper-write intent/receipt and raster state.

It does **not** capture the global CHRONOS coordinator's deadline book, watermarks, dispatched obligations, external event sources, replay input identity/log/digest/cursor, or caller-owned event queues. Those remain outside this machine snapshot and are required by the broader R1/G5 coherent-cut/replay contract. Therefore this artifact is not evidence that G5 is PASS and does not close all of Z80-08A by itself.

The machine snapshot intentionally derives `Debug` and `Clone`, not structural `PartialEq/Eq`: pending I/O authorization contains opaque credentials that must not be treated as ordinary comparable data. Tests compare the stable device/transaction projections explicitly.

**Candidate validation:** PR #2153, CI #52093576114 SUCCESS on HEAD `085e44e103294d860b9a589883d382731c0bc34a`. Merge remains pending.
