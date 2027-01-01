#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandId {
    OpenMedia,
    OpenRecent(String),
    ClearMedia,
    Quit,
    CloseMenu,
    SelectSms1,
    SelectSg1000,
    SelectGameGear,
    SetGgRegion(String),
    SetGgBiosEnabled(bool),
    ChooseGgBiosFile,
    ClearGgBiosFile,
    SetMonitoringLevel(String),
    ChooseLogsDirectory,
    ResetLogsDirectory,
    OpenLogsDirectory,
    RequestClearLogs,
    ConfirmClearLogs,
    CancelClearLogs,
    ChooseFirmwareDirectory,
    ChooseDirectory(String),
    ResetDirectory(String),
    ScanFirmware,
    SetFirmwareRegion(String),
    SetFirmwareConsole(String),
    SetFirmwareBootMode(String),
    SelectFirmware(String),
    SelectRendererVulkan,
    SelectRendererDx12,
    SelectRendererOpenGl,
    Aspect4x3,
    AspectNative,
    AspectReal,
    Aspect1x1,
    Aspect16x9,
    SetCropLeftColumn(bool),
    SetSpriteLimitEnabled(bool),
    SetIntegerScale(bool),
    SetPixelFilter(String),
    SetShowFps(bool),
    SetShaderPreset(String),
    SetShaderNtscFilter(bool),
    SetShaderCurvature(bool),
    SetShaderIntensity(u8),
    SetShaderHdrBoost(bool),
    SetShaderHdrGain(u8),
    SetSyncMode(String),
    SetHotkeyKey {
        action: String,
        key: String,
    },
    SetHotkeyModifier {
        action: String,
        modifier: String,
    },
    BeginHotkeyGamepadCapture(String),
    ClearHotkeyGamepad(String),
    CancelHotkeyGamepadCapture,
    ResetHotkeys,
    ResetSectionDefaults(String),
    OpenGithubUrl,
    OpenLicenseUrl,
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
    SetAudioFmMode(String),
    SetAudioFmGain(u16),
    SetAudioTransferCurve(String),
    SetAudioChannelEnabled {
        channel: usize,
        enabled: bool,
    },
    SetAudioHighPassEnabled(bool),
    SetAudioHighPassHz(u32),
    SetAudioLowPassEnabled(bool),
    SetAudioLowPassHz(u32),
    SetAudioSoftClipEnabled(bool),
    SetAudioSoftClipKnee(u32),
    ApplyAudioDspPreset(String),
    SelectControlsPlayer(u8),
    SetControlsSource {
        player: u8,
        source: String,
    },
    BeginGamepadCapture {
        player: u8,
        action: String,
    },
    CancelGamepadCapture,
    SetGamepadLeftStick {
        player: u8,
        enabled: bool,
    },
    SetGamepadDeadzone {
        player: u8,
        percent: u8,
    },
    ResetGamepadMapping(u8),
    RescanGamepads,
    SaveStateSlot(u8),
    SaveStateSave,
    SaveStateLoad,
    SetFastForwardSpeed(u8),
    SetFastForwardKey(String),
    SetRewindEnabled(bool),
    SetRewindSeconds(u8),
    SetRewindKey(String),
    SetRunAheadFrames(u8),
    SetRaEnabled(bool),
    SetRaHardcore(bool),
    SetRaHudNotifications(bool),
    RaLogout,
    SetSegaScopeMode(String),
    SetLightPhaserEnabled(bool),
    SetLightPhaserInput(String),
    SetLightPhaserAxisX(String),
    SetLightPhaserAxisY(String),
    SetLightPhaserSensitivity(u16),
    SetLightPhaserDeadzone(u8),
    SetLightPhaserCalX(i16),
    SetLightPhaserCalY(i16),
    SetLightPhaserCrosshair(bool),
    SetLightPhaserCrosshairSize(u8),
    SetLightPhaserDualsenseTrigger(bool),
    SetLightPhaserDualsenseMode(String),
    SetLightPhaserDualsenseStrength(u8),
    SetLightPhaserFireKey(String),
    SetLightPhaserFireGamepad(String),
    ResetLightPhaserCalibration,
    RecenterLightPhaserAim,
    SetRapidFire {
        system: String,
        button: u8,
        enabled: bool,
    },
}

impl CommandId {
    pub fn parse(value: &str) -> Option<Self> {
        if let Some(key) = value.strip_prefix("directory.choose:") {
            return match key {
                "bios" => Some(Self::ChooseFirmwareDirectory),
                "roms" | "sg1000_roms" | "gg_roms" | "save_states" | "sram" | "controls"
                | "shaders" => Some(Self::ChooseDirectory(key.to_owned())),
                _ => None,
            };
        }
        if let Some(key) = value.strip_prefix("directory.reset:") {
            return matches!(
                key,
                "roms"
                    | "sg1000_roms"
                    | "gg_roms"
                    | "bios"
                    | "save_states"
                    | "sram"
                    | "controls"
                    | "shaders"
            )
            .then(|| Self::ResetDirectory(key.to_owned()));
        }
        if let Some(mode) = value.strip_prefix("segascope.mode:") {
            return matches!(mode, "auto" | "left" | "right")
                .then(|| Self::SetSegaScopeMode(mode.to_owned()));
        }
        if let Some(flag) = value.strip_prefix("lightphaser.enabled:") {
            return match flag {
                "on" => Some(Self::SetLightPhaserEnabled(true)),
                "off" => Some(Self::SetLightPhaserEnabled(false)),
                _ => None,
            };
        }
        if let Some(src) = value.strip_prefix("lightphaser.input:") {
            return matches!(src, "mouse" | "keyboard" | "analog" | "gyro")
                .then(|| Self::SetLightPhaserInput(src.to_owned()));
        }
        if let Some(axis) = value.strip_prefix("lightphaser.axis.x:") {
            return matches!(axis, "left_x" | "right_x")
                .then(|| Self::SetLightPhaserAxisX(axis.to_owned()));
        }
        if let Some(axis) = value.strip_prefix("lightphaser.axis.y:") {
            return matches!(axis, "left_y" | "right_y")
                .then(|| Self::SetLightPhaserAxisY(axis.to_owned()));
        }
        if let Some(val) = value.strip_prefix("lightphaser.sensitivity:") {
            return val
                .parse::<u16>()
                .ok()
                .filter(|v| (10..=500).contains(v))
                .map(Self::SetLightPhaserSensitivity);
        }
        if let Some(val) = value.strip_prefix("lightphaser.deadzone:") {
            return val
                .parse::<u8>()
                .ok()
                .filter(|v| (5..=50).contains(v))
                .map(Self::SetLightPhaserDeadzone);
        }
        if let Some(val) = value.strip_prefix("lightphaser.cal.x:") {
            return val
                .parse::<i16>()
                .ok()
                .filter(|v| (-32..=32).contains(v))
                .map(Self::SetLightPhaserCalX);
        }
        if let Some(val) = value.strip_prefix("lightphaser.cal.y:") {
            return val
                .parse::<i16>()
                .ok()
                .filter(|v| (-32..=32).contains(v))
                .map(Self::SetLightPhaserCalY);
        }
        if let Some(flag) = value.strip_prefix("lightphaser.crosshair:") {
            return match flag {
                "on" => Some(Self::SetLightPhaserCrosshair(true)),
                "off" => Some(Self::SetLightPhaserCrosshair(false)),
                _ => None,
            };
        }
        if let Some(val) = value.strip_prefix("lightphaser.crosshair.size:") {
            return val
                .parse::<u8>()
                .ok()
                .filter(|v| (12..=48).contains(v))
                .map(Self::SetLightPhaserCrosshairSize);
        }
        if let Some(flag) = value.strip_prefix("lightphaser.dualsense.trigger:") {
            return match flag {
                "on" => Some(Self::SetLightPhaserDualsenseTrigger(true)),
                "off" => Some(Self::SetLightPhaserDualsenseTrigger(false)),
                _ => None,
            };
        }
        if let Some(mode) = value.strip_prefix("lightphaser.dualsense.mode:") {
            return matches!(mode, "weapon" | "continuous" | "vibration" | "bow")
                .then(|| Self::SetLightPhaserDualsenseMode(mode.to_owned()));
        }
        if let Some(val) = value.strip_prefix("lightphaser.dualsense.strength:") {
            return val
                .parse::<u8>()
                .ok()
                .filter(|v| (1..=8).contains(v))
                .map(Self::SetLightPhaserDualsenseStrength);
        }
        if let Some(key) = value.strip_prefix("lightphaser.fire.key:") {
            return (!key.is_empty()).then(|| Self::SetLightPhaserFireKey(key.to_owned()));
        }
        if let Some(btn) = value.strip_prefix("lightphaser.fire.gamepad:") {
            return (!btn.is_empty()).then(|| Self::SetLightPhaserFireGamepad(btn.to_owned()));
        }
        if value == "lightphaser.cal.reset" {
            return Some(Self::ResetLightPhaserCalibration);
        }
        if value == "lightphaser.recenter" {
            return Some(Self::RecenterLightPhaserAim);
        }
        if let Some(rest) = value.strip_prefix("rapidfire:") {
            let mut parts = rest.split(':');
            let system = parts.next()?;
            let button = parts.next()?.parse::<u8>().ok()?;
            let flag = parts.next()?;
            if matches!(system, "sms" | "sg1000" | "gg") && matches!(button, 1 | 2) {
                let enabled = match flag {
                    "on" => true,
                    "off" => false,
                    _ => return None,
                };
                return Some(Self::SetRapidFire {
                    system: system.to_owned(),
                    button,
                    enabled,
                });
            }
            return None;
        }
        if let Some(level) = value.strip_prefix("diagnostics.level:") {
            return matches!(level, "full" | "basic" | "zero")
                .then(|| Self::SetMonitoringLevel(level.to_owned()));
        }
        if let Some(region) = value.strip_prefix("gg.region:") {
            return matches!(region, "export" | "japan")
                .then(|| Self::SetGgRegion(region.to_owned()));
        }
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
        if let Some(mode) = value.strip_prefix("audio.fm.mode:") {
            return matches!(mode, "off" | "auto" | "on")
                .then(|| Self::SetAudioFmMode(mode.to_owned()));
        }
        if let Some(gain) = value.strip_prefix("audio.fm.gain:") {
            return gain
                .parse::<u16>()
                .ok()
                .filter(|v| (0..=200).contains(v))
                .map(Self::SetAudioFmGain);
        }
        if let Some(curve) = value.strip_prefix("audio.transfer:") {
            return matches!(
                curve,
                "ares_v148" | "sn76489_2db_unipolar" | "sn76489_2db_bipolar"
            )
            .then(|| Self::SetAudioTransferCurve(curve.to_owned()));
        }
        if let Some(hz) = value.strip_prefix("audio.hpf.hz:") {
            let hz = hz
                .parse::<u32>()
                .ok()
                .filter(|v| matches!(v, 20 | 35 | 60 | 90))?;
            return Some(Self::SetAudioHighPassHz(hz));
        }
        if let Some(hz) = value.strip_prefix("audio.lpf.hz:") {
            let hz = hz
                .parse::<u32>()
                .ok()
                .filter(|v| matches!(v, 4_000 | 6_000 | 7_500 | 10_000 | 14_000))?;
            return Some(Self::SetAudioLowPassHz(hz));
        }
        if let Some(knee) = value.strip_prefix("audio.softclip.knee:") {
            let knee = knee
                .parse::<u32>()
                .ok()
                .filter(|v| matches!(v, 75 | 100 | 150 | 200))?;
            return Some(Self::SetAudioSoftClipKnee(knee));
        }
        if let Some(preset) = value.strip_prefix("audio.preset:") {
            return matches!(preset, "neutral" | "console_rc" | "crisp")
                .then(|| Self::ApplyAudioDspPreset(preset.to_owned()));
        }
        if let Some(player) = value.strip_prefix("controls.player:") {
            let player = player.parse::<u8>().ok().filter(|p| matches!(p, 1 | 2))?;
            return Some(Self::SelectControlsPlayer(player));
        }
        if let Some(rest) = value.strip_prefix("controls.source:") {
            let (player_str, source) = rest.split_once(':')?;
            let player = player_str
                .parse::<u8>()
                .ok()
                .filter(|p| matches!(p, 1 | 2))?;
            return (!source.is_empty()).then(|| Self::SetControlsSource {
                player,
                source: source.to_owned(),
            });
        }
        if let Some(rest) = value.strip_prefix("controls.capture:") {
            let (player_str, action) = rest.split_once(':')?;
            let player = player_str
                .parse::<u8>()
                .ok()
                .filter(|p| matches!(p, 1 | 2))?;
            return matches!(
                action,
                "up" | "down" | "left" | "right" | "button1" | "button2" | "pause"
            )
            .then(|| Self::BeginGamepadCapture {
                player,
                action: action.to_owned(),
            });
        }
        if let Some(rest) = value.strip_prefix("controls.stick:") {
            let (player_str, state) = rest.split_once(':')?;
            let player = player_str
                .parse::<u8>()
                .ok()
                .filter(|p| matches!(p, 1 | 2))?;
            let enabled = match state {
                "on" => true,
                "off" => false,
                _ => return None,
            };
            return Some(Self::SetGamepadLeftStick { player, enabled });
        }
        if let Some(rest) = value.strip_prefix("controls.deadzone:") {
            let (player_str, pct_str) = rest.split_once(':')?;
            let player = player_str
                .parse::<u8>()
                .ok()
                .filter(|p| matches!(p, 1 | 2))?;
            let percent = pct_str
                .parse::<u8>()
                .ok()
                .filter(|v| (10..=80).contains(v))?;
            return Some(Self::SetGamepadDeadzone { player, percent });
        }
        if let Some(player) = value.strip_prefix("controls.reset:") {
            let player = player.parse::<u8>().ok().filter(|p| matches!(p, 1 | 2))?;
            return Some(Self::ResetGamepadMapping(player));
        }
        if let Some(path) = value.strip_prefix("media.open-recent:") {
            return (!path.is_empty()).then(|| Self::OpenRecent(path.to_owned()));
        }
        if let Some(slot) = value.strip_prefix("savestate.slot:") {
            return slot
                .parse::<u8>()
                .ok()
                .filter(|v| *v <= 9)
                .map(Self::SaveStateSlot);
        }
        if let Some(speed) = value.strip_prefix("enhancements.ff.speed:") {
            return speed
                .parse::<u8>()
                .ok()
                .filter(|v| matches!(v, 0 | 2 | 4))
                .map(Self::SetFastForwardSpeed);
        }
        if let Some(key) = value.strip_prefix("enhancements.ff.key:") {
            return (!key.is_empty()).then(|| Self::SetFastForwardKey(key.to_owned()));
        }
        if let Some(sec) = value.strip_prefix("enhancements.rewind.seconds:") {
            return sec
                .parse::<u8>()
                .ok()
                .filter(|v| (3..=5).contains(v))
                .map(Self::SetRewindSeconds);
        }
        if let Some(key) = value.strip_prefix("enhancements.rewind.key:") {
            return (!key.is_empty()).then(|| Self::SetRewindKey(key.to_owned()));
        }
        if let Some(frames) = value.strip_prefix("enhancements.runahead:") {
            return frames
                .parse::<u8>()
                .ok()
                .filter(|v| *v <= 3)
                .map(Self::SetRunAheadFrames);
        }
        if let Some(preset) = value.strip_prefix("video.shader:") {
            return matches!(
                preset,
                "none"
                    | "ntsc_composite"
                    | "crt_consumer"
                    | "crt_lottes"
                    | "crt_guest"
                    | "lcd_grid"
            )
            .then(|| Self::SetShaderPreset(preset.to_owned()));
        }
        if let Some(mode) = value.strip_prefix("video.sync:") {
            return matches!(mode, "auto" | "vrr" | "vsync")
                .then(|| Self::SetSyncMode(mode.to_owned()));
        }
        if let Some(val) = value.strip_prefix("video.shader.intensity:") {
            return val
                .parse::<u8>()
                .ok()
                .filter(|v| (10..=100).contains(v))
                .map(Self::SetShaderIntensity);
        }
        if let Some(val) = value.strip_prefix("video.shader.hdr.gain:") {
            return val
                .parse::<u8>()
                .ok()
                .filter(|v| (100..=160).contains(v))
                .map(Self::SetShaderHdrGain);
        }
        if let Some(rest) = value.strip_prefix("hotkey.key:") {
            let (action, key) = rest.split_once(':')?;
            return (matches!(
                action,
                "save_state"
                    | "load_state"
                    | "fast_forward"
                    | "rewind"
                    | "pause"
                    | "reset"
                    | "fullscreen"
            ) && !key.is_empty())
            .then(|| Self::SetHotkeyKey {
                action: action.to_owned(),
                key: key.to_owned(),
            });
        }
        if let Some(rest) = value.strip_prefix("hotkey.mod:") {
            let (action, modifier) = rest.split_once(':')?;
            return (matches!(
                action,
                "save_state"
                    | "load_state"
                    | "fast_forward"
                    | "rewind"
                    | "pause"
                    | "reset"
                    | "fullscreen"
            ) && matches!(modifier, "Nenhum" | "Ctrl" | "Alt" | "Shift"))
            .then(|| Self::SetHotkeyModifier {
                action: action.to_owned(),
                modifier: modifier.to_owned(),
            });
        }
        if let Some(action) = value.strip_prefix("hotkey.gamepad.capture:") {
            return matches!(
                action,
                "modifier"
                    | "save_state"
                    | "load_state"
                    | "fast_forward"
                    | "rewind"
                    | "pause"
                    | "reset"
                    | "fullscreen"
            )
            .then(|| Self::BeginHotkeyGamepadCapture(action.to_owned()));
        }
        if let Some(section) = value.strip_prefix("section.reset:") {
            return matches!(
                section,
                "video"
                    | "audio"
                    | "controls"
                    | "firmware"
                    | "directories"
                    | "enhancements"
                    | "hotkeys"
                    | "retroachievements"
            )
            .then(|| Self::ResetSectionDefaults(section.to_owned()));
        }
        if let Some(action) = value.strip_prefix("hotkey.gamepad.clear:") {
            return matches!(
                action,
                "modifier"
                    | "save_state"
                    | "load_state"
                    | "fast_forward"
                    | "rewind"
                    | "pause"
                    | "reset"
                    | "fullscreen"
            )
            .then(|| Self::ClearHotkeyGamepad(action.to_owned()));
        }

        Some(match value {
            "media.open" => Self::OpenMedia,
            "media.clear" => Self::ClearMedia,
            "app.quit" => Self::Quit,
            "menu.close" => Self::CloseMenu,
            "system.sms1" => Self::SelectSms1,
            "system.sg1000" => Self::SelectSg1000,
            "system.gamegear" => Self::SelectGameGear,
            "gg.bios.on" => Self::SetGgBiosEnabled(true),
            "gg.bios.off" => Self::SetGgBiosEnabled(false),
            "gg.bios.choose" => Self::ChooseGgBiosFile,
            "gg.bios.clear" => Self::ClearGgBiosFile,
            "diagnostics.logs.choose" => Self::ChooseLogsDirectory,
            "diagnostics.logs.reset" => Self::ResetLogsDirectory,
            "diagnostics.logs.open" => Self::OpenLogsDirectory,
            "diagnostics.logs.clear-request" => Self::RequestClearLogs,
            "diagnostics.logs.clear-confirm" => Self::ConfirmClearLogs,
            "diagnostics.logs.clear-cancel" => Self::CancelClearLogs,
            "firmware.directory.choose" => Self::ChooseFirmwareDirectory,
            "firmware.scan" => Self::ScanFirmware,
            "graphics.renderer.vulkan" => Self::SelectRendererVulkan,
            "graphics.renderer.dx12" => Self::SelectRendererDx12,
            "graphics.renderer.opengl" => Self::SelectRendererOpenGl,
            "view.aspect.4:3" => Self::Aspect4x3,
            "view.aspect.native" => Self::AspectNative,
            "view.aspect.real" => Self::AspectReal,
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
            "video.shader.ntsc.on" => Self::SetShaderNtscFilter(true),
            "video.shader.ntsc.off" => Self::SetShaderNtscFilter(false),
            "video.shader.curvature.on" => Self::SetShaderCurvature(true),
            "video.shader.curvature.off" => Self::SetShaderCurvature(false),
            "video.shader.hdr.on" => Self::SetShaderHdrBoost(true),
            "video.shader.hdr.off" => Self::SetShaderHdrBoost(false),
            "hotkey.gamepad.cancel" => Self::CancelHotkeyGamepadCapture,
            "hotkey.reset_defaults" => Self::ResetHotkeys,
            "help.open_github" => Self::OpenGithubUrl,
            "help.open_license" => Self::OpenLicenseUrl,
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
            "audio.channel.0.on" => Self::SetAudioChannelEnabled {
                channel: 0,
                enabled: true,
            },
            "audio.channel.0.off" => Self::SetAudioChannelEnabled {
                channel: 0,
                enabled: false,
            },
            "audio.channel.1.on" => Self::SetAudioChannelEnabled {
                channel: 1,
                enabled: true,
            },
            "audio.channel.1.off" => Self::SetAudioChannelEnabled {
                channel: 1,
                enabled: false,
            },
            "audio.channel.2.on" => Self::SetAudioChannelEnabled {
                channel: 2,
                enabled: true,
            },
            "audio.channel.2.off" => Self::SetAudioChannelEnabled {
                channel: 2,
                enabled: false,
            },
            "audio.channel.3.on" => Self::SetAudioChannelEnabled {
                channel: 3,
                enabled: true,
            },
            "audio.channel.3.off" => Self::SetAudioChannelEnabled {
                channel: 3,
                enabled: false,
            },
            "audio.hpf.on" => Self::SetAudioHighPassEnabled(true),
            "audio.hpf.off" => Self::SetAudioHighPassEnabled(false),
            "audio.lpf.on" => Self::SetAudioLowPassEnabled(true),
            "audio.lpf.off" => Self::SetAudioLowPassEnabled(false),
            "audio.softclip.on" => Self::SetAudioSoftClipEnabled(true),
            "audio.softclip.off" => Self::SetAudioSoftClipEnabled(false),
            "controls.capture.cancel" => Self::CancelGamepadCapture,
            "controls.rescan" => Self::RescanGamepads,
            "savestate.save" => Self::SaveStateSave,
            "savestate.load" => Self::SaveStateLoad,
            "enhancements.rewind.on" => Self::SetRewindEnabled(true),
            "enhancements.rewind.off" => Self::SetRewindEnabled(false),
            "ra.enabled.on" => Self::SetRaEnabled(true),
            "ra.enabled.off" => Self::SetRaEnabled(false),
            "ra.hardcore.on" => Self::SetRaHardcore(true),
            "ra.hardcore.off" => Self::SetRaHardcore(false),
            "ra.hud.on" => Self::SetRaHudNotifications(true),
            "ra.hud.off" => Self::SetRaHudNotifications(false),
            "ra.logout" => Self::RaLogout,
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
            CommandId::parse("directory.choose:roms"),
            Some(CommandId::ChooseDirectory("roms".to_owned()))
        );
        assert_eq!(
            CommandId::parse("directory.choose:bios"),
            Some(CommandId::ChooseFirmwareDirectory)
        );
        assert_eq!(
            CommandId::parse("directory.reset:sram"),
            Some(CommandId::ResetDirectory("sram".to_owned()))
        );
        assert_eq!(CommandId::parse("directory.choose:unknown"), None);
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
        assert_eq!(
            CommandId::parse("system.sg1000"),
            Some(CommandId::SelectSg1000)
        );
        assert_eq!(CommandId::parse("system.megadrive"), None);
        assert_eq!(CommandId::parse("unknown"), None);
    }

    #[test]
    fn fm_modes_and_zero_gain_are_accepted_with_bounded_values() {
        assert_eq!(
            CommandId::parse("audio.fm.mode:off"),
            Some(CommandId::SetAudioFmMode("off".to_owned()))
        );
        assert_eq!(
            CommandId::parse("audio.fm.mode:auto"),
            Some(CommandId::SetAudioFmMode("auto".to_owned()))
        );
        assert_eq!(
            CommandId::parse("audio.fm.mode:on"),
            Some(CommandId::SetAudioFmMode("on".to_owned()))
        );
        assert_eq!(
            CommandId::parse("audio.fm.gain:0"),
            Some(CommandId::SetAudioFmGain(0))
        );
        assert_eq!(
            CommandId::parse("audio.fm.gain:200"),
            Some(CommandId::SetAudioFmGain(200))
        );
        assert_eq!(CommandId::parse("audio.fm.gain:201"), None);
        assert_eq!(CommandId::parse("audio.fm.gain:invalid"), None);
        assert_eq!(CommandId::parse("audio.fm.mode:unknown"), None);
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
