#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    OpenMedia,
    CloseMedia,
    Quit,
    CloseMenu,
    SelectSms1,
    Aspect4x3,
    Aspect1x1,
    Aspect16x9,
    ToggleFullscreen,
    ToggleFps,
    EnableFps,
    DisableFps,
    Start,
    Pause,
    Stop,
    Reset,
    StepFrame,
    OpenLibrary,
    OpenSettings,
    OpenControls,
    OpenDiagnostics,
}

impl CommandId {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "media.open" => Self::OpenMedia,
            "media.close" => Self::CloseMedia,
            "app.quit" => Self::Quit,
            "menu.close" => Self::CloseMenu,
            "system.sms1" => Self::SelectSms1,
            "view.aspect.4:3" => Self::Aspect4x3,
            "view.aspect.1:1" => Self::Aspect1x1,
            "view.aspect.16:9" => Self::Aspect16x9,
            "view.fullscreen" => Self::ToggleFullscreen,
            "view.fps.toggle" => Self::ToggleFps,
            "view.fps.on" => Self::EnableFps,
            "view.fps.off" => Self::DisableFps,
            "session.start" => Self::Start,
            "session.pause" => Self::Pause,
            "session.stop" => Self::Stop,
            "session.reset" => Self::Reset,
            "session.step-frame" => Self::StepFrame,
            "page.library" => Self::OpenLibrary,
            "page.settings" => Self::OpenSettings,
            "page.controls" => Self::OpenControls,
            "page.diagnostics" => Self::OpenDiagnostics,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::CommandId;

    #[test]
    fn command_ids_are_stable_and_unknown_commands_fail_closed() {
        assert_eq!(CommandId::parse("media.open"), Some(CommandId::OpenMedia));
        assert_eq!(CommandId::parse("media.close"), Some(CommandId::CloseMedia));
        assert_eq!(
            CommandId::parse("page.library"),
            Some(CommandId::OpenLibrary)
        );
        assert_eq!(
            CommandId::parse("page.settings"),
            Some(CommandId::OpenSettings)
        );
        assert_eq!(
            CommandId::parse("page.controls"),
            Some(CommandId::OpenControls)
        );
        assert_eq!(
            CommandId::parse("page.diagnostics"),
            Some(CommandId::OpenDiagnostics)
        );
        assert_eq!(
            CommandId::parse("session.step-frame"),
            Some(CommandId::StepFrame)
        );
        assert_eq!(CommandId::parse("system.sg1000"), None);
        assert_eq!(CommandId::parse("unknown"), None);
    }
}
