//! Sega Game Gear memory and cartridge mapping, reusing `sun-sms-memory`.
//!
//! Game Gear shares the Master System's 8 KiB system RAM (`$C000..$DFFF`, mirrored
//! at `$E000..$FFFF`) and cartridge mappers (Linear, Sega Standard/Extended up to
//! 4 MiB with optional battery-backed SRAM, Codemasters, Korean, MSX, Nemesis,
//! Janggun, 4PAK, and Korean multicarts).

use sun_sms_memory::{
    BusRead, Cartridge, CartridgeImage, CartridgeSramSize, MemoryControl, SYSTEM_RAM_BYTES,
    SegaMapperRevision, SmsMemory, SmsMemorySnapshot, SmsSoftwareMapper, detect_sms_mapper,
};

/// Game Gear memory wrapper backed by `sun-sms-memory::SmsMemory`, with optional 1 KiB GG BIOS.
pub struct GgMemory {
    inner: SmsMemory,
    mapper_label: &'static str,
    bios: Option<Vec<u8>>,
    bios_enabled: bool,
}

impl GgMemory {
    /// Construct Game Gear memory from raw ROM bytes without a boot ROM.
    pub fn from_rom(rom: Vec<u8>) -> Result<Self, String> {
        Self::from_rom_with_bios(rom, None)
    }

    /// Construct Game Gear memory from raw ROM bytes and an optional 1 KiB Game Gear BIOS.
    ///
    /// When a BIOS is provided, addresses `$0000..$03FF` (or up to `bios.len()`) read from
    /// the BIOS until software writes Port `$3E` with bit 3 set (`0x08`), handing control
    /// permanently over to the cartridge.
    pub fn from_rom_with_bios(rom: Vec<u8>, bios: Option<Vec<u8>>) -> Result<Self, String> {
        let valid_bios = match bios {
            Some(bytes) if !bytes.is_empty() && bytes.len() <= 0x4000 => Some(bytes),
            Some(bytes) => {
                return Err(format!(
                    "BIOS Game Gear inválida ({} bytes; esperado até 16 KiB, padrão 1 KiB).",
                    bytes.len()
                ));
            }
            None => None,
        };
        let bios_enabled = valid_bios.is_some();
        let image = CartridgeImage::from_bytes(rom)
            .map_err(|err| format!("Game Gear ROM inválida: {err}"))?;
        let detection = detect_sms_mapper(&image);
        let (cartridge, mapper_label) = match detection.mapper() {
            SmsSoftwareMapper::SegaStandard | SmsSoftwareMapper::SegaExtended => {
                let revision = if image.as_bytes().len() > 0x10_0000 {
                    SegaMapperRevision::Extended
                } else {
                    SegaMapperRevision::Standard
                };
                let label = if revision == SegaMapperRevision::Extended {
                    "Sega Extended"
                } else {
                    "Sega Standard"
                };
                (
                    Cartridge::new_sega_image_with_sram(
                        image,
                        [0, 1, 2],
                        0,
                        revision,
                        CartridgeSramSize::KiB32,
                    )
                    .map_err(|err| format!("GG Sega mapper error: {err}"))?,
                    label,
                )
            }
            SmsSoftwareMapper::Codemasters => (
                Cartridge::new_codemasters_image(image)
                    .map_err(|err| format!("GG Codemasters mapper error: {err}"))?,
                "Codemasters",
            ),
            SmsSoftwareMapper::Korean => (
                Cartridge::new_korean_image(image)
                    .map_err(|err| format!("GG Korean mapper error: {err}"))?,
                "Korean",
            ),
            SmsSoftwareMapper::Msx => (
                Cartridge::new_msx_image(image)
                    .map_err(|err| format!("GG MSX mapper error: {err}"))?,
                "MSX",
            ),
            SmsSoftwareMapper::Nemesis => (
                Cartridge::new_nemesis_image(image)
                    .map_err(|err| format!("GG Nemesis mapper error: {err}"))?,
                "Nemesis",
            ),
            SmsSoftwareMapper::Janggun => (
                Cartridge::new_janggun_image(image)
                    .map_err(|err| format!("GG Janggun mapper error: {err}"))?,
                "Janggun",
            ),
            SmsSoftwareMapper::FourPak => (
                Cartridge::new_fourpak_image(image)
                    .map_err(|err| format!("GG 4PAK mapper error: {err}"))?,
                "4PAK",
            ),
            SmsSoftwareMapper::KoreanMultiCart(variant) => (
                Cartridge::new_korean_multicart_image(image, variant)
                    .map_err(|err| format!("GG Korean MultiCart mapper error: {err}"))?,
                "Korean MultiCart",
            ),
        };

        // 0xAB: Cartridge enabled (bit 6 = 0), RAM enabled (bit 4 = 0), BIOS/Card/Expansion disabled.
        let inner = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0u8; SYSTEM_RAM_BYTES],
        );
        Ok(Self {
            inner,
            mapper_label,
            bios: valid_bios,
            bios_enabled,
        })
    }

    pub const fn mapper_label(&self) -> &'static str {
        self.mapper_label
    }

    pub const fn bios_enabled(&self) -> bool {
        self.bios_enabled
    }

    pub fn set_bios_enabled(&mut self, enabled: bool) {
        self.bios_enabled = enabled && self.bios.is_some();
    }

    #[inline]
    pub fn read(&self, address: u16) -> u8 {
        if self.bios_enabled
            && let Some(bios) = self.bios.as_deref()
            && usize::from(address) < bios.len()
        {
            return bios[usize::from(address)];
        }
        match self.inner.read(address) {
            BusRead::Driven(b) => b,
            BusRead::OpenBus | BusRead::Unmapped => 0xFF,
        }
    }

    #[inline]
    pub fn write(&mut self, address: u16, value: u8) {
        let _ = self.inner.write(address, value);
    }

    #[inline]
    pub fn write_memory_control_port(&mut self, value: u8) {
        // On Game Gear hardware, Port $3E bit 3 (0x08) disables the 1 KiB boot ROM once set.
        // Without a boot ROM loaded, keep cartridge slot and 8 KiB work RAM permanently enabled.
        if self.bios.is_some() && (value & 0x08) != 0 {
            self.bios_enabled = false;
        }
    }

    pub fn system_ram(&self) -> &[u8; SYSTEM_RAM_BYTES] {
        self.inner.system_ram()
    }

    pub fn cartridge_sram(&self) -> Option<&[u8]> {
        self.inner.cartridge().cartridge_sram()
    }

    pub fn load_cartridge_sram(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.inner
            .load_cartridge_sram(bytes)
            .map_err(|err| format!("Falha ao carregar SRAM GG: {err}"))
    }

    pub fn snapshot(&self) -> SmsMemorySnapshot {
        self.inner.snapshot()
    }

    pub fn restore_snapshot(&mut self, snapshot: &SmsMemorySnapshot) -> Result<(), String> {
        self.inner
            .restore_snapshot(snapshot)
            .map_err(|err| format!("Falha ao restaurar snapshot de memória GG: {err:?}"))
    }
}
