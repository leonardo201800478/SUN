//! Host-side admission state for the desktop SMS session controls.
//!
//! This module does not emulate hardware or grant machine-level permissions.
//! It records the selected software target and reports the exact gates that
//! still prevent construction of an executable production session.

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
            "Backend SMS não conectado — sessão executável indisponível"
        }
    }
}

impl Default for BackendCapabilities {
    fn default() -> Self {
        Self::unavailable()
    }
}

/// Explicit software-compatibility target offered by the desktop application.
/// This is not a physical board identity and must not be used to infer silicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsRuntimeTarget {
    Sms1JapanNtsc,
}

impl SmsRuntimeTarget {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Sms1JapanNtsc => "sms1-ntsc-japan",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sms1JapanNtsc => "Master System I · Japão · NTSC",
        }
    }
}

/// One independently visible reason why the GUI cannot start gameplay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionBlocker {
    RuntimeNotSelected,
    MediaNotSelected,
    PhysicalProfileUnresolved,
    FirmwareBootNotAdmitted,
    MapperWritesNotAdmitted,
    ProductionIoNotAdmitted,
    InterruptDeliveryNotAdmitted,
    TemporalProfileNotAdmitted,
    RuntimeBackendUnavailable,
    VideoOutputUnavailable,
    AudioOutputUnavailable,
    ControllerInputUnavailable,
}

impl SessionBlocker {
    pub const fn description(self) -> &'static str {
        match self {
            Self::RuntimeNotSelected => "runtime SMS não selecionado",
            Self::MediaNotSelected => "nenhuma ROM selecionada",
            Self::PhysicalProfileUnresolved => "identidade/perfil físico SMS ainda não admitido",
            Self::FirmwareBootNotAdmitted => "boot/reset e mapeamento de firmware ainda não admitidos",
            Self::MapperWritesNotAdmitted => "escritas de mapper FFFC–FFFF permanecem BlockUnresolved",
            Self::ProductionIoNotAdmitted => "I/O de produção permanece BlockUnresolved",
            Self::InterruptDeliveryNotAdmitted => "entrega integrada de IRQ ainda não admitida",
            Self::TemporalProfileNotAdmitted => "fase/epoch/causalidade temporal SMS ainda não admitidas",
            Self::RuntimeBackendUnavailable => "runtime executável ainda não conectado à GUI",
            Self::VideoOutputUnavailable => "saída de frame do runtime não conectada",
            Self::AudioOutputUnavailable => "saída de áudio do runtime não conectada",
            Self::ControllerInputUnavailable => "entrada de controles ainda não conectada à máquina",
        }
    }
}

/// GUI-owned selection and preflight only; it never owns emulated device state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SmsSessionPreflight {
    target: Option<SmsRuntimeTarget>,
    media_selected: bool,
}

impl SmsSessionPreflight {
    pub const fn new() -> Self {
        Self {
            target: None,
            media_selected: false,
        }
    }

    pub fn select_target(&mut self, target: SmsRuntimeTarget) {
        self.target = Some(target);
    }

    pub fn clear_target(&mut self) {
        self.target = None;
    }

    pub fn set_media_selected(&mut self, selected: bool) {
        self.media_selected = selected;
    }

    pub const fn target(&self) -> Option<SmsRuntimeTarget> {
        self.target
    }

    pub const fn media_selected(&self) -> bool {
        self.media_selected
    }

    /// Compute blockers from current GUI selections and admitted backend features.
    ///
    /// The unresolved hardware gates are intentionally explicit and fail-closed.
    /// A selected target or loaded ROM is never treated as a booted machine.
    pub fn blockers(self, capabilities: BackendCapabilities) -> Vec<SessionBlocker> {
        let mut blockers = Vec::new();
        if self.target.is_none() {
            blockers.push(SessionBlocker::RuntimeNotSelected);
        }
        if !self.media_selected {
            blockers.push(SessionBlocker::MediaNotSelected);
        }

        // These gates remain closed until the corresponding machine/runtime
        // admission is implemented and validated on the exact production HEAD.
        blockers.extend([
            SessionBlocker::PhysicalProfileUnresolved,
            SessionBlocker::FirmwareBootNotAdmitted,
            SessionBlocker::MapperWritesNotAdmitted,
            SessionBlocker::ProductionIoNotAdmitted,
            SessionBlocker::InterruptDeliveryNotAdmitted,
            SessionBlocker::TemporalProfileNotAdmitted,
        ]);

        if !capabilities.sms_session {
            blockers.push(SessionBlocker::RuntimeBackendUnavailable);
        }
        if !capabilities.frame_output {
            blockers.push(SessionBlocker::VideoOutputUnavailable);
        }
        if !capabilities.audio_output {
            blockers.push(SessionBlocker::AudioOutputUnavailable);
        }
        if !capabilities.controller_input {
            blockers.push(SessionBlocker::ControllerInputUnavailable);
        }
        blockers
    }

    pub fn status(self, capabilities: BackendCapabilities) -> String {
        let blockers = self.blockers(capabilities);
        if blockers.is_empty() {
            "Preflight concluído; sessão ainda precisa ser iniciada pelo runtime.".to_owned()
        } else {
            format!(
                "Pré-verificação SMS: {}",
                blockers
                    .into_iter()
                    .map(SessionBlocker::description)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BackendCapabilities, SessionBlocker, SmsRuntimeTarget, SmsSessionPreflight,
    };

    #[test]
    fn selecting_sms_target_is_explicit_and_does_not_claim_physical_identity() {
        let mut preflight = SmsSessionPreflight::new();
        assert_eq!(preflight.target(), None);
        preflight.select_target(SmsRuntimeTarget::Sms1JapanNtsc);
        assert_eq!(preflight.target().unwrap().id(), "sms1-ntsc-japan");
        assert_eq!(
            preflight.target().unwrap().label(),
            "Master System I · Japão · NTSC"
        );
    }

    #[test]
    fn loaded_media_and_selected_target_do_not_bypass_unresolved_machine_gates() {
        let mut preflight = SmsSessionPreflight::new();
        preflight.select_target(SmsRuntimeTarget::Sms1JapanNtsc);
        preflight.set_media_selected(true);

        let blockers = preflight.blockers(BackendCapabilities::unavailable());
        assert!(!blockers.contains(&SessionBlocker::RuntimeNotSelected));
        assert!(!blockers.contains(&SessionBlocker::MediaNotSelected));
        assert!(blockers.contains(&SessionBlocker::PhysicalProfileUnresolved));
        assert!(blockers.contains(&SessionBlocker::MapperWritesNotAdmitted));
        assert!(blockers.contains(&SessionBlocker::ProductionIoNotAdmitted));
        assert!(blockers.contains(&SessionBlocker::InterruptDeliveryNotAdmitted));
        assert!(blockers.contains(&SessionBlocker::TemporalProfileNotAdmitted));
        assert!(blockers.contains(&SessionBlocker::RuntimeBackendUnavailable));
    }

    #[test]
    fn clearing_media_restores_media_preflight_blocker() {
        let mut preflight = SmsSessionPreflight::new();
        preflight.select_target(SmsRuntimeTarget::Sms1JapanNtsc);
        preflight.set_media_selected(true);
        assert!(!preflight
            .blockers(BackendCapabilities::unavailable())
            .contains(&SessionBlocker::MediaNotSelected));

        preflight.set_media_selected(false);
        assert!(preflight
            .blockers(BackendCapabilities::unavailable())
            .contains(&SessionBlocker::MediaNotSelected));
    }
}
