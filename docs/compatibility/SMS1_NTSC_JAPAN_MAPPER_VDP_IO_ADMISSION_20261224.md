# SMS1 NTSC Japan — software-modeled mapper, VDP I/O, and RAM-control admission

Status: owner-authorized software-compatibility contract for SUN V2 PR 2 and the bounded RAM-control extension.
Profile: `sms1-ntsc-japan` revision 1, contract revision 1.
Scope: Sega mapper writes at `FFFC-FFFF`, VDP I/O at low-byte ports `$BE/$BF`, and the system-RAM enable bit on low-byte port `$3E`.
Classification: software-modeled compatibility / `OBSERVATION`; not a physical silicon admission.

## Identity boundary

The software profile is selected explicitly and is independent of the nine-field SMS physical identity. The physical board, silicon, I/O ASIC, VDP part, CPU part, physical clock/reset and BIOS power-on identity remain `UNKNOWN` unless separately evidenced. No software profile, mapper selection, port decode or test result may be reported as proof of those physical identities.

## Sega mapper write admission

Only an explicitly caller-selected `CartridgeMapper::Sega` with `SegaMapperRevision::Standard` is admitted. This is a software mapper model selection, not an inferred or asserted physical mapper part number. No mapper kind or revision is inferred from ROM title, header, file extension, region or image length.

The expansion and BIOS slots must be disabled, the card slot disabled, and the cartridge slot selected. The active mapper control byte may contain only bit 7 (`0x00` or `0x80`). SMS Power documents bit 7 as ROM-write enable for ROM implemented with writable storage on development hardware. The SUN V2 cartridge image is immutable: this compatibility slice preserves bit 7 in the mapper latch and keeps writes into the cartridge window fail-closed while bit 7 is set. When bit 7 is clear (and slot 2 `$8000-$BFFF` does not select cartridge SRAM via bit 3), writes into the read-only cartridge ROM window (`$0000-$BFFF`) complete as a software no-effect bus write with one commit receipt and zero state mutation, matching immutable mask-ROM cartridges. This is a software-model behavior, not an electrical implementation of writable ROM.

Writes to `FFFD-FFFF` update the three Standard-model bank latches while the active control byte is either `0x00` or `0x80`. A write to `FFFC` is admitted only when bits 6–0 are all zero, therefore only values `0x00` and `0x80` are accepted. Bits 6–0 remain fail-closed: bank shift, SRAM enable/bank selection, external-RAM mapping and other control effects are not admitted. `BankShift512K`, SRAM, external RAM, BIOS mapper writes and non-Sega mapper writes remain outside this admission. Pending mapper authorizations restored from a machine snapshot retain the same narrow control-bit rule.

Reference: https://www.smspower.org/Development/Mappers (bit 7: ROM write enable; setting it to 0 write-protects the ROM on writable development boards).

A mapper-register write is one software memory effect. If system RAM mirroring is enabled, the mapper update and mirror byte are applied by the same `SmsMemory` operation and covered by one bus commit receipt/effect ID at the existing software `MemoryWriteWrDeassert` completion boundary. This boundary is not a claim about a physical `/WR` edge. A stale or mismatched prepared mapper authorization blocks before CHRONOS advances. Ambiguous commit failure faults the bridge; no automatic replay is attempted.

Mapper writes are not yet snapshot/replay serializable. No machine snapshot or reverse-execution guarantee is implied. Reversibility remains `UNKNOWN`.

## VDP I/O admission

The software compatibility decoder admits only the canonical low-byte ports `$BE` (data) and `$BF` (control), with the high byte ignored as an explicit software decode choice. It does not admit the broader mirrored port families.

- `$BE` write: invoke the existing VDP data-port operation at the completed I/O-write software boundary.
- `$BF` write: invoke the existing VDP control-port operation. A second control byte that selects unsupported register indices 11-15 remains `BlockUnresolved`; registers 0-10 and the existing address commands remain admitted.
- `$BE` read: perform a full-byte, stateful data-port sample at the inferred I/O-read T3 boundary using the bridge's staged-read transaction, so VDP state changes exactly once with the sampled byte.
- `$BF` read: remains `BlockUnresolved`. The status port exposes only a semantic known-bit mask; that mask is not an electrical bus-drive mask, and the lower data-bus behavior is not admitted.

## System-RAM and I/O control port admission

This software-modeled operation admits the active-low system-RAM enable bit (bit 4), I/O chip enable bit (bit 2), and unused low bits 1–0 on low-byte port `$3E`:

- The low byte must equal `$3E` (or its admitted even low-port alias); the upper byte is ignored as an explicit software decode choice, not a physical decode claim.
- Relative to the currently selected `MemoryControl` value, the written byte may change bits 4, 2, 1, and 0 only (`mask 0x17`). All slot-selection bits (`0xE8`: expansion bit 7, cartridge bit 6, card bit 5, BIOS bit 3) must remain unchanged.
- Bit 4 set disables system RAM; bit 4 clear enables system RAM. Bit 2 set disables I/O ports (`$DC/$DD` read as `$FF`); bit 2 clear enables I/O. Bits 1–0 have no controlled hardware resource on SMS1 and are preserved in the `MemoryControl` latch. The existing `SmsMemory` state is updated at the completed I/O-write software boundary with one commit receipt/effect ID.
- Writes that alter any slot-selection bit (`0xE8`) remain `BlockUnresolved` before CHRONOS advances. Expansion/card/BIOS/cartridge switching, reset behavior, and any other effects of port `$3E` are not admitted by this slice.

This behavior is used as an `OBSERVATION` software-compatibility contract for `SMS1_NTSC_JAPAN`; it is not a claim about physical port decode, `/WR` edge, sub-T-state timing, or an identified console unit.

## Failure and evidence policy

All operations outside the exact cases above remain fail-closed. The nine-field physical identity contract and its hardware-backed authorization registry are unchanged. This record is the owner-approved software compatibility evidence for the exact software-modeled operations only.

Required discriminating tests cover selected versus unselected mapper slots, Standard versus unsupported mapper revisions, `FFFC` values `0x00`/`0x80` versus unsupported control-bit combinations, all three bank latches, RAM-mirror co-effect, one-receipt/one-effect mapper commit, VDP `$BE/$BF` writes, staged `$BE` read, unsupported VDP register writes, blocked `$BF` status reads, port `$3E` RAM enable/disable, rejection of non-bit-4 changes, unrelated ports, owner/generation mismatch, no CHRONOS advance on blocked operations, and deterministic repeated execution.
