//! Korean multi-cartridge SMS mappers aligned with Gearsystem / SMS Power hardware rules.
//!
//! All 11 variants map the 48 KiB cartridge window (`$0000-$BFFF`) as six 8 KiB pages
//! (`pages[0..6]`) plus up to two auxiliary latch registers (`regs[0..2]`).

const BANK_8K: usize = 0x2000;

/// Specific Korean multi-cartridge hardware paging rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KoreanMultiCartVariant {
    /// Hi-Com 3-in-1 / 8-in-1 (`$FFFF` selects 32 KiB slot into `$0000-$7FFF`).
    FfffHiCom,
    /// 128 Hap / 188 Hap (`(addr & 0x6000) == 0x2000`, XOR 0x1F/0x1E/0x1D/0x1C).
    Addr2000Xor1F,
    /// 11 Hap Gam-Boy (`$2000` selects 32 KiB slot into `$0000-$7FFF`).
    Sms32Kb2000,
    /// 2 Hap in 1 (`$2000` selects 32 KiB slot into `$4000-$BFFF`).
    Msx32Kb2000,
    /// Zemina 4-in-1 (`$0000` with `(val ^ 0xF0) >> 2`).
    Addr0000XorFf,
    /// Game Chongjiphap 200 / Super Game World 30/75/260 / Super Multi Game 75/125 (`$0000/$0100/$0200/$0300`).
    Msx8Kb0300,
    /// Zemina Best 25/39/88 (`$8000` with XOR latch).
    MsxSms8000,
    /// Super Game 45 (`$FFFE` controlling all six 8 KiB pages).
    Fffe,
    /// Super Game 180 / 200 / 52 Hap (`$BFFC` controlling all six 8 KiB pages).
    Bffc,
    /// Super Game 150 / 270 (`$FFF3` / `$FFFC` mirrored with `| 0x4000`).
    Fff3Fffc,
    /// Pigu-Wang 7 Hap / 42 Hap / 65 Hap / 138 (`$FFF5` / `$FFFE` / `$FFFF` with `| 0x4010`).
    MdFff5,
}

impl KoreanMultiCartVariant {
    /// Returns true if an address in `$C000-$FFFF` is a mapper register for this variant.
    pub const fn handles_high_register(self, address: u16) -> bool {
        match self {
            Self::FfffHiCom => address == 0xFFFF,
            Self::Fffe => address == 0xFFFE,
            Self::Fff3Fffc => matches!(address | 0x4000, 0xFFF3 | 0xFFFC),
            Self::MdFff5 => matches!(address | 0x4010, 0xFFF5 | 0xFFFE | 0xFFFF),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KoreanMultiCartMapper {
    pub(crate) variant: KoreanMultiCartVariant,
    pub(crate) pages: [u8; 6],
    pub(crate) regs: [u8; 2],
}

impl KoreanMultiCartMapper {
    pub(crate) fn new(variant: KoreanMultiCartVariant, rom_len: usize) -> Self {
        let mask = bank_mask_8k(rom_len);
        let (pages, regs) = match variant {
            KoreanMultiCartVariant::FfffHiCom => {
                ([0, 1 & mask, 2 & mask, 3 & mask, 0, 1 & mask], [0, 0])
            }
            KoreanMultiCartVariant::Addr2000Xor1F => (
                [0, 0, 0x60 & mask, 0x61 & mask, 0x62 & mask, 0x63 & mask],
                [0, 0],
            ),
            KoreanMultiCartVariant::Sms32Kb2000 => {
                ([0, 1 & mask, 2 & mask, 3 & mask, 0, 1 & mask], [0, 0])
            }
            KoreanMultiCartVariant::Msx32Kb2000 => (
                [0, 1 & mask, 2 & mask, 3 & mask, 4 & mask, 5 & mask],
                [0, 0],
            ),
            KoreanMultiCartVariant::Addr0000XorFf => (
                [0, 1 & mask, 2 & mask, 3 & mask, 2 & mask, 3 & mask],
                [0, 0],
            ),
            KoreanMultiCartVariant::Msx8Kb0300 => (
                [0, 1 & mask, 2 & mask, 3 & mask, 4 & mask, 5 & mask],
                [0, 0],
            ),
            KoreanMultiCartVariant::MsxSms8000 => (
                [
                    0x3C & mask,
                    0x3C & mask,
                    0x01 & mask,
                    0x00,
                    0x03 & mask,
                    0x02 & mask,
                ],
                [0, 0],
            ),
            KoreanMultiCartVariant::Fffe => (
                [0, 1 & mask, 2 & mask, 3 & mask, 0x3F & mask, 0x3F & mask],
                [0, 0],
            ),
            KoreanMultiCartVariant::Bffc => (
                [0, 1 & mask, 2 & mask, 3 & mask, 0x7F & mask, 0x7F & mask],
                [0, 0],
            ),
            KoreanMultiCartVariant::Fff3Fffc => {
                ([0, 1 & mask, 2 & mask, 3 & mask, mask, mask], [0, 0])
            }
            KoreanMultiCartVariant::MdFff5 => (
                [0, 1 & mask, 2 & mask, 3 & mask, 2 & mask, 3 & mask],
                [0, 0],
            ),
        };
        Self {
            variant,
            pages,
            regs,
        }
    }

    pub(crate) fn read(&self, rom: &[u8], address: u16) -> Option<u8> {
        if address >= 0xC000 {
            return None;
        }
        let bank_count = rom.len().div_ceil(BANK_8K);
        if bank_count == 0 {
            return None;
        }
        let slot = usize::from(address >> 13);
        let bank_offset = usize::from(address & 0x1FFF);
        let requested_bank = usize::from(self.pages[slot]);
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

    pub(crate) fn write_window(&mut self, rom_len: usize, address: u16, value: u8) -> bool {
        let mask = bank_mask_8k(rom_len);
        match self.variant {
            KoreanMultiCartVariant::Addr2000Xor1F => {
                if (address & 0x6000) == 0x2000 {
                    let v = ((value ^ 0x1F) & mask) ^ 0x1F;
                    self.pages[2] = (v ^ 0x1F) & mask;
                    self.pages[3] = (v ^ 0x1E) & mask;
                    self.pages[4] = (v ^ 0x1D) & mask;
                    self.pages[5] = (v ^ 0x1C) & mask;
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Sms32Kb2000 => {
                if address == 0x2000 {
                    let base = value.wrapping_shl(2);
                    self.pages[0] = base & mask;
                    self.pages[1] = base.wrapping_add(1) & mask;
                    self.pages[2] = base.wrapping_add(2) & mask;
                    self.pages[3] = base.wrapping_add(3) & mask;
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Msx32Kb2000 => {
                if address == 0x2000 {
                    let base = value.wrapping_shl(2).wrapping_add(2);
                    self.pages[2] = base & mask;
                    self.pages[3] = base.wrapping_add(1) & mask;
                    self.pages[4] = base.wrapping_add(2) & mask;
                    self.pages[5] = base.wrapping_add(3) & mask;
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Addr0000XorFf => {
                if address == 0x0000 {
                    if (value & 0xF0) == 0xF0 {
                        self.pages[2] = 2 & mask;
                        self.pages[3] = 3 & mask;
                        self.pages[4] = 2 & mask;
                        self.pages[5] = 3 & mask;
                    } else {
                        let seg = ((value ^ 0xF0) & 0xF0) >> 2;
                        self.pages[2] = seg & mask;
                        self.pages[3] = seg.wrapping_add(1) & mask;
                        self.pages[4] = seg.wrapping_add(2) & mask;
                        self.pages[5] = seg.wrapping_add(3) & mask;
                    }
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Msx8Kb0300 => {
                let bank = value & mask;
                match address & 0xFF00 {
                    0x0000 => {
                        self.pages[4] = bank;
                        true
                    }
                    0x0100 => {
                        self.pages[2] = bank;
                        true
                    }
                    0x0200 => {
                        self.pages[1] = bank;
                        self.pages[5] = bank;
                        true
                    }
                    0x0300 => {
                        self.pages[3] = bank;
                        true
                    }
                    _ => false,
                }
            }
            KoreanMultiCartVariant::MsxSms8000 => {
                if address == 0x8000 {
                    let mut v = value;
                    if self.regs[0] == 0xFF {
                        v ^= 0x22;
                    }
                    self.regs[0] = v;
                    if (v & 0x80) != 0 {
                        self.pages[0] = (v ^ 0x03) & mask;
                        self.pages[1] = (v ^ 0x02) & mask;
                    } else {
                        self.pages[0] = 0x3C & mask;
                        self.pages[1] = 0x3C & mask;
                    }
                    self.pages[2] = (v ^ 0x01) & mask;
                    self.pages[3] = v & mask;
                    self.pages[4] = (v ^ 0x03) & mask;
                    self.pages[5] = (v ^ 0x02) & mask;
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Bffc => {
                if address == 0xBFFC {
                    let (lower, upper, mirror_high) = match value & 0xC0 {
                        0x00 => (value & 0x3E, (value & 0x3E) | 1, false),
                        0x40 => (value & 0x3F, value & 0x3F, false),
                        0x80 => (0x20, value & 0x3F, false),
                        _ => (0x20, value & 0x3F, true),
                    };
                    self.pages[0] = lower.wrapping_mul(2) & mask;
                    self.pages[1] = self.pages[0].wrapping_add(1) & mask;
                    self.pages[2] = upper.wrapping_mul(2) & mask;
                    self.pages[3] = self.pages[2].wrapping_add(1) & mask;
                    if mirror_high {
                        self.pages[4] = self.pages[3];
                        self.pages[5] = self.pages[2];
                    } else {
                        let fixed = 0x7F & mask;
                        self.pages[4] = fixed;
                        self.pages[5] = fixed;
                    }
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Fff3Fffc => {
                if matches!(address | 0x4000, 0xFFF3 | 0xFFFC) {
                    return self.write_register(rom_len, address, value);
                }
                false
            }
            KoreanMultiCartVariant::MdFff5 => {
                if matches!(address | 0x4010, 0xFFF5 | 0xFFFE | 0xFFFF) {
                    return self.write_register(rom_len, address, value);
                }
                false
            }
            KoreanMultiCartVariant::FfffHiCom | KoreanMultiCartVariant::Fffe => false,
        }
    }

    pub(crate) fn write_register(&mut self, rom_len: usize, address: u16, value: u8) -> bool {
        let mask = bank_mask_8k(rom_len);
        match self.variant {
            KoreanMultiCartVariant::FfffHiCom => {
                if address == 0xFFFF {
                    let base = value.wrapping_shl(2);
                    self.pages[0] = base & mask;
                    self.pages[1] = base.wrapping_add(1) & mask;
                    self.pages[2] = base.wrapping_add(2) & mask;
                    self.pages[3] = base.wrapping_add(3) & mask;
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Fffe => {
                if address == 0xFFFE {
                    if (value & 0x40) == 0x40 {
                        let base = (value & 0x1E).wrapping_mul(2);
                        self.pages[0] = base & mask;
                        self.pages[1] = base.wrapping_add(1) & mask;
                        self.pages[2] = base.wrapping_add(2) & mask;
                        self.pages[3] = base.wrapping_add(3) & mask;
                    } else {
                        let base = (value & 0x1F).wrapping_mul(2);
                        self.pages[0] = 0;
                        self.pages[1] = 1 & mask;
                        self.pages[2] = base & mask;
                        self.pages[3] = base.wrapping_add(1) & mask;
                    }
                    if (value & 0x60) == 0x20 {
                        let base = (value & 0x1F).wrapping_mul(2);
                        self.pages[4] = base.wrapping_add(1) & mask;
                        self.pages[5] = base & mask;
                    } else {
                        self.pages[4] = 0x3F & mask;
                        self.pages[5] = 0x3F & mask;
                    }
                    return true;
                }
                false
            }
            KoreanMultiCartVariant::Fff3Fffc => {
                let assumed = address | 0x4000;
                if assumed == 0xFFF3 {
                    self.regs[0] = value;
                } else if assumed == 0xFFFC {
                    self.regs[1] = value;
                } else {
                    return false;
                }
                let page0 = (self.regs[1] & 0x10)
                    .wrapping_mul(8)
                    .wrapping_add((self.regs[0] & 0x3E).wrapping_mul(2));
                let page1 = page0.wrapping_add(1);
                let page2 = page0.wrapping_add(2);
                let page3 = page0.wrapping_add(3);
                let odd = (self.regs[0] & 0x01) != 0;
                match self.regs[1] & 0xE0 {
                    0x00 => {
                        self.pages[0] = (if odd { page2 } else { page0 }) & mask;
                        self.pages[1] = (if odd { page3 } else { page1 }) & mask;
                        self.pages[2] = self.pages[0];
                        self.pages[3] = self.pages[1];
                        self.pages[4] = mask;
                        self.pages[5] = mask;
                    }
                    0x20 => {
                        self.pages[0] = page0 & mask;
                        self.pages[1] = page1 & mask;
                        self.pages[2] = page2 & mask;
                        self.pages[3] = page3 & mask;
                        self.pages[4] = mask;
                        self.pages[5] = mask;
                    }
                    0x40 => {
                        self.pages[0] = 0x80 & mask;
                        self.pages[1] = 0x81 & mask;
                        self.pages[2] = (if odd { page2 } else { page0 }) & mask;
                        self.pages[3] = (if odd { page3 } else { page1 }) & mask;
                        self.pages[4] = mask;
                        self.pages[5] = mask;
                    }
                    0x60 => {
                        self.pages[0] = 0x80 & mask;
                        self.pages[1] = 0x81 & mask;
                        self.pages[2] = 0xFE & mask;
                        self.pages[3] = mask;
                        self.pages[4] = (if odd { page2 } else { page0 }) & mask;
                        self.pages[5] = (if odd { page3 } else { page1 }) & mask;
                    }
                    _ => {
                        self.pages[0] = 0x80 & mask;
                        self.pages[1] = 0x81 & mask;
                        self.pages[2] = (if odd { page2 } else { page0 }) & mask;
                        self.pages[3] = (if odd { page3 } else { page1 }) & mask;
                        self.pages[4] = self.pages[3];
                        self.pages[5] = self.pages[2];
                    }
                }
                true
            }
            KoreanMultiCartVariant::MdFff5 => {
                let bank_mask: u8 = if self.regs[0] >= 0x10 { 0x1F } else { 0x0F };
                match address | 0x4010 {
                    0xFFF5 => {
                        self.regs[0] = value;
                        let base = value.wrapping_shl(2);
                        self.pages[0] = base & mask;
                        self.pages[1] = base.wrapping_add(1) & mask;
                        self.pages[2] = base.wrapping_add(2) & mask;
                        self.pages[3] = base.wrapping_add(3) & mask;
                        self.pages[4] = base.wrapping_add(2) & mask;
                        self.pages[5] = base.wrapping_add(3) & mask;
                        true
                    }
                    0xFFFE => {
                        let base = self.regs[0].wrapping_shl(2);
                        let sub = (value & bank_mask).wrapping_shl(1);
                        self.pages[2] = base.wrapping_add(sub) & mask;
                        self.pages[3] = base.wrapping_add(sub).wrapping_add(1) & mask;
                        true
                    }
                    0xFFFF => {
                        let base = self.regs[0].wrapping_shl(2);
                        let sub = (value & bank_mask).wrapping_shl(1);
                        self.pages[4] = base.wrapping_add(sub) & mask;
                        self.pages[5] = base.wrapping_add(sub).wrapping_add(1) & mask;
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

fn bank_mask_8k(rom_len: usize) -> u8 {
    let banks = rom_len.div_ceil(BANK_8K);
    if banks <= 1 {
        0
    } else {
        u8::try_from(banks.next_power_of_two().saturating_sub(1).min(0xFF)).unwrap_or(0xFF)
    }
}
