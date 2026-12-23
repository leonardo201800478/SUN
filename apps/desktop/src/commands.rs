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
    SetCropLeftColumn(bool),
    SetSpriteLimitEnabled(bool),
    ToggleFullscreen,
    Start,
    Pause,
    Stop,
    Reset,
    StepFrame,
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
            "video.crop-left.on" => Self::SetCropLeftColumn(true),
            "video.crop-left.off" => Self::SetCropLeftColumn(false),
            "video.sprite-limit.on" => Self::SetSpriteLimitEnabled(true),
            "video.sprite-limit.off" => Self::SetSpriteLimitEnabled(false),
            "view.fullscreen" => Self::ToggleFullscreen,
            "session.start" => Self::Start,
            "session.pause" => Self::Pause,
            "session.stop" => Self::Stop,
            "session.reset" => Self::Reset,
            "session.step-frame" => Self::StepFrame,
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
            CommandId::parse("graphics.renderer.vulkan"),
            Some(CommandId::SelectRendererVulkan)
        );
        assert_eq!(
            CommandId::parse("graphics.renderer.opengl"),
            Some(CommandId::SelectRendererOpenGl)
        );
        assert_eq!(
            CommandId::parse("session.step-frame"),
            Some(CommandId::StepFrame)
        );
        assert_eq!(
            CommandId::parse("video.crop-left.on"),
            Some(CommandId::SetCropLeftColumn(true))
        );
        assert_eq!(
            CommandId::parse("video.sprite-limit.off"),
            Some(CommandId::SetSpriteLimitEnabled(false))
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
