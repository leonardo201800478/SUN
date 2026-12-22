# SUN V2 — SMS memory slice

This crate provides the first SMS1 memory/cartridge implementation slice.

## Included

- Explicit linear cartridge mapping for unbanked images.
- Standard Sega mapper with three 16 KiB ROM slots and a 1 MiB maximum supported image.
- Fixed first 1 KiB of mapper slot 0.
- Explicit initial effective bank selections and control register; no universal reset values are assumed.
- Optional Sega mapper bank-shift behavior only when the board revision is explicitly identified as the 512 KiB-capable variant and the image is exactly 512 KiB.
- Explicit initial mapper control and bank registers; no universal reset state is assumed.
- 8 KiB system RAM mirrored through C000-FFFF, with initial contents supplied explicitly by the caller.
- Active-low cartridge and RAM enable state from I/O port 3E.
- Mapper register writes at FFFC-FFFF and their system-RAM mirror.
- Unmapped reads remain explicit; no open-bus byte is invented.
- Z80/CHRONOS integration tests exercise opcode fetch, operand read and WR-deassertion commit through the real `Z80ChronosBridge` + `Z80BusAdapter` + memory crate APIs.
- The integration suite executes all 49 register-only Z80 `LD r,r'` encodings from linear cartridge bytes, plus a mapper-bank fetch case; it checks the M1-only four-T-state path on the explicitly synthetic 1:3 fixture clock. This is component evidence, not a target SMS clock profile or a complete SMS machine.

## Mapper write admission boundary

The `SmsMemory` component has a unit-level Sega mapper model for writes to `FFFC–FFFF` and the corresponding internal-RAM mirror. **This does not mean mapper writes are admitted by the integrated `SmsMachine`.** The machine preflights the enabled system-RAM window `C000–FFFB`; writes to `FFFC–FFFF` remain `BlockUnresolved` before a grant.

The bridge integration test `z80_commits_mapper_register_write_at_wr_deassertion` is a component fixture using the bridge/adapter and `SmsMemory` APIs. It is not the `SmsMachine` production path and does not authorize mapper writes in the machine.

`SegaMapperRevision::{Standard, BankShift512K}` is an explicit software-model selection, not physical cartridge-chip provenance. ROM size, ROM hash, header or game title do not prove the installed mapper revision. SRAM, the FFFC external-RAM mapping bits, ROM write-protect, mapper effect receipts and mapper snapshot/replay remain outside the admitted machine slice.

See [SMS-MEM-002 admission matrix](../../docs/sms/SMS_MEM_002_ADMISSION_MATRIX_20261222.md).

## Deliberate exclusions

- Cartridge SRAM mapping.
- BIOS, card and expansion slot arbitration.
- Codemasters, Korean, Janggun and other non-Sega mappers.
- SMS2-specific behavior and Game Gear.
- Z80 I/O-cycle integration for port 3E.
- VDP, PSG, IRQ, full-machine scheduling and composite snapshots.
- Physical power-on mapper register values.

The initial memory-control port value, Sega mapper control/bank registers and system RAM contents are supplied explicitly by the caller. Zero-filled RAM is a deterministic fixture policy, not a hardware reset fact. This avoids silently promoting revision-dependent reset behavior to a universal hardware fact.

## References

- SMS Power, Memory Map: https://www.smspower.org/Development/MemoryMap
- SMS Power, Mappers: https://www.smspower.org/Development/Mappers
- SMS Power, RAM: https://www.smspower.org/Development/RAM
- SMS Power, Port 3E: https://www.smspower.org/Development/Port3E
- SMS Power, Getting Started / Mapper initialization: https://www.smspower.org/Development/GettingStarted

The mapper slot behavior follows the documented Sega mapper. The optional bank-shift feature is not enabled for the standard mapper; callers must explicitly identify the documented 512 KiB-capable revision. SRAM and board-specific reset details remain outside this slice.
