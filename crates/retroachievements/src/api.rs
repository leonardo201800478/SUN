#![forbid(unsafe_code)]

//! RetroAchievements Web API (`dorequest.php`) client using OS-native TLS (`curl`).
//!
//! All calls are synchronous and intended to be invoked strictly from a dedicated
//! background network thread — never on the UI thread or inside CHRONOS.

use std::process::Command;

const RA_API_URL: &str = "https://retroachievements.org/dorequest.php";
const USER_AGENT: &str = "SUN-Emulator-V2/0.1 (Windows; SMS)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaLoginResult {
    pub username: String,
    pub token: String,
    pub score: u64,
    pub softcore_score: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaAchievementDef {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub points: u32,
    pub mem_addr: String,
    pub badge_name: String,
    /// Official RA flags: 3 = Core (official), 5 = Unofficial.
    pub flags: u32,
    pub unlocked_softcore: bool,
    pub unlocked_hardcore: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaGameInfo {
    pub game_id: u32,
    pub title: String,
    pub console_id: u32,
    pub rom_md5: String,
    pub achievements: Vec<RaAchievementDef>,
}

fn post_form(fields: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "--silent",
        "--show-error",
        "--max-time",
        "12",
        "--user-agent",
        USER_AGENT,
        "-X",
        "POST",
    ]);
    for (key, value) in fields {
        cmd.arg("--data-urlencode");
        cmd.arg(format!("{key}={value}"));
    }
    cmd.arg(RA_API_URL);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|err| format!("Falha ao executar cliente HTTPS do sistema (curl): {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Erro de comunicação com RetroAchievements: {}",
            stderr.trim()
        ));
    }
    let body = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&body)
        .map_err(|err| format!("Resposta JSON inválida do RetroAchievements: {err}"))?;
    if json.get("Success").and_then(|v| v.as_bool()) == Some(false) {
        let msg = json
            .get("Error")
            .and_then(|v| v.as_str())
            .unwrap_or("Falha desconhecida no servidor RetroAchievements.");
        return Err(msg.to_owned());
    }
    Ok(json)
}

/// Authenticate with username + password (`r=login2`) and obtain a session token.
pub fn login_with_password(username: &str, password: &str) -> Result<RaLoginResult, String> {
    let json = post_form(&[("r", "login2"), ("u", username), ("p", password)])?;
    let user = json
        .get("User")
        .and_then(|v| v.as_str())
        .unwrap_or(username)
        .to_owned();
    let token = json
        .get("Token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Servidor RetroAchievements não retornou token de sessão.".to_owned())?
        .to_owned();
    let score = json.get("Score").and_then(|v| v.as_u64()).unwrap_or(0);
    let softcore_score = json
        .get("SoftcoreScore")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    Ok(RaLoginResult {
        username: user,
        token,
        score,
        softcore_score,
    })
}

/// Validate a previously saved DPAPI token (`r=login2` with `t=token`).
pub fn login_with_token(username: &str, token: &str) -> Result<RaLoginResult, String> {
    let json = post_form(&[("r", "login2"), ("u", username), ("t", token)])?;
    let user = json
        .get("User")
        .and_then(|v| v.as_str())
        .unwrap_or(username)
        .to_owned();
    let returned_token = json
        .get("Token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(token)
        .to_owned();
    let score = json.get("Score").and_then(|v| v.as_u64()).unwrap_or(0);
    let softcore_score = json
        .get("SoftcoreScore")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    Ok(RaLoginResult {
        username: user,
        token: returned_token,
        score,
        softcore_score,
    })
}

/// Identify a game by its MD5 hash (`r=gameid`). Returns `0` if unsupported.
pub fn lookup_game_id(md5_hex: &str) -> Result<u32, String> {
    let json = post_form(&[("r", "gameid"), ("m", md5_hex)])?;
    Ok(json.get("GameID").and_then(|v| v.as_u64()).unwrap_or(0) as u32)
}

/// Fetch game metadata, core achievements (`Flags == 3`), and current user unlocks.
pub fn load_game_data(
    username: &str,
    token: &str,
    game_id: u32,
    rom_md5: &str,
    hardcore: bool,
) -> Result<RaGameInfo, String> {
    let game_id_str = game_id.to_string();
    let patch = post_form(&[
        ("r", "patch"),
        ("u", username),
        ("t", token),
        ("g", &game_id_str),
    ])?;
    let patch_data = patch
        .get("PatchData")
        .ok_or_else(|| "Resposta patch sem PatchData.".to_owned())?;
    let title = patch_data
        .get("Title")
        .and_then(|v| v.as_str())
        .unwrap_or("Jogo RetroAchievements")
        .to_owned();
    let console_id = patch_data
        .get("ConsoleID")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;

    let unlocks_hc = fetch_unlock_ids(username, token, game_id, true).unwrap_or_default();
    let unlocks_sc = if hardcore {
        Vec::new()
    } else {
        fetch_unlock_ids(username, token, game_id, false).unwrap_or_default()
    };

    let mut achievements = Vec::new();
    if let Some(items) = patch_data.get("Achievements").and_then(|v| v.as_array()) {
        for item in items {
            let flags = item.get("Flags").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            if flags != 3 {
                // Only official Core achievements (Flags == 3).
                continue;
            }
            let id = item.get("ID").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            if id == 0 {
                continue;
            }
            achievements.push(RaAchievementDef {
                id,
                title: item
                    .get("Title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned(),
                description: item
                    .get("Description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned(),
                points: item.get("Points").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                mem_addr: item
                    .get("MemAddr")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned(),
                badge_name: item
                    .get("BadgeName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned(),
                flags,
                unlocked_hardcore: unlocks_hc.contains(&id),
                unlocked_softcore: unlocks_sc.contains(&id) || unlocks_hc.contains(&id),
            });
        }
    }

    let _ = post_form(&[
        ("r", "startsession"),
        ("u", username),
        ("t", token),
        ("g", &game_id_str),
        ("h", if hardcore { "1" } else { "0" }),
        ("m", rom_md5),
    ]);

    Ok(RaGameInfo {
        game_id,
        title,
        console_id,
        rom_md5: rom_md5.to_owned(),
        achievements,
    })
}

fn fetch_unlock_ids(
    username: &str,
    token: &str,
    game_id: u32,
    hardcore: bool,
) -> Result<Vec<u32>, String> {
    let game_id_str = game_id.to_string();
    let json = post_form(&[
        ("r", "unlocks"),
        ("u", username),
        ("t", token),
        ("g", &game_id_str),
        ("h", if hardcore { "1" } else { "0" }),
    ])?;
    let mut ids = Vec::new();
    if let Some(arr) = json.get("UserUnlocks").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.as_u64() {
                ids.push(id as u32);
            }
        }
    }
    Ok(ids)
}

/// Submit an unlocked achievement (`r=awardachievement`).
pub fn award_achievement(
    username: &str,
    token: &str,
    achievement_id: u32,
    hardcore: bool,
    rom_md5: &str,
) -> Result<(), String> {
    let id_str = achievement_id.to_string();
    let _ = post_form(&[
        ("r", "awardachievement"),
        ("u", username),
        ("t", token),
        ("a", &id_str),
        ("h", if hardcore { "1" } else { "0" }),
        ("m", rom_md5),
    ])?;
    Ok(())
}
