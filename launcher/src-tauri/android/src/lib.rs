//! The Skins page's backend for the Android app: the desktop's own (crates/skins), registered as on the desktop, called
//! by the app's launcher through JNI (jni_api.rs). What a phone does differently is decided here:
//!
//! - **The live preview** plays in a second Dolphin without a screen, as on the desktop (preview.rs), which a game that
//!   starts closes. The app makes no thumbnails or art in it: those endpoints say so ([`NoPictures`]) and the page shows
//!   the skins' own portraits.
//! - **Skins never reach an online match** (`PPO_SKINS_ONLINE=0`, library_setup.rs): only extra costume slots, each told
//!   to the game as one that plays its stock costume online, no file for the game to open there, and no skin in the
//!   place of one of the game's costumes, which online games load.
//! - **Stages and music as on the desktop.** What is on is there in every game Play starts. Of the stages that is only
//!   those that play as the stock one does (ppo-stages `For::Online`: its own file with another look), and music is only
//!   what this player hears; nothing of either is sent to anyone.
//! - **Texture packs** are in the game's own User folder (`Load/Textures`), and the game's custom textures are on when
//!   there is one that is on ([`Cards::textures`]): there is no setting of its own for them.
//! - **Project+ only**, played by Play. Replays, spectating, rooms and the other builds keep their card as it is.

mod jni_api;
mod preview;

pub use preview::{HostState, PreviewHost};

use futures::future::BoxFuture;
use futures::FutureExt;
use ppo_dolphin_base::error::{DolphinError, DolphinResult};
use ppo_dolphin_base::netplay_args::CardOverlay;
use ppo_dolphin_base::render_queue::RenderDolphin;
use ppo_dolphin_base::types::ReplayPlaybackStatus;
use ppo_ipc::{EventSink, Events, Registry};
use ppo_music::setup::{Build, Music, MusicSetup, PageSongs};
use ppo_skins::card_list::{cards_dir, recomp_list, BuildCard, ListUse, PlayerFiles};
use ppo_skins::setup::{SkinsDolphin, SkinsSetup};
use ppo_stages::library::For;
use ppo_stages::setup::{PageStages, Stages, StagesSetup};
use preview::{address_for_the_page, PhonePreview, Previews};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const LOG: ppo_core::Scope = ppo_core::Scope::new("skins/cards");
const NO_GAME_PICTURES: &str = "The app can't make pictures in the game.";
/// The games store, for the HD textures (launcher/src/android/games.ts CATALOG_URL).
const GAMES: &str = "https://brawlonline.net/downloads/games/catalog.json";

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
    /// What the page loads from its game-asset address: the pictures of the stages, and a song it plays.
    pub assets: PathBuf,
    pub website: String,
}

/// What a game start is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cards {
    /// Dolphin's `[Core] WiiSDCardList`.
    pub dolphin: PathBuf,
    /// EmissaryRecomp's `BRAWL_SD_CARD_LIST`; None: nothing of the player's is on the card.
    pub recomp: Option<PathBuf>,
    /// EmissaryRecomp's `BRAWL_TEXTURE_FOLDERS`; Dolphin finds the same folders itself, with `HiresTextures` on. None: no
    /// texture pack is on.
    pub textures: Option<PathBuf>,
}

/// Settings' disc image. (An extracted disc is read as files: no DolphinTool.)
fn disc(paths: &Paths) -> Option<(String, String)> {
    Some((paths.disc.clone(), String::new())).filter(|(disc, _)| ppo_common::fs_stat::is_dir(Path::new(disc)))
}

struct NoPictures;

impl RenderDolphin for NoPictures {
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

struct Phone {
    paths: Paths,
    previews: Arc<Previews>,
}

impl SkinsDolphin for Phone {
    /// Its `Wii/sd.raw` is the card and its `Load` the game's: a folder of the backend's own with links ([`link_user`]).
    fn netplay_user_folder(&self) -> String {
        card_user(&self.paths).to_string_lossy().into_owned()
    }
    fn launch_skin_preview_dolphin(&self, overlay: Option<CardOverlay>) -> Arc<dyn RenderDolphin> {
        PhonePreview::new(self.previews.clone(), overlay)
    }
    fn launch_skin_thumbs_dolphin(&self, _: CardOverlay, _: u32) -> Arc<dyn RenderDolphin> {
        Arc::new(NoPictures)
    }
    fn render_busy(&self) -> bool {
        false
    }
    fn disc(&self) -> Option<(String, String)> {
        disc(&self.paths)
    }
    // (On for a game when a pack is: [`Cards::textures`].)
    fn custom_textures_on(&self) -> BoxFuture<'static, bool> {
        async { true }.boxed()
    }
    fn set_custom_textures(&self, _: bool) -> BoxFuture<'static, Result<(), String>> {
        async { Ok(()) }.boxed()
    }
}

/// A User folder as the desktop's backend looks for the card (`Wii/sd.raw`) and the texture packs (`Load`) in.
fn card_user(paths: &Paths) -> PathBuf {
    paths.user_data.join("skins").join("card")
}

fn pplus(paths: &Paths) -> BuildCard {
    BuildCard { id: ppo_skins::library::PPLUS.into(), name: "Project+".into(), card: paths.card.clone(), folder: "Project+".into() }
}

/// The Music tab (app/src/music_tab.rs), with Project+ alone.
fn music(paths: &Paths) -> Arc<Music> {
    let (builds, of) = (paths.clone(), paths.clone());
    Music::new(MusicSetup {
        user_data: paths.user_data.clone(),
        assets: paths.assets.clone(),
        builds: Arc::new(move || {
            let BuildCard { id, name, card, folder } = pplus(&builds);
            Vec::from_iter(Some(Build { id, name, card, folder }).filter(|b| ppo_common::fs_stat::is_file(&b.card)))
        }),
        disc: Arc::new(move |file| ppo_skins::pack::disc_reader(&disc(&of)?.0, None)(file)),
    })
}

/// The Stages tab (app/src/stages_tab.rs).
fn stages(paths: &Paths) -> Arc<Stages> {
    let builds = paths.clone();
    Stages::new(StagesSetup {
        user_data: paths.user_data.clone(),
        assets: paths.assets.clone(),
        builds: Arc::new(move || vec![pplus(&builds)]),
        website: paths.website.clone(),
    })
}

pub struct Backend {
    paths: Paths,
    previews: Arc<Previews>,
    registry: Registry,
    music: Arc<Music>,
    stages: Arc<Stages>,
    runtime: tokio::runtime::Runtime,
    /// One list at a time: they write the same files.
    turn: Mutex<()>,
}

impl Backend {
    pub fn new(paths: Paths, events: Arc<dyn EventSink>, preview: Arc<dyn PreviewHost>) -> Result<Backend, String> {
        // Read by library_setup.rs at every game start.
        std::env::set_var("PPO_SKINS_ONLINE", "0");
        link_user(&paths).map_err(|e| format!("the skins' folder: {e}"))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("skins")
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let mut registry = Registry::new();
        let _in = runtime.enter();
        let events = Events::new(events);
        let live = Previews::new(preview, &paths.user_data, &paths.card);
        let (music, stages) = (music(&paths), stages(&paths));
        ppo_music::setup::setup(&mut registry, events.clone(), &music);
        let (previews, _) = ppo_skins::setup::setup(
            &mut registry,
            events.clone(),
            SkinsSetup {
                dolphin: Arc::new(Phone { paths: paths.clone(), previews: live.clone() }),
                user_data: paths.user_data.to_string_lossy().into_owned(),
                builds: Arc::new(Vec::new),
                website: paths.website.clone(),
                // (The accounts API is at the website's address: common/src/product.rs.)
                api: paths.website.clone(),
                games: GAMES.into(),
                songs: Some(Arc::new(PageSongs(music.clone()))),
                stages: Some(Arc::new(PageStages(stages.clone()))),
            },
        );
        ppo_stages::setup::setup(&mut registry, events, &stages, previews);
        drop(_in);
        Ok(Backend { paths, previews: live, registry, music, stages, runtime, turn: Mutex::new(()) })
    }

    /// An endpoint's answer. Blocks: the app calls it on a thread of its own.
    pub fn invoke(&self, name: &str, mut payload: Value) -> Result<Value, String> {
        leave_out_undefined(&mut payload);
        if let Some(answer) = without_the_game(name, &payload) {
            return answer;
        }
        // (First its Dolphin, which ends the wait of one still starting; then what the desktop does.)
        if name == "skins_stopPreview" {
            self.previews.host.close();
        }
        let _in = self.runtime.enter();
        let answer = self.registry.invoke(name, payload).ok_or_else(|| format!("Not available on Android yet ({name})"))?;
        let mut answer = self.runtime.block_on(answer).map_err(|e| e.message)?;
        if name == "skins_preview" || name == "stages_preview" {
            address_for_the_page(&mut answer);
        }
        Ok(answer)
    }

    /// What Play starts Project+ with; None: nothing of the player's is on, and the game starts as without this library.
    /// `running`: a game is still open, whose card stays as it is.
    pub fn play_cards(&self, running: bool) -> Result<Option<Cards>, String> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let dir = cards_dir(&self.paths.user_data);
        // The phone's games never write on the card: what the last one wrote goes, as without skins.
        if !running {
            let _ = std::fs::remove_file(dir.join("pplus.writes"));
        }
        let builds = [pplus(&self.paths)];
        let file = ppo_skins::library_setup::card_list(
            &self.paths.user_data,
            &self.paths.online_dir,
            &builds,
            ListUse::Play { running },
            &|b| self.player_files(b),
        )?;
        let textures = self.texture_folders(&builds).unwrap_or_else(|e| {
            LOG.error(format!("The texture packs were left out: {e}"));
            None
        });
        let recomp = ppo_common::fs_stat::is_file(dir.join("pplus.overlay")).then(|| recomp_list(&file));
        Ok((recomp.is_some() || textures.is_some()).then_some(Cards { dolphin: file, recomp, textures }))
    }

    /// The music and stages on the card (app/src/skin_cards.rs). What can't be read leaves the game's own.
    fn player_files(&self, b: &BuildCard) -> PlayerFiles {
        let build = Build { id: b.id.clone(), name: b.name.clone(), card: b.card.clone(), folder: b.folder.clone() };
        let (files, mut hosted) = self.music.card_files(&build, false).unwrap_or_else(|e| {
            LOG.error(format!("The music was left out: {e}"));
            Default::default()
        });
        hosted.extend(self.stages.card_files(b, For::Online).unwrap_or_else(|e| {
            LOG.error(format!("The stages were left out: {e}"));
            Vec::new()
        }));
        let stage_select = self.stages.stage_select(b, For::Online).unwrap_or_else(|e| {
            LOG.error(format!("The stage select's pictures were left out: {e}"));
            Vec::new()
        });
        PlayerFiles { files, hosted, stage_select }
    }

    /// The file of the folders with a texture in them; None: there is none.
    fn texture_folders(&self, builds: &[BuildCard]) -> Result<Option<PathBuf>, String> {
        let text = ppo_skins::texture_packs::texture_folders(&card_user(&self.paths).to_string_lossy(), builds);
        let some = |line: &&str| line.split_once('\t').is_some_and(|(_, dir)| has_texture(Path::new(dir)));
        let lines: Vec<&str> = text.lines().filter(some).collect();
        if lines.is_empty() {
            return Ok(None);
        }
        let file = cards_dir(&self.paths.user_data).join("textures.txt");
        std::fs::write(&file, lines.join("\n") + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(Some(file))
    }
}

/// A picture in `dir` or below it. (The folder of a pack that is off, or was removed, can still be there.)
fn has_texture(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let (path, kind) = (e.path(), e.file_type());
        kind.is_ok_and(|k| k.is_dir() && has_texture(&path) || k.is_file() && path.extension().is_some_and(|x| x == "dds" || x == "png"))
    })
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

/// The answers of the pictures the desktop makes in its background Dolphin, and of putting a skin in a costume's place, which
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
        "skins_picturesMake" => Some(Err(NO_GAME_PICTURES.into())),
        // (The desktop's own process plays the page's songs; here the page does, music/player.ts.)
        "music_start" => Some(Ok(json!({ "played": false }))),
        "music_volume" | "music_stop" => Some(Ok(json!({ "success": true }))),
        _ => None,
    }
}

/// `<card_user>/Wii/sd.raw` -> the card, `<card_user>/Load` -> the game's `<User>/Load`.
fn link_user(paths: &Paths) -> std::io::Result<()> {
    let user = card_user(paths);
    let load = paths.online_dir.parent().unwrap_or(&paths.online_dir).join("Load");
    ppo_common::fs_stat::create_dir_all(&load)?;
    for (link, to) in [(user.join("Wii").join("sd.raw"), &paths.card), (user.join("Load"), &load)] {
        if std::fs::read_link(&link).is_ok_and(|now| now == *to) {
            continue;
        }
        ppo_common::fs_stat::create_dir_all(link.parent().unwrap())?;
        // (0.2.69-2 had a folder of its own there, which a texture pack brought in with a skin can be in.)
        if ppo_common::fs_stat::is_dir(&link) && std::fs::read_link(&link).is_err() {
            move_into(&link, to)?;
            std::fs::remove_dir_all(&link)?;
        }
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(to, &link)?;
    }
    Ok(())
}

/// What `from` has and `to` doesn't goes there.
fn move_into(from: &Path, to: &Path) -> std::io::Result<()> {
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (from, to) = (e.path(), to.join(e.file_name()));
        if !ppo_common::fs_stat::exists(&to) {
            std::fs::rename(&from, &to)?;
        } else if ppo_common::fs_stat::is_dir(&from) && ppo_common::fs_stat::is_dir(&to) {
            move_into(&from, &to)?;
        }
    }
    Ok(())
}
