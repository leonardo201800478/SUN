//! Public desktop facade for the GUI-independent SMS PSG host adapter.

pub use sun_sms_audio_host::{
    AnalogStageConfig, OutputConfig, OutputError, OutputInfo, OutputStats, OutputStatus,
    PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline, PsgPcmPipelineError, PsgPcmReport,
    RationalRate, SmsAudioOutput, SmsAudioOutputError, SmsAudioOutputReport, WasapiOutput,
    WriteReport,
};
