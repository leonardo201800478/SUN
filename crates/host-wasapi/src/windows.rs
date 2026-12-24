use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc::sync_channel};
use std::thread::{self, JoinHandle};

use rtrb::{Consumer, Producer, RingBuffer};
use wasapi::{
    AudioClient, AudioRenderClient, DeviceEnumerator, Direction, Handle, SampleType, StreamMode,
    TimingMode, WasapiError, WaveFormat, deinitialize, initialize_mta,
};

use crate::format::{EndpointFormat, encode_mono};
use crate::{
    HostSampleFormat, LatencyMode, OutputConfig, OutputError, OutputInfo, OutputStats,
    OutputStatus, WriteReport,
};

struct WorkerStats {
    underrun_frames: AtomicU64,
    overflow_frames: AtomicU64,
    rendered_frames: AtomicU64,
    out_of_range_samples: AtomicU64,
}

impl WorkerStats {
    fn new() -> Self {
        Self {
            underrun_frames: AtomicU64::new(0),
            overflow_frames: AtomicU64::new(0),
            rendered_frames: AtomicU64::new(0),
            out_of_range_samples: AtomicU64::new(0),
        }
    }
}

struct InitializedAudio {
    client: AudioClient,
    render: AudioRenderClient,
    event: Handle,
    endpoint_format: EndpointFormat,
    info: OutputInfo,
    mono_buffer: Vec<f32>,
    output_buffer: Vec<u8>,
}

struct ComGuard;

impl ComGuard {
    fn initialize() -> Result<Self, OutputError> {
        let result = initialize_mta();
        if result.is_err() {
            return Err(OutputError::WorkerFailed(format!(
                "CoInitializeEx failed with HRESULT {result:?}"
            )));
        }
        Ok(Self)
    }
}

#[allow(unsafe_code)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        // SAFETY: `ComGuard` is created only after `initialize_mta` succeeds,
        // and is dropped on this same worker thread after all WASAPI objects
        // created in the apartment have been dropped.
        unsafe { deinitialize() };
    }
}

pub struct WasapiOutput {
    producer: Producer<f32>,
    config: OutputConfig,
    info: OutputInfo,
    stop_requested: Arc<AtomicBool>,
    status: Arc<AtomicU8>,
    stats: Arc<WorkerStats>,
    last_error: Arc<Mutex<Option<String>>>,
    worker: Option<JoinHandle<()>>,
}

impl WasapiOutput {
    /// Opens the current default render endpoint and starts its WASAPI worker.
    ///
    /// The worker owns all COM/WASAPI objects. PCM is submitted through a
    /// bounded lock-free SPSC queue; this method blocks only during startup.
    pub fn new(config: OutputConfig) -> Result<Self, OutputError> {
        if config.ring_capacity_frames < 2
            || config.ring_capacity_frames > 1_048_576
            || config.event_timeout_ms == 0
            || config.event_timeout_ms > 1_000
        {
            return Err(OutputError::InvalidConfig);
        }

        let (producer, consumer) = RingBuffer::new(config.ring_capacity_frames);
        let (startup_tx, startup_rx) = sync_channel(1);
        let stop_requested = Arc::new(AtomicBool::new(false));
        let status = Arc::new(AtomicU8::new(OutputStatus::Starting as u8));
        let stats = Arc::new(WorkerStats::new());
        let last_error = Arc::new(Mutex::new(None));

        let worker_stop = Arc::clone(&stop_requested);
        let worker_status = Arc::clone(&status);
        let worker_stats = Arc::clone(&stats);
        let worker_error = Arc::clone(&last_error);
        let worker = thread::Builder::new()
            .name("sun-wasapi-render".to_owned())
            .spawn(move || {
                worker_main(
                    consumer,
                    config,
                    worker_stop,
                    worker_status,
                    worker_stats,
                    worker_error,
                    startup_tx,
                );
            })
            .map_err(|error| OutputError::WorkerStart(error.to_string()))?;

        let info = match startup_rx.recv() {
            Ok(Ok(info)) => info,
            Ok(Err(error)) => {
                let _ = worker.join();
                return Err(error);
            }
            Err(error) => {
                let _ = worker.join();
                return Err(OutputError::WorkerStart(error.to_string()));
            }
        };

        if producer.is_abandoned() {
            let _ = worker.join();
            return Err(OutputError::WorkerStart(
                "WASAPI worker exited during startup".to_owned(),
            ));
        }

        Ok(Self {
            producer,
            config,
            info,
            stop_requested,
            status,
            stats,
            last_error,
            worker: Some(worker),
        })
    }

    /// Writes mono f32 PCM without blocking. Samples are duplicated to the
    /// endpoint's front-left and front-right channels by the render worker.
    pub fn try_write_mono(&mut self, samples: &[f32]) -> Result<WriteReport, OutputError> {
        if self.status() != OutputStatus::Running || self.producer.is_abandoned() {
            return Err(self.worker_error_or_stopped());
        }

        for (index, sample) in samples.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(OutputError::NonFiniteInput { index });
            }
        }

        let (accepted, remainder) = self.producer.push_partial_slice(samples);
        let dropped_frames = remainder.len();
        if dropped_frames > 0 {
            self.stats
                .overflow_frames
                .fetch_add(dropped_frames as u64, Ordering::Relaxed);
        }

        Ok(WriteReport {
            accepted_frames: accepted.len(),
            dropped_frames,
        })
    }

    pub fn info(&self) -> Option<OutputInfo> {
        Some(self.info)
    }

    pub fn status(&self) -> OutputStatus {
        match self.status.load(Ordering::Acquire) {
            value if value == OutputStatus::Starting as u8 => OutputStatus::Starting,
            value if value == OutputStatus::Running as u8 => OutputStatus::Running,
            value if value == OutputStatus::Stopped as u8 => OutputStatus::Stopped,
            _ => OutputStatus::Failed,
        }
    }

    pub fn stats(&self) -> OutputStats {
        OutputStats {
            status: self.status(),
            queued_frames: self.config.ring_capacity_frames - self.producer.slots(),
            underrun_frames: self.stats.underrun_frames.load(Ordering::Relaxed),
            overflow_frames: self.stats.overflow_frames.load(Ordering::Relaxed),
            rendered_frames: self.stats.rendered_frames.load(Ordering::Relaxed),
            out_of_range_samples: self.stats.out_of_range_samples.load(Ordering::Relaxed),
        }
    }

    /// Requests shutdown and joins the worker. The event wait is bounded by
    /// OutputConfig::event_timeout_ms, so shutdown does not depend on new PCM.
    pub fn stop(&mut self) -> Result<(), OutputError> {
        self.stop_requested.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.join().map_err(|_| OutputError::WorkerPanicked)?;
        }

        if self.status() == OutputStatus::Failed {
            return Err(self.worker_error_or_stopped());
        }
        Ok(())
    }

    fn worker_error_or_stopped(&self) -> OutputError {
        let error = self
            .last_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        error.map_or(OutputError::WorkerStopped, OutputError::WorkerFailed)
    }
}

impl Drop for WasapiOutput {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn worker_main(
    mut consumer: Consumer<f32>,
    config: OutputConfig,
    stop_requested: Arc<AtomicBool>,
    status: Arc<AtomicU8>,
    stats: Arc<WorkerStats>,
    last_error: Arc<Mutex<Option<String>>>,
    startup_tx: std::sync::mpsc::SyncSender<Result<OutputInfo, OutputError>>,
) {
    let _com = match ComGuard::initialize() {
        Ok(guard) => guard,
        Err(error) => {
            let message = error.to_string();
            set_worker_error(&last_error, &status, message.clone());
            let _ = startup_tx.send(Err(OutputError::WorkerFailed(message)));
            return;
        }
    };

    let initialized = match initialize_audio() {
        Ok(initialized) => initialized,
        Err(error) => {
            let message = error.to_string();
            set_worker_error(&last_error, &status, message.clone());
            let _ = startup_tx.send(Err(OutputError::WorkerFailed(message)));
            return;
        }
    };

    status.store(OutputStatus::Running as u8, Ordering::Release);
    let _ = startup_tx.send(Ok(initialized.info));

    let InitializedAudio {
        client,
        render,
        event,
        endpoint_format,
        info: _,
        mut mono_buffer,
        mut output_buffer,
    } = initialized;

    let result = RenderLoop {
        client: &client,
        render: &render,
        event: &event,
        endpoint_format,
        consumer: &mut consumer,
        mono_buffer: &mut mono_buffer,
        output_buffer: &mut output_buffer,
        event_timeout_ms: config.event_timeout_ms,
        stop_requested: &stop_requested,
        stats: &stats,
    }
    .run();

    let stop_result = client.stop_stream();
    match result {
        Err(error) => {
            set_worker_error(&last_error, &status, error);
        }
        Ok(()) => {
            if let Err(error) = stop_result {
                set_worker_error(&last_error, &status, error.to_string());
            } else {
                status.store(OutputStatus::Stopped as u8, Ordering::Release);
            }
        }
    }
}

fn initialize_audio() -> Result<InitializedAudio, OutputError> {
    let device = DeviceEnumerator::new()
        .and_then(|enumerator| enumerator.get_default_device(Direction::Render))
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let mut client = device
        .get_iaudioclient()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let wave_format = client
        .get_mixformat()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let (endpoint_format, sample_format, sample_rate, channels, channel_mask) =
        endpoint_format_from_wave_format(&wave_format)?;

    let (default_period_hns, _) = client
        .get_device_period()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;

    let (period_frames, latency_mode) =
        initialize_shared_event_stream(&mut client, &wave_format, default_period_hns)?;

    let buffer_frames = client
        .get_buffer_size()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let stream_latency_100ns = client
        .get_stream_latency()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let event = client
        .set_get_eventhandle()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let render = client
        .get_audiorenderclient()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;

    let output_bytes = usize::try_from(buffer_frames)
        .ok()
        .and_then(|frames| frames.checked_mul(endpoint_format.block_align()))
        .ok_or_else(|| OutputError::Format("WASAPI buffer size overflow".into()))?;
    let mono_buffer = vec![0.0_f32; buffer_frames as usize];
    let output_buffer = vec![0_u8; output_bytes];

    // WASAPI requires the render buffer to be primed before Start().
    render
        .write_to_device(&output_buffer, None)
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    client
        .start_stream()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;

    Ok(InitializedAudio {
        client,
        render,
        event,
        endpoint_format,
        info: OutputInfo {
            sample_rate,
            channels,
            channel_mask,
            sample_format,
            period_frames,
            buffer_frames,
            stream_latency_100ns,
            latency_mode,
        },
        mono_buffer,
        output_buffer,
    })
}

fn initialize_shared_event_stream(
    client: &mut AudioClient,
    wave_format: &WaveFormat,
    default_period_hns: i64,
) -> Result<(u32, LatencyMode), OutputError> {
    if let Ok(periods) = client.get_shared_mode_engine_period(wave_format) {
        if client
            .initialize_shared_audio_stream(wave_format, TimingMode::Events, periods.min)
            .is_ok()
        {
            return Ok((periods.min, LatencyMode::IAudioClient3Minimum));
        }

        if periods.default != periods.min
            && client
                .initialize_shared_audio_stream(wave_format, TimingMode::Events, periods.default)
                .is_ok()
        {
            return Ok((periods.default, LatencyMode::IAudioClient3Default));
        }
    }

    client
        .initialize_client(
            wave_format,
            Direction::Render,
            StreamMode::EventsShared {
                autoconvert: false,
                buffer_duration_hns: default_period_hns,
            },
            None,
        )
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;

    let sample_rate = wave_format.get_samplespersec();
    let period_frames = ((default_period_hns.max(1) as u128 * u128::from(sample_rate))
        / 10_000_000_u128)
        .clamp(1, u128::from(u32::MAX)) as u32;

    Ok((period_frames, LatencyMode::SharedEventsDefault))
}

fn endpoint_format_from_wave_format(
    wave_format: &WaveFormat,
) -> Result<(EndpointFormat, HostSampleFormat, u32, u16, u32), OutputError> {
    let channels = wave_format.get_nchannels();
    let block_align = wave_format.get_blockalign();
    let channel_mask = wave_format.get_dwchannelmask();
    let bits_per_sample = wave_format.get_bitspersample();
    let valid_bits = wave_format.get_validbitspersample();
    let sample_type = wave_format
        .get_subformat()
        .map_err(|error| OutputError::WorkerFailed(error.to_string()))?;
    let bytes_per_sample = if channels == 0 {
        return Err(OutputError::Format("endpoint reports zero channels".into()));
    } else {
        block_align / u32::from(channels)
    };
    if bytes_per_sample.saturating_mul(8) != u32::from(bits_per_sample) {
        return Err(OutputError::Format(
            "WASAPI bit depth does not match endpoint block alignment".into(),
        ));
    }

    let sample_format = match sample_type {
        SampleType::Float if bits_per_sample == 32 && valid_bits == 32 => HostSampleFormat::Float32,
        SampleType::Float if bits_per_sample == 64 && valid_bits == 64 => HostSampleFormat::Float64,
        SampleType::Int => HostSampleFormat::PcmInteger {
            valid_bits,
            container_bytes: u8::try_from(bytes_per_sample)
                .map_err(|_| OutputError::Format("unsupported PCM container size".into()))?,
        },
        _ => {
            return Err(OutputError::Format(format!(
                "unsupported WASAPI mix format: {wave_format:?}"
            )));
        }
    };

    let endpoint_format = EndpointFormat::new(channels, block_align, channel_mask, sample_format)?;

    Ok((
        endpoint_format,
        sample_format,
        wave_format.get_samplespersec(),
        channels,
        channel_mask,
    ))
}

struct RenderLoop<'a> {
    client: &'a AudioClient,
    render: &'a AudioRenderClient,
    event: &'a Handle,
    endpoint_format: EndpointFormat,
    consumer: &'a mut Consumer<f32>,
    mono_buffer: &'a mut [f32],
    output_buffer: &'a mut [u8],
    event_timeout_ms: u32,
    stop_requested: &'a AtomicBool,
    stats: &'a WorkerStats,
}

impl RenderLoop<'_> {
    fn run(self) -> Result<(), String> {
        let Self {
            client,
            render,
            event,
            endpoint_format,
            consumer,
            mono_buffer,
            output_buffer,
            event_timeout_ms,
            stop_requested,
            stats,
        } = self;

        let mut consecutive_event_timeouts = 0_u32;
        while !stop_requested.load(Ordering::Acquire) {
            match event.wait_for_event(event_timeout_ms) {
                Ok(()) => consecutive_event_timeouts = 0,
                Err(WasapiError::EventTimeout) => {
                    if stop_requested.load(Ordering::Acquire) {
                        break;
                    }
                    consecutive_event_timeouts = consecutive_event_timeouts.saturating_add(1);
                    if consecutive_event_timeouts >= 100 {
                        return Err(
                            "WASAPI render event timed out 100 consecutive times".to_owned()
                        );
                    }
                    continue;
                }
                Err(error) => return Err(error.to_string()),
            }

            if stop_requested.load(Ordering::Acquire) {
                break;
            }

            let available_frames = client
                .get_available_space_in_frames()
                .map_err(|error| error.to_string())? as usize;
            let frames = available_frames.min(mono_buffer.len());
            if frames == 0 {
                continue;
            }

            let (_, remainder) = consumer.pop_partial_slice(&mut mono_buffer[..frames]);
            let silence_frames = remainder.len();
            remainder.fill(0.0);
            if silence_frames > 0 {
                stats
                    .underrun_frames
                    .fetch_add(silence_frames as u64, Ordering::Relaxed);
            }

            let output_len = frames * endpoint_format.block_align();
            let out_of_range = encode_mono(
                &mono_buffer[..frames],
                &mut output_buffer[..output_len],
                endpoint_format,
            )
            .map_err(|error| error.to_string())?;
            if out_of_range > 0 {
                stats
                    .out_of_range_samples
                    .fetch_add(out_of_range, Ordering::Relaxed);
            }

            render
                .write_to_device(&output_buffer[..output_len], None)
                .map_err(|error| error.to_string())?;
            stats
                .rendered_frames
                .fetch_add(frames as u64, Ordering::Relaxed);
        }

        Ok(())
    }
}

fn set_worker_error(last_error: &Mutex<Option<String>>, status: &AtomicU8, message: String) {
    *last_error
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(message);
    status.store(OutputStatus::Failed as u8, Ordering::Release);
}
