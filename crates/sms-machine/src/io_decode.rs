//! Narrow, side-effect-free decoder for the accepted SMS1 N02 PSG fixture.
//!
//! This is not a general SMS I/O map and does not grant bus authorization.
//! It recognizes only the complete 16-bit port addresses and data bytes covered
//! by the software-visible N02 compatibility fixture.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum N02PsgWrite {
    Tone0VolumeLatch,
    Tone0VolumeData { attenuation: u8 },
}

impl N02PsgWrite {
    pub(crate) const fn operation_id(self) -> &'static str {
        match self {
            Self::Tone0VolumeLatch => "sms1.psg.n02.tone0-volume-latch",
            Self::Tone0VolumeData { .. } => "sms1.psg.n02.tone0-volume-data",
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
        0x00 | 0x05 | 0x0A => Some(N02PsgWrite::Tone0VolumeData {
            attenuation: data,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{N02PsgWrite, decode_n02_psg_write};

    #[test]
    fn decodes_only_the_two_exact_full_addresses() {
        for port in [0x9F7E, 0x9F7F] {
            assert_eq!(decode_n02_psg_write(port, 0x9F), Some(N02PsgWrite::Tone0VolumeLatch));
            assert_eq!(
                decode_n02_psg_write(port, 0x05),
                Some(N02PsgWrite::Tone0VolumeData { attenuation: 0x05 })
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
                    0x00 | 0x05 | 0x0A => {
                        Some(N02PsgWrite::Tone0VolumeData { attenuation: data })
                    }
                    _ => None,
                };
                assert_eq!(decode_n02_psg_write(port, data), expected, "data={data:#04X}");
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
            N02PsgWrite::Tone0VolumeData { attenuation: 5 }.operation_id(),
            "sms1.psg.n02.tone0-volume-data"
        );
    }
}
