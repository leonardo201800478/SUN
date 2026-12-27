# SMS Memory Snapshot v1

**Status:** MERGED in PR #2152 (merge SHA `371e07648a7888c4db63013f4f315a9b6adb33a4`); post-merge CI #52064238127 SUCCESS on the exact SHA. This is the device-local memory snapshot consumed by the composite machine/runtime snapshot candidate.
**Scope:** device-local mutable state of `sun-sms-memory`. This is not the composed Z80/SMS machine snapshot and does not close Z80-08A.

## Contract

`SmsMemorySnapshot` is a typed in-memory schema with explicit version `SMS_MEMORY_SNAPSHOT_VERSION = 1`. It captures:

- the complete 8 KiB system RAM;
- the raw `MemoryControl` port value;
- `SlotArbitration`;
- BIOS and cartridge presence, SHA-256 identity and byte length;
- each image's mapping kind and mapper revision;
- effective mapper control and three bank registers for each Sega mapper;
- the source mapper-write generation for fencing.

Immutable BIOS/cartridge bytes are not copied. The snapshot is only restorable into a memory instance carrying the same immutable images and compatible mapping descriptors.

## Restore preflight and atomicity

Restore checks, before mutation:

1. schema version;
2. slot-arbitration compatibility;
3. BIOS and cartridge presence independently;
4. SHA-256 and byte-length identity for each installed image;
5. mapping kind and mapper revision;
6. checked generation advancement.

Only after every check succeeds are RAM, MemoryControl and mapper latches changed. An incompatible image or mapping, unsupported version, or exhausted generation leaves the target state unchanged.

## Authorization fencing

The saved generation is never reinstated. The target generation becomes:

`max(current_generation, snapshot_generation) + 1`

using checked arithmetic. This fences authorizations issued before restore in either timeline and prevents an old opaque mapper-write authorization from becoming valid again. Overflow returns `GenerationExhausted` before any mutation. No transient authorization credential is serialized or compared for snapshot equivalence.

## Evidence and limits

- SHA-256 is computed from immutable BIOS bytes at snapshot/validation time; cartridge SHA-256 reuses the immutable image identity already calculated by `CartridgeImage`.
- `BankShift512K` is represented as mapping metadata and remains subject to its existing 512 KiB image constraint.
- This contract does not authorize additional mapper operations, change memory decode, or establish physical silicon behavior.
- Snapshot v1 is device-local and in-memory; it is not a byte codec, persistence format, rollback ledger, or composed machine/replay contract.

## Discriminating tests

- RAM and MemoryControl round-trip;
- Sega Standard mapper state round-trip;
- BankShift512K mapper state round-trip;
- independent BIOS and cartridge mapper restoration;
- changed BIOS/cart image rejection without mutation;
- mapper revision mismatch rejection without mutation;
- stale mapper authorization rejected after restore;
- generation exhaustion rejected atomically;
- read results across fixed/banked ROM, RAM mirror and mapper-visible addresses preserved after restore.

**Z80-08A remains PENDING:** compose this memory snapshot with CPU/microstate, adapter transactions, CHRONOS, grants/endpoints, VDP, PSG, IRQ/raster and replay state only after safe points and ownership boundaries are verified.


## Composite restore integration — pending Standard mapper write

The machine snapshot integration adds two memory-side operations:

- `validate_snapshot_mapper_write(snapshot, pending_write)` performs non-mutating validation of the memory snapshot and the pending Standard mapper write.
- `restore_snapshot_with_mapper_write(snapshot, pending_write)` restores memory and returns a newly issued mapper-write authorization under the new memory generation.

The previous opaque authorization is not restored. Its generation is checked against the saved snapshot; the pending write is re-authorized only after validation and under the incremented generation. The admitted shape is intentionally narrow: Standard mapper, control value zero, mapper register addresses FFFC–FFFF, and the documented FFFC value constraint. This does not broaden software-profile permissions or infer additional mapper hardware behavior.

These APIs are consumed by `SmsMachineSnapshotV1` to preserve a pending mapper write without replaying its old credential. The memory snapshot remains process-local and is not a persistent byte format.
