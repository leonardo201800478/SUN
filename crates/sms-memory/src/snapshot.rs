//! Versioned, media-bound snapshots for SMS memory.
//!
//! Immutable BIOS/cartridge bytes are not copied into snapshots. Their SHA-256,
//! size and mapping identity are checked before any mutable state is restored.
//! Mapper write generations are fenced monotonically across restore.

use sha2::{Digest, Sha256};

use crate::{
    BiosMapper, CartridgeMapper, MemoryControl, SYSTEM_RAM_BYTES, SYSTEM_RAM_START,
    SegaMapperRevision, SegaMapperWriteAuthorization, SlotArbitration, SmsMemory,
};

pub const SMS_MEMORY_SNAPSHOT_VERSION: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsMemorySnapshotError {
    UnsupportedVersion { found: u16 },
    SlotArbitrationMismatch,
    BiosPresenceMismatch,
    CartridgePresenceMismatch,
    BiosIdentityMismatch,
    CartridgeIdentityMismatch,
    BiosMappingMismatch,
    CartridgeMappingMismatch,
    CartridgeSramCapacityMismatch,
    GenerationExhausted,
    PendingMapperWriteIncompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BiosMappingIdentity {
    Linear8KiB,
    Sega { revision: SegaMapperRevision },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CartridgeMappingIdentity {
    Linear,
    Sega { revision: SegaMapperRevision },
    Codemasters,
    Korean,
    Msx,
    Nemesis,
    Janggun,
    FourPak,
    KoreanMultiCart(crate::KoreanMultiCartVariant),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BiosMapperSnapshot {
    Linear8KiB,
    Sega { control: u8, banks: [u8; 3] },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CartridgeMapperSnapshot {
    Linear,
    Sega {
        control: u8,
        banks: [u8; 3],
    },
    Codemasters {
        banks: [u8; 3],
        ram_enabled: bool,
    },
    Korean {
        slot2_bank: u8,
    },
    Msx {
        banks: [u8; 4],
        nemesis: bool,
    },
    Janggun {
        banks: [u8; 4],
        reverse_flags: [bool; 4],
    },
    FourPak {
        banks: [u8; 3],
    },
    KoreanMultiCart {
        variant: crate::KoreanMultiCartVariant,
        pages: [u8; 6],
        regs: [u8; 2],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BiosSnapshot {
    sha256: [u8; 32],
    byte_len: usize,
    mapping: BiosMappingIdentity,
    mapper: BiosMapperSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CartridgeSnapshot {
    sha256: [u8; 32],
    byte_len: usize,
    mapping: CartridgeMappingIdentity,
    mapper: CartridgeMapperSnapshot,
    sram_size: Option<crate::CartridgeSramSize>,
}

/// Complete mutable SMS memory state, bound to the immutable media installed
/// in the target machine. ROM/BIOS bytes are deliberately not embedded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsMemorySnapshot {
    version: u16,
    system_ram: Box<[u8; SYSTEM_RAM_BYTES]>,
    memory_control: u8,
    slot_arbitration: SlotArbitration,
    bios: Option<BiosSnapshot>,
    cartridge: Option<CartridgeSnapshot>,
    cartridge_sram: Option<Box<[u8]>>,
    mapper_write_generation: u64,
    sega_scope_shutter_left: bool,
    sega_scope_shutter_writes: u64,
}

impl SmsMemorySnapshot {
    pub const fn version(&self) -> u16 {
        self.version
    }

    pub const fn mapper_write_generation(&self) -> u64 {
        self.mapper_write_generation
    }

    pub const fn memory_control(&self) -> u8 {
        self.memory_control
    }
}

fn bios_snapshot(bios: &crate::BiosRom) -> BiosSnapshot {
    let sha256: [u8; 32] = Sha256::digest(bios.rom.as_ref()).into();
    let (mapping, mapper) = match &bios.mapper {
        BiosMapper::Linear8KiB => (
            BiosMappingIdentity::Linear8KiB,
            BiosMapperSnapshot::Linear8KiB,
        ),
        BiosMapper::Sega(mapper) => (
            BiosMappingIdentity::Sega {
                revision: mapper.revision,
            },
            BiosMapperSnapshot::Sega {
                control: mapper.control,
                banks: mapper.banks,
            },
        ),
    };
    BiosSnapshot {
        sha256,
        byte_len: bios.rom.len(),
        mapping,
        mapper,
    }
}

fn cartridge_snapshot(cartridge: &crate::Cartridge) -> CartridgeSnapshot {
    let (mapping, mapper) = match &cartridge.mapper {
        CartridgeMapper::Linear => (
            CartridgeMappingIdentity::Linear,
            CartridgeMapperSnapshot::Linear,
        ),
        CartridgeMapper::Sega(mapper) => (
            CartridgeMappingIdentity::Sega {
                revision: mapper.revision,
            },
            CartridgeMapperSnapshot::Sega {
                control: mapper.control,
                banks: mapper.banks,
            },
        ),
        CartridgeMapper::Codemasters(mapper) => (
            CartridgeMappingIdentity::Codemasters,
            CartridgeMapperSnapshot::Codemasters {
                banks: mapper.banks,
                ram_enabled: mapper.ram_enabled,
            },
        ),
        CartridgeMapper::Korean(mapper) => (
            CartridgeMappingIdentity::Korean,
            CartridgeMapperSnapshot::Korean {
                slot2_bank: mapper.slot2_bank,
            },
        ),
        CartridgeMapper::Msx(mapper) => (
            if mapper.nemesis {
                CartridgeMappingIdentity::Nemesis
            } else {
                CartridgeMappingIdentity::Msx
            },
            CartridgeMapperSnapshot::Msx {
                banks: mapper.banks,
                nemesis: mapper.nemesis,
            },
        ),
        CartridgeMapper::Janggun(mapper) => (
            CartridgeMappingIdentity::Janggun,
            CartridgeMapperSnapshot::Janggun {
                banks: mapper.banks,
                reverse_flags: mapper.reverse_flags,
            },
        ),
        CartridgeMapper::FourPak(mapper) => (
            CartridgeMappingIdentity::FourPak,
            CartridgeMapperSnapshot::FourPak {
                banks: mapper.banks,
            },
        ),
        CartridgeMapper::KoreanMultiCart(mapper) => (
            CartridgeMappingIdentity::KoreanMultiCart(mapper.variant),
            CartridgeMapperSnapshot::KoreanMultiCart {
                variant: mapper.variant,
                pages: mapper.pages,
                regs: mapper.regs,
            },
        ),
    };
    CartridgeSnapshot {
        sha256: cartridge.rom_sha256,
        byte_len: cartridge.rom.len(),
        mapping,
        mapper,
        sram_size: cartridge.cartridge_sram_size(),
    }
}

fn bios_image_matches(bios: &crate::BiosRom, saved: BiosSnapshot) -> bool {
    let current = bios_snapshot(bios);
    current.sha256 == saved.sha256 && current.byte_len == saved.byte_len
}

fn bios_mapping_matches(bios: &crate::BiosRom, saved: BiosSnapshot) -> bool {
    bios_snapshot(bios).mapping == saved.mapping
}

fn cartridge_image_matches(cartridge: &crate::Cartridge, saved: CartridgeSnapshot) -> bool {
    let current = cartridge_snapshot(cartridge);
    current.sha256 == saved.sha256 && current.byte_len == saved.byte_len
}

fn cartridge_mapping_matches(cartridge: &crate::Cartridge, saved: CartridgeSnapshot) -> bool {
    cartridge_snapshot(cartridge).mapping == saved.mapping
}

impl SmsMemory {
    /// Capture mutable memory/mapper state and immutable-media identities.
    pub fn snapshot(&self) -> SmsMemorySnapshot {
        SmsMemorySnapshot {
            version: SMS_MEMORY_SNAPSHOT_VERSION,
            system_ram: Box::new(self.system_ram),
            memory_control: self.memory_control.port_value(),
            slot_arbitration: self.slot_arbitration,
            bios: self.bios.as_ref().map(bios_snapshot),
            cartridge: self.cartridge.as_ref().map(cartridge_snapshot),
            cartridge_sram: self.cartridge.as_ref().and_then(|cartridge| {
                cartridge
                    .cartridge_sram()
                    .map(|bytes| bytes.to_vec().into_boxed_slice())
            }),
            mapper_write_generation: self.mapper_write_generation,
            sega_scope_shutter_left: self.sega_scope_shutter_left,
            sega_scope_shutter_writes: self.sega_scope_shutter_writes,
        }
    }

    /// Validate compatibility and calculate the monotonic post-restore generation
    /// without mutating the target memory.
    pub fn validate_snapshot(
        &self,
        snapshot: &SmsMemorySnapshot,
    ) -> Result<u64, SmsMemorySnapshotError> {
        if snapshot.version != SMS_MEMORY_SNAPSHOT_VERSION {
            return Err(SmsMemorySnapshotError::UnsupportedVersion {
                found: snapshot.version,
            });
        }
        if self.slot_arbitration != snapshot.slot_arbitration {
            return Err(SmsMemorySnapshotError::SlotArbitrationMismatch);
        }

        match (&self.bios, snapshot.bios) {
            (None, None) => {}
            (Some(current), Some(saved)) => {
                if !bios_image_matches(current, saved) {
                    return Err(SmsMemorySnapshotError::BiosIdentityMismatch);
                }
                if !bios_mapping_matches(current, saved)
                    || !matches!(
                        (&current.mapper, saved.mapper),
                        (BiosMapper::Linear8KiB, BiosMapperSnapshot::Linear8KiB)
                            | (BiosMapper::Sega(_), BiosMapperSnapshot::Sega { .. })
                    )
                {
                    return Err(SmsMemorySnapshotError::BiosMappingMismatch);
                }
            }
            _ => return Err(SmsMemorySnapshotError::BiosPresenceMismatch),
        }

        match (&self.cartridge, snapshot.cartridge) {
            (None, None) if snapshot.cartridge_sram.is_none() => {}
            (Some(current), Some(saved)) => {
                if !cartridge_image_matches(current, saved) {
                    return Err(SmsMemorySnapshotError::CartridgeIdentityMismatch);
                }
                if !cartridge_mapping_matches(current, saved)
                    || !matches!(
                        (&current.mapper, saved.mapper),
                        (CartridgeMapper::Linear, CartridgeMapperSnapshot::Linear)
                            | (
                                CartridgeMapper::Sega(_),
                                CartridgeMapperSnapshot::Sega { .. }
                            )
                            | (
                                CartridgeMapper::Codemasters(_),
                                CartridgeMapperSnapshot::Codemasters { .. }
                            )
                            | (
                                CartridgeMapper::Korean(_),
                                CartridgeMapperSnapshot::Korean { .. }
                            )
                            | (CartridgeMapper::Msx(_), CartridgeMapperSnapshot::Msx { .. })
                            | (
                                CartridgeMapper::Janggun(_),
                                CartridgeMapperSnapshot::Janggun { .. }
                            )
                            | (
                                CartridgeMapper::FourPak(_),
                                CartridgeMapperSnapshot::FourPak { .. }
                            )
                            | (
                                CartridgeMapper::KoreanMultiCart(_),
                                CartridgeMapperSnapshot::KoreanMultiCart { .. }
                            )
                    )
                {
                    return Err(SmsMemorySnapshotError::CartridgeMappingMismatch);
                }
                let snapshot_sram_len = snapshot.cartridge_sram.as_ref().map(|bytes| bytes.len());
                let expected_sram_len = saved.sram_size.map(crate::CartridgeSramSize::bytes);
                if current.cartridge_sram_size() != saved.sram_size
                    || snapshot_sram_len != expected_sram_len
                {
                    return Err(SmsMemorySnapshotError::CartridgeSramCapacityMismatch);
                }
            }
            _ => return Err(SmsMemorySnapshotError::CartridgePresenceMismatch),
        }

        self.mapper_write_generation
            .max(snapshot.mapper_write_generation)
            .checked_add(1)
            .ok_or(SmsMemorySnapshotError::GenerationExhausted)
    }

    /// Validate that a pending software-compatible mapper write can be issued
    /// again after restore fencing. The returned generation is the one the
    /// reissued authorization will carry.
    pub fn validate_snapshot_mapper_write(
        &self,
        snapshot: &SmsMemorySnapshot,
        address: u16,
        value: u8,
    ) -> Result<u64, SmsMemorySnapshotError> {
        let next_generation = self.validate_snapshot(snapshot)?;
        let mapper_register = (0xFFFC..=0xFFFF).contains(&address);
        let slot_two_sram = (0x8000..=0xBFFF).contains(&address);
        let external_sram = (SYSTEM_RAM_START..=crate::SYSTEM_RAM_MIRROR_END).contains(&address);
        if next_generation == u64::MAX || (!mapper_register && !slot_two_sram && !external_sram) {
            return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
        }
        let memory_control = MemoryControl::from_port_value(snapshot.memory_control);
        if memory_control.expansion_enabled()
            || !memory_control.cartridge_slot_selected()
            || memory_control.bios_slot_selected()
            || (external_sram && memory_control.system_ram_enabled())
        {
            return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
        }
        let Some(cartridge) = snapshot.cartridge else {
            return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
        };
        let (
            CartridgeMappingIdentity::Sega {
                revision: SegaMapperRevision::Standard | SegaMapperRevision::Extended,
            },
            CartridgeMapperSnapshot::Sega { control, banks: _ },
        ) = (cartridge.mapping, cartridge.mapper)
        else {
            return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
        };
        if control & !0x9C != 0 || (control & 0x1C != 0 && cartridge.sram_size.is_none()) {
            return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
        }
        if mapper_register {
            if address == 0xFFFC
                && (value & !0x9C != 0 || (value & 0x1C != 0 && cartridge.sram_size.is_none()))
            {
                return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
            }
        } else if slot_two_sram {
            if control & 0x08 == 0 || cartridge.sram_size.is_none() {
                return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
            }
        } else if control & 0x10 == 0 || cartridge.sram_size.is_none() {
            return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
        }
        Ok(next_generation)
    }

    /// Restore a compatible snapshot atomically. If a mapper write was pending
    /// at the captured cut, return a fresh authorization fenced to the new
    /// generation instead of reviving the old opaque token.
    pub fn restore_snapshot_with_mapper_write(
        &mut self,
        snapshot: &SmsMemorySnapshot,
        pending_mapper_write: Option<(u16, u8)>,
    ) -> Result<Option<SegaMapperWriteAuthorization>, SmsMemorySnapshotError> {
        let next_generation = match pending_mapper_write {
            Some((address, value)) => {
                self.validate_snapshot_mapper_write(snapshot, address, value)?
            }
            None => self.validate_snapshot(snapshot)?,
        };

        let reissued_authorization = if let Some((address, value)) = pending_mapper_write {
            let saved = snapshot
                .cartridge
                .ok_or(SmsMemorySnapshotError::PendingMapperWriteIncompatible)?;
            let CartridgeMapperSnapshot::Sega { banks, control } = saved.mapper else {
                return Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible);
            };
            Some(SegaMapperWriteAuthorization {
                address,
                value,
                rom_sha256: saved.sha256,
                memory_control: snapshot.memory_control,
                expected_banks: banks,
                expected_control: control,
                sram_size: saved.sram_size,
                generation: next_generation,
            })
        } else {
            None
        };

        // All fallible compatibility, reauthorization and overflow checks are
        // complete. The following state application cannot fail.
        if let (Some(bios), Some(saved)) = (&mut self.bios, snapshot.bios)
            && let (BiosMapper::Sega(mapper), BiosMapperSnapshot::Sega { control, banks, .. }) =
                (&mut bios.mapper, saved.mapper)
        {
            mapper.control = control;
            mapper.banks = banks;
        }
        if let (Some(cartridge), Some(saved)) = (&mut self.cartridge, snapshot.cartridge) {
            match (&mut cartridge.mapper, saved.mapper) {
                (
                    CartridgeMapper::Sega(mapper),
                    CartridgeMapperSnapshot::Sega { control, banks, .. },
                ) => {
                    mapper.control = control;
                    mapper.banks = banks;
                }
                (
                    CartridgeMapper::Codemasters(mapper),
                    CartridgeMapperSnapshot::Codemasters { banks, ram_enabled },
                ) => {
                    mapper.banks = banks;
                    mapper.ram_enabled = ram_enabled;
                }
                (
                    CartridgeMapper::Korean(mapper),
                    CartridgeMapperSnapshot::Korean { slot2_bank },
                ) => {
                    mapper.slot2_bank = slot2_bank;
                }
                (CartridgeMapper::Msx(mapper), CartridgeMapperSnapshot::Msx { banks, nemesis }) => {
                    mapper.banks = banks;
                    mapper.nemesis = nemesis;
                }
                (
                    CartridgeMapper::Janggun(mapper),
                    CartridgeMapperSnapshot::Janggun {
                        banks,
                        reverse_flags,
                    },
                ) => {
                    mapper.banks = banks;
                    mapper.reverse_flags = reverse_flags;
                }
                (CartridgeMapper::FourPak(mapper), CartridgeMapperSnapshot::FourPak { banks }) => {
                    mapper.banks = banks;
                }
                (
                    CartridgeMapper::KoreanMultiCart(mapper),
                    CartridgeMapperSnapshot::KoreanMultiCart {
                        variant,
                        pages,
                        regs,
                    },
                ) => {
                    mapper.variant = variant;
                    mapper.pages = pages;
                    mapper.regs = regs;
                }
                _ => {}
            }
        }
        if let (Some(cartridge), Some(saved_sram)) =
            (&mut self.cartridge, snapshot.cartridge_sram.as_deref())
            && let Some(current_sram) = cartridge.cartridge_sram.as_mut()
        {
            current_sram.copy_from_slice(saved_sram);
        }

        self.system_ram = *snapshot.system_ram;
        self.memory_control = MemoryControl::from_port_value(snapshot.memory_control);
        self.slot_arbitration = snapshot.slot_arbitration;
        self.mapper_write_generation = next_generation;
        self.sega_scope_shutter_left = snapshot.sega_scope_shutter_left;
        self.sega_scope_shutter_writes = snapshot.sega_scope_shutter_writes;
        Ok(reissued_authorization)
    }

    /// Restore a compatible snapshot atomically, invalidating all old
    /// mapper-write authorizations.
    pub fn restore_snapshot(
        &mut self,
        snapshot: &SmsMemorySnapshot,
    ) -> Result<(), SmsMemorySnapshotError> {
        self.restore_snapshot_with_mapper_write(snapshot, None)
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BIOS_POWER_ON_CONTROL, BiosMappingKind, BiosRom, BusRead, Cartridge, MemoryControl,
        ROM_BANK_BYTES, SegaMapperWriteError,
    };

    fn standard_cartridge() -> Cartridge {
        let mut rom = vec![0; 8 * ROM_BANK_BYTES];
        for (bank, bytes) in rom.chunks_mut(ROM_BANK_BYTES).enumerate() {
            bytes.fill(bank as u8);
        }
        Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap()
    }

    fn bank_shift_cartridge() -> Cartridge {
        let mut rom = vec![0; 0x80000];
        for (bank, bytes) in rom.chunks_mut(ROM_BANK_BYTES).enumerate() {
            bytes.fill(bank as u8);
        }
        Cartridge::new_sega_with_revision(rom, [0, 1, 2], 0, SegaMapperRevision::BankShift512K)
            .unwrap()
    }

    fn cartridge_memory(cartridge: Cartridge) -> SmsMemory {
        SmsMemory::with_bios_and_cartridge(
            None,
            Some(cartridge),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        )
    }

    #[test]
    fn round_trip_restores_cartridge_sram_contents_and_capacity() {
        let mut rom = vec![0; 8 * ROM_BANK_BYTES];
        rom[0x8000] = 0xA5;
        let cartridge =
            Cartridge::new_sega_with_sram(rom, [0, 1, 2], 0x08, crate::CartridgeSramSize::KiB8)
                .unwrap();
        let mut memory = cartridge_memory(cartridge);

        assert_eq!(memory.read(0x8000), BusRead::Driven(0));
        memory.write(0x8000, 0x5A);
        assert_eq!(memory.read(0xA000), BusRead::Driven(0x5A));
        let snapshot = memory.snapshot();

        memory.write(0x8000, 0xA5);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xA5));
        memory.restore_snapshot(&snapshot).unwrap();

        assert_eq!(memory.read(0x8000), BusRead::Driven(0x5A));
        assert_eq!(
            memory.cartridge().cartridge_sram_size(),
            Some(crate::CartridgeSramSize::KiB8)
        );
    }

    #[test]
    fn snapshot_rejects_a_different_cartridge_sram_capacity_atomically() {
        let rom = vec![0; 8 * ROM_BANK_BYTES];
        let snapshot_source = cartridge_memory(
            Cartridge::new_sega_with_sram(
                rom.clone(),
                [0, 1, 2],
                0x08,
                crate::CartridgeSramSize::KiB8,
            )
            .unwrap(),
        );
        let snapshot = snapshot_source.snapshot();
        let mut target = cartridge_memory(
            Cartridge::new_sega_with_sram(rom, [0, 1, 2], 0x08, crate::CartridgeSramSize::KiB16)
                .unwrap(),
        );
        let before = target.snapshot();

        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMemorySnapshotError::CartridgeSramCapacityMismatch)
        );
        assert_eq!(target.snapshot(), before);
    }

    #[test]
    fn round_trip_restores_ram_memory_control_and_mapper_registers() {
        let mut memory = cartridge_memory(standard_cartridge());
        memory.write(0xC123, 0x5A);
        memory.write(0xFFFD, 4);
        let snapshot = memory.snapshot();
        let expected = memory.read(0x0400);

        memory.write(0xC123, 0xA5);
        memory.write(0xFFFD, 6);
        memory.write_memory_control_port(0xFF);

        memory.restore_snapshot(&snapshot).unwrap();
        assert_eq!(memory.read(0xC123), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0x0400), expected);
        assert_eq!(memory.memory_control().port_value(), 0xAB);
        assert_eq!(memory.cartridge().sega_bank(0), Some(4));
    }

    #[test]
    fn round_trip_restores_bank_shift_512k_revision_state() {
        let mut memory = cartridge_memory(bank_shift_cartridge());
        memory.write(0xFFFC, 1);
        memory.write(0xFFFD, 2);
        let snapshot = memory.snapshot();
        memory.write(0xFFFC, 3);
        memory.write(0xFFFD, 7);
        memory.restore_snapshot(&snapshot).unwrap();
        assert_eq!(
            memory.cartridge().sega_revision(),
            Some(SegaMapperRevision::BankShift512K)
        );
        assert_eq!(memory.cartridge().sega_control(), Some(1));
        assert_eq!(memory.cartridge().sega_bank(0), Some(0x1A));
    }

    #[test]
    fn bios_and_cartridge_mapper_states_restore_independently() {
        let bios = BiosRom::new(
            vec![0xB0; 0x8000],
            BiosMappingKind::SegaInternal {
                initial_banks: [0, 1, 2],
                initial_control: 0,
                revision: SegaMapperRevision::Standard,
            },
        )
        .unwrap();
        let mut memory = SmsMemory::with_bios_and_cartridge(
            Some(bios),
            Some(standard_cartridge()),
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );
        memory.write(0xFFFD, 3);
        memory.write_memory_control_port(0xAB);
        memory.write(0xFFFE, 4);
        let snapshot = memory.snapshot();

        memory.write(0xFFFD, 5);
        memory.write_memory_control_port(BIOS_POWER_ON_CONTROL);
        memory.write(0xFFFD, 6);
        memory.restore_snapshot(&snapshot).unwrap();

        assert_eq!(memory.bios.as_ref().unwrap().sega_bank(0), Some(3));
        assert_eq!(memory.cartridge().sega_bank(1), Some(4));
        assert_eq!(memory.memory_control().port_value(), 0xAB);
    }

    #[test]
    fn different_cartridge_image_is_rejected_without_mutation() {
        let mut source = cartridge_memory(standard_cartridge());
        source.write(0xC010, 0x44);
        let snapshot = source.snapshot();

        let mut different_rom = vec![0; 8 * ROM_BANK_BYTES];
        different_rom[0] = 0x99;
        let mut target =
            cartridge_memory(Cartridge::new_sega(different_rom, [0, 1, 2], 0).unwrap());
        target.write(0xC010, 0x77);
        let before = target.snapshot();

        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMemorySnapshotError::CartridgeIdentityMismatch)
        );
        assert_eq!(target.snapshot(), before);
    }

    #[test]
    fn different_bios_image_is_rejected_without_mutation() {
        let make_bios =
            |byte| BiosRom::new(vec![byte; 0x2000], BiosMappingKind::Linear8KiB).unwrap();
        let mut source = SmsMemory::with_bios_and_cartridge(
            Some(make_bios(0x11)),
            None,
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );
        source.write(0xC020, 0x31);
        let snapshot = source.snapshot();
        let mut target = SmsMemory::with_bios_and_cartridge(
            Some(make_bios(0x22)),
            None,
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );
        target.write(0xC020, 0x72);
        let before = target.snapshot();

        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMemorySnapshotError::BiosIdentityMismatch)
        );
        assert_eq!(target.snapshot(), before);
    }

    #[test]
    fn mapper_revision_mismatch_is_rejected_without_mutation() {
        let same_bytes = vec![0x31; 0x80000];
        let source =
            cartridge_memory(Cartridge::new_sega(same_bytes.clone(), [0, 1, 2], 0).unwrap());
        let snapshot = source.snapshot();
        let target_cartridge = Cartridge::new_sega_with_revision(
            same_bytes,
            [0, 1, 2],
            0,
            SegaMapperRevision::BankShift512K,
        )
        .unwrap();
        let mut target = cartridge_memory(target_cartridge);
        let before = target.snapshot();
        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMemorySnapshotError::CartridgeMappingMismatch)
        );
        assert_eq!(target.snapshot(), before);
    }

    #[test]
    fn restore_fences_outstanding_mapper_authorizations() {
        let mut memory = cartridge_memory(standard_cartridge());
        let authorization = memory
            .authorize_software_compatibility_mapper_write(0xFFFD, 3)
            .unwrap();
        let snapshot = memory.snapshot();
        memory.restore_snapshot(&snapshot).unwrap();
        assert_eq!(
            memory.commit_software_compatibility_mapper_write(authorization),
            Err(SegaMapperWriteError::StaleAuthorization)
        );
    }

    #[test]
    fn restore_reissues_pending_mapper_authorization_with_fenced_generation() {
        let mut memory = cartridge_memory(standard_cartridge());
        let old_authorization = memory
            .authorize_software_compatibility_mapper_write(0xFFFD, 3)
            .unwrap();
        let old_generation = old_authorization.generation;
        let snapshot = memory.snapshot();

        let new_authorization = memory
            .restore_snapshot_with_mapper_write(&snapshot, Some((0xFFFD, 3)))
            .unwrap()
            .unwrap();

        assert!(new_authorization.generation > old_generation);
        assert_eq!(
            memory.commit_software_compatibility_mapper_write(old_authorization),
            Err(SegaMapperWriteError::StaleAuthorization)
        );
        memory
            .commit_software_compatibility_mapper_write(new_authorization)
            .unwrap();
        assert_eq!(memory.cartridge().sega_bank(0), Some(3));
    }

    #[test]
    fn exhausted_generation_rejects_restore_atomically() {
        let mut memory = cartridge_memory(standard_cartridge());
        memory.write(0xC030, 0xA4);
        let snapshot = memory.snapshot();
        memory.mapper_write_generation = u64::MAX;
        let before_ram = memory.system_ram;
        let before_control = memory.memory_control;
        assert_eq!(
            memory.restore_snapshot(&snapshot),
            Err(SmsMemorySnapshotError::GenerationExhausted)
        );
        assert_eq!(memory.system_ram, before_ram);
        assert_eq!(memory.memory_control, before_control);
        assert_eq!(memory.mapper_write_generation, u64::MAX);
    }

    #[test]
    fn restored_reads_match_the_captured_mapping_state() {
        let mut memory = cartridge_memory(standard_cartridge());
        memory.write(0xFFFD, 3);
        let snapshot = memory.snapshot();
        let before = [
            memory.read(0x0000),
            memory.read(0x0400),
            memory.read(0x4000),
            memory.read(0x8000),
            memory.read(0xC000),
            memory.read(0xFFFD),
        ];
        memory.write(0xFFFD, 7);
        memory.restore_snapshot(&snapshot).unwrap();
        let after = [
            memory.read(0x0000),
            memory.read(0x0400),
            memory.read(0x4000),
            memory.read(0x8000),
            memory.read(0xC000),
            memory.read(0xFFFD),
        ];
        assert_eq!(before, after);
    }
    #[test]
    fn round_trip_preserves_sram_selected_slot_two_as_unmapped() {
        let mut rom = vec![0; 8 * ROM_BANK_BYTES];
        rom[0x8000] = 0xA5;
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0x08).unwrap();
        let mut memory = cartridge_memory(cartridge);

        assert_eq!(memory.read(0x8000), BusRead::Unmapped);
        let snapshot = memory.snapshot();

        let write = memory.write(0x8000, 0x5A);
        assert!(!write.system_ram_written);
        assert!(!write.mapper_register_written);
        assert_eq!(memory.read(0x8000), BusRead::Unmapped);

        memory.write(0xFFFC, 0);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xA5));
        memory.restore_snapshot(&snapshot).unwrap();

        assert_eq!(memory.cartridge().sega_control(), Some(0x08));
        assert_eq!(memory.cartridge().sega_bank(2), Some(2));
        assert_eq!(memory.read(0x8000), BusRead::Unmapped);
    }

    #[test]
    fn restore_rejects_pending_mapper_authorization_with_unsupported_control_bits() {
        let mut memory = cartridge_memory(standard_cartridge());
        memory.write(0xFFFC, 0x08);
        let unsupported_state = memory.snapshot();
        assert_eq!(
            memory.validate_snapshot_mapper_write(&unsupported_state, 0xFFFD, 3),
            Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible)
        );

        let clean_memory = cartridge_memory(standard_cartridge());
        let clean_state = clean_memory.snapshot();
        assert_eq!(
            clean_memory.validate_snapshot_mapper_write(&clean_state, 0xFFFC, 0x01),
            Err(SmsMemorySnapshotError::PendingMapperWriteIncompatible)
        );
    }

    #[test]
    fn restore_reissues_pending_mapper_authorization_with_rom_write_enable_set() {
        let mut memory = cartridge_memory(standard_cartridge());
        let enable_rom_write = memory
            .authorize_software_compatibility_mapper_write(0xFFFC, 0x80)
            .unwrap();
        memory
            .commit_software_compatibility_mapper_write(enable_rom_write)
            .unwrap();
        let snapshot = memory.snapshot();

        let pending = memory
            .restore_snapshot_with_mapper_write(&snapshot, Some((0xFFFD, 4)))
            .unwrap()
            .unwrap();
        let receipt = memory
            .commit_software_compatibility_mapper_write(pending)
            .unwrap();

        assert_eq!(receipt.previous_control(), 0x80);
        assert_eq!(receipt.next_control(), 0x80);
        assert_eq!(receipt.next_banks(), [4, 1, 2]);
        assert_eq!(memory.cartridge().sega_control(), Some(0x80));
    }
}
