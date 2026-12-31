> **Estado vigente — 31/12/2026:** o crate evoluiu além do primeiro slice SMS1 descrito abaixo. A main integra detecção e execução de famílias Sega Standard/Extended, Codemasters, Korean, MSX/Zemina, Nemesis, Janggun, 4PAK e **11 variantes de Korean multi-cartridge**. O Samsung Gam*Boy é tratado como variante regional da família SMS. Consulte `src/mapper_detection.rs` e `src/korean_multicart.rs` para as regras efetivas. Catálogo CRC-32 e heurísticas classificam comportamento de software; não identificam por si só a placa física nem certificam todos os dumps/jogos. O estado de admissão por perfil permanece subordinado aos contratos de compatibilidade e à matriz de testes.

---

> **Atualização de estado — 30/12/2026:** este README descreve o primeiro slice de memória SMS1 e contém limites que foram estreitados por PRs posteriores. A main agora integra mapper Sega Standard e caminhos adicionais de mapper/perfil via PR #2243, além de admissão de mapper-register writes e RAM-control sob contratos específicos. A tabela/descrição abaixo é a documentação do slice original; para estado atual, consulte [SMS-MEM-002](../../docs/sms/SMS_MEM_002_ADMISSION_MATRIX_20261222.md), [admission contract](../../docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md) e [operational state](../../OPERATIONAL_STATE_20261230.md). Não inferir suporte universal de mapper ou SRAM.

---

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
- Integrated SMS1 software-profile I/O changes only the system-RAM enable bit through port 3E; other control-bit changes remain blocked.
- Mapper register writes at FFFC-FFFF and their system-RAM mirror.
- Unmapped reads remain explicit; no open-bus byte is invented.
- Z80/CHRONOS integration tests exercise opcode fetch, operand read and WR-deassertion commit through the real `Z80ChronosBridge` + `Z80BusAdapter` + memory crate APIs.
- The integration suite executes all 49 register-only Z80 `LD r,r'` encodings from linear cartridge bytes, plus a mapper-bank fetch case; it checks the M1-only four-T-state path on the explicitly synthetic 1:3 fixture clock. This is component evidence, not a target SMS clock profile or a complete SMS machine.

## Mapper write admission boundary

The `SmsMemory` component has a unit-level Sega mapper model for writes to `FFFC–FFFF` and the corresponding internal-RAM mirror. The integrated `SmsMachine` admits only the owner-approved `SMS1_NTSC_JAPAN` software-model slice: explicit `Standard` mapper, selected cartridge slot, mapper control `0x00` or `0x80`, `FFFC` values `0x00`/`0x80` only, and `FFFD–FFFF` bank-latch writes. Bit 7 is retained as the documented ROM-write-enable latch, but the cartridge image remains immutable and writes to ROM storage are not admitted. Bits 6–0, SRAM/external-RAM behavior, and other mapper revisions remain blocked. These effects use the authorized memory-write receipt path.

The bridge integration test `z80_commits_mapper_register_write_at_wr_deassertion` is a component fixture using the bridge/adapter and `SmsMemory` APIs. It is distinct from the integrated `SmsMachine` mapper authorization tests. The port 3E I/O path is also software-profile-only and admits changes to bit 4 only, committed once at the completed I/O-write boundary; high-byte ignore is a compatibility choice, not a physical decode claim.

`SegaMapperRevision::{Standard, BankShift512K}` is an explicit software-model selection, not physical cartridge-chip provenance. ROM size, ROM hash, header or game title do not prove the installed mapper revision. SRAM, FFFC external-RAM mapping bits, ROM-write effects, and global mapper replay remain outside the admitted machine slice. The admitted bit-7 latch is preserved across the bounded in-memory mapper snapshot/restore path; this does not establish persistent save-state or global replay support.

See [SMS-MEM-002 admission matrix](../../docs/sms/SMS_MEM_002_ADMISSION_MATRIX_20261222.md).

## Deliberate exclusions

- Cartridge SRAM mapping.
- BIOS, card and expansion slot arbitration.
- Codemasters, Korean, Janggun, MSX/Zemina, Nemesis, 4PAK and Korean multi-cartridge variants, subject to their implemented detection/dispatch contracts.
- SMS2-specific behavior and Game Gear.
- Port 3E control effects beyond system-RAM enable bit 4, and physical I/O decode/timing.
- Full VDP/PSG semantics, IRQ, full-machine scheduling and composite snapshots.
- Physical power-on mapper register values.

The initial memory-control port value, Sega mapper control/bank registers and system RAM contents are supplied explicitly by the caller. Zero-filled RAM is a deterministic fixture policy, not a hardware reset fact. This avoids silently promoting revision-dependent reset behavior to a universal hardware fact.

## References

- SMS Power, Memory Map: https://www.smspower.org/Development/MemoryMap
- SMS Power, Mappers: https://www.smspower.org/Development/Mappers
- SMS Power, RAM: https://www.smspower.org/Development/RAM
- SMS Power, Port 3E: https://www.smspower.org/Development/Port3E
- SMS Power, Getting Started / Mapper initialization: https://www.smspower.org/Development/GettingStarted

The mapper slot behavior follows the documented Sega mapper. The optional bank-shift feature is not enabled for the standard mapper; callers must explicitly identify the documented 512 KiB-capable revision. SRAM and board-specific reset details remain outside this slice.
