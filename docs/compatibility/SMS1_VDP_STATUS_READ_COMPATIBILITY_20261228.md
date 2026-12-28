# SMS1 NTSC Japan — VDP status-read software compatibility

**Status:** owner-authorized software-compatibility contract for SUN V2.
**Profile:** `sms1-ntsc-japan` revision 1, contract revision 1.
**Operation:** low-byte `$BF` and its decoded A7/A6/A0 odd mirrors.
**Classification:** `OBSERVATION` / software compatibility; not physical silicon evidence.

## Identity and evidence boundary

This contract selects the SUN software profile `SMS1_NTSC_JAPAN` and its explicit SMS1 VDP software model. It does not identify a board, ASIC, silicon revision, I/O ASIC, physical data-bus drive mask, pull-up, keeper, or undriven-bit electrical behavior. The physical nine-field identity remains `UNKNOWN`.

The byte returned by this contract is a deliberate software-visible compatibility result, aligned with the behavior retained by `legacy/v1/`. It is not a claim that the physical VDP electrically drives all eight bits. `STATUS_KNOWN_MASK = 0xE0` remains the semantic mask for documented flags and is never used as an electrical drive mask.

## Port and sample contract

- Decode: VDP control/status odd ports under the existing SMS1 A7/A6/A0 decoder; canonical low-byte `$BF`, `PortMatch(value=0x0081, mask=0x00C1)`.
- Operation identifier: `sms1.vdp.status-read`.
- Sample boundary: existing `IoReadT3Inference`, retained as an inferred software-model boundary, not a measured physical T3 edge.
- Effect: `StatefulSample { effect: "sms1.vdp.status-read" }`.
- Result disposition: `SoftwareCompatibilityByte`; this means the emulator returns the full byte selected by this software compatibility contract. It is distinct from `FullByteDriven` and makes no electrical bus-drive claim.
- Commit: staged status-only state; the sample and destructive status effect are applied once as one serialized machine operation. No full 16 KiB VRAM clone is required for this status-only effect.

## Software-visible status byte

The returned byte is:

- Bit 7: frame/VBlank pending.
- Bit 6: sprite overflow pending.
- Bit 5: sprite collision pending.
- Bits 4–0: the first additional Mode 4 SAT entry beyond the eight-sprite line limit, masked to five bits, while overflow is pending; zero when no overflow index is pending.

The overflow index is captured from the first additional sprite that intersects the evaluated line. This follows the V1 software behavior (`latch_sprite_overflow_index`) and is a compatibility choice for this profile. It does not assert a physical overflow evaluation edge or sub-scanline timing.

A status read clears frame and line interrupt pending state, sprite overflow, sprite collision, the latched overflow index, and the pending two-byte VDP control latch. The machine then refreshes the VDP interrupt line so the Z80 sees the cleared source state.

## Evidence classification for bits 4–0

- **FACT — documented status flags:** bits 7–5 represent frame/VBlank, sprite overflow, and sprite collision; reading the status port acknowledges/clears the pending status. The EmulationResources VDP document describes the remaining bits as not set by the VDP, while the SMS Power ControlPort reference describes the fifth-sprite field as TMS9918A-mode-specific/undefined outside that mode. Neither source establishes the physical SMS1 Mode 4 lower-bit value.
- **OBSERVATION — V1 behavior:** the retained V1 SMS1 path in `legacy/v1/source/native/video_core/src/sms/vdp.rs` latches the first additional sprite index into bits 4–0 and includes it in the destructive status-port result. This is a software behavior reference, not a physical silicon trace.
- **SOFTWARE COMPATIBILITY CONTRACT:** V2 reproduces that V1 result only through `software_compatibility_value` for the admitted `SMS1_NTSC_JAPAN` profile. `known_mask = 0xE0` continues to describe only the documented logical flags; `SoftwareCompatibilityByte` remains distinct from physical `FullByteDriven`.
- **UNKNOWN:** the actual electrical value/drive behavior of bits 4–0 on a physical 315-5124 in SMS Mode 4. The V1-compatible result must not be promoted to a FACT about silicon.

## Runtime and snapshot requirements

The renderer carries the first overflow SAT index in its scanline observation. The runtime latches it into VDP status at the same line-level software observation boundary where collision/overflow are currently latched. CHRONOS remains the only temporal authority; no independent VDP clock or physical HPos is introduced.

The overflow index is part of VDP mutable state and must survive VDP, machine, and runtime snapshots. Snapshot schema versions are incremented; old schema snapshots are rejected rather than partially restored.

## Required discriminating tests

- Exact SMS1 profile/model/operation/port/owner/generation authorization.
- Software compatibility result disposition is accepted only through the software registry; physical read authorization still requires `FullByteDriven`.
- Status flags and overflow index produce the expected complete byte.
- Status read clears flags, index, and pending control byte exactly once.
- Staged sample retries do not repeat the destructive effect.
- Snapshot/restore preserves the pending overflow index and status flags.
- Z80 `IN A,($BF)` reaches the authorized sample and updates A.
- Unknown profiles, HCounter, unsupported mirrors/operations, stale owner/generation, and missing authorization remain fail-closed before CHRONOS advances.
- The semantic `known_mask` is not passed to an electrical resolver and is not reinterpreted as a drive mask.

## End-to-end acceptance boundary

This contract closes only the SMS1 software-profile status-read operation. It does not establish that a game boots, that the VDP publishes a visible frame, or that PSG samples reach the audio host.

The four original quick diagnostic ROMs generated by PR #2191 remain a separate runtime gate and are not committed to the repository. Python tests validate only ROM artifacts, headers, checksums, instruction sequences, and manifests. Acceptance requires the SUN backend to execute each ROM and demonstrate its expected result marker, completed Mode 4 frame, and non-silent PSG sample capture. A blocked operation must retain its PC/port/authorization diagnostic; artifact generation alone is never runtime PASS.

## References

- V1 behavior reference: `legacy/v1/source/native/video_core/src/sms/vdp.rs`, `latch_sprite_overflow_index`, Mode 4 `overflow_index` capture, and `status_port_preserves_sprite_index_and_clears_status_flags`.
- V2 status semantics: `crates/sms-vdp/src/lib.rs`, `VdpStatusRead` and `SmsVdp::read_status_port`.
- V2 read authorization architecture: `docs/temporal-core/ADR_SMS_IO_READ_DISPOSITION_20261217.md`, with this owner-authorized software-compatibility contract as a narrowly scoped subsequent decision.
