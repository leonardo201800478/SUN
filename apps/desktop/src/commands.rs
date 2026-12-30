#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandId {
    OpenMedia,
    OpenRecent(String),
    ClearMedia,
    Quit,
    CloseMenu,
    SelectSms1,
    ChooseFirmwareDirectory,
    ScanFirmware,
    SetFirmwareRegion(String),
    SetFirmwareConsole(String),
    SetFirmwareBootMode(String),
    SelectFirmware(String),
    SelectRendererVulkan,
    Aspect4x3,
    AspectNative,
    Aspect1x1,
    Aspect16x9,
    SetCropLeftColumn(bool),
    SetSpriteLimitEnabled(bool),
    SetIntegerScale(bool),
    SetPixelFilter(String),
    SetShowFps(bool),
    ToggleFullscreen,
    Start,
    ConsolePause,
    Pause,
    Stop,
    Reset,
    StepFrame,
    SetAudioVolume(u8),
    SetAudioMuted(bool),
    SetAudioProcessingEnabled(bool),
}

impl CommandId {
    pub fn parse(value: &str) -> Option<Self> {
        if let Some(region) = value.strip_prefix("firmware.region:") {
            let key = match region {
                "Automático" => "auto",
                "Brasil" => "brazil",
                "USA" => "usa",
                "Europa" => "europe",
                "Japão" => "japan",
                "Coreia" => "korea",
                _ => return None,
            };
            return Some(Self::SetFirmwareRegion(key.to_owned()));
        }
        if let Some(console) = value.strip_prefix("firmware.console:") {
            let key = match console {
                "Master System I (SMS1)" => "sms1",
                "Master System II (SMS2)" => "sms2",
                "Samsung Gam*Boy II" => "samsung",
                _ => return None,
            };
            return Some(Self::SetFirmwareConsole(key.to_owned()));
        }
        if let Some(mode) = value.strip_prefix("firmware.boot-mode:") {
            return matches!(mode, "selected_firmware" | "compatibility_bypass")
                .then(|| Self::SetFirmwareBootMode(mode.to_owned()));
        }
        if let Some(name) = value.strip_prefix("firmware.select:") {
            return (!name.is_empty()).then(|| Self::SelectFirmware(name.to_owned()));
        }
        if let Some(volume) = value.strip_prefix("audio.volume:") {
            let volume = volume.parse::<u8>().ok().filter(|value| *value <= 100)?;
            return Some(Self::SetAudioVolume(volume));
        }
        if let Some(path) = value.strip_prefix("media.open-recent:") {
            return (!path.is_empty()).then(|| Self::OpenRecent(path.to_owned()));
        }

        Some(match value {
            "media.open" => Self::OpenMedia,
            "media.clear" => Self::ClearMedia,
            "app.quit" => Self::Quit,
            "menu.close" => Self::CloseMenu,
            "system.sms1" => Self::SelectSms1,
            "firmware.directory.choose" => Self::ChooseFirmwareDirectory,
            "firmware.scan" => Self::ScanFirmware,
            "graphics.renderer.vulkan" => Self::SelectRendererVulkan,
            "view.aspect.4:3" => Self::Aspect4x3,
            "view.aspect.native" => Self::AspectNative,
            "view.aspect.1:1" => Self::Aspect1x1,
            "view.aspect.16:9" => Self::Aspect16x9,
            "video.crop-left.on" => Self::SetCropLeftColumn(true),
            "video.crop-left.off" => Self::SetCropLeftColumn(false),
            "video.sprite-limit.on" => Self::SetSpriteLimitEnabled(true),
            "video.sprite-limit.off" => Self::SetSpriteLimitEnabled(false),
            "video.integer-scale.on" => Self::SetIntegerScale(true),
            "video.integer-scale.off" => Self::SetIntegerScale(false),
            "video.filter.nearest" => Self::SetPixelFilter("nearest".to_owned()),
            "video.filter.linear" => Self::SetPixelFilter("linear".to_owned()),
            "view.fps.on" => Self::SetShowFps(true),
            "view.fps.off" => Self::SetShowFps(false),
            "view.fullscreen" => Self::ToggleFullscreen,
            "session.start" => Self::Start,
            "session.console-pause" => Self::ConsolePause,
            "session.pause" => Self::Pause,
            "session.stop" => Self::Stop,
            "session.reset" => Self::Reset,
            "session.step-frame" => Self::StepFrame,
            "audio.mute.on" => Self::SetAudioMuted(true),
            "audio.mute.off" => Self::SetAudioMuted(false),
            "audio.processing.on" => Self::SetAudioProcessingEnabled(true),
            "audio.processing.off" => Self::SetAudioProcessingEnabled(false),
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
        assert_eq!(
            CommandId::parse("firmware.scan"),
            Some(CommandId::ScanFirmware)
        );
        assert_eq!(
            CommandId::parse("firmware.region:Japão"),
            Some(CommandId::SetFirmwareRegion("japan".to_owned()))
        );
        assert_eq!(
            CommandId::parse("firmware.console:Master System II (SMS2)"),
            Some(CommandId::SetFirmwareConsole("sms2".to_owned()))
        );
        assert_eq!(
            CommandId::parse("firmware.boot-mode:compatibility_bypass"),
            Some(CommandId::SetFirmwareBootMode(
                "compatibility_bypass".to_owned()
            ))
        );
        assert_eq!(CommandId::parse("firmware.boot-mode:unknown"), None);
        assert_eq!(
            CommandId::parse("firmware.select:Master System Japan v2.1"),
            Some(CommandId::SelectFirmware(
                "Master System Japan v2.1".to_owned()
            ))
        );
        assert_eq!(CommandId::parse("media.clear"), Some(CommandId::ClearMedia));
        assert_eq!(
            CommandId::parse("graphics.renderer.vulkan"),
            Some(CommandId::SelectRendererVulkan)
        );
        assert_eq!(
            CommandId::parse("session.console-pause"),
            Some(CommandId::ConsolePause)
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
        assert_eq!(
            CommandId::parse("audio.volume:70"),
            Some(CommandId::SetAudioVolume(70))
        );
        assert_eq!(
            CommandId::parse("audio.mute.on"),
            Some(CommandId::SetAudioMuted(true))
        );
        assert_eq!(
            CommandId::parse("audio.processing.off"),
            Some(CommandId::SetAudioProcessingEnabled(false))
        );
        assert_eq!(CommandId::parse("audio.volume:101"), None);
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
