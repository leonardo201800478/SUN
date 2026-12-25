//! Narrow, side-effect-free decoders for the accepted SMS1 PSG fixture and the
//! owner-authorized software-modeled VDP and system-RAM-control ports.
//!
//! This is not a general SMS I/O map and does not grant bus authorization.
//! It recognizes only the complete 16-bit port addresses and data bytes covered
//! by the N02 fixture plus the canonical low-byte software I/O operations.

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
    Psg(N02PsgWrite),
    VdpData,
    VdpControl,
    MemoryControlSystemRamEnable,
}

impl SmsIoWriteTarget {
    pub(crate) const fn operation_id(self) -> &'static str {
        match self {
            Self::Psg(operation) => operation.operation_id(),
            Self::VdpData => "sms1.vdp.data-write",
            Self::VdpControl => "sms1.vdp.control-write",
            Self::MemoryControlSystemRamEnable => "sms1.memory-control.system-ram-enable",
        }
    }

    pub(crate) const fn is_software_compatibility(self) -> bool {
        matches!(
            self,
            Self::VdpData | Self::VdpControl | Self::MemoryControlSystemRamEnable
        )
    }
}

/// Decode the exact admitted operation class without authorizing it.
/// PSG retains its existing exact 16-bit N02 fixture. VDP and RAM-control
/// ports use the canonical low byte only; high-byte ignore is a software
/// compatibility choice.
pub(crate) const fn decode_sms_io_write(port: u16, data: u8) -> Option<SmsIoWriteTarget> {
    if let Some(psg) = decode_n02_psg_write(port, data) {
        return Some(SmsIoWriteTarget::Psg(psg));
    }
    match port as u8 {
        0xBE => Some(SmsIoWriteTarget::VdpData),
        0xBF => Some(SmsIoWriteTarget::VdpControl),
        0x3E => Some(SmsIoWriteTarget::MemoryControlSystemRamEnable),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SmsIoReadTarget {
    VdpData,
    VdpStatus,
}

/// Decode only the two canonical SMS VDP read ports. Status-port read remains
/// separately blocked because the electrical data-bus drive is unresolved.
pub(crate) const fn decode_sms_io_read(port: u16) -> Option<SmsIoReadTarget> {
    match port as u8 {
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
            Some(SmsIoWriteTarget::MemoryControlSystemRamEnable)
        );
        assert_eq!(
            SmsIoWriteTarget::MemoryControlSystemRamEnable.operation_id(),
            "sms1.memory-control.system-ram-enable"
        );
        assert_eq!(decode_sms_io_write(0x1280, 0xA5), None);
        assert_eq!(decode_sms_io_write(0xA13F, 0xBB), None);
        assert_eq!(decode_sms_io_write(0x127E, 0x9F), None);
        assert_eq!(decode_sms_io_read(0xAABE), Some(SmsIoReadTarget::VdpData));
        assert_eq!(decode_sms_io_read(0x00BF), Some(SmsIoReadTarget::VdpStatus));
        assert_eq!(decode_sms_io_read(0xA880), None);
    }
}
