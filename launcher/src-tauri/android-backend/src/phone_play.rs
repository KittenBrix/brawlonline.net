//! What a phone does with a game the desktop's code is about to start, just before the app starts it.
//!
//! - **Settings.** The desktop has a `User` folder for Play and another for replays; a phone has one, which both of its
//!   games read. So a replay's own settings are put in it here, and the few values that are a phone's own.
//! - **EmissaryRecomp.** Android's is an add-on of the app's, which the desktop's code can't see: to that code it is not
//!   installed, so it starts Dolphin with the same card, boot file and settings. When the player picked EmissaryRecomp and
//!   the app has it, that start is turned into one of EmissaryRecomp's ([`GameStart::emissary`]).

use crate::engine::{wait_for, Game, GameStart};
use crate::host::Phone;
use futures::future::BoxFuture;
use futures::FutureExt;
use ppo_common::fetch_error::JsError;
use ppo_common::input_delay::{input_delay_for_game, offline_delay_frames, INPUT_DELAY_NORMAL, INPUT_DELAY_SMOOTH};
use ppo_dolphin_base::config::ini_file::IniFile;
use ppo_dolphin_mods::plus_family::{identify_plus_family_card_in, plus_family_builds, PlusFamilyBuild, PlusFamilyGame};
use ppo_emissary::emissary::{EmissaryOptions, EmissaryRecomp};
use ppo_emissary::fetch::{Fetch, FetchInit, Response};
use ppo_settings::settings_manager::SettingsManager;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const LOG: ppo_core::Scope = ppo_core::Scope::new("android");
const ONLINE: &str = "Online";

/// How EmissaryRecomp plays a start. Without `mod`: Project+.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct EmissaryPlay {
    #[serde(rename = "mod", skip_serializing_if = "Option::is_none")]
    pub build: Option<ModPlay>,
}

/// A mod of Project+: its folder on the card, whose codes the game gets, and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModPlay {
    pub folder: String,
    pub name: String,
}

/// The app's answer to `emissary` (which updates the add-on first, as the desktop does before Play).
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
struct AddOn {
    installed: bool,
    /// It plays mods of Project+ on their own cards.
    mods: bool,
}

pub struct PhonePlay {
    phone: Arc<dyn Phone>,
    settings: SettingsManager,
    data: PathBuf,
    /// The app has the add-on: the desktop's word that it is not installed is not for the player.
    installed: AtomicBool,
}

impl PhonePlay {
    pub fn new(phone: Arc<dyn Phone>, settings: SettingsManager, data: PathBuf) -> PhonePlay {
        PhonePlay { phone, settings, data, installed: AtomicBool::new(false) }
    }

    /// Settles `start` and writes the settings its game reads.
    pub fn prepare(&self, start: &mut GameStart) -> Result<(), String> {
        let Some(boot) = start.boot.clone() else { return Ok(()) };
        let settings = self.settings.get_value()["settings"].clone();
        let add_on = if settings["playProjectPlusWith"] == "emissary" { self.add_on() } else { AddOn::default() };
        self.installed.store(add_on.installed, Ordering::SeqCst);
        wait_for(|| {
            tokio::runtime::Handle::current().block_on(async {
                if add_on.installed {
                    start.emissary = self.emissary(start, &boot, add_on).await;
                    if start.emissary.is_some() {
                        start.game = Game::Emissary;
                    }
                }
                let user = self.data.join("User");
                match start.user.as_deref().map(Path::new) {
                    Some(own) if start.comm.is_some() && own != user => self.take_settings(own, &user).await,
                    _ => write_online(&user, self.phones_values(&settings, start.game)).await,
                }
            })
        })
    }

    fn add_on(&self) -> AddOn {
        let answer = wait_for(|| self.phone.ask("emissary", Value::Null));
        match answer.and_then(|a| if a.is_null() { Ok(AddOn::default()) } else { serde_json::from_value(a).map_err(|e| e.to_string()) }) {
            Ok(add_on) => add_on,
            Err(e) => {
                LOG.warn(format!("Dolphin plays: the app could not say whether EmissaryRecomp is there: {e}"));
                AddOn::default()
            }
        }
    }

    /// None: Dolphin's to play, as a room, a video, Project Punch, and a replay of a mod or an older Project+ are.
    async fn emissary(&self, start: &GameStart, boot: &str, add_on: AddOn) -> Option<EmissaryPlay> {
        if start.room.is_some() || !start.rest.is_empty() {
            return None;
        }
        let user = self.data.join("User");
        let card = start.config.get("Dolphin.General.WiiSDCardPath")?;
        let netplay_launcher = user.join("Launcher").join("Project+ Netplay Launcher.dol");
        if Path::new(card) == user.join("Wii").join("sd.raw") {
            return (Path::new(boot) == netplay_launcher).then(EmissaryPlay::default);
        }
        if start.comm.is_some() || !add_on.mods {
            return None;
        }
        Some(EmissaryPlay { build: Some(mod_on(plus_family_builds(), card, boot).await?) })
    }

    /// The values the desktop's code does not write, or not as a phone plays them. Normal is played as Smooth
    /// (src/android/game_settings.ts phoneInputDelay says why).
    fn phones_values(&self, settings: &Value, game: Game) -> Vec<(String, String)> {
        let config = std::fs::read(self.data.join("Config.toml")).unwrap_or_default();
        let interpolates = game == Game::Emissary && ppo_emissary::launch::config_interpolates(&String::from_utf8_lossy(&config));
        let picked = self.settings.get_input_delay();
        let delay = if picked == INPUT_DELAY_NORMAL { INPUT_DELAY_SMOOTH } else { picked };
        let offline_on = settings["offlineInputDelay"].as_bool().unwrap_or(true);
        let offline = offline_delay_frames(delay, offline_on, settings["lastOnlineInputDelay"].as_f64(), interpolates);
        let mobile = settings["matchMobile"].as_bool().unwrap_or(true);
        vec![
            ("InputDelay".into(), input_delay_for_game(delay, interpolates).to_string()),
            ("OfflineInputDelay".into(), offline.to_string()),
            ("MatchMobile".into(), if mobile { "True" } else { "False" }.into()),
        ]
    }

    /// A replay's settings into the phone's folder: every start writes all of them, so the next game has its own again.
    async fn take_settings(&self, from: &Path, to: &Path) -> Result<(), String> {
        let file = from.join("Config/Dolphin.ini").to_string_lossy().into_owned();
        let ini = IniFile::init(&file).await;
        let values = ini.get_section(ONLINE).map(|online| ini.get_keys(ONLINE).into_iter().map(|key| (key.clone(), online.get(&key, ""))).collect());
        write_online(to, values.unwrap_or_default()).await?;
        // A mod's own game settings, which the desktop's code just wrote for it.
        let Ok(files) = std::fs::read_dir(from.join("GameSettings")) else { return Ok(()) };
        let folder = to.join("GameSettings");
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for file in files.flatten() {
            std::fs::copy(file.path(), folder.join(file.file_name())).map_err(|e| format!("{}: {e}", file.path().display()))?;
        }
        Ok(())
    }

    /// An answer for the page, a start's without "EmissaryRecomp is not installed" when the app has it.
    pub fn told(&self, mut answer: Value) -> Value {
        if self.installed.load(Ordering::SeqCst) {
            if let Some(answer) = answer.as_object_mut() {
                answer.shift_remove("emissaryFallback");
            }
        }
        answer
    }
}

/// The mod of `builds` that `card` booted from `boot` is.
pub async fn mod_on(builds: &[PlusFamilyBuild], card: &str, boot: &str) -> Option<ModPlay> {
    let game = PlusFamilyGame { sd_path: Some(card.to_owned()), launcher_path: Some(boot.to_owned()) };
    let build = identify_plus_family_card_in(builds, &game, boot).await?.build;
    // (A folder in a folder, Combo Mode's, is Dolphin's: Android's EmissaryRecomp takes its codes from one folder.)
    let plain = build.folder.chars().all(|c| c.is_ascii_alphanumeric() || " ._+-".contains(c));
    plain.then_some(ModPlay { folder: build.folder, name: build.name })
}

async fn write_online(user: &Path, values: Vec<(String, String)>) -> Result<(), String> {
    let file = user.join("Config/Dolphin.ini").to_string_lossy().into_owned();
    let saved = IniFile::modify(&file, |mut ini| async move {
        for (key, value) in &values {
            ini.get_or_create_section(ONLINE).set(key, value);
        }
        ini.save().await
    });
    saved.await.map_err(|e| format!("{file}: {}", e.message))
}

/// EmissaryRecomp as the desktop's code finds it on a phone: never installed, and it asks nobody for a release.
pub fn none_installed(root: PathBuf) -> EmissaryRecomp {
    struct Offline;
    impl Fetch for Offline {
        fn fetch(&self, _: String, _: FetchInit) -> BoxFuture<'static, Result<Response, JsError>> {
            async { Err(JsError::error("the app has its own EmissaryRecomp")) }.boxed()
        }
    }
    let mut options = EmissaryOptions::new(root.to_string_lossy(), Arc::new(|| Some("disc".into())), Arc::new(|| true), Arc::new(String::new));
    options.fetch = Some(Arc::new(Offline));
    EmissaryRecomp::new(options)
}
