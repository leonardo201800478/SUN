> **Atualização de estado — 30/12/2026:** a composição `SmsRuntimeSnapshotV1` foi integrada pela PR #2152; os estados “candidate / validation pending / merge pending” abaixo são obsoletos. O snapshot permanece process-local/in-memory e não é formato de save-state persistente, rewind ou replay completo. O estado global do coordinator CHRONOS e filas/eventos externos continuam fora do escopo.

---

# SMS Runtime Snapshot v1

**Status:** IMPLEMENTED / MERGED — PR #2152; process-local in-memory runtime snapshot. Not a persistent save-state or complete replay artifact.
**Depends on:** `SmsMachineSnapshotV1` and `SmsMemorySnapshot` v1.
**Scope:** process-local in-memory runtime composition, not persistent save-state storage.

## Captured state

`SmsRuntimeSnapshotV1` captures:

- the composed `SmsMachineSnapshotV1`;
- optional `SmsMachineContextAuthoritySnapshot` (schema version, Z80 owner and next generation);
- runtime sprite-limit mode;
- optional frame-assembler state: temporal identity, next frame/scanline cursor, accumulated scanlines, whether a reusable scanline buffer existed, Mode 4/unconfigured line counts and poisoned state;
- an optional completed frame awaiting runtime-side consumption.

The machine snapshot includes the software-modeled raster driver and raster cursor. The assembler is validated against the captured raster cursor before restore.

## Validation and atomicity

The runtime validates the schema version, delegates machine preflight, checks context-authority compatibility and generation relation, stages the frame assembler, verifies assembler/raster cursor consistency, and checks the pending completed-frame relation. Restore stages the assembler before invoking machine restore; after machine restore succeeds, it applies the staged runtime fields.

An incompatible or malformed runtime snapshot is rejected before machine mutation. The candidate test `invalid_frame_assembler_snapshot_rejects_restore_without_machine_mutation` checks one malformed-assembler case. The candidate test `runtime_snapshot_rejects_context_authority_generation_rewind` checks authority mismatch rejection.

## Discriminating tests currently present

- partial frame assembly restore followed by identical completion of the remaining synthetic scanlines;
- pending completed-frame restoration and scanline-buffer recycling;
- preservation of software-modeled raster-driver phase;
- malformed frame-assembler rejection without machine mutation;
- rejection when context-authority generation has advanced incompatibly.

These are candidate-local tests; CI validation is pending. They do not demonstrate a complete hardware-timed frame or gameplay.

## Explicit exclusions

This snapshot does not capture or claim coverage of:

- external event queues, caller-owned input streams, replay logs or coordinator-owned obligations not represented in runtime state;
- audio sample queues, pending PCM, mixer/resampler state, SPSC queues or CPAL callback/device state;
- WGPU textures/resources, Slint/GUI state, host presentation or operating-system input queues;
- immutable ROM/BIOS bytes (the memory snapshot stores identity and requires compatible media to be installed);
- a portable byte encoding, disk persistence, save-state file compatibility or rewind.

The completed frame is runtime-owned pending presentation data only; capturing it does not imply that host presentation or acknowledgement is transactional.

## Acceptance gate

Z80-08A remains PENDING until exact-HEAD CI and discriminating snapshot/restore tests pass. The runtime snapshot does not by itself close G5, establish complete replay, enable additional I/O, or make the SMS runtime commercially executable.


## R1/G5 boundary

The runtime snapshot composes the machine snapshot with runtime-owned context authority, sprite-limit mode, partial frame assembler and pending completed frame. It does not snapshot the global CHRONOS coordinator deadline/watermark book, external input/event queues, replay identity/log/digest/cursor, PCM queues, CPAL, WGPU, Slint or OS state. It is an in-memory process-local snapshot, not disk persistence, rewind or a complete R1/G5 replay artifact.

**Candidate validation:** PR #2153, CI #52093576114 SUCCESS on HEAD `085e44e103294d860b9a589883d382731c0bc34a`. Merge remains pending.
