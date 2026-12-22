#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub sms_session: bool,
    pub frame_output: bool,
    pub audio_output: bool,
    pub controller_input: bool,
}

impl BackendCapabilities {
    pub const fn unavailable() -> Self {
        Self {
            sms_session: false,
            frame_output: false,
            audio_output: false,
            controller_input: false,
        }
    }

    pub fn status(self) -> &'static str {
        if self.sms_session {
            "Backend SMS disponível"
        } else {
            "Backend SMS não conectado — comandos de execução desabilitados"
        }
    }
}

impl Default for BackendCapabilities {
    fn default() -> Self {
        Self::unavailable()
    }
}
