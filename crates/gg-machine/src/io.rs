//! Sega Game Gear dedicated system I/O registers (`$00..$06`).
//!
//! Hardware register map (Charles MacDonald / SMS Power Game Gear docs):
//! - `$00` (R): Bit 7 = START (0 = pressed, 1 = released), Bit 6 = Region (1 = Export, 0 = Japan), Bit 5 = Standard (0 = NTSC, 1 = PAL), Bits 4..0 = 0.
//! - `$01` (R/W): Ext port parallel data (default `$7F`).
//! - `$02` (R/W): Ext port direction / NMI enable (default `$FF`).
//! - `$03` (R/W): Serial Tx data (default `$00`).
//! - `$04` (R): Serial Rx data (default `$FF`).
//! - `$05` (R/W): Serial control/status (default `$00`).
//! - `$06` (W): PSG stereo panning mask (bits 7..4 = Left ch 3..0, bits 3..0 = Right ch 3..0; default `$FF` = all channels active on both Left and Right).

/// Game Gear hardware region bit exposed on Port `$00` bit 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GgRegion {
    /// Export / International (`$00` bit 6 = 1).
    #[default]
    Export,
    /// Domestic Japan (`$00` bit 6 = 0).
    Japan,
}

impl GgRegion {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Export => "Game Gear Export (NTSC 60 Hz)",
            Self::Japan => "Game Gear Japão (NTSC 60 Hz)",
        }
    }
}

/// Dedicated Game Gear system registers (`$00..$06`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GgSystemRegisters {
    pub region: GgRegion,
    pub start_pressed: bool,
    pub ext_data: u8,
    pub ext_direction: u8,
    pub serial_tx: u8,
    pub serial_rx: u8,
    pub serial_control: u8,
    /// Port `$06` stereo panning mask (`0xFF` = all 4 PSG channels enabled on both L and R).
    pub psg_stereo: u8,
}

impl GgSystemRegisters {
    pub const fn new(region: GgRegion) -> Self {
        Self {
            region,
            start_pressed: false,
            ext_data: 0x7F,
            ext_direction: 0xFF,
            serial_tx: 0x00,
            serial_rx: 0xFF,
            serial_control: 0x00,
            psg_stereo: 0xFF,
        }
    }

    /// Read Game Gear port `$00..=$06`. Returns `None` for ports outside `$00..=$06`.
    #[inline]
    pub const fn read_port(&self, port: u8) -> Option<u8> {
        match port {
            0x00 => {
                let mut val = 0x00_u8;
                if !self.start_pressed {
                    val |= 0x80;
                }
                if matches!(self.region, GgRegion::Export) {
                    val |= 0x40;
                }
                // Bit 5 = 0 (NTSC 60 Hz standard on all Game Gear units).
                Some(val)
            }
            0x01 => Some(self.ext_data),
            0x02 => Some(self.ext_direction),
            0x03 => Some(self.serial_tx),
            0x04 => Some(self.serial_rx),
            0x05 => Some(self.serial_control),
            0x06 => Some(0xFF), // Write-only stereo register reads back $FF.
            _ => None,
        }
    }

    /// Write Game Gear port `$00..=$06`. Returns `true` if handled.
    #[inline]
    pub fn write_port(&mut self, port: u8, value: u8) -> bool {
        match port {
            0x00 => true, // Read-only status port.
            0x01 => {
                self.ext_data = value & 0x7F;
                true
            }
            0x02 => {
                self.ext_direction = value;
                true
            }
            0x03 => {
                self.serial_tx = value;
                true
            }
            0x04 => true, // Read-only serial Rx.
            0x05 => {
                // Only writable bits 7..3 (baud/mode); status bits 2..0 stay clear in idle.
                self.serial_control = value & 0xF8;
                true
            }
            0x06 => {
                self.psg_stereo = value;
                true
            }
            _ => false,
        }
    }
}
