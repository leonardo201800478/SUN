#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandId {
    OpenMedia,
    OpenRecent(String),
    ClearMedia,
    Quit,
    CloseMenu,
    SelectSms1,
    SelectRendererVulkan,
    SelectRendererOpenGl,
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
        if let Some(path) = value.strip_prefix("media.open-recent:") {
            return (!path.is_empty()).then(|| Self::OpenRecent(path.to_owned()));
        }

        Some(match value {
            "media.open" => Self::OpenMedia,
            "media.clear" => Self::ClearMedia,
            "app.quit" => Self::Quit,
            "menu.close" => Self::CloseMenu,
            "system.sms1" => Self::SelectSms1,
            "graphics.renderer.vulkan" => Self::SelectRendererVulkan,
            "graphics.renderer.opengl" => Self::SelectRendererOpenGl,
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
        assert_eq!(CommandId::parse("media.clear"), Some(CommandId::ClearMedia));
        assert_eq!(
            CommandId::parse("session.step-frame"),
            Some(CommandId::StepFrame)
        );
        assert_eq!(CommandId::parse("system.sg1000"), None);
        assert_eq!(CommandId::parse("unknown"), None);
    }

    #[test]
    fn recent_media_command_preserves_windows_paths_and_rejects_empty_paths() {
        let path = r"C:\Jogos\Superação.sms";
        assert_eq!(
            CommandId::parse(&format!("media.open-recent:{path}")),
            Some(CommandId::OpenRecent(path.to_owned()))
        );
        assert_eq!(CommandId::parse("media.open-recent:"), None);
    }
}
