use crate::{HostSampleFormat, OutputError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EndpointFormat {
    channels: usize,
    block_align: usize,
    bytes_per_sample: usize,
    sample_format: HostSampleFormat,
}

impl EndpointFormat {
    pub(crate) fn new(
        channels: u16,
        block_align: u32,
        channel_mask: u32,
        sample_format: HostSampleFormat,
    ) -> Result<Self, OutputError> {
        let channels = usize::from(channels);
        let block_align = block_align as usize;

        if channels < 2 || block_align == 0 || !block_align.is_multiple_of(channels) {
            return Err(OutputError::Format(
                "endpoint must have at least two channels and an integral frame size".into(),
            ));
        }

        if (channel_mask == 0 && channels > 2)
            || (channel_mask != 0
                && (channel_mask.count_ones() as usize != channels || channel_mask & 0x3 != 0x3))
        {
            return Err(OutputError::Format(
                "endpoint channel mask must contain front-left and front-right positions".into(),
            ));
        }

        let bytes_per_sample = block_align / channels;
        let expected_bytes = match sample_format {
            HostSampleFormat::Float32 => 4,
            HostSampleFormat::Float64 => 8,
            HostSampleFormat::PcmInteger {
                valid_bits,
                container_bytes,
            } => {
                let container_bits = u16::from(container_bytes) * 8;
                if valid_bits == 0
                    || valid_bits > container_bits
                    || !(1..=4).contains(&container_bytes)
                    || (valid_bits == 8 && container_bytes != 1)
                    || (valid_bits > 8 && container_bytes == 1)
                {
                    return Err(OutputError::Format(
                        "unsupported integer PCM valid/container bit layout".into(),
                    ));
                }
                usize::from(container_bytes)
            }
        };

        if bytes_per_sample != expected_bytes {
            return Err(OutputError::Format(
                "endpoint block alignment does not match its sample format".into(),
            ));
        }

        Ok(Self {
            channels,
            block_align,
            bytes_per_sample,
            sample_format,
        })
    }

    pub(crate) fn block_align(self) -> usize {
        self.block_align
    }
}

/// Encodes mono frames into the endpoint's interleaved format.
///
/// Front-left and front-right receive the same sample. Any additional endpoint
/// channels are explicitly silent. No gain, pan, normalization, or filtering is
/// applied. Integer endpoint formats are saturated only as required by their
/// finite numeric representation; the returned count records out-of-range
/// source samples.
#[cfg(test)]
pub(crate) fn encode_mono(
    mono: &[f32],
    output: &mut [u8],
    format: EndpointFormat,
) -> Result<u64, OutputError> {
    let expected = mono
        .len()
        .checked_mul(format.block_align)
        .ok_or_else(|| OutputError::Format("PCM output size overflow".into()))?;
    if output.len() != expected {
        return Err(OutputError::Format(format!(
            "PCM output buffer length mismatch: expected {expected}, got {}",
            output.len()
        )));
    }

    for (index, sample) in mono.iter().copied().enumerate() {
        if !sample.is_finite() {
            return Err(OutputError::NonFiniteInput { index });
        }
    }

    let mut out_of_range_samples = 0_u64;
    for (frame_index, sample) in mono.iter().copied().enumerate() {
        if !(-1.0..=1.0).contains(&sample) {
            out_of_range_samples = out_of_range_samples.saturating_add(1);
        }

        let frame_start = frame_index * format.block_align;
        for channel in 0..format.channels {
            let value = if channel < 2 { sample } else { 0.0 };
            let sample_start = frame_start + channel * format.bytes_per_sample;
            let sample_end = sample_start + format.bytes_per_sample;
            encode_sample(
                value,
                format.sample_format,
                &mut output[sample_start..sample_end],
            );
        }
    }

    Ok(out_of_range_samples)
}

/// Encodes stereo `[left, right]` frames into the endpoint's interleaved format.
///
/// Front-left receives `frame[0]`, front-right receives `frame[1]`, and any
/// additional endpoint channels are explicitly silent.
pub(crate) fn encode_stereo(
    stereo: &[[f32; 2]],
    output: &mut [u8],
    format: EndpointFormat,
) -> Result<u64, OutputError> {
    let expected = stereo
        .len()
        .checked_mul(format.block_align)
        .ok_or_else(|| OutputError::Format("PCM output size overflow".into()))?;
    if output.len() != expected {
        return Err(OutputError::Format(format!(
            "PCM output buffer length mismatch: expected {expected}, got {}",
            output.len()
        )));
    }

    let mut out_of_range_samples = 0_u64;
    for (frame_index, [left, right]) in stereo.iter().copied().enumerate() {
        if !left.is_finite() {
            return Err(OutputError::NonFiniteInput {
                index: frame_index * 2,
            });
        }
        if !right.is_finite() {
            return Err(OutputError::NonFiniteInput {
                index: frame_index * 2 + 1,
            });
        }
        if !(-1.0..=1.0).contains(&left) {
            out_of_range_samples = out_of_range_samples.saturating_add(1);
        }
        if !(-1.0..=1.0).contains(&right) {
            out_of_range_samples = out_of_range_samples.saturating_add(1);
        }

        let frame_start = frame_index * format.block_align;
        for channel in 0..format.channels {
            let value = match channel {
                0 => left,
                1 => right,
                _ => 0.0,
            };
            let sample_start = frame_start + channel * format.bytes_per_sample;
            let sample_end = sample_start + format.bytes_per_sample;
            encode_sample(
                value,
                format.sample_format,
                &mut output[sample_start..sample_end],
            );
        }
    }

    Ok(out_of_range_samples)
}

fn encode_sample(sample: f32, format: HostSampleFormat, output: &mut [u8]) {
    match format {
        HostSampleFormat::Float32 => output.copy_from_slice(&sample.to_le_bytes()),
        HostSampleFormat::Float64 => output.copy_from_slice(&f64::from(sample).to_le_bytes()),
        HostSampleFormat::PcmInteger {
            valid_bits: 8,
            container_bytes: 1,
        } => {
            let value = ((sample.clamp(-1.0, 1.0) + 1.0) * 127.5).round() as u8;
            output[0] = value;
        }
        HostSampleFormat::PcmInteger {
            valid_bits,
            container_bytes,
        } => {
            let max_value = (1_i64 << (valid_bits - 1)) - 1;
            let min_value = -(1_i64 << (valid_bits - 1));
            let clamped = sample.clamp(-1.0, 1.0);
            let signed_value = if clamped <= -1.0 {
                min_value
            } else {
                (f64::from(clamped) * max_value as f64)
                    .round()
                    .clamp(min_value as f64, max_value as f64) as i64
            };
            let container_bits = u32::from(container_bytes) * 8;
            let stored_value = signed_value << (container_bits - u32::from(valid_bits));
            let bytes = stored_value.to_le_bytes();
            output.copy_from_slice(&bytes[..usize::from(container_bytes)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{EndpointFormat, encode_mono};
    use crate::HostSampleFormat;

    #[test]
    fn float32_stereo_output_duplicates_each_sample_bit_exactly() {
        let format = EndpointFormat::new(2, 8, 0x3, HostSampleFormat::Float32).unwrap();
        let input = [0.0_f32, 0.25, -0.5, 1.0, -1.0];
        let mut output = vec![0_u8; input.len() * format.block_align()];

        assert_eq!(encode_mono(&input, &mut output, format), Ok(0));

        for (index, sample) in input.iter().copied().enumerate() {
            let frame = &output[index * 8..(index + 1) * 8];
            let left = f32::from_le_bytes(frame[0..4].try_into().unwrap());
            let right = f32::from_le_bytes(frame[4..8].try_into().unwrap());
            assert_eq!(left.to_bits(), sample.to_bits());
            assert_eq!(right.to_bits(), sample.to_bits());
        }
    }

    #[test]
    fn multichannel_output_duplicates_front_pair_and_silences_other_channels() {
        let format = EndpointFormat::new(6, 24, 0x3f, HostSampleFormat::Float32).unwrap();
        let mut output = [0_u8; 24];

        encode_mono(&[0.375], &mut output, format).unwrap();

        let (sample_bytes, remainder) = output.as_chunks::<4>();
        assert!(remainder.is_empty());
        let samples: Vec<f32> = sample_bytes
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        assert_eq!(samples[0].to_bits(), 0.375_f32.to_bits());
        assert_eq!(samples[1].to_bits(), 0.375_f32.to_bits());
        assert_eq!(&samples[2..], &[0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn float32_out_of_range_samples_are_preserved_without_master_gain() {
        let format = EndpointFormat::new(2, 8, 0x3, HostSampleFormat::Float32).unwrap();
        let input = [1.5_f32, -1.5];
        let mut output = [0_u8; 16];

        assert_eq!(encode_mono(&input, &mut output, format), Ok(2));

        let left_0 = f32::from_le_bytes(output[0..4].try_into().unwrap());
        let right_0 = f32::from_le_bytes(output[4..8].try_into().unwrap());
        let left_1 = f32::from_le_bytes(output[8..12].try_into().unwrap());
        let right_1 = f32::from_le_bytes(output[12..16].try_into().unwrap());
        assert_eq!(left_0, 1.5);
        assert_eq!(right_0, 1.5);
        assert_eq!(left_1, -1.5);
        assert_eq!(right_1, -1.5);
    }

    #[test]
    fn integer_stereo_channels_receive_identical_quantized_samples() {
        let format = EndpointFormat::new(
            2,
            4,
            0x3,
            HostSampleFormat::PcmInteger {
                valid_bits: 16,
                container_bytes: 2,
            },
        )
        .unwrap();
        let mut output = [0_u8; 4];

        encode_mono(&[0.5], &mut output, format).unwrap();

        assert_eq!(&output[0..2], &output[2..4]);
        assert_eq!(i16::from_le_bytes([output[0], output[1]]), 16_384);
    }

    #[test]
    fn twenty_four_valid_bits_in_a_thirty_two_bit_container_are_left_aligned() {
        let format = EndpointFormat::new(
            2,
            8,
            0x3,
            HostSampleFormat::PcmInteger {
                valid_bits: 24,
                container_bytes: 4,
            },
        )
        .unwrap();
        let mut output = [0_u8; 8];

        encode_mono(&[0.5], &mut output, format).unwrap();

        assert_eq!(&output[0..4], &output[4..8]);
        assert_eq!(
            i32::from_le_bytes(output[0..4].try_into().unwrap()),
            0x4000_0000
        );
    }

    #[test]
    fn invalid_output_length_is_rejected_without_partial_mutation() {
        let format = EndpointFormat::new(2, 8, 0x3, HostSampleFormat::Float32).unwrap();
        let mut output = [0x7f_u8; 7];

        assert!(encode_mono(&[0.25], &mut output, format).is_err());
        assert_eq!(output, [0x7f; 7]);
    }

    #[test]
    fn non_finite_input_is_rejected_without_partial_mutation() {
        let format = EndpointFormat::new(2, 8, 0x3, HostSampleFormat::Float32).unwrap();
        let mut output = [0x7f_u8; 8];

        assert!(encode_mono(&[f32::NAN], &mut output, format).is_err());
        assert_eq!(output, [0x7f; 8]);
    }

    #[test]
    fn channel_mask_without_front_left_and_right_is_rejected() {
        assert!(EndpointFormat::new(2, 8, 0x4, HostSampleFormat::Float32).is_err());
    }

    #[test]
    fn multichannel_endpoint_without_speaker_mask_is_rejected() {
        assert!(EndpointFormat::new(6, 24, 0, HostSampleFormat::Float32).is_err());
    }

    #[test]
    fn integer_out_of_range_samples_are_counted_and_saturated() {
        let format = EndpointFormat::new(
            2,
            4,
            0x3,
            HostSampleFormat::PcmInteger {
                valid_bits: 16,
                container_bytes: 2,
            },
        )
        .unwrap();
        let mut output = [0_u8; 8];

        assert_eq!(encode_mono(&[1.5, -1.5], &mut output, format), Ok(2));
        assert_eq!(i16::from_le_bytes([output[0], output[1]]), i16::MAX);
        assert_eq!(i16::from_le_bytes([output[4], output[5]]), i16::MIN);
    }
}
