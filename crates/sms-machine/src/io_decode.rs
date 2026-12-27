//! Narrow, side-effect-free decoders for the N02 PSG fixture and the admitted
//! SMS1 software-compatibility PSG, VDP, memory-control and controller operations.
//!
//! Decoding does not grant bus authorization. The software PSG path models the
//! SMS write window selected by A7:A6 = 01; its separate opaque authorization
//! is still required before a CPU grant or device effect.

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
    VdpData,
    VdpControl,
    MemoryControlRamAndIoEnable,
    ControllerPortControl,
}

impl SmsIoWriteTarget {
    pub(crate) const fn operation_id(self) -> &'static str {
        match self {
            Self::Psg(operation) => operation.operation_id(),
            Self::PsgSoftwareCompatibility => "sms1.psg.data-write",
            Self::HighPortWriteNoEffect => "sms1.io.high-port-write-no-effect",
            Self::VdpData => "sms1.vdp.data-write",
            Self::VdpControl => "sms1.vdp.control-write",
            Self::MemoryControlRamAndIoEnable => "sms1.memory-control.ram-and-io-enable",
            Self::ControllerPortControl => "sms1.controller.port-control-write",
        }
    }

    pub(crate) const fn is_software_compatibility(self) -> bool {
        matches!(
            self,
            Self::PsgSoftwareCompatibility
                | Self::HighPortWriteNoEffect
                | Self::VdpData
                | Self::VdpControl
                | Self::MemoryControlRamAndIoEnable
                | Self::ControllerPortControl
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
    match port as u8 {
        0xC0..=0xDF => Some(SmsIoWriteTarget::HighPortWriteNoEffect),
        0xBE => Some(SmsIoWriteTarget::VdpData),
        0xBF => Some(SmsIoWriteTarget::VdpControl),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SmsIoReadTarget {
    VdpData,
    VdpStatus,
    ControllerPortA,
    ControllerPortB,
}

/// Decode canonical VDP reads and the SMS controller-port mirror ranges.
/// SMS1 controller A mirrors even low-byte ports $C0-$FE; controller B mirrors
/// odd low-byte ports $C1-$FF. The high address byte is not part of this
/// software-compatibility decode.
pub(crate) const fn decode_sms_io_read(port: u16) -> Option<SmsIoReadTarget> {
    let low = port as u8;
    if low & 0xC1 == 0xC0 {
        return Some(SmsIoReadTarget::ControllerPortA);
    }
    if low & 0xC1 == 0xC1 {
        return Some(SmsIoReadTarget::ControllerPortB);
    }
    match low {
        0xBE => Some(SmsIoReadTarget::VdpData),
        0xBF => Some(SmsIoReadTarget::VdpStatus),
        _ => None,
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
    fn decodes_only_canonical_vdp_low_byte_ports_for_software_compatibility() {
        assert_eq!(
            decode_sms_io_write(0x12BE, 0xA5),
            Some(SmsIoWriteTarget::VdpData)
        );
        assert_eq!(
            decode_sms_io_write(0xFFBF, 0x40),
            Some(SmsIoWriteTarget::VdpControl)
        );
        assert_eq!(
            decode_sms_io_write(0xA13E, 0xBB),
            Some(SmsIoWriteTarget::MemoryControlRamAndIoEnable)
        );
        assert_eq!(
            SmsIoWriteTarget::MemoryControlRamAndIoEnable.operation_id(),
            "sms1.memory-control.ram-and-io-enable"
        );
        assert_eq!(
            decode_sms_io_write(0xA101, 0xFD),
            Some(SmsIoWriteTarget::ControllerPortControl)
        );
        assert_eq!(
            SmsIoWriteTarget::ControllerPortControl.operation_id(),
            "sms1.controller.port-control-write"
        );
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
        assert_eq!(decode_sms_io_write(0x1280, 0xA5), None);
        assert_eq!(
            decode_sms_io_write(0x127E, 0x9F),
            Some(SmsIoWriteTarget::PsgSoftwareCompatibility)
        );
        for low_port in 0x40_u8..=0x7F {
            for data in [0x00, 0x7F, 0x80, 0x9F, 0xFF] {
                assert_eq!(
                    decode_sms_io_write(0xAB00 | u16::from(low_port), data),
                    Some(SmsIoWriteTarget::PsgSoftwareCompatibility),
                    "port={:#06X} data={data:#04X}",
                    0xAB00 | u16::from(low_port)
                );
            }
        }
        for low_port in [0xC0_u8, 0xDF] {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low_port), 0x9F),
                Some(SmsIoWriteTarget::HighPortWriteNoEffect),
                "low port={low_port:#04X}"
            );
        }
        for low_port in [0x80_u8, 0xE0, 0xEF, 0xF0, 0xF2, 0xF3, 0xFF] {
            assert_eq!(
                decode_sms_io_write(0xAB00 | u16::from(low_port), 0x9F),
                None,
                "low port={low_port:#04X}"
            );
        }
        assert_eq!(
            decode_sms_io_write(0xABBE, 0x00),
            Some(SmsIoWriteTarget::VdpData)
        );
        assert_eq!(
            decode_sms_io_write(0xABBF, 0x00),
            Some(SmsIoWriteTarget::VdpControl)
        );
        assert_eq!(decode_sms_io_read(0xAABE), Some(SmsIoReadTarget::VdpData));
        assert_eq!(decode_sms_io_read(0x00BF), Some(SmsIoReadTarget::VdpStatus));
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
        assert_eq!(decode_sms_io_read(0xA880), None);
    }
}
