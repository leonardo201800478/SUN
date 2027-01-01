//! Narrow, side-effect-free decoders for the N02 PSG fixture and the admitted
//! SMS1 software-compatibility PSG, VDP, memory-control and controller operations.
//!
//! Decoding does not grant bus authorization. The software PSG path models the
//! SMS write window selected by A7:A6 = 01; its separate opaque authorization
//! is still required before a CPU grant or device effect.

use sun_sms_vdp::{VdpPort, decode_vdp_port};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum N02PsgWrite {
    Tone0VolumeLatch,
    Tone0VolumeData,
}

impl N02PsgWrite {
    pub(crate) const fn operation_id(self) -> &'static str {
        match self {
            Self::Tone0VolumeLatch => "sms1.psg.n02.tone0-volume-latch",
            Self::Tone0VolumeData => "sms1.psg.n02.tone0-volume-data",
        }
    }
}

/// Decode one exact N02 write without mutating device or bus state.
///
/// FACT: these complete addresses and bytes are the bounded N02 software
/// fixture. This function deliberately does not recognize mirrors, partial
/// port masks, other PSG registers, or the broader observed PSG port range.
pub(crate) const fn decode_n02_psg_write(port: u16, data: u8) -> Option<N02PsgWrite> {
    if !matches!(port, 0x9F7E | 0x9F7F) {
        return None;
    }

    match data {
        0x9F => Some(N02PsgWrite::Tone0VolumeLatch),
        0x00 | 0x05 | 0x0A => Some(N02PsgWrite::Tone0VolumeData),
        _ => None,
    }
}

/// One admitted software I/O write target. Decoding is side-effect free;
/// a separate opaque authorization is still required before the CPU grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SmsIoWriteTarget {
    /// Exact physical-hardware N02 fixture retained independently.
    Psg(N02PsgWrite),
    /// SMS1 software-compatibility PSG write window ($40-$7F, mirrored).
    PsgSoftwareCompatibility,
    /// SMS1 high I/O write window with no selected peripheral effect ($C0-$DF).
    HighPortWriteNoEffect,
    /// Optional Japanese FM ports when no YM2413 device is attached in this software profile.
    FmPortNoEffectWithoutYm2413,
    /// YM2413 register address latch (`$F0`) when YM2413 is attached.
    FmYm2413Address,
    /// YM2413 register data write (`$F1`) when YM2413 is attached.
    FmYm2413Data,
    /// SMS FM audio routing/detection control write (`$F2`) when YM2413 is attached.
    FmAudioControl,
    VdpData,
    VdpControl,
    MemoryControlRamAndIoEnable,
    ControllerPortControl,
    /// SDSC Debug Console control port (`$FC`, write-only diagnostic sink).
    SdscControl,
    /// SDSC Debug Console data port (`$FD`, write-only diagnostic sink).
    SdscData,
}

impl SmsIoWriteTarget {
    pub(crate) const fn operation_id(self) -> &'static str {
        match self {
            Self::Psg(operation) => operation.operation_id(),
            Self::PsgSoftwareCompatibility => "sms1.psg.data-write",
            Self::HighPortWriteNoEffect => "sms1.io.high-port-write-no-effect",
            Self::FmPortNoEffectWithoutYm2413 => "sms1.fm.port-write-no-effect-without-ym2413",
            Self::FmYm2413Address => "sms1.fm.ym2413-address-write",
            Self::FmYm2413Data => "sms1.fm.ym2413-data-write",
            Self::FmAudioControl => "sms1.fm.audio-control-write",
            Self::VdpData => "sms1.vdp.data-write",
            Self::VdpControl => "sms1.vdp.control-write",
            Self::MemoryControlRamAndIoEnable => "sms1.memory-control.ram-and-io-enable",
            Self::ControllerPortControl => "sms1.controller.port-control-write",
            Self::SdscControl => "sms1.sdsc.control-write",
            Self::SdscData => "sms1.sdsc.data-write",
        }
    }

    pub(crate) const fn is_software_compatibility(self) -> bool {
        matches!(
            self,
            Self::PsgSoftwareCompatibility
                | Self::HighPortWriteNoEffect
                | Self::FmPortNoEffectWithoutYm2413
                | Self::FmYm2413Address
                | Self::FmYm2413Data
                | Self::FmAudioControl
                | Self::VdpData
                | Self::VdpControl
                | Self::MemoryControlRamAndIoEnable
                | Self::ControllerPortControl
                | Self::SdscControl
                | Self::SdscData
        )
    }
}

/// Decode the admitted operation class without authorizing it.
/// The exact N02 fixture keeps precedence. For the SMS1 software profile, PSG
/// writes decode on A7:A6 = 01 (low-byte $40-$7F), including $7E/$7F mirrors;
/// the data byte is the SN76489 latch/data protocol and is not pre-filtered.
pub(crate) const fn decode_sms_io_write(port: u16, data: u8) -> Option<SmsIoWriteTarget> {
    if let Some(psg) = decode_n02_psg_write(port, data) {
        return Some(SmsIoWriteTarget::Psg(psg));
    }
    let low = port as u8;
    if low & 0xC1 == 0x00 {
        return Some(SmsIoWriteTarget::MemoryControlRamAndIoEnable);
    }
    if low & 0xC1 == 0x01 {
        return Some(SmsIoWriteTarget::ControllerPortControl);
    }
    if low & 0xC0 == 0x40 {
        return Some(SmsIoWriteTarget::PsgSoftwareCompatibility);
    }
    if low >= 0xF0 && low <= 0xF2 {
        return Some(SmsIoWriteTarget::FmPortNoEffectWithoutYm2413);
    }
    // SDSC Debug Console (write-only): $FC control, $FD data. The high
    // address byte is ignored, matching the other SMS low-byte decodes.
    // No SDSC read operation is admitted; reads keep the pre-existing
    // controller-window decode in decode_sms_io_read (unchanged by this slice).
    if low == 0xFC {
        return Some(SmsIoWriteTarget::SdscControl);
    }
    if low == 0xFD {
        return Some(SmsIoWriteTarget::SdscData);
    }
    if low >= 0xC0 && low <= 0xDF {
        return Some(SmsIoWriteTarget::HighPortWriteNoEffect);
    }
    match decode_vdp_port(port) {
        Some(VdpPort::Data) => Some(SmsIoWriteTarget::VdpData),
        Some(VdpPort::Control) => Some(SmsIoWriteTarget::VdpControl),
        None => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SmsIoReadTarget {
    VdpVCounter,
    VdpHCounter,
    VdpData,
    VdpStatus,
    ControllerPortA,
    ControllerPortB,
    FmAudioControl,
    /// Low I/O read window `$00-$3F`: open bus on SMS1 profiles, `$FF` on
    /// SMS2 profiles (see `docs/compatibility/SMS_IO_LOW_PORT_READ_WINDOW_20270101.md`).
    LowPortWindow,
}

/// Decode SMS I/O reads using the hardware-visible A7/A6/A0 lines.
/// The high address byte and A1-A5 are ignored by this software-profile decode.
pub(crate) const fn decode_sms_io_read(port: u16) -> Option<SmsIoReadTarget> {
    match decode_vdp_port(port) {
        Some(VdpPort::Data) => Some(SmsIoReadTarget::VdpData),
        Some(VdpPort::Control) => Some(SmsIoReadTarget::VdpStatus),
        None if (port as u8) & 0xC0 == 0x00 => Some(SmsIoReadTarget::LowPortWindow),
        None => match (port as u8) & 0xC1 {
            0x40 => Some(SmsIoReadTarget::VdpVCounter),
            0x41 => Some(SmsIoReadTarget::VdpHCounter),
            0xC0 => Some(SmsIoReadTarget::ControllerPortA),
            0xC1 => Some(SmsIoReadTarget::ControllerPortB),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        N02PsgWrite, SmsIoReadTarget, SmsIoWriteTarget, decode_n02_psg_write, decode_sms_io_read,
        decode_sms_io_write,
    };

    #[test]
    fn decodes_only_the_two_exact_full_addresses() {
        for port in [0x9F7E, 0x9F7F] {
            assert_eq!(
                decode_n02_psg_write(port, 0x9F),
                Some(N02PsgWrite::Tone0VolumeLatch)
            );
            assert_eq!(
                decode_n02_psg_write(port, 0x05),
                Some(N02PsgWrite::Tone0VolumeData)
            );
        }

        for port in 0..=u16::MAX {
            if !matches!(port, 0x9F7E | 0x9F7F) {
                assert_eq!(decode_n02_psg_write(port, 0x9F), None, "port={port:#06X}");
                assert_eq!(decode_n02_psg_write(port, 0x05), None, "port={port:#06X}");
            }
        }
    }

    #[test]
    fn rejects_every_data_byte_outside_the_bounded_fixture() {
        for port in [0x9F7E, 0x9F7F] {
            for data in 0..=u8::MAX {
                let expected = match data {
                    0x9F => Some(N02PsgWrite::Tone0VolumeLatch),
                    0x00 | 0x05 | 0x0A => Some(N02PsgWrite::Tone0VolumeData),
                    _ => None,
                };
                assert_eq!(
                    decode_n02_psg_write(port, data),
                    expected,
                    "data={data:#04X}"
                );
            }
        }
    }

    #[test]
    fn software_sms1_high_output_window_decodes_as_no_effect() {
        for low in 0xC0_u8..=0xDF {
            assert_eq!(
                decode_sms_io_write(u16::from(low), 0x5A),
                Some(SmsIoWriteTarget::HighPortWriteNoEffect),
                "low port={low:#04X}"
            );
        }
        for low in 0xE0_u8..=0xFF {
            if (0xF0..=0xF2).contains(&low) || matches!(low, 0xFC | 0xFD) {
                continue;
            }
            assert_eq!(
                decode_sms_io_write(u16::from(low), 0x5A),
                None,
                "low port={low:#04X}"
            );
        }
        for low in 0x00_u8..=0xBF {
            if (low & 0xC1 == 0x00)
                || (low & 0xC1 == 0x01)
                || (low & 0xC0 == 0x40)
                || matches!(low & 0xC1, 0x80 | 0x81)
            {
                continue;
            }
            assert_eq!(
                decode_sms_io_write(u16::from(low), 0x5A),
                None,
                "low port={low:#04X}"
            );
        }
    }

    #[test]
    fn software_sms1_fm_ports_are_no_effect_only_without_an_ym2413_device() {
        for low in 0xF0_u8..=0xF2 {
            assert_eq!(
                decode_sms_io_write(u16::from(low), 0x5A),
                Some(SmsIoWriteTarget::FmPortNoEffectWithoutYm2413),
                "low port={low:#04X}"
            );
        }
        for low in [0xEF_u8, 0xF3, 0xFF] {
            assert_eq!(
                decode_sms_io_write(u16::from(low), 0x5A),
                None,
                "low port={low:#04X}"
            );
        }
    }

    #[test]
    fn sdsc_debug_console_ports_decode_write_only_in_any_mirror() {
        // $FC control / $FD data, high byte ignored (e.g. $02FC in the field
        // failure). Neighbouring unadmitted ports stay unresolved.
        for high in [0x0000_u16, 0x0200, 0xAB00, 0xFF00] {
            assert_eq!(
                decode_sms_io_write(high | 0xFC, 0x02),
                Some(SmsIoWriteTarget::SdscControl),
                "control mirror={high:#06X}"
            );
            assert_eq!(
                decode_sms_io_write(high | 0xFD, b'Z'),
                Some(SmsIoWriteTarget::SdscData),
                "data mirror={high:#06X}"
            );
        }
        for low in [0xFA_u8, 0xFB, 0xFE, 0xFF] {
            assert_eq!(
                decode_sms_io_write(u16::from(low), 0x5A),
                None,
                "low port={low:#04X} must stay unresolved"
            );
        }
        assert_eq!(
            SmsIoWriteTarget::SdscControl.operation_id(),
            "sms1.sdsc.control-write"
        );
        assert_eq!(
            SmsIoWriteTarget::SdscData.operation_id(),
            "sms1.sdsc.data-write"
        );
        assert!(SmsIoWriteTarget::SdscControl.is_software_compatibility());
        assert!(SmsIoWriteTarget::SdscData.is_software_compatibility());
    }

    #[test]
    fn exposes_stable_operation_ids_without_authorizing_them() {
        assert_eq!(
            N02PsgWrite::Tone0VolumeLatch.operation_id(),
            "sms1.psg.n02.tone0-volume-latch"
        );
        assert_eq!(
            N02PsgWrite::Tone0VolumeData.operation_id(),
            "sms1.psg.n02.tone0-volume-data"
        );
    }

    #[test]
    fn decodes_sms1_io_address_lines_and_all_documented_mirrors() {
        for low in (0x80_u8..=0xBE).step_by(2) {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0xA5),
                Some(SmsIoWriteTarget::VdpData),
                "VDP data write mirror={low:#04X}"
            );
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::VdpData),
                "VDP data read mirror={low:#04X}"
            );
        }
        for low in (0x81_u8..=0xBF).step_by(2) {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0x40),
                Some(SmsIoWriteTarget::VdpControl),
                "VDP control write mirror={low:#04X}"
            );
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::VdpStatus),
                "VDP status read mirror={low:#04X}"
            );
        }
        for low in (0x40_u8..=0x7E).step_by(2) {
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::VdpVCounter),
                "V counter mirror={low:#04X}"
            );
        }
        for low in (0x41_u8..=0x7F).step_by(2) {
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::VdpHCounter),
                "H counter mirror={low:#04X}"
            );
        }
        for low in (0x00_u8..=0x3E).step_by(2) {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0xAB),
                Some(SmsIoWriteTarget::MemoryControlRamAndIoEnable),
                "memory-control mirror={low:#04X}"
            );
        }
        for low in (0x01_u8..=0x3F).step_by(2) {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0xFF),
                Some(SmsIoWriteTarget::ControllerPortControl),
                "controller-control mirror={low:#04X}"
            );
        }
        for low in 0x40_u8..=0x7F {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0x9F),
                Some(SmsIoWriteTarget::PsgSoftwareCompatibility),
                "PSG write mirror={low:#04X}"
            );
        }
        for low in [0xC0_u8, 0xDF] {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0x9F),
                Some(SmsIoWriteTarget::HighPortWriteNoEffect),
                "high-port no-effect mirror={low:#04X}"
            );
        }
        for low in (0xC0_u8..=0xFE).step_by(2) {
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::ControllerPortA),
                "controller A mirror={low:#04X}"
            );
        }
        for low in (0xC1_u8..=0xFF).step_by(2) {
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::ControllerPortB),
                "controller B mirror={low:#04X}"
            );
        }
        // Low read window $00-$3F (memory-control / I/O-port-control reads):
        // open bus on SMS1, $FF on SMS2; the value is selected by profile in
        // the machine layer, the decode only identifies the window.
        for low in 0x00_u8..=0x3F {
            assert_eq!(
                decode_sms_io_read(0xAB00 | u16::from(low)),
                Some(SmsIoReadTarget::LowPortWindow),
                "low-port read window mirror={low:#04X}"
            );
        }
        for low in [0xF0_u8, 0xF1, 0xF2] {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0x9F),
                Some(SmsIoWriteTarget::FmPortNoEffectWithoutYm2413),
                "optional FM no-effect mirror={low:#04X}"
            );
        }
        for low in [0xE0_u8, 0xEF, 0xF3, 0xFF] {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low), 0x9F),
                None,
                "unadmitted output port={low:#04X}"
            );
        }
    }
}
