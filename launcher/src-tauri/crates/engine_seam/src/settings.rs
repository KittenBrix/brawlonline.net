//! Settings > Game client: what the page lists and asks for (docs/mobile-backends.md, section 7). The page's
//! channels (`engines:list`, `engines:select`, `engines:preview`, `engines:leavePreview`, `engines:revert`,
//! `engines:pin`, `engines:unpin`, `engines:install`, `engines:refresh`, `engines:sideload`) are answered by these functions; app/src/mobile/engine_ipc.rs only
//! registers them. Everything goes through the [`Store`], which gives the reason for every refusal.
//!
//! Where a version is to come from (the engine packs of the `android-v*` releases) is [`Packs`]'s: the
//! download itself is download.rs's. The page asks the player before each download, and says its size.

// As in engines.rs.
#![allow(clippy::disallowed_methods)]

use crate::Engines;
use crate::pack;
use ppo_engines::{parse_version, EngineId, Installed, Origin, Store, StoreError, Update, Usable, Version};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A version somebody has for download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub backend: String,
    pub version: Version,
    pub core: Version,
    /// Of the download.
    pub bytes: u64,
}

/// A version's unpacked files on their way into the store, deleted with this.
#[derive(Debug)]
pub struct PackFolder(PathBuf, Option<Box<dyn Any + Send>>);

impl PackFolder {
    pub fn new(folder: PathBuf) -> PackFolder {
        PackFolder(folder, None)
    }

    /// Drops `what` after the files are deleted.
    pub fn with(mut self, what: impl Any + Send) -> PackFolder {
        self.1 = Some(Box::new(what));
        self
    }
}

impl Deref for PackFolder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for PackFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// The player stopped it.
    Stopped,
    /// Why, as the user is shown it.
    Failed(String),
}

impl From<String> for FetchError {
    fn from(why: String) -> FetchError {
        FetchError::Failed(why)
    }
}

impl From<&str> for FetchError {
    fn from(why: &str) -> FetchError {
        FetchError::Failed(why.into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Downloading,
    /// It is being unpacked and put into the store, which can't be stopped.
    Installing,
}

/// The download under way (`engines:progress`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub backend: String,
    pub version: String,
    /// Bytes, of `total`.
    pub done: u64,
    pub total: u64,
    pub phase: Phase,
}

/// Where versions that are not installed come from.
pub trait Packs: Send + Sync {
    /// The versions that may be had, as far as the last [`refresh`](Self::refresh) knows; the installed ones may be
    /// among them.
    fn offered(&self) -> Vec<Offer>;
    /// The oldest core matchmaking takes, when it is known.
    fn online_core(&self) -> Option<Version>;
    /// Looks again which there are; it takes as long as the network does. An Err leaves what was known.
    fn refresh(&self) -> Result<(), String>;
    /// Makes the version available as a folder with a manifest, for the store to install.
    fn fetch(&self, backend: &str, version: &Version) -> Result<PackFolder, FetchError>;
    /// The [`fetch`](Self::fetch) under way, until its [`PackFolder`] is dropped.
    fn progress(&self) -> Option<Download>;
    /// Stops it.
    fn cancel(&self);
}

/// No downloads (this build has none yet): what is installed is all there is.
pub struct NoPacks;

impl Packs for NoPacks {
    fn offered(&self) -> Vec<Offer> {
        Vec::new()
    }
    fn online_core(&self) -> Option<Version> {
        None
    }
    fn refresh(&self) -> Result<(), String> {
        Ok(())
    }
    fn fetch(&self, _backend: &str, _version: &Version) -> Result<PackFolder, FetchError> {
        Err("Game clients can't be downloaded in this version of the app.".into())
    }
    fn progress(&self) -> Option<Download> {
        None
    }
    fn cancel(&self) {}
}

/// A game client, usable or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientRow {
    pub id: String,
    pub name: String,
    pub usable: bool,
    /// Why not, when it isn't.
    pub reason: Option<String>,
    /// Installed versions of it.
    pub installed: usize,
    /// The client that plays.
    pub selected: bool,
}

/// An installed version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    pub backend: String,
    pub version: String,
    pub core: String,
    pub selected: bool,
    pub pinned: bool,
    pub preview: bool,
    /// Matchmaking takes no game of this version.
    pub offline_only: bool,
    /// It was built without online play.
    pub no_online: bool,
    pub usable: bool,
    pub reason: Option<String>,
    /// The user added it from a file or folder.
    pub sideloaded: bool,
}

/// A version to download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferRow {
    pub backend: String,
    pub version: String,
    pub core: String,
    pub preview: bool,
    pub offline_only: bool,
    /// Of the download.
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub clients: Vec<ClientRow>,
    pub versions: Vec<VersionRow>,
    /// To download: not installed, or installed as an older build, or as one the user added (which only
    /// `engines:install` with `replace` replaces).
    pub offers: Vec<OfferRow>,
    /// One version is built into the app: there is nothing to choose between (iOS).
    pub linked: bool,
    /// Nothing can be changed under a game.
    pub game_running: bool,
    /// The versions can't be read yet (the app is starting).
    pub ready: bool,
}

/// What a change answered: the new state either way, and, if it was refused, why (nothing when the player stopped
/// it). With `ok`, a message is something to tell besides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub ok: bool,
    pub message: Option<String>,
    pub state: State,
}

/// A version, as the page names it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub backend: String,
    /// "1.4.2". `engines:select` without one means the client's newest version that can be used.
    pub version: Option<String>,
    /// `engines:install`: the player agreed that it replaces the one they added themselves.
    #[serde(default)]
    pub replace: bool,
}

pub fn list(engines: &Engines, packs: &dyn Packs) -> State {
    let store = engines.store();
    let online_core = packs.online_core();
    let installed = store.as_ref().map(|store| store.list(online_core.as_ref())).unwrap_or_default();
    let selected = store.as_ref().and_then(|store| store.selected());
    let clients = engines
        .clients()
        .into_iter()
        .map(|client| ClientRow {
            id: client.id.to_owned(),
            name: client.name.to_owned(),
            usable: client.usable.is_yes(),
            reason: client.usable.reason().map(str::to_owned),
            installed: installed.iter().filter(|v| v.manifest.backend == client.id).count(),
            selected: selected.as_ref().is_some_and(|s| s.backend == client.id),
        })
        .collect();
    let versions: Vec<VersionRow> = installed.iter().map(version_row).collect();
    let offers = packs
        .offered()
        .into_iter()
        .filter(|offer| engines.check_offer(&offer.backend, &offer.version).is_yes())
        // What is installed is listed as installed, unless this is another build of it.
        .filter(|offer| {
            let same = installed.iter().find(|v| v.manifest.backend == offer.backend && v.manifest.version == offer.version);
            same.is_none_or(|v| v.sideloaded || v.manifest.core < offer.core)
        })
        .map(|offer| OfferRow {
            preview: !offer.version.pre.is_empty(),
            offline_only: online_core.as_ref().is_some_and(|core| offer.core < *core),
            core: offer.core.to_string(),
            version: offer.version.to_string(),
            bytes: offer.bytes,
            backend: offer.backend,
        })
        .collect();
    State { clients, versions, offers, linked: engines.is_linked(), game_running: engines.dispatcher().running(), ready: store.is_some() }
}

fn version_row(v: &Installed) -> VersionRow {
    VersionRow {
        backend: v.manifest.backend.clone(),
        version: v.manifest.version.to_string(),
        core: v.manifest.core.to_string(),
        selected: v.selected,
        pinned: v.pinned,
        preview: v.preview,
        offline_only: v.offline_only,
        no_online: v.manifest.no_online(),
        usable: v.usable.is_yes(),
        reason: v.usable.reason().map(str::to_owned),
        sideloaded: v.sideloaded,
    }
}

/// `engines:refresh`: looks which versions may be had. An Err's reason is the message, with the state as it was.
pub fn refresh(engines: &Engines, packs: &dyn Packs) -> Outcome {
    let result = packs.refresh().map(|()| None).map_err(|why| Refusal::Refused(StoreError::Refused(why)));
    outcome(engines, packs, result)
}

/// `engines:install`: an offered version. It plays from then on when nothing was selected, or when it is an update of
/// the version that is (not of one that is kept). Other clients' and older ones wait to be selected.
pub fn install(engines: &Engines, packs: &dyn Packs, pick: &Pick) -> Outcome {
    let result = change(engines, |store| {
        let id = id_of_required(pick)?;
        let title = title(engines, &id);
        let mine = store.list(None).iter().any(|v| v.sideloaded && EngineId::from(&v.manifest) == id);
        if mine && !pick.replace {
            // (Before the download: the store would refuse it after.)
            return Err(StoreError::Refused(format!("You added {title} yourself. It is only replaced when you say so.")).into());
        }
        let source = fetch(engines, packs, &id)?;
        store.install_as(&source, Origin::Offered { replace: pick.replace })?;
        drop(source);
        if store.selected().is_none() || store.update_for(&id) == Update::Install {
            store.select(&id)?;
            clean_up(store);
        }
        Ok(None)
    });
    outcome(engines, packs, result)
}

/// `engines:sideload`: a pack of the user's, a zip or an unpacked folder. `abi`: Android's name of this device's
/// processor. It plays from then on only when nothing was selected.
pub fn sideload(engines: &Engines, packs: &dyn Packs, path: &Path, abi: &str) -> Outcome {
    let result = change(engines, |store| {
        if engines.takes_no_packs() {
            return Err(StoreError::Refused("This app has its game client built in.".into()).into());
        }
        let refused = |why: String| Refusal::Refused(StoreError::Refused(why));
        let unpacked = PackFolder::new(engines.folder().join(".sideload"));
        let (folder, manifest) = if path.is_dir() {
            let folder = pack::folder_with_manifest(path).map_err(refused)?;
            let manifest = pack::read_folder(&folder, abi).map_err(refused)?;
            (folder, manifest)
        } else {
            (unpacked.to_owned(), pack::open(path, &unpacked, abi).map_err(refused)?)
        };
        // (The store checks the client, the system, the host and every file.)
        let id = store.install_as(&folder, Origin::Sideloaded)?;
        let title = title(engines, &id);
        debug_assert_eq!(id, EngineId::from(&manifest));
        if store.selected().is_some() {
            return Ok(Some(format!("{title} was added. Choose Use to play with it.")));
        }
        store.select(&id)?;
        Ok(Some(format!("{title} was added and is in use.")))
    });
    outcome(engines, packs, result)
}

fn title(engines: &Engines, id: &EngineId) -> String {
    let clients = engines.clients();
    let name = clients.iter().find(|client| client.id == id.backend).map_or(id.backend.as_str(), |client| client.name);
    format!("{name} {}", id.version)
}

/// Downloads `id`, if it could be used at all.
fn fetch(engines: &Engines, packs: &dyn Packs, id: &EngineId) -> Result<PackFolder, Refusal> {
    if let Usable::No(why) = engines.check_offer(&id.backend, &id.version) {
        return Err(StoreError::Refused(why).into());
    }
    packs.fetch(&id.backend, &id.version).map_err(|err| match err {
        FetchError::Stopped => Refusal::Stopped,
        FetchError::Failed(why) => StoreError::Refused(why).into(),
    })
}

/// After a download was selected: each version takes 250 MB. What can't be deleted now is at the next one.
fn clean_up(store: &Store) {
    let _ = store.clean_up();
}

/// `engines:select`: a client's newest usable version, or the version named.
pub fn select(engines: &Engines, packs: &dyn Packs, pick: &Pick) -> Outcome {
    let result = change(engines, |store| {
        if let Some(version) = &pick.version {
            return Ok(store.select(&id_of(pick, version)?).map(|()| None)?);
        }
        let online_core = packs.online_core();
        let versions: Vec<Installed> = store.list(online_core.as_ref()).into_iter().filter(|v| v.manifest.backend == pick.backend).collect();
        // A release before a preview.
        let best = versions.iter().filter(|v| v.usable.is_yes()).min_by_key(|v| v.preview);
        match best {
            Some(v) => Ok(store.select(&EngineId::from(&v.manifest)).map(|()| None)?),
            None => Err(StoreError::Refused(why_none(engines, &pick.backend, &versions)).into()),
        }
    });
    outcome(engines, packs, result)
}

fn why_none(engines: &Engines, backend: &str, versions: &[Installed]) -> String {
    let client = engines.clients().into_iter().find(|c| c.id == backend);
    match client {
        None => format!("This app doesn't know the game client \"{backend}\"."),
        Some(client) => match client.usable {
            Usable::No(why) => why,
            Usable::Yes => match versions.first().and_then(|v| v.usable.reason()) {
                Some(why) => why.to_owned(),
                None => format!("{} isn't installed on this device.", client.name),
            },
        },
    }
}

/// `engines:preview`: a prerelease, installed first when only offered, and selected.
pub fn preview(engines: &Engines, packs: &dyn Packs, pick: &Pick) -> Outcome {
    let result = change(engines, |store| {
        let id = id_of_required(pick)?;
        if id.is_preview() && has(store, &id) {
            return Ok(store.select(&id).map(|()| None)?);
        }
        let source = fetch(engines, packs, &id)?;
        store.preview(&source)?;
        drop(source);
        clean_up(store);
        Ok(None)
    });
    outcome(engines, packs, result)
}

/// `engines:leavePreview`: from a preview back to the newest release.
pub fn leave_preview(engines: &Engines, packs: &dyn Packs) -> Outcome {
    let result = change(engines, |store| Ok(store.leave_preview().map(|_| None)?));
    outcome(engines, packs, result)
}

/// `engines:revert`: an older version, installed first when only offered; it is pinned.
pub fn revert(engines: &Engines, packs: &dyn Packs, pick: &Pick) -> Outcome {
    let result = change(engines, |store| {
        let id = id_of_required(pick)?;
        if has(store, &id) {
            return Ok(store.revert(&id).map(|()| None)?);
        }
        let source = fetch(engines, packs, &id)?;
        store.install(&source)?;
        drop(source);
        store.revert(&id)?;
        clean_up(store);
        Ok(None)
    });
    outcome(engines, packs, result)
}

/// `engines:pin`: updates are offered, not installed, while this version plays.
pub fn pin(engines: &Engines, packs: &dyn Packs, pick: &Pick) -> Outcome {
    let result = change(engines, |store| Ok(store.pin(&id_of_required(pick)?).map(|()| None)?));
    outcome(engines, packs, result)
}

pub fn unpin(engines: &Engines, packs: &dyn Packs, pick: &Pick) -> Outcome {
    let result = change(engines, |store| Ok(store.unpin(&pick.backend).map(|()| None)?));
    outcome(engines, packs, result)
}

fn has(store: &Store, id: &EngineId) -> bool {
    store.list(None).iter().any(|v| EngineId::from(&v.manifest) == *id)
}

/// Why a change was not made.
enum Refusal {
    /// The player stopped it, and needs no reason.
    Stopped,
    Refused(StoreError),
}

impl From<StoreError> for Refusal {
    fn from(err: StoreError) -> Refusal {
        Refusal::Refused(err)
    }
}

/// Something to tell, or nothing.
type Changed = Result<Option<String>, Refusal>;

fn change(engines: &Engines, run: impl FnOnce(&Arc<Store>) -> Changed) -> Changed {
    match engines.store() {
        Some(store) => run(&store),
        None => Err(StoreError::Refused("The game client isn't ready yet. Try again in a moment.".into()).into()),
    }
}

fn outcome(engines: &Engines, packs: &dyn Packs, result: Changed) -> Outcome {
    let ok = result.is_ok();
    let message = match result {
        Ok(note) => note,
        Err(Refusal::Stopped) => None,
        Err(Refusal::Refused(err)) => Some(err.to_string()),
    };
    Outcome { ok, message, state: list(engines, packs) }
}

fn id_of(pick: &Pick, version: &str) -> Result<EngineId, StoreError> {
    let version = parse_version(version).map_err(|e| StoreError::Refused(e.to_string()))?;
    Ok(EngineId::new(pick.backend.clone(), version))
}

fn id_of_required(pick: &Pick) -> Result<EngineId, StoreError> {
    match &pick.version {
        Some(version) => id_of(pick, version),
        None => Err(StoreError::Refused("No version was named.".into())),
    }
}
