> **Atualização de estado — 30/12/2026:** o limite histórico de bloqueio total para `FFFC–FFFF` foi estreitado por contratos posteriores. No perfil `SMS1_NTSC_JAPAN`, o mapper Sega Standard tem writes admitidos sob precondições explícitas; `FFFC` aceita `0x00/0x80` sem SRAM declarada e bits adicionais somente quando capacidade SRAM é explicitamente configurada. Ver [SMS-MEM-002](SMS_MEM_002_ADMISSION_MATRIX_20261222.md) e [contrato de admissão atual](../compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md). A implementação não autoriza mapper físico universal nem remove os bloqueios fora do perfil.

---

# SMS-MEM-001 — Memory, cartridge and Z80 bus slice

**Status:** IMPLEMENTED — SMS-MEM-001 acceptance PASS. This does not imply full SMS machine or gameplay validation.
**Target:** Sega Master System / Mark III common cartridge memory map, first implementation slice.
**Authority:** approved R1 v0.3.18, approved R2, R5 accepted architecture and limitations.

## Evidence classification

| Statement | Class | Source / limitation |
|---|---|---|
| Cartridge region occupies 0000-BFFF; system RAM is C000-DFFF mirrored at E000-FFFF | FACT | SMS Power Memory Map and RAM |
| System RAM is 8 KiB and port 3E bit 4 disables it (active low) | FACT | SMS Power RAM and Port 3E |
| Port 3E bit 6 enables the cartridge slot when zero | FACT | SMS Power Port 3E |
| Sega mapper exposes three 16 KiB ROM slots and a fixed first 1 KiB at slot 0 | FACT | SMS Power Mappers |
| Largest documented Sega mapper bank select is 6 bits (1 MiB); bank-shift behavior is documented for a 512 KiB mapper revision | FACT | SMS Power Mappers |
| Mapper writes at FFFC-FFFF are mirrored by system RAM; reads return the RAM mirror | FACT | SMS Power Memory Map and Mappers |
| Bank-shift bits are applied to bank values when a bank register is written on the documented 512 KiB-capable mapper revision | FACT | SMS Power Mappers; not generalized to every mapper revision |
| Universal mapper reset banks | UNKNOWN | SMS Power documents revision-dependent/undefined reset states |
| Power-on contents of system RAM | UNKNOWN | No zero-filled hardware reset behavior is assumed |
| Open-bus byte for unpopulated or disabled regions | UNKNOWN | Not selected by this slice |
| Cartridge SRAM mapping and electrical contention | OUT OF SCOPE | No SRAM device is modeled |
| Port 3E Z80 I/O cycle timing | OUT OF SCOPE | Z80 I/O actions are not implemented in the current CPU subset |

## Implemented behavior

- Linear ROM mapping for explicitly unbanked images.
- Sega mapper with caller-supplied initial control and effective bank selections.
- Optional bank shift only for an explicitly selected 512 KiB-capable mapper revision with an exactly 512 KiB image.
- Sega mapper images larger than the documented 1 MiB bank window are rejected.
- Three ROM slots and the fixed first 1 KiB region.
- 8 KiB system RAM and 8 KiB mirroring across C000-FFFF; initial bytes are supplied explicitly.
- Active-low cartridge and system-RAM enable state.
- FFFC-FFFF mapper writes, including RAM write-through.
- Unmapped reads represented as BusRead::Unmapped, without asserting an electrical open-bus value.
- Z80 bridge integration tests for opcode fetch, immediate operand reads, RAM writes and mapper-register commits. The test ratio is a synthetic exact fixture grid, not a physical SMS clock claim.

## Causal boundary

The memory component owns no clock and advances no time. Reads are sampled by the existing Z80/CHRONOS bridge at its declared read boundary. Writes are applied only inside the bridge's WR-deassertion commit closure. This slice does not claim a multi-device common timeline; VDP/PSG participant composition remains future work.

## Validation record

- **PR:** #1500 — merged by squash.
- **Validated code HEAD:** 6d83ba4f59b33c84d30b11294af0ee638cc64b48.
- **Merge SHA:** 7fa9530b2d5d706f50de3774bddb77984441ead1.
- **Windows x64 CI:** run #47139795699 SUCCESS.
- **Rustfmt:** PASS.
- **Clippy:** PASS.
- **Workspace tests:** PASS.
- **SMS memory unit tests:** 16/16 PASS in `sms-memory/src/lib.rs`.
- **Z80/CHRONOS integration tests at original PR #1500 acceptance:** 3/3 PASS on that historical candidate.
- **Current Z80/CHRONOS integration inventory:** 20/20 `#[test]` cases in `sms-memory/tests/z80_memory_integration.rs`; the current workspace regression passed on Windows x64 in CI #14806 at PR #1807 HEAD `b9575e07f9061c4ef9868b655424c4363baa23d8`. The historical 3/3 count is not the current suite size.
- **Release build:** PASS.
- **V1 isolation, PowerShell tooling, change impact classification and documentation hygiene:** PASS.
- **R2, R3 and workflow validation:** SKIPPED; not counted as PASS.
- **Local Rust tests:** NOT RUN.
- **F2-SMS-001 / gameplay:** BLOCKED / NOT RUN.

## Acceptance

1. Existing workspace tests remain passing.
2. Memory-map and mapper unit tests pass.
3. Z80 integration tests pass through existing CHRONOS grants and transaction ledger.
4. Formatting, Clippy and Release build pass on Windows x64.
5. No R1/R2/R5 canonical document or CHRONOS production implementation is modified.
6. WORK_STATE records the exact validated SHA and leaves F2 NOT RUN / BLOCKED.

## References

- https://www.smspower.org/Development/MemoryMap
- https://www.smspower.org/Development/Mappers
- https://www.smspower.org/Development/RAM
- https://www.smspower.org/Development/Port3E
- https://www.smspower.org/Development/GettingStarted

---

## Addendum — integrated mapper-write admission boundary (2026-12-22)

This clarification preserves the original SMS-MEM-001 acceptance record and distinguishes the memory component's unit model from the integrated SMS machine:

- **FACT:** `SmsMemory::write` models writes to `FFFC–FFFF`, updates the selected Sega mapper register when the cartridge slot is enabled, and writes through to the internal-RAM mirror when system RAM is enabled.
- **FACT:** `SmsMachine::step_tstate_internal` admits only enabled system-RAM writes in `C000–FFFB`. A `MemoryWrite` targeting `FFFC–FFFF` is rejected as `BlockUnresolved(MemoryWriteTargetUnresolved)` before another grant/time advance. The test `mapper_register_write_is_blocked_before_time_advance` covers `FFFC`; the range check blocks the full mapper-register range.
- **FACT:** `z80_commits_mapper_register_write_at_wr_deassertion` is a bridge/adapter + `SmsMemory` component fixture. It is not an integrated `SmsMachine` authorization test.
- **UNKNOWN/BLOCKED:** physical mapper provenance, per-chip bank widths, FFFC SRAM/ROM-write semantics, mapper-specific commit receipt, exactly-once/replay in the integrated machine, and snapshot/reversibility are not accepted.

Therefore the phrase “mapper-register commits” in the original implementation inventory refers to the component fixture only. It does not supersede the fail-closed machine boundary. See [SMS-MEM-002 admission matrix](SMS_MEM_002_ADMISSION_MATRIX_20261222.md).

---

## Addendum — bounded software-model port 3E RAM control (2026-12-25)

This addendum records a narrow extension for the explicitly selected `SMS1_NTSC_JAPAN` software-compatibility profile; it does not revise the historical hardware identity or physical-timing claims above:

- **OBSERVATION / software-compatibility contract:** low-byte port `$3E` admits only a change to active-low system-RAM enable bit 4. Upper-byte ignore is an explicit software decode choice.
- The new value must preserve every other control bit relative to the current `MemoryControl`; slot selection, I/O gating, reset behavior and other port effects remain outside the admitted operation.
- The `SmsMachine` applies the `SmsMemory` update at its completed I/O-write software boundary under one commit receipt/effect ID. This is not a physical `/WR` edge or sub-T-state timing claim.
- Writes that change any other control bit, unrelated ports, other profiles and unsupported operations remain `BlockUnresolved`; blocked operations do not advance CHRONOS.
- **UNKNOWN:** physical decode, electrical bus behavior and port-cycle timing remain unresolved. The software profile does not establish console silicon identity.

The exact authorization record and evidence digest are maintained in [the SMS1 software-compatibility contract](../compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md).


## Addendum — bounded Standard mapper bit-7 compatibility extension (2026-12-27)

The integrated `SMS1_NTSC_JAPAN` software model now admits the documented `$FFFC` bit-7 ROM-write-enable latch for the explicitly selected `SegaMapperRevision::Standard` mapper:

- `$FFFC` values `0x00` and `0x80` are admitted; bits 6–0 remain `BlockUnresolved`.
- `$FFFD–FFFF` bank-latch writes are admitted while the active control is `0x00` or `0x80`.
- The cartridge ROM image remains immutable. Bit 7 is retained in the mapper state but does not authorize writes to ROM storage; writes into the cartridge ROM address window remain blocked.
- The bit-7 latch and pending-write reauthorization are preserved by the existing in-memory `SmsMemorySnapshot` path. This does not establish persistent save-state, rewind, global CHRONOS replay or physical reversibility.
- SRAM, external RAM, bank shift, other mapper revisions and physical mapper identity remain outside the admitted slice.

**Evidence classification:** SMS Power's `$FFFC` bit description is `OBSERVATION` of the published mapper model; Kenseiden's `$FFFC <- $80` is `OBSERVATION` of one local execution. The accepted implementation is a software-compatibility contract, not proof of physical silicon behavior. See `docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md` and `docs/sms/SMS_MEM_002_ADMISSION_MATRIX_20261222.md`.
