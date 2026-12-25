# SMS1 NTSC Japan — software-modeled mapper and VDP I/O admission

Status: owner-authorized software-compatibility contract for SUN V2 PR 2.
Profile: `sms1-ntsc-japan` revision 1, contract revision 1.
Scope: Sega mapper writes at `FFFC-FFFF` and VDP I/O at low-byte ports `$BE/$BF`.
Classification: software-modeled compatibility / `OBSERVATION`; not a physical silicon admission.

## Identity boundary

The software profile is selected explicitly and is independent of the nine-field SMS physical identity. The physical board, silicon, I/O ASIC, VDP part, CPU part, physical clock/reset and BIOS power-on identity remain `UNKNOWN` unless separately evidenced. No software profile, mapper selection, port decode or test result may be reported as proof of those physical identities.

## Sega mapper write admission

Only an explicitly caller-selected `CartridgeMapper::Sega` with `SegaMapperRevision::Standard` is admitted. This is a software mapper model selection, not an inferred or asserted physical mapper part number. No mapper kind or revision is inferred from ROM title, header, file extension, region or image length.

The expansion and BIOS slots must be disabled, the card slot disabled, and the cartridge slot selected; the active mapper control byte must be zero. Writes to `FFFD-FFFF` update the three standard bank latches. A write to `FFFC` is admitted only when the written value is exactly zero; nonzero control values remain `BlockUnresolved`, preserving unknown bank-shift, SRAM, external-RAM and write-protect semantics. `BankShift512K`, SRAM, external RAM, BIOS mapper writes and non-Sega mapper writes remain outside this admission.

A mapper-register write is one software memory effect. If system RAM mirroring is enabled, the mapper update and mirror byte are applied by the same `SmsMemory` operation and covered by one bus commit receipt/effect ID at the existing software `MemoryWriteWrDeassert` completion boundary. This boundary is not a claim about a physical `/WR` edge. A stale or mismatched prepared mapper authorization blocks before CHRONOS advances. Ambiguous commit failure faults the bridge; no automatic replay is attempted.

Mapper writes are not yet snapshot/replay serializable. No machine snapshot or reverse-execution guarantee is implied. Reversibility remains `UNKNOWN`.

## VDP I/O admission

The software compatibility decoder admits only the canonical low-byte ports `$BE` (data) and `$BF` (control), with the high byte ignored as an explicit software decode choice. It does not admit the broader mirrored port families.

- `$BE` write: invoke the existing VDP data-port operation at the completed I/O-write software boundary.
- `$BF` write: invoke the existing VDP control-port operation. A second control byte that selects unsupported register indices 11-15 remains `BlockUnresolved`; registers 0-10 and the existing address commands remain admitted.
- `$BE` read: perform a full-byte, stateful data-port sample at the inferred I/O-read T3 boundary using the bridge's staged-read transaction, so VDP state changes exactly once with the sampled byte.
- `$BF` read: remains `BlockUnresolved`. The status port exposes only a semantic known-bit mask; that mask is not an electrical bus-drive mask, and the lower data-bus behavior is not admitted.

These are software operation contracts. No physical I/O ASIC decode, exact electrical drive, `/RD` or `/WR` edge, sub-T-state timing, or mirrored-port behavior is claimed.

## Failure and evidence policy

All operations outside the exact cases above remain fail-closed. The nine-field physical identity contract and its hardware-backed authorization registry are unchanged. This record is the owner-approved software compatibility evidence for the exact software-modeled operations only.

Required discriminating tests cover selected versus unselected mapper slots, Standard versus unsupported mapper revisions, `FFFC` zero versus nonzero values, all three bank latches, RAM-mirror co-effect, one-receipt/one-effect commit, VDP `$BE/$BF` writes, staged `$BE` read, unsupported VDP register writes, blocked `$BF` status reads, unrelated ports, owner/generation mismatch, no CHRONOS advance on blocked operations, and deterministic repeated execution.
