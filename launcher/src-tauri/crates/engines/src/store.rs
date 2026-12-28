//! The installed versions of the clients, and which one plays. docs/mobile-backends.md, section 3.2.
//!
//! ```text
//! <engines>/<backend>/<version>/ppo-engine.json, lib/, runtime/    the versions
//! <engines>/selected.json                                          the choice
//! <marker>/versions/v<version>/WiiCompiled, ppo-engine.json        what upstream's launcher sees
//! <marker>/current.json
//! ```
//!
//! `<marker>` is upstream's `<netplay>/emissary-recomp`. Upstream takes the marker for an ordinary
//! install and starts its (empty) program; the manifest beside it says which version that is. Its
//! version there is written as a release's tag (`v1.4.2`), as upstream names and shows a download's.
//!
//! **Order of a switch.** The marker's manifest, then current.json, then selected.json, each written
//! beside its place and renamed into it. Upstream plays what current.json names, so an interrupted
//! switch leaves the old version or the new one, and [`Store::start_up`] makes the marker match
//! selected.json again.
//!
//! **Links.** Upstream plays from `program/`, hard links of the marker folder, linked again only when
//! current.json's version or `installedAt` changed (emissary.rs `link_stamp`). So every write of
//! current.json has an `installedAt` never used before, and a marker's file is only ever replaced,
//! never written in place: its links share its bytes.
//!
//! The marker root's portable.txt and UserData are its owner's (the app's adapter), as is telling
//! upstream not to look for releases (`latest()` would undo a pin).

// ppo_common::fs_stat (clippy.toml) is for Windows drives; this crate depends on none of the launcher's.
#![allow(clippy::disallowed_methods)]

use crate::manifest::is_id;
use crate::{parse_version, EngineManifest, Registry, SystemInfo, Usable, Version, MANIFEST_FILE};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// The marker's program: its name on Linux, which upstream takes iOS and Android for.
pub const MARKER_PROGRAM: &str = "WiiCompiled";

const SELECTED: &str = "selected.json";
const CURRENT: &str = "current.json";
/// Folders of an install under way, and of the version it replaces. No version starts with a dot.
const PARTIAL: &str = ".partial-";
const OLD: &str = ".old-";
/// In the folder of a version the user added from a file or folder of theirs.
const SIDELOADED: &str = ".sideloaded";

/// One version of one client.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EngineId {
    pub backend: String,
    pub version: Version,
}

impl EngineId {
    pub fn new(backend: impl Into<String>, version: Version) -> EngineId {
        EngineId { backend: backend.into(), version }
    }

    pub fn is_preview(&self) -> bool {
        !self.version.pre.is_empty()
    }
}

impl From<&EngineManifest> for EngineId {
    fn from(manifest: &EngineManifest) -> EngineId {
        EngineId::new(manifest.backend.clone(), manifest.version.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// It may not be done; why, as the user is shown it.
    Refused(String),
    /// A file could not be read or written.
    Io(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Refused(why) | StoreError::Io(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for StoreError {}

type Result<T> = std::result::Result<T, StoreError>;

fn refuse<T>(why: impl Into<String>) -> Result<T> {
    Err(StoreError::Refused(why.into()))
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> StoreError + '_ {
    move |err| StoreError::Io(format!("{}: {err}", path.display()))
}

/// Where a version comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The launcher's own downloads, or the app itself. It takes the place of a version the user added only when
    /// `replace` says that they agreed.
    Offered { replace: bool },
    /// A file or folder of the user's.
    Sideloaded,
}

/// An installed version, for the settings' list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub manifest: EngineManifest,
    pub usable: Usable,
    pub selected: bool,
    pub pinned: bool,
    /// A prerelease.
    pub preview: bool,
    /// Its core is older than the one matchmaking asks for.
    pub offline_only: bool,
    /// The user added it from a file or folder: never cleaned up, nor replaced without asking.
    pub sideloaded: bool,
}

/// What [`Store::start_up`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartUp {
    /// No version is installed.
    Nothing,
    /// The selected version plays.
    Kept(EngineId),
    /// Another version was selected: the first one ever (`from` is None), or in place of one that
    /// can't be used any more, for the reason `why`.
    Moved { from: Option<EngineId>, to: EngineId, why: Option<String> },
    /// None of the installed versions can be used; the choice is left as it was. `why` is the selected
    /// version's reason, or the newest one's.
    Unusable { why: String },
}

/// What to do about a newer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// Nothing: it isn't newer, or is another client's.
    None,
    /// Tell the user: the selected version is pinned, or this one is a preview.
    Offer,
    /// Install and select it.
    Install,
}

pub struct StoreOptions {
    /// `<userData>/engines`.
    pub engines: PathBuf,
    /// Upstream's `<netplay>/emissary-recomp`.
    pub marker: PathBuf,
    pub registry: Registry,
    pub system: SystemInfo,
    /// The kinds of host this launcher has (a manifest's `host` and `hostAbi`).
    pub hosts: Vec<(String, u32)>,
    /// A game runs. Asked while the store is locked: it must not call the store.
    pub running: Arc<dyn Fn() -> bool + Send + Sync>,
}

/// The versions and the choice between them. One per folder: its lock is what keeps two changes apart.
pub struct Store {
    options: StoreOptions,
    lock: Mutex<()>,
}

/// selected.json.
#[derive(Debug, Clone, Default, PartialEq)]
struct Choice {
    selected: Option<EngineId>,
    /// The one before it, to go back to.
    previous: Option<EngineId>,
    /// At most one of each client.
    pins: Vec<EngineId>,
}

/// A version's manifest, read, and its file as it is.
struct VersionFile {
    manifest: EngineManifest,
    json: Vec<u8>,
}

impl Store {
    pub fn new(options: StoreOptions) -> Store {
        Store { options, lock: Mutex::new(()) }
    }

    /// The version's folder, which its manifest's paths are from.
    pub fn folder(&self, id: &EngineId) -> PathBuf {
        version_folder(&self.options.engines, id)
    }

    /// The selected version, whether or not it can be used.
    pub fn selected(&self) -> Option<EngineId> {
        let _lock = self.locked();
        self.choice().selected
    }

    /// Every installed version whose manifest can be read: by client, as registered, the newest first.
    /// `online_core` is the oldest core matchmaking takes, when it is known.
    pub fn list(&self, online_core: Option<&Version>) -> Vec<Installed> {
        let _lock = self.locked();
        let choice = self.choice();
        let known: Vec<&str> = self.options.registry.backends().map(|b| b.id()).collect();
        let mut ids = self.ids();
        ids.sort_by_key(|id| known.iter().position(|k| *k == id.backend).unwrap_or(known.len()));
        ids.iter()
            .filter_map(|id| {
                let manifest = self.read(id).ok()?.manifest;
                Some(Installed {
                    usable: self.vet(&manifest),
                    selected: choice.selected.as_ref() == Some(id),
                    pinned: choice.pins.contains(id),
                    preview: id.is_preview(),
                    offline_only: online_core.is_some_and(|core| manifest.core < *core),
                    sideloaded: self.is_sideloaded(id),
                    manifest,
                })
            })
            .collect()
    }

    /// Installs the version in `source`, a folder with a manifest: the files the manifest names, each
    /// checked as it is copied. It doesn't select it. Installed again, it replaces the one before, but not one
    /// the user added ([`install_as`](Self::install_as)).
    pub fn install(&self, source: &Path) -> Result<EngineId> {
        self.install_as(source, Origin::Offered { replace: false })
    }

    pub fn install_as(&self, source: &Path, origin: Origin) -> Result<EngineId> {
        let _lock = self.locked();
        self.install_from(source, origin)
    }

    /// Makes an installed version the one that plays.
    pub fn select(&self, id: &EngineId) -> Result<()> {
        let _lock = self.locked();
        self.switch(id, false)
    }

    /// Installs the prerelease in `source` and selects it.
    pub fn preview(&self, source: &Path) -> Result<EngineId> {
        let _lock = self.locked();
        self.refuse_while_running()?;
        let manifest = read_manifest(source)?.manifest;
        if !manifest.is_preview() {
            return refuse(format!("{} is not a preview.", self.title(&(&manifest).into())));
        }
        let id = self.install_from(source, Origin::Offered { replace: false })?;
        self.switch(&id, false)?;
        Ok(id)
    }

    /// From a preview back to the client's newest installed release that can be used.
    pub fn leave_preview(&self) -> Result<EngineId> {
        let _lock = self.locked();
        self.refuse_while_running()?;
        let Some(preview) = self.choice().selected.filter(EngineId::is_preview) else {
            return refuse("No preview is selected.");
        };
        let mut why = None;
        for id in self.ids().into_iter().filter(|id| id.backend == preview.backend && !id.is_preview()) {
            match self.switch(&id, false) {
                Ok(()) => return Ok(id),
                Err(StoreError::Refused(reason)) => why = why.or(Some(reason)),
                Err(err) => return Err(err),
            }
        }
        refuse(why.unwrap_or_else(|| "No release is installed to go back to.".into()))
    }

    /// Goes back to an older installed version of the selected client and pins it.
    pub fn revert(&self, id: &EngineId) -> Result<()> {
        let _lock = self.locked();
        match self.choice().selected {
            Some(selected) if selected.backend == id.backend && id.version < selected.version => self.switch(id, true),
            _ => refuse(format!("{} is not older than the selected version.", self.title(id))),
        }
    }

    /// Holds the client to this installed version while it is the selected one: updates are offered, not
    /// installed. It is kept until unpinned, or another version of its client is pinned.
    pub fn pin(&self, id: &EngineId) -> Result<()> {
        let _lock = self.locked();
        self.read(id)?;
        let mut choice = self.choice();
        choice.pin(id);
        self.write_choice(&choice)
    }

    pub fn unpin(&self, backend: &str) -> Result<()> {
        let _lock = self.locked();
        let mut choice = self.choice();
        choice.pins.retain(|p| p.backend != backend);
        self.write_choice(&choice)
    }

    /// What to do about `id`, a version that may be had.
    pub fn update_for(&self, id: &EngineId) -> Update {
        let _lock = self.locked();
        let choice = self.choice();
        let Some(selected) = choice.selected.as_ref().filter(|s| s.backend == id.backend && s.version < id.version) else {
            return Update::None;
        };
        if choice.pins.contains(selected) || (id.is_preview() && !selected.is_preview()) {
            Update::Offer
        } else {
            Update::Install
        }
    }

    /// Deletes the selected client's versions but the selected one, the one before it, the pinned ones and those
    /// the user added; what it deleted. To be called once a new version is selected: one only installed is deleted
    /// too. Other clients' versions stay.
    pub fn clean_up(&self) -> Result<Vec<EngineId>> {
        let _lock = self.locked();
        self.refuse_while_running()?;
        let choice = self.choice();
        let Some(client) = choice.selected.as_ref().map(|selected| selected.backend.clone()) else { return Ok(Vec::new()) };
        self.finish_installs()?;
        let mut deleted = Vec::new();
        for id in self.ids().into_iter().filter(|id| id.backend == client && !choice.keeps(id) && !self.is_sideloaded(id)) {
            let folder = self.folder(&id);
            fs::remove_dir_all(&folder).map_err(at(&folder))?;
            deleted.push(id);
        }
        Ok(deleted)
    }

    /// At the launcher's start, and when the marker's folder changes: finishes what was interrupted, and
    /// moves a choice that can't be used (a launcher update raised a minimum) to the newest version that
    /// can. The selected client's versions come first, and a release before a preview unless a preview was
    /// selected. Files are looked for, not hashed, unless it moves to them. Nothing changes under a game.
    pub fn start_up(&self) -> Result<StartUp> {
        let _lock = self.locked();
        let choice = self.choice();
        if (self.options.running)() {
            return Ok(choice.selected.map_or(StartUp::Nothing, StartUp::Kept));
        }
        self.finish_installs()?;
        let mut why = None;
        if let Some(id) = &choice.selected {
            match self.check(id) {
                Ok(read) => {
                    if !self.marker_is(&read) {
                        self.write_marker(&read)?;
                    }
                    self.remove_other_markers(id);
                    return Ok(StartUp::Kept(id.clone()));
                }
                Err(reason) => why = Some(reason.to_string()),
            }
        }
        let failed = choice.selected.clone();
        let order: Vec<&str> = self.options.registry.backends().map(|b| b.id()).collect();
        let mut ids = self.ids();
        // (Stable: the newest first within each.)
        ids.sort_by_key(|id| {
            let other = failed.as_ref().is_some_and(|f| f.backend != id.backend);
            let registered = order.iter().position(|o| *o == id.backend).unwrap_or(order.len());
            (other, registered, id.is_preview() && !failed.as_ref().is_some_and(EngineId::is_preview))
        });
        let none_installed = failed.is_none() && ids.is_empty();
        for id in ids.into_iter().filter(|id| Some(id) != failed.as_ref()) {
            let read = match self.verify(&id) {
                Ok(read) => read,
                Err(reason) => {
                    why.get_or_insert(reason.to_string());
                    continue;
                }
            };
            // What can't be used is nothing to go back to or to hold on to.
            let mut next = choice.clone();
            next.selected = Some(id.clone());
            next.previous = next.previous.filter(|p| *p != id);
            next.pins.retain(|p| Some(p) != failed.as_ref());
            self.commit(&choice, &next, &read)?;
            return Ok(StartUp::Moved { why: failed.as_ref().and(why), from: failed, to: id });
        }
        if none_installed {
            return Ok(StartUp::Nothing);
        }
        Ok(StartUp::Unusable { why: why.unwrap_or_default() })
    }

    fn locked(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn refuse_while_running(&self) -> Result<()> {
        if (self.options.running)() {
            return refuse("A game is running. Close it first.");
        }
        Ok(())
    }

    /// "Emissary 1.4.2".
    fn title(&self, id: &EngineId) -> String {
        self.options.registry.title(&id.backend, &id.version)
    }

    /// Every version's folder, the newest first.
    fn ids(&self) -> Vec<EngineId> {
        let mut ids = Vec::new();
        for backend in folders(&self.options.engines).into_iter().filter(|b| is_id(b)) {
            for name in folders(&self.options.engines.join(&backend)) {
                if let Some(version) = parse_version(&name).ok().filter(|v| v.to_string() == name) {
                    ids.push(EngineId::new(backend.clone(), version));
                }
            }
        }
        ids.sort_by(|a, b| b.version.cmp(&a.version).then_with(|| a.backend.cmp(&b.backend)));
        ids
    }

    fn read(&self, id: &EngineId) -> Result<VersionFile> {
        let folder = self.folder(id);
        if !is_id(&id.backend) || !folder.is_dir() {
            return refuse(format!("{} isn't installed.", self.title(id)));
        }
        let read = read_manifest(&folder)?;
        if EngineId::from(&read.manifest) != *id {
            return refuse(format!("{}'s folder holds another version. Install it again.", self.title(id)));
        }
        Ok(read)
    }

    /// Whether the launcher and the system take the version.
    fn vet(&self, manifest: &EngineManifest) -> Usable {
        self.options.registry.check_hosted(manifest, &self.options.system, &self.options.hosts)
    }

    /// The version can be used and its files are there.
    fn check(&self, id: &EngineId) -> Result<VersionFile> {
        let read = self.read(id)?;
        if let Usable::No(why) = self.vet(&read.manifest) {
            return refuse(why);
        }
        if let Usable::No(why) = self.options.registry.check_files(&read.manifest, &self.folder(id)) {
            return refuse(why);
        }
        Ok(read)
    }

    /// [`check`](Self::check), and its files are the ones it came with.
    fn verify(&self, id: &EngineId) -> Result<VersionFile> {
        let read = self.check(id)?;
        for (file, sha256) in &read.manifest.sha256 {
            let path = self.folder(id).join(file);
            if copy_hashed(&path, &mut io::sink()).map_err(at(&path))? != *sha256 {
                return refuse(self.damaged(id, file));
            }
        }
        Ok(read)
    }

    fn damaged(&self, id: &EngineId, file: &str) -> String {
        format!("{} is damaged: {file} isn't the file it came with. Install it again.", self.title(id))
    }

    fn is_sideloaded(&self, id: &EngineId) -> bool {
        self.folder(id).join(SIDELOADED).exists()
    }

    fn install_from(&self, source: &Path, origin: Origin) -> Result<EngineId> {
        let read = read_manifest(source)?;
        if let Usable::No(why) = self.vet(&read.manifest) {
            return refuse(why);
        }
        let id = EngineId::from(&read.manifest);
        if self.read(&id).is_ok_and(|now| now.json == read.json) && self.verify(&id).is_ok() {
            if origin == (Origin::Offered { replace: true }) {
                remove_file(&self.folder(&id).join(SIDELOADED))?;
            }
            return Ok(id);
        }
        if self.is_sideloaded(&id) && origin == (Origin::Offered { replace: false }) {
            return refuse(format!("You added {} yourself. It is only replaced when you say so.", self.title(&id)));
        }
        let choice = self.choice();
        let selected = choice.selected.as_ref() == Some(&id);
        if selected {
            self.refuse_while_running()?;
        }
        let folder = self.folder(&id);
        let (partial, old) = (self.beside(&id, PARTIAL), self.beside(&id, OLD));
        remove_folder(&partial)?;
        let marked = || match origin {
            Origin::Sideloaded => write_synced(&partial.join(SIDELOADED), b""),
            Origin::Offered { .. } => Ok(()),
        };
        if let Err(err) = self.copy_version(&id, &read, source, &partial).and_then(|()| marked()) {
            let _ = remove_folder(&partial);
            return Err(err);
        }
        // Whole, then swapped in; finish_installs puts the old one back if this ends halfway.
        remove_folder(&old)?;
        if folder.is_dir() {
            fs::rename(&folder, &old).map_err(at(&folder))?;
        }
        if let Err(err) = fs::rename(&partial, &folder) {
            let _ = fs::rename(&old, &folder);
            let _ = remove_folder(&partial);
            return Err(at(&folder)(err));
        }
        let _ = remove_folder(&old);
        if selected {
            self.write_marker(&read)?;
        }
        Ok(id)
    }

    fn beside(&self, id: &EngineId, prefix: &str) -> PathBuf {
        self.options.engines.join(&id.backend).join(format!("{prefix}{}", id.version))
    }

    fn copy_version(&self, id: &EngineId, read: &VersionFile, source: &Path, dest: &Path) -> Result<()> {
        fs::create_dir_all(dest).map_err(at(dest))?;
        for (file, sha256) in &read.manifest.sha256 {
            let (from, to) = (source.join(file), dest.join(file));
            if !from.is_file() {
                return refuse(format!("{} is damaged: {file} is missing. Install it again.", self.title(id)));
            }
            if let Some(dir) = to.parent() {
                fs::create_dir_all(dir).map_err(at(dir))?;
            }
            let mut out = fs::File::create(&to).map_err(at(&to))?;
            if copy_hashed(&from, &mut out).map_err(at(&from))? != *sha256 {
                return refuse(self.damaged(id, file));
            }
            out.sync_all().map_err(at(&to))?;
            // Read-only: Android may refuse to load code that can still be written.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&to, fs::Permissions::from_mode(0o555)).map_err(at(&to))?;
            }
        }
        write_synced(&dest.join(MANIFEST_FILE), &read.json)
    }

    /// Installs that ended halfway: a replaced version whose successor never came is put back.
    fn finish_installs(&self) -> Result<()> {
        for backend in folders(&self.options.engines).into_iter().filter(|b| is_id(b)) {
            let dir = self.options.engines.join(backend);
            for name in folders(&dir) {
                let path = dir.join(&name);
                if let Some(version) = name.strip_prefix(OLD).filter(|v| !dir.join(v).is_dir()) {
                    fs::rename(&path, dir.join(version)).map_err(at(&path))?;
                } else if name.starts_with(OLD) || name.starts_with(PARTIAL) {
                    remove_folder(&path)?;
                }
            }
        }
        Ok(())
    }

    fn switch(&self, id: &EngineId, pin: bool) -> Result<()> {
        self.refuse_while_running()?;
        let read = self.verify(id)?;
        let choice = self.choice();
        let mut next = choice.clone();
        next.move_to(id);
        if pin {
            next.pin(id);
        }
        self.commit(&choice, &next, &read)
    }

    /// Writes a switch from `before` to `next`, whose selected version is `read`. One that fails leaves
    /// the version before it playing, as far as that can be written.
    fn commit(&self, before: &Choice, next: &Choice, read: &VersionFile) -> Result<()> {
        if let Err(err) = self.write_marker(read).and_then(|()| self.write_choice(next)) {
            if let Some(old) = before.selected.as_ref().and_then(|id| self.check(id).ok()) {
                if !self.marker_is(&old) {
                    let _ = self.write_marker(&old);
                }
            }
            return Err(err);
        }
        self.remove_other_markers(&(&read.manifest).into());
        Ok(())
    }

    fn marker_folder(&self, version: &Version) -> PathBuf {
        self.options.marker.join("versions").join(tag(version))
    }

    /// Makes `read` what upstream's launcher finds installed.
    fn write_marker(&self, read: &VersionFile) -> Result<()> {
        let manifest = &read.manifest;
        let root = &self.options.marker;
        let folder = self.marker_folder(&manifest.version);
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        // One upstream downloaded for later would be switched to at the next Play.
        remove_file(&root.join("staged.json"))?;
        let program = folder.join(MARKER_PROGRAM);
        if fs::metadata(&program).is_ok_and(|m| m.len() > 0) {
            return Err(StoreError::Io(format!("{} is a real program, not a marker", program.display())));
        }
        // (Beside current.json until they are whole: what lies in the version's folder is linked with it.)
        replace_file(&program, &root.join("marker.tmp"), b"")?;
        replace_file(&folder.join(MANIFEST_FILE), &root.join("ppo-engine.json.tmp"), &read.json)?;
        let bytes: u64 = manifest.sha256.keys().filter_map(|f| fs::metadata(self.folder(&manifest.into()).join(f)).ok()).map(|m| m.len()).sum();
        let mut current = json!({
            "v": 1,
            "version": tag(&manifest.version),
            "program": MARKER_PROGRAM,
            "installedAt": self.new_installed_at(),
            "programBytes": bytes,
            "features": manifest.features,
            // Ours: which manifest was in the folder when this was written (marker_is).
            "engineManifest": sha256_of(&read.json),
        });
        if manifest.no_online() {
            // Ours too: Play starts it for all that (emissary.rs `plays_offline`).
            current["playsOffline"] = true.into();
        }
        replace_file(&root.join(CURRENT), &root.join("current.json.tmp"), &pretty(&current))
    }

    /// Now, but always later than the last one, or upstream wouldn't link the folder again.
    fn new_installed_at(&self) -> String {
        let now = chrono::Utc::now();
        let last = self.current().and_then(|c| chrono::DateTime::parse_from_rfc3339(c["installedAt"].as_str()?).ok());
        let next = last.map(|last| last.to_utc() + chrono::Duration::milliseconds(1)).filter(|next| *next > now);
        next.unwrap_or(now).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }

    fn current(&self) -> Option<Value> {
        read_json(&self.options.marker.join(CURRENT)).filter(|c| c["v"] == 1)
    }

    /// The marker is `read`'s, and was linked by upstream, if at all, as it is now: current.json is
    /// written after the manifest it names, always with a new `installedAt`.
    fn marker_is(&self, read: &VersionFile) -> bool {
        let folder = self.marker_folder(&read.manifest.version);
        let current = self.current().is_some_and(|c| {
            c["version"] == tag(&read.manifest.version)
                && c["program"] == MARKER_PROGRAM
                && c["engineManifest"] == sha256_of(&read.json)
                && (c["playsOffline"] == true) == read.manifest.no_online()
                && c["installedAt"].as_str().is_some_and(|at| !at.is_empty())
        });
        current
            && folder.join(MARKER_PROGRAM).is_file()
            && fs::read(folder.join(MANIFEST_FILE)).is_ok_and(|json| json == read.json)
            && !self.options.marker.join("staged.json").exists()
    }

    /// The markers of versions that no longer play, never a program upstream downloaded.
    fn remove_other_markers(&self, id: &EngineId) {
        let versions = self.options.marker.join("versions");
        for name in folders(&versions).into_iter().filter(|name| *name != tag(&id.version)) {
            let folder = versions.join(name);
            if fs::metadata(folder.join(MARKER_PROGRAM)).is_ok_and(|m| m.len() == 0) {
                let _ = fs::remove_dir_all(&folder);
            }
        }
    }

    /// selected.json; no choice when there is none, or it can't be read.
    fn choice(&self) -> Choice {
        let Some(json) = read_json(&self.options.engines.join(SELECTED)) else { return Choice::default() };
        let id = |value: &Value| {
            let (backend, version) = (value["backend"].as_str()?, parse_version(value["version"].as_str()?).ok()?);
            is_id(backend).then(|| EngineId::new(backend, version))
        };
        let mut choice = Choice { selected: id(&json), previous: id(&json["previous"]), pins: Vec::new() };
        for pin in json["pins"].as_array().into_iter().flatten().filter_map(id) {
            choice.pin(&pin);
        }
        if let Some(selected) = choice.selected.clone().filter(|_| json["pinned"] == true) {
            choice.pin(&selected);
        }
        choice
    }

    fn write_choice(&self, choice: &Choice) -> Result<()> {
        let id = |id: &EngineId| json!({ "backend": id.backend, "version": id.version.to_string() });
        let mut json = choice.selected.as_ref().map_or_else(|| json!({}), id);
        json["pinned"] = choice.selected.as_ref().is_some_and(|s| choice.pins.contains(s)).into();
        json["previous"] = choice.previous.as_ref().map_or(Value::Null, id);
        json["pins"] = choice.pins.iter().map(id).collect();
        let engines = &self.options.engines;
        fs::create_dir_all(engines).map_err(at(engines))?;
        replace_file(&engines.join(SELECTED), &engines.join("selected.json.tmp"), &pretty(&json))
    }
}

impl Choice {
    fn move_to(&mut self, id: &EngineId) {
        let Some(from) = self.selected.replace(id.clone()).filter(|from| from != id) else { return };
        // From one preview to the next, the release before them stays the one to go back to.
        let release_before = self.previous.as_ref().is_some_and(|p| p.backend == id.backend && !p.is_preview());
        if !(release_before && from.backend == id.backend && from.is_preview() && id.is_preview()) {
            self.previous = Some(from);
        }
    }

    fn pin(&mut self, id: &EngineId) {
        self.pins.retain(|p| p.backend != id.backend);
        self.pins.push(id.clone());
    }

    fn keeps(&self, id: &EngineId) -> bool {
        self.selected.as_ref() == Some(id) || self.previous.as_ref() == Some(id) || self.pins.contains(id)
    }
}

/// A version as upstream's records have it: its release's tag.
fn tag(version: &Version) -> String {
    format!("v{version}")
}

/// Where a version is kept below `engines`.
pub(crate) fn version_folder(engines: &Path, id: &EngineId) -> PathBuf {
    engines.join(&id.backend).join(id.version.to_string())
}

fn read_manifest(folder: &Path) -> Result<VersionFile> {
    let path = folder.join(MANIFEST_FILE);
    let json = fs::read(&path).map_err(at(&path))?;
    let manifest = EngineManifest::parse(&json).map_err(|err| StoreError::Refused(err.to_string()))?;
    Ok(VersionFile { manifest, json })
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn pretty(value: &Value) -> Vec<u8> {
    format!("{value:#}\n").into_bytes()
}

/// The names of `dir`'s folders; none when it can't be read.
fn folders(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).filter_map(|e| e.file_name().into_string().ok()).collect()
}

fn remove_folder(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(at(path)(err)),
        _ => Ok(()),
    }
}

fn remove_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(at(path)(err)),
        _ => Ok(()),
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<()> {
    let write = || {
        let mut file = fs::File::create(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    };
    write().map_err(at(path))
}

/// `path` becomes `bytes` at once, by way of `tmp` (on the same disk).
fn replace_file(path: &Path, tmp: &Path, bytes: &[u8]) -> Result<()> {
    write_synced(tmp, bytes)?;
    fs::rename(tmp, path).map_err(at(path))
}

/// Copies `from` into `to`; its SHA-256.
fn copy_hashed(from: &Path, to: &mut impl Write) -> io::Result<String> {
    let mut file = fs::File::open(from)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hex(&hash.finalize())),
            n => {
                hash.update(&buffer[..n]);
                to.write_all(&buffer[..n])?;
            }
        }
    }
}

fn sha256_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
