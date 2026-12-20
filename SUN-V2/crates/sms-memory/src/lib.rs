#![forbid(unsafe_code)]

//! Sega Master System memory and Sega cartridge mapping primitives.
//!
//! This crate deliberately owns no clock, CPU execution, VDP, PSG, I/O
//! dispatcher, BIOS, or host resources. Reads that have no modeled bus driver
//! are reported as Unmapped instead of inventing an open-bus value.

mod rom_header;
pub use rom_header::{
    SmsHeaderRegion, SmsHeaderRomSize, SmsRomHeader, SMS_HEADER_MAGIC, SMS_HEADER_OFFSETS,
};

use core::fmt;

pub const SYSTEM_RAM_BYTES: usize = 0x2000;
pub const ROM_BANK_BYTES: usize = 0x4000;
pub const CARTRIDGE_ADDRESS_END: u16 = 0xBFFF;
pub const SYSTEM_RAM_START: u16 = 0xC000;
pub const SYSTEM_RAM_MIRROR_END: u16 = 0xFFFB;
pub const SEGA_MAPPER_REGISTER_START: u16 = 0xFFFC;

/// The cartridge mapping hardware selected by the image/board metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapperKind {
    /// Direct, unbanked image mapping from address zero.
    Linear,
    /// Standard Sega mapper with three 16 KiB ROM slots.
    Sega,
}

/// Errors detected while constructing a cartridge image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CartridgeError {
    EmptyRom,
    LinearRomExceedsCartridgeWindow,
    SegaRomExceedsSupportedWindow,
    BankShiftRevisionRequires512KiBImage,
}

impl fmt::Display for CartridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for CartridgeError {}

/// Board/mapper revision capabilities that are not universal across Sega mapper chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegaMapperRevision {
    /// Standard Sega mapper without the optional bank-shift feature.
    Standard,
    /// Revision documented with the 512 KiB mapper bank-shift feature.
    BankShift512K,
}

#[derive(Debug)]
struct SegaMapper {
    control: u8,
    banks: [u8; 3],
    revision: SegaMapperRevision,
}

impl SegaMapper {
    /// Initial bank values are effective slot selections. The constructor does
    /// not infer the write history that produced them.
    const fn new(
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    ) -> Self {
        Self {
            control: initial_control,
            banks: initial_banks,
            revision,
        }
    }

    fn bank_shift(control: u8, revision: SegaMapperRevision) -> u8 {
        match revision {
            SegaMapperRevision::Standard => 0,
            SegaMapperRevision::BankShift512K => {
                [0x00, 0x18, 0x10, 0x08][usize::from(control & 0x03)]
            }
        }
    }

    fn write_register(&mut self, address: u16, value: u8) -> bool {
        match address {
            0xFFFC => {
                self.control = value;
                true
            }
            0xFFFD..=0xFFFF => {
                let slot = usize::from(address - 0xFFFD);
                self.banks[slot] =
                    value.wrapping_add(Self::bank_shift(self.control, self.revision));
                true
            }
            _ => false,
        }
    }

    fn selected_bank(&self, slot: usize) -> u8 {
        self.banks[slot]
    }

    fn read_rom(&self, rom: &[u8], address: u16) -> Option<u8> {
        if address <= 0x03FF {
            return rom.get(usize::from(address)).copied();
        }

        let (slot, bank_offset) = match address {
            0x0400..=0x3FFF => (0, usize::from(address)),
            0x4000..=0x7FFF => (1, usize::from(address - 0x4000)),
            0x8000..=0xBFFF => {
                // Bit 3 selects cartridge RAM in slot 2. This first slice has
                // no cartridge SRAM device, so the selected slot has no driver.
                if self.control & 0x08 != 0 {
                    return None;
                }
                (2, usize::from(address - 0x8000))
            }
            _ => return None,
        };

        let bank_count = rom.len().div_ceil(ROM_BANK_BYTES);
        let requested_bank = usize::from(self.banks[slot]);
        let bank = if rom.len().is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else if requested_bank < bank_count {
            requested_bank
        } else {
            return None;
        };

        let offset = bank.checked_mul(ROM_BANK_BYTES)?.checked_add(bank_offset)?;
        rom.get(offset).copied()
    }
}

/// Immutable ROM plus an explicitly selected mapping model.
///
/// Mapper reset values are caller-supplied. This is intentional: SMS Power
/// documents reset differences between mapper revisions, so this type does
/// not claim one universal physical power-on bank configuration.
#[derive(Debug)]
pub struct Cartridge {
    rom: Box<[u8]>,
    mapper: CartridgeMapper,
}

#[derive(Debug)]
enum CartridgeMapper {
    Linear,
    Sega(SegaMapper),
}

impl Cartridge {
    /// Construct a linear cartridge. The image may occupy at most the
    /// 48 KiB cartridge window; bytes beyond its actual length are unmapped.
    pub fn new_linear(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        if rom.is_empty() {
            return Err(CartridgeError::EmptyRom);
        }
        if rom.len() > 0xC000 {
            return Err(CartridgeError::LinearRomExceedsCartridgeWindow);
        }
        Ok(Self {
            rom: rom.into_boxed_slice(),
            mapper: CartridgeMapper::Linear,
        })
    }

    /// Construct a standard Sega-mapper cartridge with explicit initial control
    /// and effective bank selections. The optional bank-shift revision is not inferred.
    pub fn new_sega(
        rom: Vec<u8>,
        initial_banks: [u8; 3],
        initial_control: u8,
    ) -> Result<Self, CartridgeError> {
        Self::new_sega_with_revision(
            rom,
            initial_banks,
            initial_control,
            SegaMapperRevision::Standard,
        )
    }

    /// Construct a Sega-mapper cartridge with an explicitly identified board revision.
    ///
    /// Initial bank values are effective slot selections, not a reconstructed
    /// register-write history. BankShift512K must only be selected when board
    /// metadata identifies that mapper revision and the image is exactly 512 KiB.
    pub fn new_sega_with_revision(
        rom: Vec<u8>,
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    ) -> Result<Self, CartridgeError> {
        if rom.is_empty() {
            return Err(CartridgeError::EmptyRom);
        }
        if rom.len() > 0x10_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        if revision == SegaMapperRevision::BankShift512K && rom.len() != 0x08_0000 {
            return Err(CartridgeError::BankShiftRevisionRequires512KiBImage);
        }
        Ok(Self {
            rom: rom.into_boxed_slice(),
            mapper: CartridgeMapper::Sega(SegaMapper::new(
                initial_banks,
                initial_control,
                revision,
            )),
        })
    }

    pub fn mapper_kind(&self) -> MapperKind {
        match &self.mapper {
            CartridgeMapper::Linear => MapperKind::Linear,
            CartridgeMapper::Sega(_) => MapperKind::Sega,
        }
    }

    pub fn rom_len(&self) -> usize {
        self.rom.len()
    }

    /// Returns the effective selected bank for a Sega mapper slot.
    pub fn sega_bank(&self, slot: usize) -> Option<u8> {
        match &self.mapper {
            CartridgeMapper::Sega(mapper) if slot < 3 => Some(mapper.selected_bank(slot)),
            _ => None,
        }
    }

    pub fn sega_control(&self) -> Option<u8> {
        match &self.mapper {
            CartridgeMapper::Sega(mapper) => Some(mapper.control),
            CartridgeMapper::Linear => None,
        }
    }

    pub fn sega_revision(&self) -> Option<SegaMapperRevision> {
        match &self.mapper {
            CartridgeMapper::Sega(mapper) => Some(mapper.revision),
            CartridgeMapper::Linear => None,
        }
    }

    fn read(&self, address: u16) -> Option<u8> {
        match &self.mapper {
            CartridgeMapper::Linear => self.rom.get(usize::from(address)).copied(),
            CartridgeMapper::Sega(mapper) => mapper.read_rom(&self.rom, address),
        }
    }

    fn write_mapper_register(&mut self, address: u16, value: u8) -> bool {
        match &mut self.mapper {
            CartridgeMapper::Sega(mapper) => mapper.write_register(address, value),
            CartridgeMapper::Linear => false,
        }
    }
}

/// Electrical enable state written through Z80 I/O port 3E.
///
/// Bits are active-low. A zero enables the corresponding SMS resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryControl(u8);

impl MemoryControl {
    pub const fn from_port_value(value: u8) -> Self {
        Self(value)
    }

    pub const fn port_value(self) -> u8 {
        self.0
    }

    pub const fn cartridge_enabled(self) -> bool {
        self.0 & 0x40 == 0
    }

    pub const fn system_ram_enabled(self) -> bool {
        self.0 & 0x10 == 0
    }
}

/// Result of a memory read, retaining the distinction between driven data
/// and an address not represented by this implementation.
/// Unmapped does not assert an electrical open-bus value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusRead {
    Driven(u8),
    Unmapped,
}

impl BusRead {
    pub const fn driven(self) -> Option<u8> {
        match self {
            Self::Driven(value) => Some(value),
            Self::Unmapped => None,
        }
    }
}

/// Side effects applied by a memory write.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WriteOutcome {
    pub system_ram_written: bool,
    pub mapper_register_written: bool,
}

/// SMS memory map for the first SMS1 cartridge/RAM slice.
///
/// The initial port-3E value is explicit; no hardware reset value is inferred.
#[derive(Debug)]
pub struct SmsMemory {
    cartridge: Cartridge,
    system_ram: [u8; SYSTEM_RAM_BYTES],
    memory_control: MemoryControl,
}

impl SmsMemory {
    /// Construct memory with explicit initial RAM contents.
    ///
    /// Zero-filled RAM is a fixture/initialization policy, not an inferred
    /// physical power-on state.
    pub fn new(
        cartridge: Cartridge,
        memory_control: MemoryControl,
        initial_ram: [u8; SYSTEM_RAM_BYTES],
    ) -> Self {
        Self {
            cartridge,
            system_ram: initial_ram,
            memory_control,
        }
    }

    pub const fn memory_control(&self) -> MemoryControl {
        self.memory_control
    }

    /// Apply a write to the SMS memory-control I/O port 3E.
    ///
    /// This is an explicit host/device operation, not a Z80 memory write.
    /// Z80 I/O-cycle support is outside the current CPU slice.
    pub fn write_memory_control_port(&mut self, value: u8) {
        self.memory_control = MemoryControl::from_port_value(value);
    }

    pub const fn cartridge(&self) -> &Cartridge {
        &self.cartridge
    }

    /// Read the address space without fabricating a value for unmapped regions.
    pub fn read(&self, address: u16) -> BusRead {
        if address <= CARTRIDGE_ADDRESS_END {
            if !self.memory_control.cartridge_enabled() {
                return BusRead::Unmapped;
            }
            return self
                .cartridge
                .read(address)
                .map_or(BusRead::Unmapped, BusRead::Driven);
        }

        if !self.memory_control.system_ram_enabled() {
            return BusRead::Unmapped;
        }

        let index = usize::from(address) & (SYSTEM_RAM_BYTES - 1);
        BusRead::Driven(self.system_ram[index])
    }

    /// Report whether the selected memory model has a defined target for a write.
    ///
    /// This is a decode query only. The write's effects are still committed by
    /// the machine at its existing bus transaction-completion boundary.
    pub fn supports_write_target(&self, address: u16) -> bool {
        if address >= SYSTEM_RAM_START
            && address <= SYSTEM_RAM_MIRROR_END
            && self.memory_control.system_ram_enabled()
        {
            return true;
        }

        address >= SEGA_MAPPER_REGISTER_START
            && self.memory_control.cartridge_enabled()
            && matches!(&self.cartridge.mapper, CartridgeMapper::Sega(_))
    }

    /// Commit a memory write. Sega mapper registers are write-only devices
    /// mirrored by the system RAM when that RAM is enabled.
    pub fn write(&mut self, address: u16, value: u8) -> WriteOutcome {
        let mapper_register_written = address >= SEGA_MAPPER_REGISTER_START
            && self.memory_control.cartridge_enabled()
            && self.cartridge.write_mapper_register(address, value);

        let system_ram_written =
            if address >= SYSTEM_RAM_START && self.memory_control.system_ram_enabled() {
                let index = usize::from(address) & (SYSTEM_RAM_BYTES - 1);
                self.system_ram[index] = value;
                true
            } else {
                false
            };

        WriteOutcome {
            system_ram_written,
            mapper_register_written,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BusRead, Cartridge, CartridgeError, MapperKind, MemoryControl, SYSTEM_RAM_BYTES,
        SegaMapperRevision, SmsMemory,
    };

    fn enabled_memory(cartridge: Cartridge) -> SmsMemory {
        SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0x00),
            [0; SYSTEM_RAM_BYTES],
        )
    }

    #[test]
    fn write_target_decode_distinguishes_ram_mapper_and_unmapped_targets() {
        let linear = enabled_memory(Cartridge::new_linear(vec![0; 0x4000]).unwrap());
        assert!(linear.supports_write_target(0xC000));
        assert!(!linear.supports_write_target(0xFFFC));
        assert!(!linear.supports_write_target(0x8000));

        let sega = enabled_memory(Cartridge::new_sega(vec![0; 0x10000], [0, 1, 2], 0).unwrap());
        assert!(sega.supports_write_target(0xC000));
        assert!(sega.supports_write_target(0xFFFC));
        assert!(sega.supports_write_target(0xFFFF));
        assert!(!sega.supports_write_target(0x8000));

        let mut disabled = sega;
        disabled.write_memory_control_port(0x50);
        assert!(!disabled.supports_write_target(0xC000));
        assert!(!disabled.supports_write_target(0xFFFC));
    }

    #[test]
    fn linear_cartridge_maps_only_its_present_bytes() {
        let memory = enabled_memory(Cartridge::new_linear(vec![0x11; 0x4000]).unwrap());
        assert_eq!(memory.read(0x0000), BusRead::Driven(0x11));
        assert_eq!(memory.read(0x3FFF), BusRead::Driven(0x11));
        assert_eq!(memory.read(0x4000), BusRead::Unmapped);
    }

    #[test]
    fn linear_cartridge_rejects_images_larger_than_its_window() {
        assert_eq!(
            Cartridge::new_linear(vec![0; 0xC001]).err(),
            Some(CartridgeError::LinearRomExceedsCartridgeWindow)
        );
        assert_eq!(
            Cartridge::new_linear(Vec::new()).err(),
            Some(CartridgeError::EmptyRom)
        );
    }

    #[test]
    fn system_ram_is_mirrored_across_c000_to_ffff() {
        let mut memory = enabled_memory(Cartridge::new_linear(vec![0; 0x4000]).unwrap());
        let outcome = memory.write(0xC123, 0xA5);
        assert!(outcome.system_ram_written);
        assert_eq!(memory.read(0xC123), BusRead::Driven(0xA5));
        assert_eq!(memory.read(0xE123), BusRead::Driven(0xA5));
        assert_eq!(memory.read(0xFFFC), BusRead::Driven(0x00));
        assert_eq!(SYSTEM_RAM_BYTES, 0x2000);
    }

    #[test]
    fn caller_supplied_ram_contents_are_preserved_at_construction() {
        let mut initial_ram = [0; SYSTEM_RAM_BYTES];
        initial_ram[0x0123] = 0xA5;
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x4000]).unwrap(),
            MemoryControl::from_port_value(0),
            initial_ram,
        );

        assert_eq!(memory.read(0xC123), BusRead::Driven(0xA5));
        assert_eq!(memory.read(0xE123), BusRead::Driven(0xA5));
    }

    #[test]
    fn port_3e_disables_cartridge_and_system_ram_active_low() {
        let cartridge = Cartridge::new_linear(vec![0x5A; 0x4000]).unwrap();
        let mut memory = enabled_memory(cartridge);
        memory.write_memory_control_port(0x50);
        assert_eq!(memory.read(0x0000), BusRead::Unmapped);
        assert_eq!(memory.read(0xC000), BusRead::Unmapped);

        memory.write_memory_control_port(0x40);
        assert_eq!(memory.read(0x0000), BusRead::Unmapped);
        assert_eq!(memory.read(0xC000), BusRead::Driven(0));
    }

    #[test]
    fn sega_mapper_rejects_roms_larger_than_the_documented_one_megabyte_window() {
        assert_eq!(
            Cartridge::new_sega(vec![0; 0x10_0001], [0, 1, 2], 0).err(),
            Some(CartridgeError::SegaRomExceedsSupportedWindow)
        );
    }

    #[test]
    fn bank_shift_revision_requires_a_512_kibibyte_image() {
        assert_eq!(
            Cartridge::new_sega_with_revision(
                vec![0; 0x40000],
                [0, 1, 2],
                0,
                SegaMapperRevision::BankShift512K,
            )
            .err(),
            Some(CartridgeError::BankShiftRevisionRequires512KiBImage)
        );
    }

    #[test]
    fn sega_mapper_keeps_the_first_kibibyte_fixed_and_maps_three_slots() {
        let mut rom = vec![0; 4 * 0x4000];
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes.fill(bank as u8);
        }
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let memory = enabled_memory(cartridge);

        assert_eq!(memory.read(0x0000), BusRead::Driven(0));
        assert_eq!(memory.read(0x03FF), BusRead::Driven(0));
        assert_eq!(memory.read(0x0400), BusRead::Driven(0));
        assert_eq!(memory.read(0x4000), BusRead::Driven(1));
        assert_eq!(memory.read(0x8000), BusRead::Driven(2));
        assert_eq!(memory.cartridge().mapper_kind(), MapperKind::Sega);
    }

    #[test]
    fn sega_mapper_register_writes_also_update_the_ram_mirror() {
        let mut rom = vec![0; 4 * 0x4000];
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes.fill(bank as u8);
        }
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());

        let outcome = memory.write(0xFFFD, 3);
        assert!(outcome.mapper_register_written);
        assert!(outcome.system_ram_written);
        assert_eq!(memory.cartridge().sega_bank(0), Some(3));
        assert_eq!(memory.read(0xFFFD), BusRead::Driven(3));
        assert_eq!(memory.read(0xDFFD), BusRead::Driven(3));
        assert_eq!(memory.read(0x0000), BusRead::Driven(0));
        assert_eq!(memory.read(0x0400), BusRead::Driven(3));
    }

    #[test]
    fn sega_mapper_bank_shift_is_applied_when_bank_register_is_written() {
        let rom = vec![0x5A; 32 * 0x4000];
        let cartridge =
            Cartridge::new_sega_with_revision(rom, [0, 1, 2], 0, SegaMapperRevision::BankShift512K)
                .unwrap();
        let mut memory = enabled_memory(cartridge);

        memory.write(0xFFFC, 0b01);
        memory.write(0xFFFD, 0x01);
        assert_eq!(memory.cartridge().sega_control(), Some(0b01));
        assert_eq!(memory.read(0xFFFC), BusRead::Driven(0b01));
        assert_eq!(
            memory.cartridge().sega_revision(),
            Some(SegaMapperRevision::BankShift512K)
        );
        assert_eq!(memory.cartridge().sega_bank(0), Some(0x19));
    }

    #[test]
    fn standard_sega_mapper_does_not_assume_the_optional_bank_shift_feature() {
        let rom = vec![0x5A; 32 * 0x4000];
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());

        memory.write(0xFFFC, 0b01);
        memory.write(0xFFFD, 0x01);
        assert_eq!(memory.cartridge().sega_bank(0), Some(0x01));
    }

    #[test]
    fn power_of_two_rom_size_mirrors_out_of_range_bank_numbers() {
        let mut rom = vec![0; 4 * 0x4000];
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes.fill(bank as u8);
        }
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());

        memory.write(0xFFFD, 4);
        assert_eq!(memory.cartridge().sega_bank(0), Some(4));
        assert_eq!(memory.read(0x0400), BusRead::Driven(0));
    }

    #[test]
    fn non_power_of_two_rom_size_does_not_mirror_unavailable_banks() {
        let mut rom = vec![0; 3 * 0x4000];
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes.fill(bank as u8);
        }
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());

        memory.write(0xFFFD, 3);
        assert_eq!(memory.read(0x0400), BusRead::Unmapped);
    }

    #[test]
    fn selecting_unimplemented_cartridge_ram_unmaps_slot_two_instead_of_returning_rom() {
        let rom = vec![0x77; 4 * 0x4000];
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());
        memory.write(0xFFFC, 0x08);
        assert_eq!(memory.read(0x8000), BusRead::Unmapped);
    }

    #[test]
    fn mapper_register_remains_active_when_system_ram_is_disabled() {
        let mut rom = vec![0; 4 * 0x4000];
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes.fill(bank as u8);
        }
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());
        memory.write_memory_control_port(0x10);

        let outcome = memory.write(0xFFFD, 3);
        assert!(outcome.mapper_register_written);
        assert!(!outcome.system_ram_written);
        assert_eq!(memory.read(0x0400), BusRead::Driven(3));
        assert_eq!(memory.read(0xFFFD), BusRead::Unmapped);
    }

    #[test]
    fn mapper_register_write_is_ignored_when_cartridge_slot_is_disabled() {
        let rom = vec![0x11; 4 * 0x4000];
        let mut memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());
        memory.write_memory_control_port(0x40);
        let outcome = memory.write(0xFFFD, 3);
        assert!(!outcome.mapper_register_written);
        assert!(outcome.system_ram_written);
        assert_eq!(memory.cartridge().sega_bank(0), Some(0));
    }
}
