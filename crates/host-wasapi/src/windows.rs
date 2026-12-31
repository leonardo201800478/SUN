use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc::sync_channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rtrb::{Consumer, Producer, RingBuffer};
use wasapi::{
    AudioClient, AudioRenderClient, DeviceEnumerator, Direction, Handle, SampleType, StreamMode,
    TimingMode, WasapiError, WaveFormat, deinitialize, initialize_mta,
};

use crate::adaptive::{
    AdaptiveBufferPolicy, AdaptiveBufferState, SharedPeriodCapabilities,
    recommended_ring_capacity_frames, select_stable_shared_period,
};
use crate::format::{EndpointFormat, encode_stereo};
use crate::{
    HostSampleFormat, LatencyMode, OutputConfig, OutputError, OutputInfo, OutputStats,
    OutputStatus, WriteReport,
};

struct WorkerStats {
    underrun_frames: AtomicU64,
    overflow_frames: AtomicU64,
    rendered_frames: AtomicU64,
    out_of_range_samples: AtomicU64,
    recent_underrun_frames: AtomicU64,
    peak_queued_frames: AtomicUsize,
    avg_queued_frames: AtomicUsize,
    target_margin_frames: AtomicUsize,
    recovery_count: AtomicU64,
    adaptive_state: AtomicU8,
}

impl WorkerStats {
    fn new() -> Self {
        Self {
            underrun_frames: AtomicU64::new(0),
            overflow_frames: AtomicU64::new(0),
            rendered_frames: AtomicU64::new(0),
            out_of_range_samples: AtomicU64::new(0),
            recent_underrun_frames: AtomicU64::new(0),
            peak_queued_frames: AtomicUsize::new(0),
            avg_queued_frames: AtomicUsize::new(0),
            target_margin_frames: AtomicUsize::new(0),
            recovery_count: AtomicU64::new(0),
            adaptive_state: AtomicU8::new(AdaptiveBufferState::Stable as u8),
        }
    }
}

struct InitializedAudio {
    client: AudioClient,
    render: AudioRenderClient,
    event: Handle,
    endpoint_format: EndpointFormat,
    info: OutputInfo,
    stereo_buffer: Vec<[f32; 2]>,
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
    producer: Producer<[f32; 2]>,
    ring_capacity_frames: usize,
    info: OutputInfo,
    stop_requested: Arc<AtomicBool>,
    status: Arc<AtomicU8>,
    stats: Arc<WorkerStats>,
    last_error: Arc<Mutex<Option<String>>>,
    worker: Option<JoinHandle<()>>,
    mono_scratch: Vec<[f32; 2]>,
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

        // Pre-allocate with a stability-safe floor (scaled to 48 kHz nominal minimum;
        // the adaptive policy scales its safety margin to the negotiated endpoint rate).
        let effective_capacity =
            recommended_ring_capacity_frames(config.ring_capacity_frames, 48_000, 480);
        let (producer, consumer) = RingBuffer::new(effective_capacity);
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
                    effective_capacity,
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
            ring_capacity_frames: effective_capacity,
            info,
            stop_requested,
            status,
            stats,
            last_error,
            worker: Some(worker),
            mono_scratch: Vec::with_capacity(4096),
        })
    }

    /// Writes mono f32 PCM without blocking. Samples are duplicated to the
    /// endpoint's front-left and front-right channels.
    pub fn try_write_mono(&mut self, samples: &[f32]) -> Result<WriteReport, OutputError> {
        if self.status() != OutputStatus::Running || self.producer.is_abandoned() {
            return Err(self.worker_error_or_stopped());
        }

        for (index, sample) in samples.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(OutputError::NonFiniteInput { index });
            }
        }

        self.mono_scratch.clear();
        self.mono_scratch
            .extend(samples.iter().copied().map(|s| [s, s]));
        let (accepted, remainder) = self.producer.push_partial_slice(&self.mono_scratch);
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

    /// Writes true stereo `[left, right]` f32 PCM frames without blocking.
    pub fn try_write_stereo(&mut self, frames: &[[f32; 2]]) -> Result<WriteReport, OutputError> {
        if self.status() != OutputStatus::Running || self.producer.is_abandoned() {
            return Err(self.worker_error_or_stopped());
        }

        for (index, [left, right]) in frames.iter().copied().enumerate() {
            if !left.is_finite() {
                return Err(OutputError::NonFiniteInput { index: index * 2 });
            }
            if !right.is_finite() {
                return Err(OutputError::NonFiniteInput {
                    index: index * 2 + 1,
                });
            }
        }

        let (accepted, remainder) = self.producer.push_partial_slice(frames);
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
            queued_frames: self.ring_capacity_frames - self.producer.slots(),
            underrun_frames: self.stats.underrun_frames.load(Ordering::Relaxed),
            overflow_frames: self.stats.overflow_frames.load(Ordering::Relaxed),
            rendered_frames: self.stats.rendered_frames.load(Ordering::Relaxed),
            out_of_range_samples: self.stats.out_of_range_samples.load(Ordering::Relaxed),
            recent_underrun_frames: self.stats.recent_underrun_frames.load(Ordering::Relaxed),
            peak_queued_frames: self.stats.peak_queued_frames.load(Ordering::Relaxed),
            avg_queued_frames: self.stats.avg_queued_frames.load(Ordering::Relaxed),
            target_margin_frames: self.stats.target_margin_frames.load(Ordering::Relaxed),
            recovery_count: self.stats.recovery_count.load(Ordering::Relaxed),
            adaptive_state: AdaptiveBufferState::from_u8(
                self.stats.adaptive_state.load(Ordering::Relaxed),
            ),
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

#[allow(clippy::too_many_arguments)]
fn worker_main(
    mut consumer: Consumer<[f32; 2]>,
    config: OutputConfig,
    ring_capacity_frames: usize,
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

    let mut current_audio = match initialize_audio() {
        Ok(initialized) => initialized,
        Err(error) => {
            let message = error.to_string();
            set_worker_error(&last_error, &status, message.clone());
            let _ = startup_tx.send(Err(OutputError::WorkerFailed(message)));
            return;
        }
    };

    let mut policy = AdaptiveBufferPolicy::new(
        current_audio.info.sample_rate,
        current_audio.info.period_frames,
        ring_capacity_frames,
    );
    stats
        .target_margin_frames
        .store(policy.target_margin_frames(), Ordering::Relaxed);
    status.store(OutputStatus::Running as u8, Ordering::Release);
    let _ = startup_tx.send(Ok(current_audio.info));

    loop {
        let run_result = {
            let InitializedAudio {
                ref client,
                ref render,
                ref event,
                endpoint_format,
                info: _,
                ref mut stereo_buffer,
                ref mut output_buffer,
            } = current_audio;

            RenderLoop {
                client,
                render,
                event,
                endpoint_format,
                consumer: &mut consumer,
                stereo_buffer,
                output_buffer,
                event_timeout_ms: config.event_timeout_ms,
                stop_requested: &stop_requested,
                stats: &stats,
                policy: &mut policy,
            }
            .run()
        };

        let _ = current_audio.client.stop_stream();

        if stop_requested.load(Ordering::Acquire) {
            status.store(OutputStatus::Stopped as u8, Ordering::Release);
            return;
        }

        match run_result {
            Ok(()) => {
                status.store(OutputStatus::Stopped as u8, Ordering::Release);
                return;
            }
            Err(_render_error) => {
                // Automatic endpoint recovery (e.g. device disconnected, default changed,
                // endpoint invalidated, or system resume from sleep). Never blocks CHRONOS.
                stats
                    .adaptive_state
                    .store(AdaptiveBufferState::Recovering as u8, Ordering::Relaxed);
                let mut recovered = None;
                let mut backoff_ms = 50_u64;
                for _attempt in 0..20 {
                    if stop_requested.load(Ordering::Acquire) {
                        status.store(OutputStatus::Stopped as u8, Ordering::Release);
                        return;
                    }
                    // Sleep in small slices so stop_requested is observed promptly.
                    let mut waited = 0_u64;
                    while waited < backoff_ms && !stop_requested.load(Ordering::Acquire) {
                        let step = (backoff_ms - waited).min(25);
                        thread::sleep(Duration::from_millis(step));
                        waited += step;
                    }
                    if stop_requested.load(Ordering::Acquire) {
                        status.store(OutputStatus::Stopped as u8, Ordering::Release);
                        return;
                    }
                    if let Ok(reinit) = initialize_audio() {
                        recovered = Some(reinit);
                        break;
                    }
                    backoff_ms = (backoff_ms * 2).min(500);
                }

                if let Some(reinit) = recovered {
                    stats.recovery_count.fetch_add(1, Ordering::Relaxed);
                    policy = AdaptiveBufferPolicy::new(
                        reinit.info.sample_rate,
                        reinit.info.period_frames,
                        ring_capacity_frames,
                    );
                    stats
                        .target_margin_frames
                        .store(policy.target_margin_frames(), Ordering::Relaxed);
                    stats
                        .adaptive_state
                        .store(policy.state() as u8, Ordering::Relaxed);
                    current_audio = reinit;
                } else {
                    set_worker_error(
                        &last_error,
                        &status,
                        "WASAPI endpoint lost and could not recover after 20 attempts".to_owned(),
                    );
                    return;
                }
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
    let stereo_buffer = vec![[0.0_f32; 2]; buffer_frames as usize];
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
        stereo_buffer,
        output_buffer,
    })
}

fn initialize_shared_event_stream(
    client: &mut AudioClient,
    wave_format: &WaveFormat,
    default_period_hns: i64,
) -> Result<(u32, LatencyMode), OutputError> {
    let sample_rate = wave_format.get_samplespersec();
    if let Ok(periods) = client.get_shared_mode_engine_period(wave_format) {
        let caps = SharedPeriodCapabilities {
            default_frames: periods.default,
            fundamental_frames: periods.fundamental,
            min_frames: periods.min,
            max_frames: periods.max,
        };
        let selected = select_stable_shared_period(caps, sample_rate);

        // Stability-first: prefer the negotiated stable period (typically default ~10 ms)
        // instead of chasing `periods.min` (which can be 2.67 ms and starve on modest PCs).
        if client
            .initialize_shared_audio_stream(wave_format, TimingMode::Events, selected.period_frames)
            .is_ok()
        {
            let mode = if selected.period_frames == periods.min && periods.min != periods.default {
                LatencyMode::IAudioClient3Minimum
            } else {
                LatencyMode::IAudioClient3Default
            };
            return Ok((selected.period_frames, mode));
        }

        if periods.default != selected.period_frames
            && client
                .initialize_shared_audio_stream(wave_format, TimingMode::Events, periods.default)
                .is_ok()
        {
            return Ok((periods.default, LatencyMode::IAudioClient3Default));
        }

        if periods.min != selected.period_frames
            && periods.min != periods.default
            && client
                .initialize_shared_audio_stream(wave_format, TimingMode::Events, periods.min)
                .is_ok()
        {
            return Ok((periods.min, LatencyMode::IAudioClient3Minimum));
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
    consumer: &'a mut Consumer<[f32; 2]>,
    stereo_buffer: &'a mut [[f32; 2]],
    output_buffer: &'a mut [u8],
    event_timeout_ms: u32,
    stop_requested: &'a AtomicBool,
    stats: &'a WorkerStats,
    policy: &'a mut AdaptiveBufferPolicy,
}

impl RenderLoop<'_> {
    fn run(self) -> Result<(), String> {
        let Self {
            client,
            render,
            event,
            endpoint_format,
            consumer,
            stereo_buffer,
            output_buffer,
            event_timeout_ms,
            stop_requested,
            stats,
            policy,
        } = self;

        let mut consecutive_event_timeouts = 0_u32;
        // Start in repriming state so the ring builds up to `target_margin_frames`
        // before draining, avoiding startup micro-underruns across modest machines.
        let mut repriming = true;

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
            let frames = available_frames.min(stereo_buffer.len());
            if frames == 0 {
                continue;
            }

            let queued_before = consumer.slots();
            let target_margin = policy.target_margin_frames();
            let mut silence_frames = 0_usize;

            if repriming {
                if queued_before >= target_margin.max(frames) {
                    repriming = false;
                } else {
                    stereo_buffer[..frames].fill([0.0, 0.0]);
                }
            }

            if !repriming {
                let (_, remainder) = consumer.pop_partial_slice(&mut stereo_buffer[..frames]);
                silence_frames = remainder.len();
                remainder.fill([0.0, 0.0]);
                if silence_frames > 0 {
                    stats
                        .underrun_frames
                        .fetch_add(silence_frames as u64, Ordering::Relaxed);
                    // Reprime cleanly if the queue completely drained so we don't chatter.
                    if consumer.slots() == 0 {
                        repriming = true;
                    }
                }
            }

            let queued_after = consumer.slots();
            if policy.observe_render(frames, silence_frames, queued_after) {
                stats
                    .recent_underrun_frames
                    .store(policy.last_window_underrun_frames(), Ordering::Relaxed);
                stats
                    .peak_queued_frames
                    .store(policy.last_window_peak_queued(), Ordering::Relaxed);
                stats
                    .avg_queued_frames
                    .store(policy.last_window_avg_queued(), Ordering::Relaxed);
                stats
                    .target_margin_frames
                    .store(policy.target_margin_frames(), Ordering::Relaxed);
                stats
                    .adaptive_state
                    .store(policy.state() as u8, Ordering::Relaxed);
            }

            let output_len = frames * endpoint_format.block_align();
            let out_of_range = encode_stereo(
                &stereo_buffer[..frames],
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
