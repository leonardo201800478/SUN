use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread::{self, JoinHandle},
};

use sun_retroachievements::{
    RaCredentials, RaGameInfo, RaLoginResult, RaRuntimeEvaluator, RaTriggeredAchievement,
    award_achievement, clear_credentials, default_credentials_path, load_credentials,
    load_game_data, login_with_password, login_with_token, lookup_game_id, save_credentials,
    sms_rom_md5_hex,
};

pub enum RaRequest {
    RestoreSavedSession,
    Login {
        username: String,
        password: String,
    },
    Logout,
    IdentifyRom {
        path: PathBuf,
        hardcore: bool,
    },
    ClearGame,
    AwardAchievement {
        achievement_id: u32,
        title: String,
        points: u32,
        hardcore: bool,
    },
    Shutdown,
}

pub enum RaEvent {
    LoginSucceeded {
        username: String,
        score: u64,
        softcore_score: u64,
        from_saved_credentials: bool,
    },
    LoginFailed(String),
    LoggedOut,
    GameIdentified {
        game: RaGameInfo,
        evaluator: RaRuntimeEvaluator,
        hardcore: bool,
    },
    GameUnsupported {
        md5: String,
    },
    GameLookupFailed(String),
    GameCleared,
    AwardConfirmed {
        title: String,
        points: u32,
        hardcore: bool,
    },
    AwardFailed {
        title: String,
        error: String,
    },
}

pub struct RaManager {
    tx: Sender<RaRequest>,
    rx: Receiver<RaEvent>,
    _join: Option<JoinHandle<()>>,
}

impl RaManager {
    pub fn start() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<RaRequest>();
        let (evt_tx, evt_rx) = mpsc::channel::<RaEvent>();
        let join = thread::Builder::new()
            .name("sun-retroachievements".to_owned())
            .spawn(move || run_ra_worker(req_rx, evt_tx))
            .ok();
        Self {
            tx: req_tx,
            rx: evt_rx,
            _join: join,
        }
    }

    pub fn restore_saved_session(&self) {
        let _ = self.tx.send(RaRequest::RestoreSavedSession);
    }

    pub fn login(&self, username: String, password: String) {
        let _ = self.tx.send(RaRequest::Login { username, password });
    }

    pub fn logout(&self) {
        let _ = self.tx.send(RaRequest::Logout);
    }

    pub fn identify_rom(&self, path: PathBuf, hardcore: bool) {
        let _ = self.tx.send(RaRequest::IdentifyRom { path, hardcore });
    }

    pub fn clear_game(&self) {
        let _ = self.tx.send(RaRequest::ClearGame);
    }

    pub fn award_achievement(&self, unlocked: &RaTriggeredAchievement, hardcore: bool) {
        let _ = self.tx.send(RaRequest::AwardAchievement {
            achievement_id: unlocked.id,
            title: unlocked.title.clone(),
            points: unlocked.points,
            hardcore,
        });
    }

    pub fn try_recv(&self) -> Result<RaEvent, TryRecvError> {
        self.rx.try_recv()
    }
}

impl Drop for RaManager {
    fn drop(&mut self) {
        let _ = self.tx.send(RaRequest::Shutdown);
    }
}

fn run_ra_worker(requests: Receiver<RaRequest>, events: Sender<RaEvent>) {
    let creds_path = default_credentials_path();
    let mut active_credentials: Option<RaCredentials> = None;
    let mut active_rom_md5 = String::new();

    while let Ok(request) = requests.recv() {
        match request {
            RaRequest::RestoreSavedSession => match load_credentials(&creds_path) {
                Ok(Some(creds)) => match login_with_token(&creds.username, &creds.token) {
                    Ok(RaLoginResult {
                        username,
                        token,
                        score,
                        softcore_score,
                    }) => {
                        let refreshed = RaCredentials {
                            username: username.clone(),
                            token,
                        };
                        let _ = save_credentials(&creds_path, &refreshed);
                        active_credentials = Some(refreshed);
                        let _ = events.send(RaEvent::LoginSucceeded {
                            username,
                            score,
                            softcore_score,
                            from_saved_credentials: true,
                        });
                    }
                    Err(err) => {
                        let _ = events.send(RaEvent::LoginFailed(format!(
                            "Sessão salva expirada ou offline: {err}"
                        )));
                    }
                },
                Ok(None) => {}
                Err(err) => {
                    let _ = events.send(RaEvent::LoginFailed(format!(
                        "Não foi possível descriptografar credenciais salvas: {err}"
                    )));
                }
            },
            RaRequest::Login { username, password } => {
                let trimmed_user = username.trim().to_owned();
                if trimmed_user.is_empty() || password.is_empty() {
                    let _ = events.send(RaEvent::LoginFailed(
                        "Informe usuário e senha do RetroAchievements.".to_owned(),
                    ));
                    continue;
                }
                match login_with_password(&trimmed_user, &password) {
                    Ok(RaLoginResult {
                        username,
                        token,
                        score,
                        softcore_score,
                    }) => {
                        let creds = RaCredentials {
                            username: username.clone(),
                            token,
                        };
                        if let Err(err) = save_credentials(&creds_path, &creds) {
                            let _ = events.send(RaEvent::LoginFailed(format!(
                                "Login ok, mas falhou ao criptografar token via DPAPI: {err}"
                            )));
                        }
                        active_credentials = Some(creds);
                        let _ = events.send(RaEvent::LoginSucceeded {
                            username,
                            score,
                            softcore_score,
                            from_saved_credentials: false,
                        });
                    }
                    Err(err) => {
                        let _ = events.send(RaEvent::LoginFailed(err));
                    }
                }
            }
            RaRequest::Logout => {
                active_credentials = None;
                active_rom_md5.clear();
                let _ = clear_credentials(&creds_path);
                let _ = events.send(RaEvent::LoggedOut);
            }
            RaRequest::IdentifyRom { path, hardcore } => {
                let Some(creds) = active_credentials.as_ref() else {
                    continue;
                };
                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(err) => {
                        let _ = events.send(RaEvent::GameLookupFailed(format!(
                            "Erro ao ler ROM para hash RA: {err}"
                        )));
                        continue;
                    }
                };
                let md5 = sms_rom_md5_hex(&bytes);
                match lookup_game_id(&md5) {
                    Ok(0) => {
                        active_rom_md5.clear();
                        let _ = events.send(RaEvent::GameUnsupported { md5 });
                    }
                    Ok(game_id) => {
                        match load_game_data(&creds.username, &creds.token, game_id, &md5, hardcore)
                        {
                            Ok(game) => {
                                active_rom_md5 = md5;
                                let evaluator =
                                    RaRuntimeEvaluator::load(&game.achievements, hardcore);
                                let _ = events.send(RaEvent::GameIdentified {
                                    game,
                                    evaluator,
                                    hardcore,
                                });
                            }
                            Err(err) => {
                                let _ = events.send(RaEvent::GameLookupFailed(err));
                            }
                        }
                    }
                    Err(err) => {
                        let _ = events.send(RaEvent::GameLookupFailed(err));
                    }
                }
            }
            RaRequest::ClearGame => {
                active_rom_md5.clear();
                let _ = events.send(RaEvent::GameCleared);
            }
            RaRequest::AwardAchievement {
                achievement_id,
                title,
                points,
                hardcore,
            } => {
                let Some(creds) = active_credentials.as_ref() else {
                    continue;
                };
                match award_achievement(
                    &creds.username,
                    &creds.token,
                    achievement_id,
                    hardcore,
                    &active_rom_md5,
                ) {
                    Ok(()) => {
                        let _ = events.send(RaEvent::AwardConfirmed {
                            title,
                            points,
                            hardcore,
                        });
                    }
                    Err(err) => {
                        let _ = events.send(RaEvent::AwardFailed { title, error: err });
                    }
                }
            }
            RaRequest::Shutdown => break,
        }
    }
}
