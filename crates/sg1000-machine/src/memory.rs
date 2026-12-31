//! Sega SG-1000 memory map and cartridge mapper rules.
//!
//! Hardware map (1983 SG-1000):
//! - `$0000-$BFFF`: Cartridge ROM (8 / 16 / 24 / 32 / 48 KiB) and optional on-cart RAM
//!   (The Castle 8 KiB at `$8000-$9FFF`, Othello 2 KiB at `$8000-$87FF`,
//!   Taiwanese MSX-adapter Type A 8 KiB at `$2000-$3FFF`, Type B 8 KiB at `$C000-$DFFF`).
//! - `$C000-$FFFF`: 1 KiB System RAM mirrored 16x (`addr & 0x03FF`), or 8 KiB RAM for Type B.

/// Standard SG-1000 internal System RAM size (1 KiB).
pub const SG1000_SYSTEM_RAM_BYTES: usize = 1024;
/// Extended 8 KiB RAM size used by The Castle and Taiwanese MSX adapters.
pub const SG1000_EXTENDED_RAM_BYTES: usize = 8192;
/// 2 KiB cartridge RAM size used by Othello.
pub const SG1000_OTHELLO_RAM_BYTES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sg1000MapperKind {
    /// Standard SG-1000 ROM (`$0000-$BFFF`, up to 48 KiB) + 1 KiB System RAM (`$C000-$FFFF`).
    Standard,
    /// The Castle (32 KiB ROM + 8 KiB cartridge RAM at `$8000-$9FFF`, mirrored at `$A000-$BFFF`).
    CastleRam8k,
    /// Othello (32 KiB ROM + 2 KiB cartridge RAM at `$8000-$87FF`, mirrored across `$8000-$BFFF`).
    OthelloRam2k,
    /// Taiwanese Dahjee Type A adapter (8 KiB RAM at `$2000-$3FFF` + 1 KiB System RAM at `$C000-$FFFF`).
    TaiwanRam2000,
    /// Taiwanese Dahjee Type B adapter (48 KiB ROM + 8 KiB RAM at `$C000-$DFFF`, mirrored at `$E000-$FFFF`).
    TaiwanRamC000,
}

impl Sg1000MapperKind {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Standard => "SG-1000 Standard",
            Self::CastleRam8k => "SG-1000 Castle (8 KiB Cart RAM)",
            Self::OthelloRam2k => "SG-1000 Othello (2 KiB Cart RAM)",
            Self::TaiwanRam2000 => "SG-1000 Taiwan RAM ($2000)",
            Self::TaiwanRamC000 => "SG-1000 Taiwan RAM ($C000)",
        }
    }
}

/// Deterministic snapshot of SG-1000 RAM state (immutable ROM stays outside snapshot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sg1000MemorySnapshot {
    pub mapper: Sg1000MapperKind,
    pub system_ram: Vec<u8>,
    pub cart_ram: Vec<u8>,
}

/// SG-1000 64 KiB Z80 memory space.
#[derive(Debug, Clone)]
pub struct Sg1000Memory {
    rom: Vec<u8>,
    mapper: Sg1000MapperKind,
    system_ram: Vec<u8>,
    cart_ram: Vec<u8>,
}

impl Sg1000Memory {
    /// Create SG-1000 memory with automatic mapper detection from ROM bytes.
    pub fn new(rom: Vec<u8>) -> Result<Self, &'static str> {
        if rom.is_empty() {
            return Err("SG-1000 ROM cannot be empty");
        }
        let mapper = detect_sg1000_mapper(&rom);
        Ok(Self::with_mapper(rom, mapper))
    }

    /// Create SG-1000 memory with an explicit mapper rule.
    pub fn with_mapper(rom: Vec<u8>, mapper: Sg1000MapperKind) -> Self {
        let system_ram_len = match mapper {
            Sg1000MapperKind::TaiwanRamC000 => SG1000_EXTENDED_RAM_BYTES,
            _ => SG1000_SYSTEM_RAM_BYTES,
        };
        let cart_ram_len = match mapper {
            Sg1000MapperKind::CastleRam8k | Sg1000MapperKind::TaiwanRam2000 => {
                SG1000_EXTENDED_RAM_BYTES
            }
            Sg1000MapperKind::OthelloRam2k => SG1000_OTHELLO_RAM_BYTES,
            Sg1000MapperKind::Standard | Sg1000MapperKind::TaiwanRamC000 => 0,
        };
        Self {
            rom,
            mapper,
            system_ram: vec![0; system_ram_len],
            cart_ram: vec![0; cart_ram_len],
        }
    }

    pub const fn mapper(&self) -> Sg1000MapperKind {
        self.mapper
    }

    pub fn system_ram(&self) -> &[u8] {
        &self.system_ram
    }

    pub fn rom_len(&self) -> usize {
        self.rom.len()
    }

    #[inline]
    pub fn read(&self, address: u16) -> u8 {
        let addr = usize::from(address);
        if addr >= 0xC000 {
            let mask = self.system_ram.len() - 1;
            return self.system_ram[(addr - 0xC000) & mask];
        }
        match self.mapper {
            Sg1000MapperKind::Standard | Sg1000MapperKind::TaiwanRamC000 => self.read_rom(addr),
            Sg1000MapperKind::CastleRam8k => {
                if addr >= 0x8000 {
                    self.cart_ram[(addr - 0x8000) & (SG1000_EXTENDED_RAM_BYTES - 1)]
                } else {
                    self.read_rom(addr)
                }
            }
            Sg1000MapperKind::OthelloRam2k => {
                if addr >= 0x8000 {
                    self.cart_ram[(addr - 0x8000) & (SG1000_OTHELLO_RAM_BYTES - 1)]
                } else {
                    self.read_rom(addr)
                }
            }
            Sg1000MapperKind::TaiwanRam2000 => {
                if (0x2000..0x4000).contains(&addr) {
                    self.cart_ram[addr - 0x2000]
                } else {
                    self.read_rom(addr)
                }
            }
        }
    }

    #[inline]
    pub fn write(&mut self, address: u16, value: u8) {
        let addr = usize::from(address);
        if addr >= 0xC000 {
            let mask = self.system_ram.len() - 1;
            self.system_ram[(addr - 0xC000) & mask] = value;
            return;
        }
        match self.mapper {
            Sg1000MapperKind::CastleRam8k if addr >= 0x8000 => {
                self.cart_ram[(addr - 0x8000) & (SG1000_EXTENDED_RAM_BYTES - 1)] = value;
            }
            Sg1000MapperKind::OthelloRam2k if addr >= 0x8000 => {
                self.cart_ram[(addr - 0x8000) & (SG1000_OTHELLO_RAM_BYTES - 1)] = value;
            }
            Sg1000MapperKind::TaiwanRam2000 if (0x2000..0x4000).contains(&addr) => {
                self.cart_ram[addr - 0x2000] = value;
            }
            _ => {}
        }
    }

    #[inline]
    fn read_rom(&self, addr: usize) -> u8 {
        if addr < self.rom.len() {
            self.rom[addr]
        } else if self.rom.len() <= 0x8000 && addr < 0x8000 {
            // Mirror 8 KiB / 16 KiB ROMs within the lower 32 KiB slot.
            self.rom[addr % self.rom.len()]
        } else {
            0xFF
        }
    }

    pub fn snapshot(&self) -> Sg1000MemorySnapshot {
        Sg1000MemorySnapshot {
            mapper: self.mapper,
            system_ram: self.system_ram.clone(),
            cart_ram: self.cart_ram.clone(),
        }
    }

    pub fn restore_snapshot(&mut self, snap: &Sg1000MemorySnapshot) -> Result<(), &'static str> {
        if snap.mapper != self.mapper
            || snap.system_ram.len() != self.system_ram.len()
            || snap.cart_ram.len() != self.cart_ram.len()
        {
            return Err("SG-1000 memory snapshot incompatible with active cartridge");
        }
        self.system_ram.copy_from_slice(&snap.system_ram);
        self.cart_ram.copy_from_slice(&snap.cart_ram);
        Ok(())
    }
}

/// Detect SG-1000 cartridge RAM mappers using verified CRC-32 hashes and size heuristics.
pub fn detect_sg1000_mapper(rom: &[u8]) -> Sg1000MapperKind {
    let crc = crc32(rom);
    match crc {
        // The Castle (Japan) / (Taiwan)
        0x092F29D6 | 0x2E366CCF => Sg1000MapperKind::CastleRam8k,
        // Othello (Japan) / (Taiwan)
        0xAF4F14BC | 0x1D1A0D3E => Sg1000MapperKind::OthelloRam2k,
        // Known Taiwanese Dahjee Type A (8 KiB RAM at $2000-$3FFF)
        0x37FCA2EB | 0x207E7E99 | 0x99C3DE21 | 0x5A24C7CF | 0x89BA6B67 | 0x49CAE925
        | 0xE316C06D | 0x62AB1911 | 0xB977CDC4 | 0x61FA9EA0 | 0xA4AC35D8 | 0x69FC1494 => {
            Sg1000MapperKind::TaiwanRam2000
        }
        // Known Taiwanese Dahjee Type B (8 KiB RAM at $C000-$FFFF)
        0x54316EAE | 0x2A2C8A76 | 0xE7E0F0E3 | 0x6D909857 => Sg1000MapperKind::TaiwanRamC000,
        _ => Sg1000MapperKind::Standard,
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
