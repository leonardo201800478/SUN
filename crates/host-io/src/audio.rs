//! CPAL host audio output backed by a lock-free SPSC queue.
//!
//! The CPAL callback performs bounded queue reads, sample conversion and
//! atomic metric updates. It never allocates, locks, logs, waits, or advances
//! emulated time. A future mixer adapter will be the queue producer.

use ringbuf::{HeapCons, HeapProd, HeapRb, traits::*};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioMetrics {
    pub callbacks: u64,
    pub samples_played: u64,
    pub underrun_samples: u64,
    pub overrun_samples: u64,
    pub stream_errors: u64,
}

#[derive(Default)]
struct SharedMetrics {
    callbacks: AtomicU64,
    samples_played: AtomicU64,
    underrun_samples: AtomicU64,
    overrun_samples: AtomicU64,
    stream_errors: AtomicU64,
}

impl SharedMetrics {
    fn snapshot(&self) -> AudioMetrics {
        AudioMetrics {
            callbacks: self.callbacks.load(Ordering::Relaxed),
            samples_played: self.samples_played.load(Ordering::Relaxed),
            underrun_samples: self.underrun_samples.load(Ordering::Relaxed),
            overrun_samples: self.overrun_samples.load(Ordering::Relaxed),
            stream_errors: self.stream_errors.load(Ordering::Relaxed),
        }
    }
}

#[cfg(windows)]
pub struct AudioOutput {
    stream: cpal::Stream,
    producer: HeapProd<f32>,
    metrics: Arc<SharedMetrics>,
    sample_rate: u32,
    channels: u16,
}

#[cfg(windows)]
impl AudioOutput {
    /// Opens the default Windows output device. The stream remains paused;
    /// call play explicitly after host initialization.
    pub fn open_default(queue_samples: usize) -> Result<Self, String> {
        use cpal::traits::{DeviceTrait, HostTrait};

        if queue_samples == 0 {
            return Err("audio queue capacity must be greater than zero".to_owned());
        }
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default audio output device is available".to_owned())?;
        let supported = device
            .default_output_config()
            .map_err(|error| error.to_string())?;
        let sample_rate = supported.sample_rate();
        let channels = supported.channels();
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let metrics = Arc::new(SharedMetrics::default());
        let ring = HeapRb::<f32>::new(queue_samples);
        let (producer, consumer) = ring.split();

        let stream = match sample_format {
            cpal::SampleFormat::F32 => {
                build_f32_stream(&device, config, consumer, Arc::clone(&metrics))?
            }
            cpal::SampleFormat::I16 => {
                build_i16_stream(&device, config, consumer, Arc::clone(&metrics))?
            }
            cpal::SampleFormat::U16 => {
                build_u16_stream(&device, config, consumer, Arc::clone(&metrics))?
            }
            other => return Err(format!("unsupported CPAL output sample format: {other:?}")),
        };
        Ok(Self {
            stream,
            producer,
            metrics,
            sample_rate,
            channels,
        })
    }

    pub fn play(&self) -> Result<(), String> {
        use cpal::traits::StreamTrait;
        self.stream.play().map_err(|error| error.to_string())
    }

    pub fn pause(&self) -> Result<(), String> {
        use cpal::traits::StreamTrait;
        self.stream.pause().map_err(|error| error.to_string())
    }

    /// Queues interleaved floating-point samples and returns the accepted count.
    pub fn push_samples(&mut self, samples: &[f32]) -> usize {
        let mut accepted = 0;
        for sample in samples {
            if self.producer.try_push(sample.clamp(-1.0, 1.0)).is_ok() {
                accepted += 1;
            } else {
                self.metrics.overrun_samples.fetch_add(1, Ordering::Relaxed);
            }
        }
        accepted
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    pub fn channels(&self) -> u16 {
        self.channels
    }
    pub fn metrics(&self) -> AudioMetrics {
        self.metrics.snapshot()
    }
}

#[cfg(windows)]
fn next_sample(consumer: &mut HeapCons<f32>, metrics: &SharedMetrics) -> f32 {
    match consumer.try_pop() {
        Some(sample) => {
            metrics.samples_played.fetch_add(1, Ordering::Relaxed);
            sample
        }
        None => {
            metrics.underrun_samples.fetch_add(1, Ordering::Relaxed);
            0.0
        }
    }
}

#[cfg(windows)]
fn build_f32_stream(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut consumer: HeapCons<f32>,
    metrics: Arc<SharedMetrics>,
) -> Result<cpal::Stream, String> {
    use cpal::traits::DeviceTrait;
    let callback_metrics = Arc::clone(&metrics);
    device
        .build_output_stream(
            config,
            move |output: &mut [f32], _| {
                callback_metrics.callbacks.fetch_add(1, Ordering::Relaxed);
                for sample in output {
                    *sample = next_sample(&mut consumer, &callback_metrics);
                }
            },
            move |_| {
                metrics.stream_errors.fetch_add(1, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn build_i16_stream(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut consumer: HeapCons<f32>,
    metrics: Arc<SharedMetrics>,
) -> Result<cpal::Stream, String> {
    use cpal::traits::DeviceTrait;
    let callback_metrics = Arc::clone(&metrics);
    device
        .build_output_stream(
            config,
            move |output: &mut [i16], _| {
                callback_metrics.callbacks.fetch_add(1, Ordering::Relaxed);
                for sample in output {
                    *sample =
                        (next_sample(&mut consumer, &callback_metrics) * i16::MAX as f32) as i16;
                }
            },
            move |_| {
                metrics.stream_errors.fetch_add(1, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn build_u16_stream(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut consumer: HeapCons<f32>,
    metrics: Arc<SharedMetrics>,
) -> Result<cpal::Stream, String> {
    use cpal::traits::DeviceTrait;
    let callback_metrics = Arc::clone(&metrics);
    device
        .build_output_stream(
            config,
            move |output: &mut [u16], _| {
                callback_metrics.callbacks.fetch_add(1, Ordering::Relaxed);
                for sample in output {
                    let normalized = next_sample(&mut consumer, &callback_metrics);
                    *sample = ((normalized * 0.5 + 0.5) * u16::MAX as f32) as u16;
                }
            },
            move |_| {
                metrics.stream_errors.fetch_add(1, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub struct AudioOutput;

#[cfg(not(windows))]
impl AudioOutput {
    pub fn open_default(_: usize) -> Result<Self, String> {
        Err(
            "CPAL host output is currently enabled only for the primary Windows x64 target"
                .to_owned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::AudioMetrics;

    #[test]
    fn audio_metrics_default_to_zero() {
        assert_eq!(
            AudioMetrics::default(),
            AudioMetrics {
                callbacks: 0,
                samples_played: 0,
                underrun_samples: 0,
                overrun_samples: 0,
                stream_errors: 0,
            }
        );
    }
}
