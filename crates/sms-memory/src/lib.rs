#![forbid(unsafe_code)]

//! Sega Master System memory and Sega cartridge mapping primitives.
//!
//! This crate deliberately owns no clock, CPU execution, VDP, PSG, or I/O
//! dispatcher. The separate CartridgeImage API performs explicit pre-session
//! file loading; the address-space read/write path never accesses storage.
//! Selected empty external slots return OpenBus; unresolved mapping behavior stays Unmapped.

mod cartridge_image;
pub use cartridge_image::{CartridgeImage, CartridgeImageError, CartridgeImageLoadError};

mod mapper_detection;
pub use mapper_detection::{
    SmsMapperDetection, SmsMapperDetectionBasis, SmsSoftwareMapper, detect_sms_mapper,
};

mod snapshot;
pub use snapshot::{SMS_MEMORY_SNAPSHOT_VERSION, SmsMemorySnapshot, SmsMemorySnapshotError};

mod no_intro_dat;
pub use no_intro_dat::{
    DatGameEntry, DatIdentifyError, DatParseError, DatRomEntry, NoIntroDat, SMS_DAT_VERSION,
};

mod rom_header;
pub use rom_header::{
    SMS_HEADER_MAGIC, SMS_HEADER_OFFSETS, SmsHeaderRegion, SmsHeaderRomSize, SmsRomHeader,
};

use core::fmt;
use std::path::Path;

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
    /// Standard or extended Sega mapper with three 16 KiB ROM slots.
    Sega,
    /// Codemasters mapper ($0000/$4000/$8000 slots, no fixed 1 KiB, optional 8 KiB RAM).
    Codemasters,
    /// Korean mapper (fixed slots 0-1, switchable slot 2 via $A000).
    Korean,
    /// MSX / Zemina 8 KiB mapper ($0000-$0003 controlling $4000-$BFFF in 8 KiB banks).
    Msx,
    /// Nemesis (MSX 8 KiB variant with $0000-$1FFF initially mapped to the last 8 KiB bank).
    Nemesis,
    /// Janggun 8 KiB mapper ($4000/$6000/$8000/$A000 + $FFFE/$FFFF with optional bit-reversal).
    Janggun,
    /// 4 PAK All Action mapper ($3FFE/$7FFF/$BFFF controlling 3x 16 KiB slots).
    FourPak,
    /// Korean 2000-XOR-1F multi-cart mapper ($2000 selecting 4x 8 KiB banks via value ^ 0x1F).
    Korean2000Xor1F,
    /// Korean HiCom 32 KiB multi-cart mapper ($FFFF selecting 32 KiB game slot).
    KoreanHiCom,
}

/// Errors detected while constructing a cartridge image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CartridgeError {
    EmptyRom,
    LinearRomExceedsCartridgeWindow,
    SegaRomExceedsSupportedWindow,
    BankShiftRevisionRequires512KiBImage,
    InvalidSramSize { size: usize, expected: usize },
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
    /// Standard Sega mapper without the optional bank-shift feature (up to 1 MiB).
    Standard,
    /// Extended Sega mapper supporting up to 4 MiB (256 × 16 KiB banks).
    Extended,
    /// Revision documented with the 512 KiB mapper bank-shift feature.
    BankShift512K,
}

/// Explicit cartridge SRAM capacity supplied by cartridge metadata.
/// This is a software compatibility choice, not a physical mapper identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CartridgeSramSize {
    KiB8,
    KiB16,
    KiB32,
}

impl CartridgeSramSize {
    pub const fn bytes(self) -> usize {
        match self {
            Self::KiB8 => 0x2000,
            Self::KiB16 => 0x4000,
            Self::KiB32 => 0x8000,
        }
    }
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
            SegaMapperRevision::Standard | SegaMapperRevision::Extended => 0,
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
        // Power-of-two ROMs leave unused address lines unconnected. Mirror
        // the complete physical image inside each 16 KiB slot, including
        // 8 KiB cartridges; bank selection alone does not model this alias.
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset
        };
        rom.get(physical_offset).copied()
    }
}

/// Immutable ROM plus an explicitly selected mapping model.
///
/// Mapper reset values are caller-supplied. This is intentional: SMS Power
/// documents reset differences between mapper revisions, so this type does
/// not claim one universal physical power-on bank configuration.
pub struct Cartridge {
    rom: Box<[u8]>,
    rom_sha256: [u8; 32],
    rom_sha1: [u8; 20],
    rom_crc32: u32,
    mapper: CartridgeMapper,
    cartridge_sram_size: Option<CartridgeSramSize>,
    cartridge_sram: Option<Box<[u8]>>,
}

impl fmt::Debug for Cartridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cartridge")
            .field("rom_len", &self.rom.len())
            .field("rom_sha256", &self.rom_sha256_hex())
            .field("rom_sha1", &self.rom_sha1_hex())
            .field("rom_crc32", &format_args!("{:08x}", self.rom_crc32))
            .field("mapper", &self.mapper)
            .finish()
    }
}

#[derive(Debug)]
pub enum CartridgeFileError {
    Load(CartridgeImageLoadError),
    Mapping(CartridgeError),
}
impl fmt::Display for CartridgeFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Load(error) => write!(f, "{error}"),
            Self::Mapping(error) => write!(f, "cartridge mapping rejected: {error}"),
        }
    }
}
impl std::error::Error for CartridgeFileError {}

#[derive(Debug)]
struct CodemastersMapper {
    banks: [u8; 3],
    ram_enabled: bool,
    ram: Box<[u8; 0x2000]>,
}

impl CodemastersMapper {
    fn new() -> Self {
        Self {
            banks: [0, 1, 0],
            ram_enabled: false,
            ram: Box::new([0; 0x2000]),
        }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        if self.ram_enabled && (0xA000..=0xBFFF).contains(&address) {
            return Some(self.ram[usize::from(address - 0xA000)]);
        }
        let (slot, bank_offset) = match address {
            0x0000..=0x3FFF => (0, usize::from(address)),
            0x4000..=0x7FFF => (1, usize::from(address - 0x4000)),
            0x8000..=0xBFFF => (2, usize::from(address - 0x8000)),
            _ => return None,
        };
        let bank_count = rom.len().div_ceil(ROM_BANK_BYTES);
        if bank_count == 0 {
            return None;
        }
        let requested_bank = usize::from(self.banks[slot]);
        let bank = if bank_count.is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else {
            requested_bank % bank_count
        };
        let offset = bank.checked_mul(ROM_BANK_BYTES)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset).copied()
    }

    fn write(&mut self, address: u16, value: u8) -> bool {
        if self.ram_enabled && (0xA000..=0xBFFF).contains(&address) {
            self.ram[usize::from(address - 0xA000)] = value;
            return true;
        }
        match address {
            0x0000..=0x3FFF => {
                self.banks[0] = value;
                true
            }
            0x4000..=0x7FFF => {
                self.ram_enabled = value & 0x80 != 0;
                self.banks[1] = value & 0x7F;
                true
            }
            0x8000..=0xBFFF => {
                self.banks[2] = value;
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug)]
struct KoreanMapper {
    slot2_bank: u8,
}

impl KoreanMapper {
    const fn new() -> Self {
        Self { slot2_bank: 2 }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        let (bank, bank_offset) = match address {
            0x0000..=0x3FFF => (0usize, usize::from(address)),
            0x4000..=0x7FFF => (1usize, usize::from(address - 0x4000)),
            0x8000..=0xBFFF => (usize::from(self.slot2_bank), usize::from(address - 0x8000)),
            _ => return None,
        };
        let bank_count = rom.len().div_ceil(ROM_BANK_BYTES);
        if bank_count == 0 {
            return None;
        }
        let bank = if bank_count.is_power_of_two() {
            bank & (bank_count - 1)
        } else {
            bank % bank_count
        };
        let offset = bank.checked_mul(ROM_BANK_BYTES)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset).copied()
    }

    fn write(&mut self, address: u16, value: u8) -> bool {
        if address == 0xA000 {
            self.slot2_bank = value;
            true
        } else {
            false
        }
    }
}

#[derive(Debug)]
struct MsxMapper {
    banks: [u8; 4],
    nemesis: bool,
}

impl MsxMapper {
    const fn new(nemesis: bool) -> Self {
        Self {
            banks: [0, 1, 2, 3],
            nemesis,
        }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        const BANK_8K: usize = 0x2000;
        let bank_count = rom.len().div_ceil(BANK_8K);
        if bank_count == 0 {
            return None;
        }
        let (requested_bank, bank_offset) = match address {
            0x0000..=0x1FFF => {
                let bank0 = if self.nemesis {
                    bank_count.saturating_sub(1)
                } else {
                    0
                };
                (bank0, usize::from(address))
            }
            0x2000..=0x3FFF => (1, usize::from(address - 0x2000)),
            0x4000..=0x5FFF => (usize::from(self.banks[2]), usize::from(address - 0x4000)),
            0x6000..=0x7FFF => (usize::from(self.banks[3]), usize::from(address - 0x6000)),
            0x8000..=0x9FFF => (usize::from(self.banks[0]), usize::from(address - 0x8000)),
            0xA000..=0xBFFF => (usize::from(self.banks[1]), usize::from(address - 0xA000)),
            _ => return None,
        };
        let bank = if bank_count.is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else {
            requested_bank % bank_count
        };
        let offset = bank.checked_mul(BANK_8K)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset).copied()
    }

    fn write(&mut self, address: u16, value: u8) -> bool {
        match address {
            0x0000..=0x0003 => {
                self.banks[usize::from(address)] = value;
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug)]
struct JanggunMapper {
    banks: [u8; 4],
    reverse_flags: [bool; 4],
}

impl JanggunMapper {
    const fn new() -> Self {
        Self {
            banks: [2, 3, 4, 5],
            reverse_flags: [false; 4],
        }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        const BANK_8K: usize = 0x2000;
        let bank_count = rom.len().div_ceil(BANK_8K);
        if bank_count == 0 {
            return None;
        }
        let (requested_bank, bank_offset, reverse) = match address {
            0x0000..=0x1FFF => (0usize, usize::from(address), false),
            0x2000..=0x3FFF => (1usize, usize::from(address - 0x2000), false),
            0x4000..=0x5FFF => (
                usize::from(self.banks[0]),
                usize::from(address - 0x4000),
                self.reverse_flags[0],
            ),
            0x6000..=0x7FFF => (
                usize::from(self.banks[1]),
                usize::from(address - 0x6000),
                self.reverse_flags[1],
            ),
            0x8000..=0x9FFF => (
                usize::from(self.banks[2]),
                usize::from(address - 0x8000),
                self.reverse_flags[2],
            ),
            0xA000..=0xBFFF => (
                usize::from(self.banks[3]),
                usize::from(address - 0xA000),
                self.reverse_flags[3],
            ),
            _ => return None,
        };
        let bank = if bank_count.is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else {
            requested_bank % bank_count
        };
        let offset = bank.checked_mul(BANK_8K)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset)
            .copied()
            .map(|b| if reverse { b.reverse_bits() } else { b })
    }

    fn write_window(&mut self, address: u16, value: u8) -> bool {
        match address {
            0x4000 => {
                self.banks[0] = value & 0x3F;
                true
            }
            0x6000 => {
                self.banks[1] = value & 0x3F;
                true
            }
            0x8000 => {
                self.banks[2] = value & 0x3F;
                true
            }
            0xA000 => {
                self.banks[3] = value & 0x3F;
                true
            }
            _ => false,
        }
    }

    fn write_register(&mut self, address: u16, value: u8) -> bool {
        match address {
            0xFFFE => {
                let b = (value & 0x3F).wrapping_shl(1);
                self.banks[0] = b;
                self.banks[1] = b.wrapping_add(1);
                let rev = value & 0x40 != 0;
                self.reverse_flags[0] = rev;
                self.reverse_flags[1] = rev;
                true
            }
            0xFFFF => {
                let b = (value & 0x3F).wrapping_shl(1);
                self.banks[2] = b;
                self.banks[3] = b.wrapping_add(1);
                let rev = value & 0x40 != 0;
                self.reverse_flags[2] = rev;
                self.reverse_flags[3] = rev;
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug)]
struct FourPakMapper {
    banks: [u8; 3],
}

impl FourPakMapper {
    const fn new() -> Self {
        Self { banks: [0, 1, 2] }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        let (slot, bank_offset) = match address {
            0x0000..=0x3FFF => (0, usize::from(address)),
            0x4000..=0x7FFF => (1, usize::from(address - 0x4000)),
            0x8000..=0xBFFF => (2, usize::from(address - 0x8000)),
            _ => return None,
        };
        let bank_count = rom.len().div_ceil(ROM_BANK_BYTES);
        if bank_count == 0 {
            return None;
        }
        let requested_bank = usize::from(self.banks[slot]);
        let bank = if bank_count.is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else {
            requested_bank % bank_count
        };
        let offset = bank.checked_mul(ROM_BANK_BYTES)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset).copied()
    }

    fn write(&mut self, address: u16, value: u8) -> bool {
        match address {
            0x3FFE => {
                self.banks[0] = value;
                true
            }
            0x7FFF => {
                self.banks[1] = value;
                true
            }
            0xBFFF => {
                self.banks[2] = (self.banks[0] & 0x30).wrapping_add(value);
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug)]
struct Korean2000Xor1FMapper {
    banks: [u8; 4],
}

impl Korean2000Xor1FMapper {
    const fn new() -> Self {
        Self {
            banks: [0, 1, 2, 3],
        }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        const BANK_8K: usize = 0x2000;
        let bank_count = rom.len().div_ceil(BANK_8K);
        if bank_count == 0 {
            return None;
        }
        let (requested_bank, bank_offset) = match address {
            0x0000..=0x1FFF => (0usize, usize::from(address)),
            0x2000..=0x3FFF => (1usize, usize::from(address - 0x2000)),
            0x4000..=0x5FFF => (usize::from(self.banks[0]), usize::from(address - 0x4000)),
            0x6000..=0x7FFF => (usize::from(self.banks[1]), usize::from(address - 0x6000)),
            0x8000..=0x9FFF => (usize::from(self.banks[2]), usize::from(address - 0x8000)),
            0xA000..=0xBFFF => (usize::from(self.banks[3]), usize::from(address - 0xA000)),
            _ => return None,
        };
        let bank = if bank_count.is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else {
            requested_bank % bank_count
        };
        let offset = bank.checked_mul(BANK_8K)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset).copied()
    }

    fn write(&mut self, address: u16, value: u8) -> bool {
        if (0x2000..=0x2FFF).contains(&address) {
            let base = value ^ 0x1F;
            self.banks = [
                base,
                base.wrapping_add(1),
                base.wrapping_add(2),
                base.wrapping_add(3),
            ];
            true
        } else {
            false
        }
    }
}

#[derive(Debug)]
struct KoreanHiComMapper {
    game_bank: u8,
}

impl KoreanHiComMapper {
    const fn new() -> Self {
        Self { game_bank: 0 }
    }

    fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        let bank_count = rom.len().div_ceil(ROM_BANK_BYTES);
        if bank_count == 0 {
            return None;
        }
        let base = usize::from(self.game_bank).wrapping_mul(2);
        let (requested_bank, bank_offset) = match address {
            0x0000..=0x3FFF => (base, usize::from(address)),
            0x4000..=0x7FFF => (base.wrapping_add(1), usize::from(address - 0x4000)),
            0x8000..=0xBFFF => (base.wrapping_add(1), usize::from(address - 0x8000)),
            _ => return None,
        };
        let bank = if bank_count.is_power_of_two() {
            requested_bank & (bank_count - 1)
        } else {
            requested_bank % bank_count
        };
        let offset = bank.checked_mul(ROM_BANK_BYTES)?.checked_add(bank_offset)?;
        let physical_offset = if rom.len().is_power_of_two() {
            offset & (rom.len() - 1)
        } else {
            offset % rom.len()
        };
        rom.get(physical_offset).copied()
    }

    fn write_register(&mut self, address: u16, value: u8) -> bool {
        if address == 0xFFFF {
            self.game_bank = value;
            true
        } else {
            false
        }
    }
}

#[derive(Debug)]
enum CartridgeMapper {
    Linear,
    Sega(SegaMapper),
    Codemasters(CodemastersMapper),
    Korean(KoreanMapper),
    Msx(MsxMapper),
    Janggun(JanggunMapper),
    FourPak(FourPakMapper),
    Korean2000Xor1F(Korean2000Xor1FMapper),
    KoreanHiCom(KoreanHiComMapper),
}

impl Cartridge {
    /// Construct a linear cartridge from bytes already loaded into host memory.
    pub fn new_linear(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_linear_image(image)
    }

    /// Construct a linear cartridge from an immutable, SHA-256 identified image.
    pub fn new_linear_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0xC000 {
            return Err(CartridgeError::LinearRomExceedsCartridgeWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Linear,
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Explicit host-side file load. Call before creating/running the machine.
    pub fn new_linear_from_file(path: impl AsRef<Path>) -> Result<Self, CartridgeFileError> {
        let image = CartridgeImage::read_file(path).map_err(CartridgeFileError::Load)?;
        Self::new_linear_image(image).map_err(CartridgeFileError::Mapping)
    }

    /// Construct a standard Sega-mapper cartridge with explicit initial state.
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
    pub fn new_sega_with_revision(
        rom: Vec<u8>,
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    ) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_sega_image(image, initial_banks, initial_control, revision)
    }

    /// Construct a mapper-backed cartridge from immutable identified media.
    pub fn new_sega_image(
        image: CartridgeImage,
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    ) -> Result<Self, CartridgeError> {
        let length = image.as_bytes().len();
        let max_len = match revision {
            SegaMapperRevision::Extended => 0x40_0000,
            SegaMapperRevision::Standard | SegaMapperRevision::BankShift512K => 0x10_0000,
        };
        if length > max_len {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        if revision == SegaMapperRevision::BankShift512K && length != 0x08_0000 {
            return Err(CartridgeError::BankShiftRevisionRequires512KiBImage);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Sega(SegaMapper::new(
                initial_banks,
                initial_control,
                revision,
            )),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Codemasters-mapper cartridge from an immutable image.
    pub fn new_codemasters_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Codemasters(CodemastersMapper::new()),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Codemasters-mapper cartridge from bytes.
    pub fn new_codemasters(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_codemasters_image(image)
    }

    /// Construct a Korean-mapper cartridge ($A000 slot 2 latch) from an immutable image.
    pub fn new_korean_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Korean(KoreanMapper::new()),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Korean-mapper cartridge from bytes.
    pub fn new_korean(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_korean_image(image)
    }

    /// Construct an MSX / Zemina 8 KiB mapper cartridge from an immutable image.
    pub fn new_msx_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Msx(MsxMapper::new(false)),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct an MSX / Zemina 8 KiB mapper cartridge from bytes.
    pub fn new_msx(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_msx_image(image)
    }

    /// Construct a Nemesis (MSX 8 KiB variant) cartridge from an immutable image.
    pub fn new_nemesis_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Msx(MsxMapper::new(true)),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Nemesis (MSX 8 KiB variant) cartridge from bytes.
    pub fn new_nemesis(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_nemesis_image(image)
    }

    /// Construct a Janggun 8 KiB mapper cartridge from an immutable image.
    pub fn new_janggun_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Janggun(JanggunMapper::new()),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Janggun 8 KiB mapper cartridge from bytes.
    pub fn new_janggun(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_janggun_image(image)
    }

    /// Construct a 4 PAK All Action mapper cartridge from an immutable image.
    pub fn new_fourpak_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::FourPak(FourPakMapper::new()),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a 4 PAK All Action mapper cartridge from bytes.
    pub fn new_fourpak(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_fourpak_image(image)
    }

    /// Construct a Korean 2000-XOR-1F multi-cart mapper cartridge from an immutable image.
    pub fn new_korean_2000_xor_1f_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::Korean2000Xor1F(Korean2000Xor1FMapper::new()),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Korean HiCom 32 KiB multi-cart mapper cartridge from an immutable image.
    pub fn new_korean_hicom_image(image: CartridgeImage) -> Result<Self, CartridgeError> {
        if image.as_bytes().len() > 0x40_0000 {
            return Err(CartridgeError::SegaRomExceedsSupportedWindow);
        }
        let (rom, rom_sha256, rom_sha1, rom_crc32) = image.into_parts();
        Ok(Self {
            rom,
            rom_sha256,
            rom_sha1,
            rom_crc32,
            mapper: CartridgeMapper::KoreanHiCom(KoreanHiComMapper::new()),
            cartridge_sram_size: None,
            cartridge_sram: None,
        })
    }

    /// Construct a Sega mapper cartridge with explicitly declared SRAM.
    /// Capacity is never inferred from ROM size, title or mapper family.
    pub fn new_sega_image_with_sram(
        image: CartridgeImage,
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
        sram_size: CartridgeSramSize,
    ) -> Result<Self, CartridgeError> {
        let mut cartridge = Self::new_sega_image(image, initial_banks, initial_control, revision)?;
        cartridge.cartridge_sram_size = Some(sram_size);
        cartridge.cartridge_sram = Some(vec![0; sram_size.bytes()].into_boxed_slice());
        Ok(cartridge)
    }

    /// Convenience constructor for a standard Sega mapper with explicit SRAM.
    pub fn new_sega_with_sram(
        rom: Vec<u8>,
        initial_banks: [u8; 3],
        initial_control: u8,
        sram_size: CartridgeSramSize,
    ) -> Result<Self, CartridgeError> {
        let image = CartridgeImage::from_bytes(rom).map_err(|_| CartridgeError::EmptyRom)?;
        Self::new_sega_image_with_sram(
            image,
            initial_banks,
            initial_control,
            SegaMapperRevision::Standard,
            sram_size,
        )
    }

    /// Explicit host-side file load with caller-supplied mapper identity/state.
    pub fn new_sega_from_file(
        path: impl AsRef<Path>,
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    ) -> Result<Self, CartridgeFileError> {
        let image = CartridgeImage::read_file(path).map_err(CartridgeFileError::Load)?;
        Self::new_sega_image(image, initial_banks, initial_control, revision)
            .map_err(CartridgeFileError::Mapping)
    }

    pub fn mapper_kind(&self) -> MapperKind {
        match &self.mapper {
            CartridgeMapper::Linear => MapperKind::Linear,
            CartridgeMapper::Sega(_) => MapperKind::Sega,
            CartridgeMapper::Codemasters(_) => MapperKind::Codemasters,
            CartridgeMapper::Korean(_) => MapperKind::Korean,
            CartridgeMapper::Msx(m) if m.nemesis => MapperKind::Nemesis,
            CartridgeMapper::Msx(_) => MapperKind::Msx,
            CartridgeMapper::Janggun(_) => MapperKind::Janggun,
            CartridgeMapper::FourPak(_) => MapperKind::FourPak,
            CartridgeMapper::Korean2000Xor1F(_) => MapperKind::Korean2000Xor1F,
            CartridgeMapper::KoreanHiCom(_) => MapperKind::KoreanHiCom,
        }
    }

    pub fn rom_len(&self) -> usize {
        self.rom.len()
    }

    /// Return the immutable image identity used when this cartridge was loaded.
    pub const fn rom_sha256(&self) -> &[u8; 32] {
        &self.rom_sha256
    }

    /// Return the No-Intro SHA-1 interoperability fingerprint.
    pub const fn rom_sha1(&self) -> &[u8; 20] {
        &self.rom_sha1
    }

    pub fn rom_sha1_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(40);
        for byte in self.rom_sha1 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }

    pub const fn rom_crc32(&self) -> u32 {
        self.rom_crc32
    }

    /// Return the ROM identity as lowercase hexadecimal.
    pub fn rom_sha256_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);
        for byte in self.rom_sha256 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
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
            CartridgeMapper::Linear
            | CartridgeMapper::Codemasters(_)
            | CartridgeMapper::Korean(_)
            | CartridgeMapper::Msx(_)
            | CartridgeMapper::Janggun(_)
            | CartridgeMapper::FourPak(_)
            | CartridgeMapper::Korean2000Xor1F(_)
            | CartridgeMapper::KoreanHiCom(_) => None,
        }
    }

    pub fn sega_revision(&self) -> Option<SegaMapperRevision> {
        match &self.mapper {
            CartridgeMapper::Sega(mapper) => Some(mapper.revision),
            CartridgeMapper::Linear
            | CartridgeMapper::Codemasters(_)
            | CartridgeMapper::Korean(_)
            | CartridgeMapper::Msx(_)
            | CartridgeMapper::Janggun(_)
            | CartridgeMapper::FourPak(_)
            | CartridgeMapper::Korean2000Xor1F(_)
            | CartridgeMapper::KoreanHiCom(_) => None,
        }
    }

    pub const fn cartridge_sram_size(&self) -> Option<CartridgeSramSize> {
        self.cartridge_sram_size
    }

    pub fn cartridge_sram(&self) -> Option<&[u8]> {
        self.cartridge_sram.as_deref()
    }

    /// Load battery-backed contents for the explicitly configured capacity.
    pub fn load_cartridge_sram(&mut self, contents: &[u8]) -> Result<(), CartridgeError> {
        let Some(sram) = self.cartridge_sram.as_mut() else {
            return Err(CartridgeError::InvalidSramSize {
                size: contents.len(),
                expected: 0,
            });
        };
        if contents.len() != sram.len() {
            return Err(CartridgeError::InvalidSramSize {
                size: contents.len(),
                expected: sram.len(),
            });
        }
        sram.copy_from_slice(contents);
        Ok(())
    }

    fn read_external_sram(&self, address: u16) -> Option<u8> {
        if address < SYSTEM_RAM_START {
            return None;
        }
        let CartridgeMapper::Sega(mapper) = &self.mapper else {
            return None;
        };
        if mapper.control & 0x10 == 0 {
            return None;
        }
        let sram = self.cartridge_sram.as_deref()?;
        let index = usize::from(address - SYSTEM_RAM_START) % sram.len();
        sram.get(index).copied()
    }

    fn write_slot_two_sram(&mut self, address: u16, value: u8) -> Option<(usize, u8)> {
        if !(0x8000..=0xBFFF).contains(&address) {
            return None;
        }
        let CartridgeMapper::Sega(mapper) = &self.mapper else {
            return None;
        };
        if mapper.control & 0x08 == 0 {
            return None;
        }
        let bank_offset = usize::from((mapper.control >> 2) & 1) * ROM_BANK_BYTES;
        let offset = usize::from(address - 0x8000);
        let sram = self.cartridge_sram.as_mut()?;
        let index = (bank_offset + offset) % sram.len();
        let previous = sram[index];
        sram[index] = value;
        Some((index, previous))
    }

    fn write_external_sram(&mut self, address: u16, value: u8) -> Option<(usize, u8)> {
        if address < SYSTEM_RAM_START {
            return None;
        }
        let CartridgeMapper::Sega(mapper) = &self.mapper else {
            return None;
        };
        if mapper.control & 0x10 == 0 {
            return None;
        }
        let sram = self.cartridge_sram.as_mut()?;
        let index = usize::from(address - SYSTEM_RAM_START) % sram.len();
        let previous = sram[index];
        sram[index] = value;
        Some((index, previous))
    }

    fn read(&self, address: u16) -> Option<u8> {
        match &self.mapper {
            CartridgeMapper::Linear => self.rom.get(usize::from(address)).copied(),
            CartridgeMapper::Sega(mapper)
                if (0x8000..=0xBFFF).contains(&address) && mapper.control & 0x08 != 0 =>
            {
                let sram = self.cartridge_sram.as_deref()?;
                let bank_offset = usize::from((mapper.control >> 2) & 1) * ROM_BANK_BYTES;
                let offset = usize::from(address - 0x8000);
                sram.get((bank_offset + offset) % sram.len()).copied()
            }
            CartridgeMapper::Sega(mapper) => mapper.read_rom(&self.rom, address),
            CartridgeMapper::Codemasters(mapper) => mapper.read(&self.rom, address),
            CartridgeMapper::Korean(mapper) => mapper.read(&self.rom, address),
            CartridgeMapper::Msx(mapper) => mapper.read(&self.rom, address),
            CartridgeMapper::Janggun(mapper) => mapper.read(&self.rom, address),
            CartridgeMapper::FourPak(mapper) => mapper.read(&self.rom, address),
            CartridgeMapper::Korean2000Xor1F(mapper) => mapper.read(&self.rom, address),
            CartridgeMapper::KoreanHiCom(mapper) => mapper.read(&self.rom, address),
        }
    }

    fn write_cartridge_window(&mut self, address: u16, value: u8) -> bool {
        match &mut self.mapper {
            CartridgeMapper::Codemasters(mapper) => mapper.write(address, value),
            CartridgeMapper::Korean(mapper) => mapper.write(address, value),
            CartridgeMapper::Msx(mapper) => mapper.write(address, value),
            CartridgeMapper::Janggun(mapper) => mapper.write_window(address, value),
            CartridgeMapper::FourPak(mapper) => mapper.write(address, value),
            CartridgeMapper::Korean2000Xor1F(mapper) => mapper.write(address, value),
            CartridgeMapper::Linear
            | CartridgeMapper::Sega(_)
            | CartridgeMapper::KoreanHiCom(_) => false,
        }
    }

    fn write_mapper_register(&mut self, address: u16, value: u8) -> bool {
        match &mut self.mapper {
            CartridgeMapper::Sega(mapper) => mapper.write_register(address, value),
            CartridgeMapper::Janggun(mapper) => mapper.write_register(address, value),
            CartridgeMapper::KoreanHiCom(mapper) => mapper.write_register(address, value),
            CartridgeMapper::Linear
            | CartridgeMapper::Codemasters(_)
            | CartridgeMapper::Korean(_)
            | CartridgeMapper::Msx(_)
            | CartridgeMapper::FourPak(_)
            | CartridgeMapper::Korean2000Xor1F(_) => false,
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

    pub const fn expansion_enabled(self) -> bool {
        self.0 & 0x80 == 0
    }

    pub const fn cartridge_enabled(self) -> bool {
        self.0 & 0x40 == 0
    }

    pub const fn card_enabled(self) -> bool {
        self.0 & 0x20 == 0
    }

    pub const fn system_ram_enabled(self) -> bool {
        self.0 & 0x10 == 0
    }

    pub const fn bios_enabled(self) -> bool {
        self.0 & 0x08 == 0
    }

    pub const fn io_enabled(self) -> bool {
        self.0 & 0x04 == 0
    }

    pub const fn firmware_enabled(self) -> bool {
        self.bios_enabled()
    }

    /// SMS1 software-compatibility slot selection (active-low enables).
    pub const fn cartridge_slot_selected(self) -> bool {
        !self.card_enabled() && self.cartridge_enabled()
    }

    pub const fn bios_slot_selected(self) -> bool {
        self.bios_enabled() && (self.0 & 0xE0 == 0xE0)
    }
}

/// Result of a memory read, distinguishing driven data, electrical open bus,
/// and an unresolved address mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusRead {
    Driven(u8),
    /// A selected but empty/unimplemented external slot does not drive the data bus.
    OpenBus,
    /// The access is outside the admitted mapping and must remain fail-closed.
    Unmapped,
}

impl BusRead {
    pub const fn driven(self) -> Option<u8> {
        match self {
            Self::Driven(value) => Some(value),
            Self::OpenBus | Self::Unmapped => None,
        }
    }
}

/// Side effects applied by a memory write.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WriteOutcome {
    pub system_ram_written: bool,
    pub mapper_register_written: bool,
    pub cartridge_sram_written: bool,
    pub external_ram_written: bool,
}

/// Opaque preflight authorization for one exact software-modeled Sega
/// Standard mapper register write. It is bound to cartridge content, selected
/// slot, mapper state and a monotonic memory-local generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegaMapperWriteAuthorization {
    address: u16,
    value: u8,
    rom_sha256: [u8; 32],
    memory_control: u8,
    expected_banks: [u8; 3],
    expected_control: u8,
    sram_size: Option<CartridgeSramSize>,
    generation: u64,
}

impl SegaMapperWriteAuthorization {
    pub const fn address(self) -> u16 {
        self.address
    }
    pub const fn value(self) -> u8 {
        self.value
    }
    pub const fn generation(self) -> u64 {
        self.generation
    }
}

/// One software transaction receipt for a mapper latch and optional RAM mirror.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegaMapperWriteReceipt {
    address: u16,
    value: u8,
    previous_banks: [u8; 3],
    next_banks: [u8; 3],
    previous_control: u8,
    next_control: u8,
    system_ram_mirror_written: bool,
    cartridge_sram_index: Option<usize>,
    previous_cartridge_sram_value: Option<u8>,
    generation_before: u64,
    generation_after: u64,
}

impl SegaMapperWriteReceipt {
    pub const fn address(self) -> u16 {
        self.address
    }
    pub const fn value(self) -> u8 {
        self.value
    }
    pub const fn previous_banks(self) -> [u8; 3] {
        self.previous_banks
    }
    pub const fn next_banks(self) -> [u8; 3] {
        self.next_banks
    }
    pub const fn previous_control(self) -> u8 {
        self.previous_control
    }
    pub const fn next_control(self) -> u8 {
        self.next_control
    }
    pub const fn system_ram_mirror_written(self) -> bool {
        self.system_ram_mirror_written
    }
    pub const fn cartridge_sram_index(self) -> Option<usize> {
        self.cartridge_sram_index
    }
    pub const fn previous_cartridge_sram_value(self) -> Option<u8> {
        self.previous_cartridge_sram_value
    }
    pub const fn generation_before(self) -> u64 {
        self.generation_before
    }
    pub const fn generation_after(self) -> u64 {
        self.generation_after
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegaMapperWriteError {
    UnsupportedAddress,
    CartridgeSlotNotSelected,
    MissingCartridge,
    UnsupportedMapper,
    UnsupportedRevision,
    UnsupportedControlState,
    UnsupportedControlValue,
    SramNotConfigured,
    SramNotSelected,
    GenerationExhausted,
    StaleAuthorization,
    MapperEffectNotApplied,
}

/// Maximum image size accepted by the explicitly selected Sega internal mapper.
pub const SMS_BIOS_WINDOW_BYTES: usize = 0x10_0000;
pub const BIOS_POWER_ON_CONTROL: u8 = 0xE0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotArbitration {
    Sms1Priority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiosMappingKind {
    Linear8KiB,
    SegaInternal {
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    },
}

#[derive(Debug)]
enum BiosMapper {
    Linear8KiB,
    Sega(SegaMapper),
}

/// Complete firmware image and its independent internal mapper state.
/// The image is never split into a synthetic cartridge.
pub struct BiosRom {
    rom: Box<[u8]>,
    mapper: BiosMapper,
}

impl fmt::Debug for BiosRom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BiosRom")
            .field("rom_len", &self.rom.len())
            .field("mapper", &self.mapper)
            .finish()
    }
}

impl BiosRom {
    pub fn new(
        bytes: impl Into<Box<[u8]>>,
        mapping: BiosMappingKind,
    ) -> Result<Self, CartridgeError> {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return Err(CartridgeError::EmptyRom);
        }
        let mapper = match mapping {
            BiosMappingKind::Linear8KiB => {
                if bytes.len() != 0x2000 {
                    return Err(CartridgeError::LinearRomExceedsCartridgeWindow);
                }
                BiosMapper::Linear8KiB
            }
            BiosMappingKind::SegaInternal {
                initial_banks,
                initial_control,
                revision,
            } => {
                if bytes.len() > SMS_BIOS_WINDOW_BYTES {
                    return Err(CartridgeError::SegaRomExceedsSupportedWindow);
                }
                if revision == SegaMapperRevision::BankShift512K && bytes.len() != 0x08_0000 {
                    return Err(CartridgeError::BankShiftRevisionRequires512KiBImage);
                }
                if !bytes.len().is_multiple_of(ROM_BANK_BYTES) {
                    return Err(CartridgeError::SegaRomExceedsSupportedWindow);
                }
                BiosMapper::Sega(SegaMapper::new(initial_banks, initial_control, revision))
            }
        };
        Ok(Self { rom: bytes, mapper })
    }

    fn read(&self, address: u16) -> Option<u8> {
        match &self.mapper {
            BiosMapper::Linear8KiB => self.rom.get(usize::from(address & 0x1FFF)).copied(),
            BiosMapper::Sega(mapper) => mapper.read_rom(&self.rom, address),
        }
    }

    fn write_mapper_register(&mut self, address: u16, value: u8) -> bool {
        match &mut self.mapper {
            BiosMapper::Linear8KiB => false,
            BiosMapper::Sega(mapper) => mapper.write_register(address, value),
        }
    }

    pub fn sega_bank(&self, slot: usize) -> Option<u8> {
        match &self.mapper {
            BiosMapper::Sega(mapper) if slot < 3 => Some(mapper.selected_bank(slot)),
            _ => None,
        }
    }

    pub fn rom_len(&self) -> usize {
        self.rom.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareMappingError {
    EmptyFirmware,
    FirmwareExceedsWindow { size: usize, maximum: usize },
    InvalidLinearFirmwareSize { size: usize },
}

impl fmt::Display for FirmwareMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for FirmwareMappingError {}

/// SMS memory map with independent BIOS and cartridge slots.
pub struct SmsMemory {
    bios: Option<BiosRom>,
    cartridge: Option<Cartridge>,
    system_ram: [u8; SYSTEM_RAM_BYTES],
    memory_control: MemoryControl,
    slot_arbitration: SlotArbitration,
    mapper_write_generation: u64,
}

impl core::fmt::Debug for SmsMemory {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SmsMemory")
            .field("bios", &self.bios)
            .field("cartridge", &self.cartridge)
            .field("system_ram_bytes", &self.system_ram.len())
            .field("memory_control", &self.memory_control)
            .field("slot_arbitration", &self.slot_arbitration)
            .field("mapper_write_generation", &self.mapper_write_generation)
            .finish()
    }
}

impl SmsMemory {
    pub fn new(
        cartridge: Cartridge,
        memory_control: MemoryControl,
        initial_ram: [u8; SYSTEM_RAM_BYTES],
    ) -> Self {
        Self::with_bios_and_cartridge(None, Some(cartridge), memory_control, initial_ram)
    }

    pub fn with_bios_and_cartridge(
        bios: Option<BiosRom>,
        cartridge: Option<Cartridge>,
        memory_control: MemoryControl,
        initial_ram: [u8; SYSTEM_RAM_BYTES],
    ) -> Self {
        Self {
            bios,
            cartridge,
            system_ram: initial_ram,
            memory_control,
            slot_arbitration: SlotArbitration::Sms1Priority,
            mapper_write_generation: 0,
        }
    }

    /// Backward-compatible constructor for a conventional, exactly 8 KiB BIOS.
    pub fn new_with_firmware(
        cartridge: Cartridge,
        memory_control: MemoryControl,
        initial_ram: [u8; SYSTEM_RAM_BYTES],
        firmware: &[u8],
    ) -> Result<Self, FirmwareMappingError> {
        if firmware.len() > SMS_BIOS_WINDOW_BYTES {
            return Err(FirmwareMappingError::FirmwareExceedsWindow {
                size: firmware.len(),
                maximum: SMS_BIOS_WINDOW_BYTES,
            });
        }
        let bios =
            BiosRom::new(firmware.to_vec(), BiosMappingKind::Linear8KiB).map_err(|error| {
                match error {
                    CartridgeError::EmptyRom => FirmwareMappingError::EmptyFirmware,
                    CartridgeError::LinearRomExceedsCartridgeWindow => {
                        FirmwareMappingError::InvalidLinearFirmwareSize {
                            size: firmware.len(),
                        }
                    }
                    _ => FirmwareMappingError::FirmwareExceedsWindow {
                        size: firmware.len(),
                        maximum: SMS_BIOS_WINDOW_BYTES,
                    },
                }
            })?;
        Ok(Self::with_bios_and_cartridge(
            Some(bios),
            Some(cartridge),
            memory_control,
            initial_ram,
        ))
    }

    pub fn firmware_len(&self) -> Option<usize> {
        self.bios.as_ref().map(BiosRom::rom_len)
    }

    pub const fn memory_control(&self) -> MemoryControl {
        self.memory_control
    }

    pub fn write_memory_control_port(&mut self, value: u8) {
        self.memory_control = MemoryControl::from_port_value(value);
    }

    pub const fn cartridge_opt(&self) -> Option<&Cartridge> {
        self.cartridge.as_ref()
    }

    pub fn load_cartridge_sram(&mut self, contents: &[u8]) -> Result<(), CartridgeError> {
        let Some(cartridge) = self.cartridge.as_mut() else {
            return Err(CartridgeError::InvalidSramSize {
                size: contents.len(),
                expected: 0,
            });
        };
        cartridge.load_cartridge_sram(contents)
    }

    ///
    /// Compatibility accessor for call sites whose construction guarantees a cartridge.
    pub fn cartridge(&self) -> &Cartridge {
        self.cartridge
            .as_ref()
            .expect("this memory map has no external cartridge")
    }

    pub const fn bios(&self) -> Option<&BiosRom> {
        self.bios.as_ref()
    }

    /// Read-only view of the 8 KiB SMS System RAM (`$C000-$DFFF`).
    pub const fn system_ram(&self) -> &[u8; SYSTEM_RAM_BYTES] {
        &self.system_ram
    }

    pub const fn slot_arbitration(&self) -> SlotArbitration {
        self.slot_arbitration
    }

    /// Preflight one Standard Sega mapper write under the SMS1 software
    /// compatibility profile. Physical mapper identity is not inferred.
    pub fn authorize_software_compatibility_mapper_write(
        &self,
        address: u16,
        value: u8,
    ) -> Result<SegaMapperWriteAuthorization, SegaMapperWriteError> {
        let mapper_register = (0xFFFC..=0xFFFF).contains(&address);
        let slot_two_sram = (0x8000..=0xBFFF).contains(&address);
        let external_sram = (SYSTEM_RAM_START..=SYSTEM_RAM_MIRROR_END).contains(&address)
            && !self.memory_control.system_ram_enabled();
        if !mapper_register && !slot_two_sram && !external_sram {
            return Err(SegaMapperWriteError::UnsupportedAddress);
        }
        if self.memory_control.expansion_enabled()
            || !self.memory_control.cartridge_slot_selected()
            || self.memory_control.bios_slot_selected()
        {
            return Err(SegaMapperWriteError::CartridgeSlotNotSelected);
        }
        let cartridge = self
            .cartridge
            .as_ref()
            .ok_or(SegaMapperWriteError::MissingCartridge)?;
        if cartridge.mapper_kind() != MapperKind::Sega {
            return Err(SegaMapperWriteError::UnsupportedMapper);
        }
        if !matches!(
            cartridge.sega_revision(),
            Some(SegaMapperRevision::Standard | SegaMapperRevision::Extended)
        ) {
            return Err(SegaMapperWriteError::UnsupportedRevision);
        }
        let current_control = cartridge
            .sega_control()
            .ok_or(SegaMapperWriteError::UnsupportedMapper)?;
        let sram_size = cartridge.cartridge_sram_size();
        // D7 remains a software latch only. D4/D3/D2 are admitted only when
        // this cartridge has an explicit SRAM capacity; D1-D0 bank shift and
        // D6-D5 remain fail-closed.
        if current_control & !0x9C != 0 || (current_control & 0x1C != 0 && sram_size.is_none()) {
            return Err(SegaMapperWriteError::UnsupportedControlState);
        }
        if mapper_register {
            if address == 0xFFFC
                && (value & !0x9C != 0 || (value & 0x1C != 0 && sram_size.is_none()))
            {
                return Err(SegaMapperWriteError::UnsupportedControlValue);
            }
        } else if slot_two_sram {
            if current_control & 0x08 == 0 {
                return Err(SegaMapperWriteError::SramNotSelected);
            }
            if sram_size.is_none() {
                return Err(SegaMapperWriteError::SramNotConfigured);
            }
        } else {
            if current_control & 0x10 == 0 {
                return Err(SegaMapperWriteError::SramNotSelected);
            }
            if sram_size.is_none() {
                return Err(SegaMapperWriteError::SramNotConfigured);
            }
        }
        if self.mapper_write_generation == u64::MAX {
            return Err(SegaMapperWriteError::GenerationExhausted);
        }
        let expected_banks = [
            cartridge
                .sega_bank(0)
                .ok_or(SegaMapperWriteError::UnsupportedMapper)?,
            cartridge
                .sega_bank(1)
                .ok_or(SegaMapperWriteError::UnsupportedMapper)?,
            cartridge
                .sega_bank(2)
                .ok_or(SegaMapperWriteError::UnsupportedMapper)?,
        ];
        Ok(SegaMapperWriteAuthorization {
            address,
            value,
            rom_sha256: *cartridge.rom_sha256(),
            memory_control: self.memory_control.port_value(),
            expected_banks,
            expected_control: current_control,
            sram_size,
            generation: self.mapper_write_generation,
        })
    }

    /// Commit a previously authorized mapper write. The authorization is
    /// single-use and the mapper plus optional RAM mirror form one software effect.
    pub fn commit_software_compatibility_mapper_write(
        &mut self,
        authorization: SegaMapperWriteAuthorization,
    ) -> Result<SegaMapperWriteReceipt, SegaMapperWriteError> {
        if self.mapper_write_generation != authorization.generation
            || self.mapper_write_generation == u64::MAX
            || self.memory_control.port_value() != authorization.memory_control
            || self.memory_control.expansion_enabled()
            || !self.memory_control.cartridge_slot_selected()
            || self.memory_control.bios_slot_selected()
        {
            return Err(SegaMapperWriteError::StaleAuthorization);
        }
        let cartridge = self
            .cartridge
            .as_mut()
            .ok_or(SegaMapperWriteError::MissingCartridge)?;
        if cartridge.rom_sha256() != &authorization.rom_sha256
            || cartridge.mapper_kind() != MapperKind::Sega
            || !matches!(
                cartridge.sega_revision(),
                Some(SegaMapperRevision::Standard | SegaMapperRevision::Extended)
            )
            || cartridge.sega_control() != Some(authorization.expected_control)
            || [
                cartridge.sega_bank(0),
                cartridge.sega_bank(1),
                cartridge.sega_bank(2),
            ] != authorization.expected_banks.map(Some)
        {
            return Err(SegaMapperWriteError::StaleAuthorization);
        }
        if cartridge.cartridge_sram_size() != authorization.sram_size
            || authorization.expected_control & !0x9C != 0
            || (authorization.expected_control & 0x1C != 0 && authorization.sram_size.is_none())
        {
            return Err(SegaMapperWriteError::StaleAuthorization);
        }
        if authorization.address == 0xFFFC
            && (authorization.value & !0x9C != 0
                || (authorization.value & 0x1C != 0 && authorization.sram_size.is_none()))
        {
            return Err(SegaMapperWriteError::UnsupportedControlValue);
        }
        let previous_banks = authorization.expected_banks;
        let previous_control = authorization.expected_control;
        let mut next_banks = previous_banks;
        let mut next_control = previous_control;
        let mapper_register = (0xFFFC..=0xFFFF).contains(&authorization.address);
        let mut cartridge_sram_write = None;
        if mapper_register {
            match authorization.address {
                0xFFFC => next_control = authorization.value,
                0xFFFD => next_banks[0] = authorization.value,
                0xFFFE => next_banks[1] = authorization.value,
                0xFFFF => next_banks[2] = authorization.value,
                _ => unreachable!("mapper register range was checked"),
            }
            if !cartridge.write_mapper_register(authorization.address, authorization.value) {
                return Err(SegaMapperWriteError::MapperEffectNotApplied);
            }
            // With internal RAM disabled, FFFC.D4 maps external SRAM over
            // C000-FFFF. The FFFC-FFFF write itself also reaches that window.
            if !self.memory_control.system_ram_enabled() && next_control & 0x10 != 0 {
                cartridge_sram_write =
                    cartridge.write_external_sram(authorization.address, authorization.value);
                if cartridge_sram_write.is_none() {
                    return Err(SegaMapperWriteError::MapperEffectNotApplied);
                }
            }
        } else if (0x8000..=0xBFFF).contains(&authorization.address) {
            cartridge_sram_write =
                cartridge.write_slot_two_sram(authorization.address, authorization.value);
            if cartridge_sram_write.is_none() {
                return Err(SegaMapperWriteError::MapperEffectNotApplied);
            }
        } else if (SYSTEM_RAM_START..=SYSTEM_RAM_MIRROR_END).contains(&authorization.address) {
            cartridge_sram_write =
                cartridge.write_external_sram(authorization.address, authorization.value);
            if cartridge_sram_write.is_none() {
                return Err(SegaMapperWriteError::MapperEffectNotApplied);
            }
        } else {
            return Err(SegaMapperWriteError::UnsupportedAddress);
        }
        let system_ram_mirror_written = mapper_register && self.memory_control.system_ram_enabled();
        if system_ram_mirror_written {
            let index = usize::from(authorization.address) & (SYSTEM_RAM_BYTES - 1);
            self.system_ram[index] = authorization.value;
        }
        let generation_before = self.mapper_write_generation;
        self.mapper_write_generation += 1;
        Ok(SegaMapperWriteReceipt {
            address: authorization.address,
            value: authorization.value,
            previous_banks,
            next_banks,
            previous_control,
            next_control,
            system_ram_mirror_written,
            cartridge_sram_index: cartridge_sram_write.map(|(index, _)| index),
            previous_cartridge_sram_value: cartridge_sram_write.map(|(_, previous)| previous),
            generation_before,
            generation_after: self.mapper_write_generation,
        })
    }

    pub fn read(&self, address: u16) -> BusRead {
        if address <= CARTRIDGE_ADDRESS_END {
            if self.memory_control.card_enabled() {
                return BusRead::OpenBus;
            }
            if self.memory_control.cartridge_slot_selected() {
                return match self.cartridge.as_ref() {
                    Some(cart) => cart
                        .read(address)
                        .map_or(BusRead::Unmapped, BusRead::Driven),
                    None => BusRead::OpenBus,
                };
            }
            if self.memory_control.expansion_enabled() {
                return BusRead::OpenBus;
            }
            if self.memory_control.bios_slot_selected() {
                return match self.bios.as_ref() {
                    Some(bios) => bios
                        .read(address)
                        .map_or(BusRead::Unmapped, BusRead::Driven),
                    None => BusRead::OpenBus,
                };
            }
            return BusRead::OpenBus;
        }
        if !self.memory_control.system_ram_enabled() {
            if self.memory_control.cartridge_slot_selected()
                && let Some(value) = self
                    .cartridge
                    .as_ref()
                    .and_then(|cart| cart.read_external_sram(address))
            {
                return BusRead::Driven(value);
            }
            return BusRead::Unmapped;
        }
        let index = usize::from(address) & (SYSTEM_RAM_BYTES - 1);
        BusRead::Driven(self.system_ram[index])
    }

    pub fn write(&mut self, address: u16, value: u8) -> WriteOutcome {
        let cartridge_sram_written = if (0x8000..=0xBFFF).contains(&address)
            && self.memory_control.cartridge_slot_selected()
        {
            self.cartridge
                .as_mut()
                .and_then(|cart| cart.write_slot_two_sram(address, value))
                .is_some()
        } else {
            false
        };

        let cartridge_window_mapper_written =
            if address <= CARTRIDGE_ADDRESS_END && self.memory_control.cartridge_slot_selected() {
                self.cartridge
                    .as_mut()
                    .is_some_and(|cart| cart.write_cartridge_window(address, value))
            } else {
                false
            };

        let mapper_register_written = cartridge_window_mapper_written
            || if address >= SEGA_MAPPER_REGISTER_START {
                if self.memory_control.cartridge_slot_selected() {
                    self.cartridge
                        .as_mut()
                        .is_some_and(|cart| cart.write_mapper_register(address, value))
                } else if self.memory_control.bios_slot_selected() {
                    self.bios
                        .as_mut()
                        .is_some_and(|bios| bios.write_mapper_register(address, value))
                } else {
                    false
                }
            } else {
                false
            };

        let system_ram_written =
            if address >= SYSTEM_RAM_START && self.memory_control.system_ram_enabled() {
                let index = usize::from(address) & (SYSTEM_RAM_BYTES - 1);
                self.system_ram[index] = value;
                true
            } else {
                false
            };

        // The external SRAM window is selected only while internal system RAM
        // is disabled and FFFC.D4 is set. Mapper writes are applied first, so
        // writes to FFFC-FFFF observe the newly committed latch as in V1.
        let external_ram_written = address >= SYSTEM_RAM_START
            && !self.memory_control.system_ram_enabled()
            && self.memory_control.cartridge_slot_selected()
            && self
                .cartridge
                .as_mut()
                .and_then(|cart| cart.write_external_sram(address, value))
                .is_some();

        if mapper_register_written || cartridge_sram_written || external_ram_written {
            self.mapper_write_generation = self.mapper_write_generation.saturating_add(1);
        }
        WriteOutcome {
            system_ram_written,
            mapper_register_written,
            cartridge_sram_written,
            external_ram_written,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BIOS_POWER_ON_CONTROL, BiosMappingKind, BiosRom, BusRead, Cartridge, CartridgeError,
        CartridgeSramSize, FirmwareMappingError, MapperKind, MemoryControl, ROM_BANK_BYTES,
        SMS_BIOS_WINDOW_BYTES, SYSTEM_RAM_BYTES, SegaMapperRevision, SegaMapperWriteError,
        SmsMemory,
    };

    fn enabled_memory(cartridge: Cartridge) -> SmsMemory {
        SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        )
    }

    #[test]
    fn eight_kib_sram_mirrors_across_both_slot_two_halves() {
        let cartridge = Cartridge::new_sega_with_sram(
            vec![0; 8 * ROM_BANK_BYTES],
            [0, 1, 2],
            0x08,
            CartridgeSramSize::KiB8,
        )
        .unwrap();
        let mut memory = enabled_memory(cartridge);

        memory.write(0x8000, 0x5A);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0xA000), BusRead::Driven(0x5A));

        memory.write(0xFFFC, 0x0C);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0x5A));
        memory.write(0xA000, 0xA5);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xA5));
    }

    #[test]
    fn sixteen_kib_sram_uses_one_full_slot_two_page() {
        let cartridge = Cartridge::new_sega_with_sram(
            vec![0; 8 * ROM_BANK_BYTES],
            [0, 1, 2],
            0x08,
            CartridgeSramSize::KiB16,
        )
        .unwrap();
        let mut memory = enabled_memory(cartridge);

        memory.write(0x8000, 0x5A);
        memory.write(0xA000, 0xA5);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0xA000), BusRead::Driven(0xA5));

        memory.write(0xFFFC, 0x0C);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0xA000), BusRead::Driven(0xA5));
    }

    #[test]
    fn thirty_two_kib_sram_selects_two_slot_two_pages_with_fffc_bit_two() {
        let cartridge = Cartridge::new_sega_with_sram(
            vec![0; 8 * ROM_BANK_BYTES],
            [0, 1, 2],
            0x08,
            CartridgeSramSize::KiB32,
        )
        .unwrap();
        let mut memory = enabled_memory(cartridge);

        memory.write(0x8000, 0x5A);
        memory.write(0xFFFC, 0x0C);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0));
        memory.write(0x8000, 0xA5);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xA5));

        memory.write(0xFFFC, 0x08);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0x5A));
        memory.write(0xFFFC, 0x0C);
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xA5));
    }

    #[test]
    fn external_sram_window_obeys_fffc_bit_four_and_memory_control() {
        let cartridge = Cartridge::new_sega_with_sram(
            vec![0; 8 * ROM_BANK_BYTES],
            [0, 1, 2],
            0,
            CartridgeSramSize::KiB8,
        )
        .unwrap();
        let mut memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xBB),
            [0; SYSTEM_RAM_BYTES],
        );

        memory.write(0xFFFC, 0x10);
        memory.write(0xC000, 0x5A);
        assert_eq!(memory.read(0xC000), BusRead::Driven(0x5A));

        memory.write_memory_control_port(0xAB);
        memory.write(0xC000, 0xA5);
        assert_eq!(memory.read(0xC000), BusRead::Driven(0xA5));

        memory.write_memory_control_port(0xBB);
        assert_eq!(memory.read(0xC000), BusRead::Driven(0x5A));

        memory.write(0xFFFC, 0x00);
        assert_eq!(memory.read(0xC000), BusRead::Unmapped);
    }

    #[test]
    fn immutable_cartridge_image_identity_survives_mapping_and_debug_hides_bytes() {
        let image = super::CartridgeImage::from_bytes(b"abc".to_vec()).unwrap();
        let cartridge = Cartridge::new_linear_image(image).unwrap();
        assert_eq!(
            cartridge.rom_sha1_hex(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(cartridge.rom_crc32(), 0x3524_41C2);
        assert_eq!(
            cartridge.rom_sha256_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(!format!("{cartridge:?}").contains("abc"));
    }

    #[test]
    fn linear_file_loader_reads_into_owned_memory_and_records_identity() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "sun-sms-cartridge-{}-{}.rom",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, b"abc").unwrap();
        let cartridge = Cartridge::new_linear_from_file(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(cartridge.rom_len(), 3);
        assert_eq!(
            cartridge.rom_sha256_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(cartridge.read(0), Some(b'a'));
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
            MemoryControl::from_port_value(0xAB),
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
        assert_eq!(memory.read(0x0000), BusRead::OpenBus);
        assert_eq!(memory.read(0xC000), BusRead::Unmapped);

        memory.write_memory_control_port(0x40);
        assert_eq!(memory.read(0x0000), BusRead::OpenBus);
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
    fn sega_mapper_mirrors_an_eight_kibibyte_rom_through_all_three_slots() {
        let mut rom = vec![0x11; 0x2000];
        rom[..0x1000].fill(0x12);
        rom[0x1000..].fill(0x34);
        let memory = enabled_memory(Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap());

        // Fixed first KiB and banked windows all mirror the physical 8 KiB.
        assert_eq!(memory.read(0x0000), BusRead::Driven(0x12));
        assert_eq!(memory.read(0x1000), BusRead::Driven(0x34));
        assert_eq!(memory.read(0x2000), BusRead::Driven(0x12));
        assert_eq!(memory.read(0x3000), BusRead::Driven(0x34));
        assert_eq!(memory.read(0x4000), BusRead::Driven(0x12));
        assert_eq!(memory.read(0x5000), BusRead::Driven(0x34));
        assert_eq!(memory.read(0x8000), BusRead::Driven(0x12));
        assert_eq!(memory.read(0x9000), BusRead::Driven(0x34));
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
        assert_eq!(memory.read(0xFFFD), BusRead::Driven(3));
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
    fn sega_mapper_bank_shift_table_is_applied_to_each_written_slot() {
        const CONTROL_AND_SHIFT: [(u8, u8); 4] =
            [(0b00, 0x00), (0b01, 0x18), (0b10, 0x10), (0b11, 0x08)];
        const SLOT_ADDRESSES: [u16; 3] = [0x0400, 0x4000, 0x8000];

        for (control, shift) in CONTROL_AND_SHIFT {
            let mut rom = vec![0; 32 * 0x4000];
            for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
                bytes.fill(bank as u8);
            }
            let cartridge = Cartridge::new_sega_with_revision(
                rom,
                [0, 1, 2],
                0,
                SegaMapperRevision::BankShift512K,
            )
            .unwrap();
            let mut memory = enabled_memory(cartridge);

            let control_outcome = memory.write(0xFFFC, control);
            assert!(control_outcome.mapper_register_written);
            assert!(control_outcome.system_ram_written);
            assert_eq!(memory.cartridge().sega_control(), Some(control));

            for (slot, read_address) in SLOT_ADDRESSES.into_iter().enumerate() {
                let requested_bank = slot as u8;
                let register_address = 0xFFFD + slot as u16;
                let outcome = memory.write(register_address, requested_bank);
                let selected_bank = requested_bank.wrapping_add(shift);

                assert!(outcome.mapper_register_written);
                assert!(outcome.system_ram_written);
                assert_eq!(memory.cartridge().sega_bank(slot), Some(selected_bank));
                assert_eq!(
                    memory.read(read_address),
                    BusRead::Driven(selected_bank),
                    "control={control:#04X}, slot={slot}"
                );
                assert_eq!(
                    memory.read(register_address),
                    BusRead::Driven(requested_bank),
                    "RAM mirror must retain the byte written to FFFC-FFFF"
                );
            }
        }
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
        memory.write_memory_control_port(0xBF);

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
    #[test]
    fn bios_with_internal_game_uses_its_own_sega_mapper_without_touching_cartridge() {
        let mut bios_bytes = vec![0; 8 * 0x4000];
        for (bank, bytes) in bios_bytes.chunks_mut(0x4000).enumerate() {
            bytes.fill(0xB0 + bank as u8);
        }
        let bios = BiosRom::new(
            bios_bytes,
            BiosMappingKind::SegaInternal {
                initial_banks: [0, 1, 2],
                initial_control: 0,
                revision: SegaMapperRevision::Standard,
            },
        )
        .unwrap();

        let mut cart_bytes = vec![0; 4 * 0x4000];
        for (bank, bytes) in cart_bytes.chunks_mut(0x4000).enumerate() {
            bytes.fill(0xC0 + bank as u8);
        }
        let cart = Cartridge::new_sega(cart_bytes, [0, 1, 2], 0).unwrap();
        let mut memory = SmsMemory::with_bios_and_cartridge(
            Some(bios),
            Some(cart),
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );

        assert_eq!(memory.read(0), BusRead::Driven(0xB0));
        let write = memory.write(0xFFFF, 7);
        assert!(write.mapper_register_written);
        assert_eq!(memory.bios().unwrap().sega_bank(2), Some(7));
        assert_eq!(memory.cartridge().sega_bank(2), Some(2));
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xB7));

        memory.write_memory_control_port(0xAB);
        assert_eq!(memory.read(0), BusRead::Driven(0xC0));
        assert_eq!(memory.read(0x4000), BusRead::Driven(0xC1));
        assert_eq!(memory.read(0x8000), BusRead::Driven(0xC2));
        assert_eq!(memory.cartridge().sega_bank(2), Some(2));
    }

    #[test]
    fn bios_only_session_keeps_empty_external_slot_open_and_reselects_internal_rom() {
        let mut bios_bytes = vec![0; 8 * 0x4000];
        for (bank, bytes) in bios_bytes.chunks_mut(0x4000).enumerate() {
            bytes.fill(0xB0 + bank as u8);
        }
        let bios = BiosRom::new(
            bios_bytes,
            BiosMappingKind::SegaInternal {
                initial_banks: [0, 1, 2],
                initial_control: 0,
                revision: SegaMapperRevision::Standard,
            },
        )
        .unwrap();
        let mut memory = SmsMemory::with_bios_and_cartridge(
            Some(bios),
            None,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );

        assert_eq!(memory.read(0), BusRead::OpenBus);
        memory.write_memory_control_port(BIOS_POWER_ON_CONTROL);
        assert_eq!(memory.read(0), BusRead::Driven(0xB0));
    }

    #[test]
    fn bios_linear_mapping_requires_exactly_eight_kib_and_mirrors_the_whole_window() {
        let bios = BiosRom::new(vec![0x5A; 0x2000], BiosMappingKind::Linear8KiB).unwrap();
        let memory = SmsMemory::with_bios_and_cartridge(
            Some(bios),
            None,
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );

        assert_eq!(memory.read(0x0000), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0x1FFF), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0x2000), BusRead::Driven(0x5A));
        assert!(BiosRom::new(vec![0x5A; 0x2001], BiosMappingKind::Linear8KiB).is_err());
    }

    #[test]
    fn bios_overlay_wins_until_port_3e_disables_it_then_cartridge_is_visible() {
        let mut rom = vec![0x11; 0x8000];
        rom[0] = 0x22;
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let mut firmware = vec![0xA5; 0x2000];
        firmware[1] = 0x5A;
        let mut memory = SmsMemory::new_with_firmware(
            cartridge,
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
            &firmware,
        )
        .unwrap();

        assert_eq!(memory.firmware_len(), Some(0x2000));
        assert_eq!(memory.read(0x0000), BusRead::Driven(0xA5));
        assert_eq!(memory.read(0x0001), BusRead::Driven(0x5A));
        assert_eq!(memory.read(0x1FFF), BusRead::Driven(0xA5));
        assert_eq!(memory.read(0x2000), BusRead::Driven(0xA5));

        memory.write_memory_control_port(0xAB);
        assert_eq!(memory.read(0x0000), BusRead::Driven(0x22));
        assert_eq!(memory.read(0x0001), BusRead::Driven(0x11));
    }

    #[test]
    fn bios_mapping_rejects_empty_and_oversized_images() {
        let cartridge = || Cartridge::new_sega(vec![0; 0x8000], [0, 1, 2], 0).unwrap();
        assert_eq!(
            SmsMemory::new_with_firmware(
                cartridge(),
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
                &[],
            )
            .err(),
            Some(FirmwareMappingError::EmptyFirmware)
        );
        assert_eq!(
            SmsMemory::new_with_firmware(
                cartridge(),
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
                &[0; SMS_BIOS_WINDOW_BYTES + 1],
            )
            .err(),
            Some(FirmwareMappingError::FirmwareExceedsWindow {
                size: SMS_BIOS_WINDOW_BYTES + 1,
                maximum: SMS_BIOS_WINDOW_BYTES,
            })
        );
    }

    #[test]
    fn software_compatibility_standard_mapper_write_is_single_use_and_mirrors_once() {
        let mut rom = vec![0; 8 * ROM_BANK_BYTES];
        for (bank, bytes) in rom.chunks_mut(ROM_BANK_BYTES).enumerate() {
            bytes.fill(bank as u8);
        }
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let mut memory = SmsMemory::with_bios_and_cartridge(
            None,
            Some(cartridge),
            MemoryControl::from_port_value(0xA9),
            [0; SYSTEM_RAM_BYTES],
        );
        let authorization = memory
            .authorize_software_compatibility_mapper_write(0xFFFD, 3)
            .unwrap();
        let duplicate = authorization;
        let receipt = memory
            .commit_software_compatibility_mapper_write(authorization)
            .unwrap();

        assert_eq!(receipt.previous_banks(), [0, 1, 2]);
        assert_eq!(receipt.next_banks(), [3, 1, 2]);
        assert!(receipt.system_ram_mirror_written());
        assert_eq!(receipt.generation_after(), receipt.generation_before() + 1);
        assert_eq!(memory.cartridge().sega_bank(0), Some(3));
        assert_eq!(memory.read(0x0400), BusRead::Driven(3));
        assert_eq!(
            memory.commit_software_compatibility_mapper_write(duplicate),
            Err(SegaMapperWriteError::StaleAuthorization)
        );

        let slot_one = memory
            .authorize_software_compatibility_mapper_write(0xFFFE, 4)
            .unwrap();
        let slot_one_receipt = memory
            .commit_software_compatibility_mapper_write(slot_one)
            .unwrap();
        assert_eq!(slot_one_receipt.next_banks(), [3, 4, 2]);
        assert_eq!(memory.read(0x4000), BusRead::Driven(4));
        assert_eq!(memory.read(0xFFFE), BusRead::Driven(4));

        let slot_two = memory
            .authorize_software_compatibility_mapper_write(0xFFFF, 5)
            .unwrap();
        let slot_two_receipt = memory
            .commit_software_compatibility_mapper_write(slot_two)
            .unwrap();
        assert_eq!(slot_two_receipt.next_banks(), [3, 4, 5]);
        assert_eq!(memory.cartridge().sega_bank(2), Some(5));
        assert_eq!(memory.read(0xFFFF), BusRead::Driven(5));
    }

    #[test]
    fn software_compatibility_mapper_admits_only_rom_write_enable_control_bit() {
        let cartridge = Cartridge::new_sega(vec![0; 8 * ROM_BANK_BYTES], [0, 1, 2], 0).unwrap();
        let mut memory = SmsMemory::with_bios_and_cartridge(
            None,
            Some(cartridge),
            MemoryControl::from_port_value(0xBB),
            [0; SYSTEM_RAM_BYTES],
        );
        for unsupported in [0x01, 0x08, 0x10, 0x84, 0x88] {
            assert_eq!(
                memory.authorize_software_compatibility_mapper_write(0xFFFC, unsupported),
                Err(SegaMapperWriteError::UnsupportedControlValue),
                "control value {unsupported:#04x}"
            );
        }

        let authorization = memory
            .authorize_software_compatibility_mapper_write(0xFFFC, 0x80)
            .unwrap();
        let receipt = memory
            .commit_software_compatibility_mapper_write(authorization)
            .unwrap();
        assert_eq!(receipt.previous_control(), 0);
        assert_eq!(receipt.next_control(), 0x80);
        assert!(!receipt.system_ram_mirror_written());

        let bank_write = memory
            .authorize_software_compatibility_mapper_write(0xFFFD, 3)
            .unwrap();
        let bank_receipt = memory
            .commit_software_compatibility_mapper_write(bank_write)
            .unwrap();
        assert_eq!(bank_receipt.previous_control(), 0x80);
        assert_eq!(bank_receipt.next_control(), 0x80);
        assert_eq!(bank_receipt.next_banks(), [3, 1, 2]);

        let reset_control = memory
            .authorize_software_compatibility_mapper_write(0xFFFC, 0)
            .unwrap();
        memory
            .commit_software_compatibility_mapper_write(reset_control)
            .unwrap();
        assert_eq!(memory.cartridge().sega_control(), Some(0));
    }

    #[test]
    fn software_compatibility_mapper_rejects_unsupported_preexisting_control_bits() {
        let cartridge = Cartridge::new_sega(vec![0; 8 * ROM_BANK_BYTES], [0, 1, 2], 0x08).unwrap();
        let memory = SmsMemory::with_bios_and_cartridge(
            None,
            Some(cartridge),
            MemoryControl::from_port_value(0xBB),
            [0; SYSTEM_RAM_BYTES],
        );
        assert_eq!(
            memory.authorize_software_compatibility_mapper_write(0xFFFD, 3),
            Err(SegaMapperWriteError::UnsupportedControlState)
        );
    }

    #[test]
    fn software_compatibility_mapper_rejects_unselected_slot_and_shift_revision() {
        let cartridge = Cartridge::new_sega(vec![0; 8 * ROM_BANK_BYTES], [0, 1, 2], 0).unwrap();
        let unselected = SmsMemory::with_bios_and_cartridge(
            None,
            Some(cartridge),
            MemoryControl::from_port_value(0xE9),
            [0; SYSTEM_RAM_BYTES],
        );
        assert_eq!(
            unselected.authorize_software_compatibility_mapper_write(0xFFFD, 1),
            Err(SegaMapperWriteError::CartridgeSlotNotSelected)
        );

        let expansion = Cartridge::new_sega(vec![0; 8 * ROM_BANK_BYTES], [0, 1, 2], 0).unwrap();
        let expansion_memory = SmsMemory::with_bios_and_cartridge(
            None,
            Some(expansion),
            MemoryControl::from_port_value(0x29),
            [0; SYSTEM_RAM_BYTES],
        );
        assert_eq!(
            expansion_memory.authorize_software_compatibility_mapper_write(0xFFFD, 1),
            Err(SegaMapperWriteError::CartridgeSlotNotSelected)
        );

        let card = Cartridge::new_sega(vec![0; 8 * ROM_BANK_BYTES], [0, 1, 2], 0).unwrap();
        let card_memory = SmsMemory::with_bios_and_cartridge(
            None,
            Some(card),
            MemoryControl::from_port_value(0x89),
            [0; SYSTEM_RAM_BYTES],
        );
        assert_eq!(
            card_memory.authorize_software_compatibility_mapper_write(0xFFFD, 1),
            Err(SegaMapperWriteError::CartridgeSlotNotSelected)
        );

        let shifted = Cartridge::new_sega_with_revision(
            vec![0; 0x80000],
            [0, 1, 2],
            0,
            SegaMapperRevision::BankShift512K,
        )
        .unwrap();
        let shifted_memory = SmsMemory::with_bios_and_cartridge(
            None,
            Some(shifted),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        assert_eq!(
            shifted_memory.authorize_software_compatibility_mapper_write(0xFFFD, 1),
            Err(SegaMapperWriteError::UnsupportedRevision)
        );
    }

    #[test]
    fn msx_and_nemesis_mappers_bank_switch_8kib_slots_and_snapshot_roundtrip() {
        let mut rom = vec![0u8; 16 * 0x2000];
        for bank in 0..16u8 {
            rom[usize::from(bank) * 0x2000] = 0xA0 + bank;
        }

        let mut msx = enabled_memory(Cartridge::new_msx(rom.clone()).unwrap());
        assert_eq!(msx.read(0x0000), BusRead::Driven(0xA0));
        assert_eq!(msx.read(0x2000), BusRead::Driven(0xA1));
        let _ = msx.write(0x0002, 7);
        let _ = msx.write(0x0003, 9);
        let _ = msx.write(0x0000, 11);
        let _ = msx.write(0x0001, 13);
        assert_eq!(msx.read(0x4000), BusRead::Driven(0xA7));
        assert_eq!(msx.read(0x6000), BusRead::Driven(0xA9));
        assert_eq!(msx.read(0x8000), BusRead::Driven(0xAB));
        assert_eq!(msx.read(0xA000), BusRead::Driven(0xAD));
        let snap = msx.snapshot();
        let _ = msx.write(0x0002, 2);
        msx.restore_snapshot(&snap).unwrap();
        assert_eq!(msx.read(0x4000), BusRead::Driven(0xA7));

        let nemesis = enabled_memory(Cartridge::new_nemesis(rom).unwrap());
        // Nemesis maps $0000-$1FFF to the last 8 KiB bank (bank 15).
        assert_eq!(nemesis.read(0x0000), BusRead::Driven(0xAF));
        assert_eq!(nemesis.read(0x2000), BusRead::Driven(0xA1));
    }

    #[test]
    fn janggun_mapper_switches_8kib_banks_supports_bit_reversal_and_snapshot_roundtrip() {
        let mut rom = vec![0u8; 16 * 0x2000];
        for bank in 0..16u8 {
            rom[usize::from(bank) * 0x2000] = 0x10 + bank;
        }
        let mut mem = enabled_memory(Cartridge::new_janggun(rom).unwrap());
        assert_eq!(mem.read(0x0000), BusRead::Driven(0x10));
        assert_eq!(mem.read(0x4000), BusRead::Driven(0x12));
        // Direct 8 KiB bank select via $4000-$A000
        let _ = mem.write(0x4000, 5);
        assert_eq!(mem.read(0x4000), BusRead::Driven(0x15));
        // $FFFE with bit 6 set selects pair (3<<1 = 6, 7) with bit-reversal enabled
        let _ = mem.write(0xFFFE, 0x43);
        assert_eq!(mem.read(0x4000), BusRead::Driven(0x16u8.reverse_bits()));
        assert_eq!(mem.read(0x6000), BusRead::Driven(0x17u8.reverse_bits()));
        let snap = mem.snapshot();
        let _ = mem.write(0xFFFE, 0x01);
        assert_eq!(mem.read(0x4000), BusRead::Driven(0x12));
        mem.restore_snapshot(&snap).unwrap();
        assert_eq!(mem.read(0x4000), BusRead::Driven(0x16u8.reverse_bits()));
    }

    #[test]
    fn fourpak_mapper_switches_16kib_slots_and_applies_upper_bits_on_bfff() {
        let mut rom = vec![0u8; 64 * ROM_BANK_BYTES];
        for bank in 0..64u8 {
            rom[usize::from(bank) * ROM_BANK_BYTES] = bank;
        }
        let mut mem = enabled_memory(Cartridge::new_fourpak(rom).unwrap());
        let _ = mem.write(0x3FFE, 0x12);
        let _ = mem.write(0x7FFF, 0x05);
        let _ = mem.write(0xBFFF, 0x03);
        assert_eq!(mem.read(0x0000), BusRead::Driven(0x12));
        assert_eq!(mem.read(0x4000), BusRead::Driven(0x05));
        // Slot 2 = (banks[0] & 0x30) + 0x03 = 0x10 + 0x03 = 0x13
        assert_eq!(mem.read(0x8000), BusRead::Driven(0x13));
        let snap = mem.snapshot();
        let _ = mem.write(0xBFFF, 0x01);
        mem.restore_snapshot(&snap).unwrap();
        assert_eq!(mem.read(0x8000), BusRead::Driven(0x13));
    }
}
