//! Desktop construction boundary for an admitted SMS audio session.
//!
//! The GUI never performs DSP or advances CHRONOS. A session owner calls this
//! factory only after the SMS runtime session has passed its independent
//! boot/mapper/I/O admission checks.

pub use sun_sms_audio_host::{
    AnalogStageConfig, OutputConfig, OutputError, OutputInfo, OutputStats, OutputStatus,
    PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline, PsgPcmPipelineError, PsgPcmReport,
    RationalRate, SmsAudioOutput, SmsAudioOutputError, SmsAudioOutputReport, WasapiOutput,
    WasapiPcmSink, WriteReport,
};
pub use sun_sms_audio_session::{
    PcmSink, PcmSinkStats, PcmSinkStatus, PcmWriteReport, SmsAudioCounters,
    SmsAudioSession, SmsAudioSessionConfig, SmsAudioSessionError, SmsAudioSessionReport,
};

/// Open WASAPI and compose the host-independent runtime audio session.
///
/// `config.pcm_capacity` is also the maximum host submission block, ensuring
/// one non-blocking sink call per successfully converted capture block.
pub fn create_sms_audio_session<const TAPS: usize, const PHASES: usize>(
    runtime: sun_sms_runtime::SmsRuntime,
    config: SmsAudioSessionConfig<TAPS, PHASES>,
    host_config: OutputConfig,
) -> Result<SmsAudioSession<WasapiPcmSink, TAPS, PHASES>, String> {
    let sink = WasapiPcmSink::new(host_config, config.pcm_capacity)
        .map_err(|error| error.to_string())?;
    SmsAudioSession::new(runtime, sink, config).map_err(|error| error.to_string())
}
