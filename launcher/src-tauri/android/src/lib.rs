//! The Skins page's backend for the Android app: the desktop's own (crates/skins), registered as on the desktop, called
//! by the app's launcher through JNI (jni_api.rs). What a phone does differently is decided here:
//!
//! - **No picture of the running game.** The desktop makes thumbnails and the live preview in a second Dolphin in the
//!   background; the phone's Dolphin is a screen of its own. Those endpoints say so ([`NoDolphin`]) and the page shows
//!   the skins' own portraits.
//! - **Skins never reach an online match** (`PPO_SKINS_ONLINE=0`, library_setup.rs): only extra costume slots, each told
//!   to the game as one that plays its stock costume online, no file for the game to open there, and no skin in the
//!   place of one of the game's costumes, which online games load.
//! - **Project+ only**, played by Play. Replays, spectating, rooms and the other builds keep their card as it is.

mod jni_api;

use futures::future::BoxFuture;
use futures::FutureExt;
use ppo_dolphin_base::error::{DolphinError, DolphinResult};
use ppo_dolphin_base::netplay_args::CardOverlay;
use ppo_dolphin_base::render_queue::RenderDolphin;
use ppo_dolphin_base::types::ReplayPlaybackStatus;
use ppo_ipc::{EventSink, Events, Registry};
use ppo_skins::card_list::{cards_dir, recomp_list, BuildCard, ListUse, PlayerFiles};
use ppo_skins::setup::{SkinsDolphin, SkinsSetup};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const NO_GAME_PICTURES: &str = "The app can't show the running game here.";

/// Where the app keeps what the backend reads.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paths {
    /// The library's folder is `<userData>/skins`.
    pub user_data: PathBuf,
    /// Project+'s card, which the game plays (files/data/sd.raw).
    pub card: PathBuf,
    /// The extracted disc, "" for none yet.
    #[serde(default)]
    pub disc: String,
    /// The core's `<User>/Online`, where the game reads skins.json.
    pub online_dir: PathBuf,
    pub website: String,
}

/// What a game start is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cards {
    /// Dolphin's `[Core] WiiSDCardList`.
    pub dolphin: PathBuf,
    /// EmissaryRecomp's `BRAWL_SD_CARD_LIST`.
    pub recomp: PathBuf,
}

struct NoDolphin(Paths);

impl RenderDolphin for NoDolphin {
    fn play(&self, _: Map<String, Value>) -> BoxFuture<'_, DolphinResult<()>> {
        async { Err(DolphinError::new(NO_GAME_PICTURES)) }.boxed()
    }
    fn read_status(&self) -> BoxFuture<'_, DolphinResult<Option<ReplayPlaybackStatus>>> {
        async { Err(DolphinError::new(NO_GAME_PICTURES)) }.boxed()
    }
    fn is_open(&self) -> bool {
        false
    }
    fn close(&self) -> BoxFuture<'_, DolphinResult<()>> {
        async { Ok(()) }.boxed()
    }
}

impl SkinsDolphin for NoDolphin {
    /// Its `Wii/sd.raw` is the card: a folder of the backend's own with a link to it ([`Backend::new`]).
    fn netplay_user_folder(&self) -> String {
        card_user(&self.0).to_string_lossy().into_owned()
    }
    fn launch_skin_preview_dolphin(&self, _: Option<CardOverlay>) -> Arc<dyn RenderDolphin> {
        Arc::new(NoDolphin(self.0.clone()))
    }
    fn launch_skin_thumbs_dolphin(&self, _: CardOverlay, _: u32) -> Arc<dyn RenderDolphin> {
        Arc::new(NoDolphin(self.0.clone()))
    }
    fn render_busy(&self) -> bool {
        false
    }
    fn disc(&self) -> Option<(String, String)> {
        // (An extracted disc is read as files: no DolphinTool.)
        Some((self.0.disc.clone(), String::new())).filter(|(disc, _)| ppo_common::fs_stat::is_dir(Path::new(disc)))
    }
    fn custom_textures_on(&self) -> BoxFuture<'static, bool> {
        async { false }.boxed()
    }
    fn set_custom_textures(&self, _: bool) -> BoxFuture<'static, Result<(), String>> {
        async { Err("Texture packs are not in the Android app yet.".to_owned()) }.boxed()
    }
}

/// A User folder as the desktop's backend looks for the card in: `Wii/sd.raw`.
fn card_user(paths: &Paths) -> PathBuf {
    paths.user_data.join("skins").join("card")
}

pub struct Backend {
    paths: Paths,
    registry: Registry,
    runtime: tokio::runtime::Runtime,
    /// One list at a time: they write the same files.
    turn: Mutex<()>,
}

impl Backend {
    pub fn new(paths: Paths, events: Arc<dyn EventSink>) -> Result<Backend, String> {
        // Read by library_setup.rs at every game start.
        std::env::set_var("PPO_SKINS_ONLINE", "0");
        link_card(&paths).map_err(|e| format!("the skins' folder: {e}"))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("skins")
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let mut registry = Registry::new();
        let _in = runtime.enter();
        ppo_skins::setup::setup(
            &mut registry,
            Events::new(events),
            SkinsSetup {
                dolphin: Arc::new(NoDolphin(paths.clone())),
                user_data: paths.user_data.to_string_lossy().into_owned(),
                builds: Arc::new(Vec::new),
                website: paths.website.clone(),
                songs: None,
                stages: None,
            },
        );
        drop(_in);
        Ok(Backend { paths, registry, runtime, turn: Mutex::new(()) })
    }

    /// An endpoint's answer. Blocks: the app calls it on a thread of its own.
    pub fn invoke(&self, name: &str, mut payload: Value) -> Result<Value, String> {
        leave_out_undefined(&mut payload);
        if let Some(answer) = without_the_game(name, &payload) {
            return answer;
        }
        let _in = self.runtime.enter();
        let answer = self.registry.invoke(name, payload).ok_or_else(|| format!("Not available on Android yet ({name})"))?;
        self.runtime.block_on(answer).map_err(|e| e.message)
    }

    /// What Play starts Project+ with; None: no skin is on, and the game starts as without this library.
    /// `running`: a game is still open, whose card stays as it is.
    pub fn play_cards(&self, running: bool) -> Result<Option<Cards>, String> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let dir = cards_dir(&self.paths.user_data);
        // The phone's games never write on the card: what the last one wrote goes, as without skins.
        if !running {
            let _ = std::fs::remove_file(dir.join("pplus.writes"));
        }
        let card = BuildCard { id: ppo_skins::library::PPLUS.into(), name: "Project+".into(), card: self.paths.card.clone(), folder: "Project+".into() };
        let file = ppo_skins::library_setup::card_list(
            &self.paths.user_data,
            &self.paths.online_dir,
            &[card],
            ListUse::Play { running },
            &|_| PlayerFiles::default(),
        )?;
        Ok(ppo_common::fs_stat::is_file(dir.join("pplus.overlay")).then(|| Cards { recomp: recomp_list(&file), dolphin: file }))
    }
}

/// What the page left undefined comes as this text (launcher/src/android/electron_shim.ts `encode`); the desktop's
/// endpoints know it as a member that isn't there.
fn leave_out_undefined(value: &mut Value) {
    const UNDEFINED: &str = "__undefined";
    match value {
        Value::Object(members) => {
            members.retain(|_, v| v.as_str() != Some(UNDEFINED));
            members.values_mut().for_each(leave_out_undefined);
        }
        Value::Array(items) => items.iter_mut().for_each(leave_out_undefined),
        _ => {}
    }
}

/// The answers of what the desktop does with its background Dolphin, and of putting a skin in a costume's place, which
/// this app doesn't do (above). None: the desktop's own answer.
fn without_the_game(name: &str, payload: &Value) -> Option<Result<Value, String>> {
    match name {
        "skins_replace" if payload["on"] == json!(true) => Some(Err(
            "On Android a skin gets a costume slot of its own. It can't take the place of one of the game's costumes.".into(),
        )),
        // (null: there is none, and the page shows the skin's portrait.)
        "skins_thumbs" => {
            let shas = payload["shas"].as_array().into_iter().flatten().filter_map(Value::as_str);
            Some(Ok(json!({ "thumbs": shas.map(|sha| (sha.to_owned(), Value::Null)).collect::<Map<_, _>>() })))
        }
        "skins_preview" | "skins_picturesMake" => Some(Err(NO_GAME_PICTURES.into())),
        _ => None,
    }
}

/// `<card_user>/Wii/sd.raw` -> the card.
fn link_card(paths: &Paths) -> std::io::Result<()> {
    let link = card_user(paths).join("Wii").join("sd.raw");
    if std::fs::read_link(&link).is_ok_and(|to| to == paths.card) {
        return Ok(());
    }
    ppo_common::fs_stat::create_dir_all(link.parent().unwrap())?;
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&paths.card, &link)
}
