//! Android: what is brought over from the old app (net.brawlonline.emissary), without Android: which files of the folder
//! that the player picked are wanted and where they go, the copy, and what of the old settings, sign-ins and libraries
//! joins this app's. Nothing here is ever replaced, and nothing is written or deleted in the old app. Nothing but std
//! and serde_json, as tests/android_import_old.rs runs it on a computer. The system's side is import_ipc.rs.
//!
//! The old app shows one folder to the picker, its game data (AppFilesProvider.java): replays, texture packs and the
//! disc. Its launcher's folder (settings, sign-ins, skins, stages, music) is known here too ([`Roots::launcher`]), so
//! an old app that shows it, or a copy of it that the player has, needs nothing else.

use serde_json::{json, Map, Value};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

/// The old app's documents, as Android names their provider (its package and AppFilesProvider's ending).
pub const OLD_APP: &str = "content://net.brawlonline.emissary.files/";
/// Left free after a copy: a full phone misbehaves (FilePicker.kt's).
pub const SPARE_BYTES: u64 = 200_000_000;
/// A text file that is read whole (the settings, a library's list) is no larger.
const MOST_TEXT: u64 = 32 << 20;
/// How deep a folder is followed.
const DEEPEST: usize = 24;
const PARTIAL: &str = ".partial";

/// A file or folder of the picked one.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What the source knows it by.
    pub id: String,
    pub name: String,
    pub folder: bool,
    /// None: its app does not tell.
    pub bytes: Option<u64>,
}

/// The picked folder: only ever read.
pub trait Source {
    fn children(&self, folder: &str) -> Result<Vec<Entry>, String>;
    fn open(&self, file: &str) -> Result<Box<dyn Read>, String>;
}

/// OldAppImport.kt's `children`: four lines each (address, name, "folder" or "file", bytes or -1).
pub fn entries(answer: &str) -> Vec<Entry> {
    let lines: Vec<&str> = answer.split('\n').collect();
    let entry = |of: &[&str]| Entry { id: of[0].to_owned(), name: of[1].to_owned(), folder: of[2] == "folder", bytes: of[3].parse().ok() };
    lines.chunks_exact(4).map(entry).collect()
}

/// What can be brought over, each for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Replays,
    Textures,
    Settings,
    SignIn,
    Skins,
    Stages,
    Music,
    Disc,
}

impl Kind {
    pub const ALL: [Kind; 8] =
        [Kind::Replays, Kind::Textures, Kind::Settings, Kind::SignIn, Kind::Skins, Kind::Stages, Kind::Music, Kind::Disc];

    /// The page's name of it (src/engines/ipc.ts).
    pub fn id(self) -> &'static str {
        match self {
            Kind::Replays => "replays",
            Kind::Textures => "textures",
            Kind::Settings => "settings",
            Kind::SignIn => "signIn",
            Kind::Skins => "skins",
            Kind::Stages => "stages",
            Kind::Music => "music",
            Kind::Disc => "disc",
        }
    }

    pub fn of(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

/// The folders in what was picked.
#[derive(Debug, Default, PartialEq)]
pub struct Roots {
    /// Dolphin's User folder, with `Replays` and `Load`.
    user: Option<String>,
    /// The disc's files.
    disc: Option<String>,
    /// `launcher-settings.json`.
    settings: Option<String>,
    /// The launcher's folder, with `sessions.json`, `skins`, `stages` and `music`.
    launcher: Option<String>,
}

impl Roots {
    pub fn is_empty(&self) -> bool {
        *self == Roots::default()
    }

    /// Something of the launcher's folder is there.
    pub fn has_launcher(&self) -> bool {
        self.launcher.is_some() || self.settings.is_some()
    }
}

fn named<'a>(list: &'a [Entry], name: &str, folder: bool) -> Option<&'a Entry> {
    list.iter().find(|entry| entry.folder == folder && entry.name == name)
}

/// The picked folder may be the old app's own, a copy of it, or one of the folders in it.
pub fn roots(source: &dyn Source, picked: &str) -> Result<Roots, String> {
    let list = source.children(picked)?;
    let folder = |name: &str| named(&list, name, true).map(|entry| entry.id.clone());
    let itself = |names: &[&str]| names.iter().any(|name| folder(name).is_some()).then(|| picked.to_owned());
    let has_sessions = named(&list, "sessions.json", false).map(|_| picked.to_owned());
    Ok(Roots {
        user: folder("User").or_else(|| itself(&["Replays", "Load"])),
        disc: folder("game"),
        settings: named(&list, "launcher-settings.json", false).map(|entry| entry.id.clone()),
        launcher: folder("launcher").or(has_sessions).or_else(|| itself(&["skins", "stages", "music"])),
    })
}

/// A file to copy: where it is, and its path in the kind's folder of this app.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub path: PathBuf,
    pub bytes: Option<u64>,
}

/// What there is of one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub items: Vec<Item>,
    /// The list that belongs to the files (`library.json`), or the whole of the settings or sign-ins.
    pub list: Option<String>,
}

impl Found {
    pub fn bytes(&self) -> u64 {
        self.items.iter().filter_map(|item| item.bytes).sum()
    }
}

/// Another app's word is never a way out of the folder.
fn is_safe(name: &str) -> bool {
    !["", ".", ".."].contains(&name) && name.len() + PARTIAL.len() <= 255 && !name.chars().any(|c| matches!(c, '/' | '\\') || c.is_control())
}

/// Every file under `folder` that `wanted` takes, by its name.
fn walk(
    source: &dyn Source,
    folder: &str,
    at: &Path,
    depth: usize,
    wanted: &dyn Fn(&str) -> bool,
    items: &mut Vec<Item>,
) -> Result<(), String> {
    for entry in source.children(folder)?.into_iter().filter(|entry| is_safe(&entry.name)) {
        let path = at.join(&entry.name);
        if !entry.folder {
            if wanted(&entry.name) {
                items.push(Item { id: entry.id, path, bytes: entry.bytes });
            }
        } else if depth < DEEPEST {
            walk(source, &entry.id, &path, depth + 1, wanted, items)?;
        }
    }
    Ok(())
}

fn is_whole(name: &str) -> bool {
    let name = name.to_lowercase();
    ![PARTIAL, ".tmp", ".bad"].iter().any(|ending| name.ends_with(ending))
}

/// What there is to bring over. A kind that is not there is left out.
pub fn scan(source: &dyn Source, roots: &Roots) -> Result<Vec<Found>, String> {
    let mut found = Vec::new();
    let children = |folder: &Option<String>| folder.as_ref().map_or(Ok(Vec::new()), |id| source.children(id));
    let in_user = children(&roots.user)?;
    let mut add = |kind: Kind, items: Vec<Item>, list: Option<String>| {
        if !items.is_empty() || list.is_some() {
            found.push(Found { kind, items, list });
        }
    };

    let mut replays = Vec::new();
    if let Some(folder) = named(&in_user, "Replays", true) {
        walk(source, &folder.id, Path::new(""), 0, &|name| name.to_lowercase().ends_with(".brep"), &mut replays)?;
    }
    add(Kind::Replays, replays, None);

    let mut textures = Vec::new();
    if let Some(load) = named(&in_user, "Load", true) {
        for folder in source.children(&load.id)?.iter().filter(|e| e.folder && ["Textures", "TexturesOff"].contains(&e.name.as_str())) {
            walk(source, &folder.id, Path::new(&folder.name), 0, &is_whole, &mut textures)?;
        }
    }
    add(Kind::Textures, textures, None);

    add(Kind::Settings, Vec::new(), roots.settings.clone());
    let launcher = children(&roots.launcher)?;
    add(Kind::SignIn, Vec::new(), named(&launcher, "sessions.json", false).map(|entry| entry.id.clone()));
    // (What else is in these folders is made again from these: pictures, the card's files.)
    for (kind, name, files) in [(Kind::Skins, "skins", "library"), (Kind::Stages, "stages", "files"), (Kind::Music, "music", "songs")] {
        let Some(folder) = named(&launcher, name, true) else { continue };
        let inside = source.children(&folder.id)?;
        // Without its list, no file says what it is.
        let Some(list) = named(&inside, "library.json", false) else { continue };
        let mut items = Vec::new();
        if let Some(files) = named(&inside, files, true) {
            walk(source, &files.id, Path::new(&files.name), 0, &is_whole, &mut items)?;
        }
        if kind == Kind::Music {
            // What plays on which stage, a file for each game.
            let games = inside.iter().filter(|e| !e.folder && is_safe(&e.name) && e.name.ends_with(".json"));
            let games = games.filter(|e| !["library.json", "pictures.json"].contains(&e.name.as_str()));
            items.extend(games.map(|e| Item { id: e.id.clone(), path: PathBuf::from(&e.name), bytes: e.bytes }));
        }
        add(kind, items, Some(list.id.clone()));
    }

    let mut disc = Vec::new();
    if let Some(folder) = &roots.disc {
        walk(source, folder, Path::new(""), 0, &is_whole, &mut disc)?;
    }
    add(Kind::Disc, disc, None);
    Ok(found)
}

/// A small file, whole. The error never has what is in it: it may be the sign-ins.
pub fn read_json(source: &dyn Source, file: &str) -> Result<Value, String> {
    let mut bytes = Vec::new();
    source.open(file)?.take(MOST_TEXT + 1).read_to_end(&mut bytes).map_err(|err| err.kind().to_string())?;
    if bytes.len() as u64 > MOST_TEXT {
        return Err("it is too large".to_owned());
    }
    serde_json::from_slice(&bytes).map_err(|_| "it can't be read".to_owned())
}

/// What a copy does with a file whose name is taken by another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Taken {
    /// This app's stays, the old one is not copied.
    Leave,
    /// The old one gets a name of its own.
    Rename,
}

#[derive(Debug, Default, PartialEq)]
pub struct Copied {
    pub copied: usize,
    /// They were here already.
    pub kept: usize,
    /// They could not be read.
    pub failed: usize,
    /// Of the first of those.
    pub why: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Stop {
    /// By the player.
    Cancelled,
    Failed(String),
}

/// Whether `need` bytes fit, with some to spare. `free`: None when the system does not tell.
pub fn fits(need: u64, free: Option<u64>) -> Result<(), String> {
    let size = |bytes: u64| if bytes >= 1_000_000_000 { format!("{:.1} GB", bytes as f64 / 1e9) } else { format!("{} MB", bytes.div_ceil(1_000_000)) };
    match free {
        Some(free) if need > 0 && need.saturating_add(SPARE_BYTES) > free => Err(format!(
            "It needs {} of free space on this device, which has {}.",
            size(need.saturating_add(SPARE_BYTES)),
            size(free)
        )),
        _ => Ok(()),
    }
}

/// A file's place here: None when it is here already, or its name is another's that stays.
fn place(to: PathBuf, bytes: Option<u64>, taken: Taken) -> Option<PathBuf> {
    // (Without its size, one of the same name is taken for the same.)
    let same = |at: &Path| std::fs::metadata(at).is_ok_and(|is| is.is_file() && bytes.is_none_or(|bytes| is.len() == bytes));
    let there = |at: &Path| at.symlink_metadata().is_ok();
    if !there(&to) {
        return Some(to);
    }
    if taken == Taken::Leave || same(&to) {
        return None;
    }
    let stem = to.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ending = to.extension().map(|ending| format!(".{}", ending.to_string_lossy())).unwrap_or_default();
    let names = (1..).map(|n| to.with_file_name(if n == 1 { format!("{stem} (old app){ending}") } else { format!("{stem} (old app {n}){ending}") }));
    for name in names {
        if !there(&name) {
            return Some(name);
        }
        if same(&name) {
            return None;
        }
    }
    None
}

/// The bytes that are not here yet.
pub fn needed(items: &[Item], folder: &Path, taken: Taken) -> u64 {
    items.iter().filter(|item| place(folder.join(&item.path), item.bytes, taken).is_some()).filter_map(|item| item.bytes).sum()
}

/// Copies the files into `folder`, each to a `.partial` first: one that has its name is whole, so a copy that was stopped
/// goes on from there the next time. A file that can't be read is counted, one that can't be written ends it.
/// `going`: told of each piece's bytes, false to stop.
pub fn copy(source: &dyn Source, items: &[Item], folder: &Path, taken: Taken, going: &mut dyn FnMut(usize) -> bool) -> Result<Copied, Stop> {
    let mut done = Copied::default();
    for item in items {
        if !going(0) {
            return Err(Stop::Cancelled);
        }
        let Some(to) = place(folder.join(&item.path), item.bytes, taken) else {
            done.kept += 1;
            continue;
        };
        let mut making = to.clone().into_os_string();
        making.push(PARTIAL);
        let making = PathBuf::from(making);
        let result = copy_one(source, item, &making, going).and_then(|()| std::fs::rename(&making, &to).map_err(|err| End::Write(err.to_string())));
        if result.is_err() {
            let _ = std::fs::remove_file(&making);
        }
        match result {
            Ok(()) => done.copied += 1,
            Err(End::Read(why)) => {
                done.failed += 1;
                done.why.get_or_insert(why);
            }
            Err(End::Write(why)) => return Err(Stop::Failed(why)),
            Err(End::Cancelled) => return Err(Stop::Cancelled),
        }
    }
    Ok(done)
}

enum End {
    Read(String),
    Write(String),
    Cancelled,
}

fn copy_one(source: &dyn Source, item: &Item, making: &Path, going: &mut dyn FnMut(usize) -> bool) -> Result<(), End> {
    let write = |err: std::io::Error| End::Write(if err.kind() == ErrorKind::StorageFull { "This device is full.".to_owned() } else { err.to_string() });
    let mut from = source.open(&item.id).map_err(End::Read)?;
    if let Some(parent) = making.parent() {
        std::fs::create_dir_all(parent).map_err(write)?;
    }
    let mut to = std::fs::File::create(making).map_err(write)?;
    let mut buffer = vec![0; 1 << 20];
    let mut all = 0;
    loop {
        let read = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(End::Read(err.to_string())),
        };
        to.write_all(&buffer[..read]).map_err(write)?;
        all += read as u64;
        if !going(read) {
            return Err(End::Cancelled);
        }
    }
    if item.bytes.is_some_and(|bytes| bytes != all) {
        return Err(End::Read("a file changed while it was copied".to_owned()));
    }
    Ok(())
}

/// The settings that are about the player, not about a phone, its folders or the old app. (Interface zoom is not one:
/// the old app's page has another scale.)
const SETTINGS: [&str; 32] = [
    "enableNetplayReplays",
    "useMonthlySubfolders",
    "launchGameOnPlay",
    "onlineGame",
    "howToPlayAsked",
    "inputDelay",
    "offlineInputDelay",
    "enableMusic",
    "backgroundAudio",
    "disableChat",
    "quickChat",
    "potatoMode",
    "disableScreenShake",
    "redFlashLCancel",
    "holdToPause",
    "rankedOpponent",
    "enableStreamGames",
    "saveSpectatedGames",
    "inputDisplay",
    "clipOnLrz",
    "clipHotkeys",
    "disableHighlightDetection",
    "clipResolution",
    "enableRankDisplay",
    "notificationSounds",
    "notificationVolume",
    "themeColor",
    "launcherFont",
    "disableAnimations",
    "discordActivity",
    "discordShowPlayers",
    "discordButtons",
];

/// A folder or document of the old app's, anywhere in a value.
fn has_path(value: &Value) -> bool {
    match value {
        Value::String(text) => ["/storage/", "/data/", "/sdcard", "content:", "file:"].iter().any(|start| text.starts_with(start)),
        Value::Array(items) => items.iter().any(has_path),
        Value::Object(fields) => fields.values().any(has_path),
        _ => false,
    }
}

/// The old app's settings that come over: known ones that this app has not stored (`stored`), of the kind of this app's
/// own value (`defaults`).
pub fn settings_to_bring(old: &Value, stored: &Value, defaults: &Value) -> Vec<(String, Value)> {
    let Some(old) = old.get("settings").and_then(Value::as_object) else { return Vec::new() };
    let mut bring = Vec::new();
    for key in SETTINGS {
        let Some(value) = old.get(key) else { continue };
        let default = defaults.get(key).filter(|default| !default.is_null());
        let of_its_kind = default.is_none_or(|default| std::mem::discriminant(value) == std::mem::discriminant(default));
        if stored.get(key).is_some() || value.is_null() || !of_its_kind || has_path(value) {
            continue;
        }
        // Match Offline was stored as 2 frames before it was a setting of its own (settings_manager.rs, which looks at
        // this app's stored settings only as it starts).
        let split = old.get("matchOfflineSplit").and_then(Value::as_bool) == Some(true);
        let value = if key == "inputDelay" && !split && value.as_f64() == Some(2.0) { json!(-4) } else { value.clone() };
        bring.push((key.to_owned(), value));
    }
    bring
}

/// A sign-in's secret: it has no way into a log or a message.
pub struct Token(String);

impl Token {
    /// For the store that seals it, and nothing else.
    pub fn secret(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}

/// The sign-ins of the old app's sessions.json, which has them unsealed (`plain:`). One that is sealed is of another
/// device's: nobody can read it.
pub fn sign_ins(sessions: &Value) -> Vec<(String, Token)> {
    if sessions.get("version").and_then(Value::as_u64) != Some(1) {
        return Vec::new();
    }
    let sessions = sessions.get("sessions").and_then(Value::as_object);
    let token = |stored: &Value| stored.as_str()?.strip_prefix("plain:").filter(|token| !token.is_empty()).map(|token| Token(token.to_owned()));
    sessions.into_iter().flatten().filter(|(uid, _)| !uid.is_empty()).filter_map(|(uid, stored)| Some((uid.clone(), token(stored)?))).collect()
}

fn account_id(account: &Value) -> Option<&str> {
    account.get("id").and_then(Value::as_str)
}

/// The accounts, with the old app's that are in `signed_in` and not here yet.
pub fn join_accounts(here: Option<&Value>, old: &Value, signed_in: &[String]) -> Value {
    let list_of = |accounts: Option<&Value>| accounts.and_then(|a| a.get("list")).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut list = list_of(here);
    for account in list_of(Some(old)) {
        let new = account_id(&account).is_some_and(|id| signed_in.iter().any(|uid| uid == id) && !list.iter().any(|a| account_id(a) == Some(id)));
        if new {
            list.push(account);
        }
    }
    let known = |accounts: Option<&Value>| {
        let id = accounts.and_then(|a| a.get("activeId")).and_then(Value::as_str)?;
        list.iter().any(|a| account_id(a) == Some(id)).then(|| id.to_owned())
    };
    let active = known(here).or_else(|| known(Some(old))).or_else(|| list.first().and_then(account_id).map(str::to_owned));
    json!({ "activeId": active, "list": list })
}

/// This app's sessions.json with the sealed sign-ins (`enc:`) that it has none for.
pub fn join_sessions(here: Option<&Value>, sealed: &Value) -> Value {
    let of = |file: Option<&Value>| file.and_then(|f| f.get("sessions")).and_then(Value::as_object).cloned().unwrap_or_default();
    let mut sessions = of(here);
    for (uid, stored) in of(Some(sealed)) {
        if stored.as_str().is_some_and(|stored| stored.starts_with("enc:")) {
            sessions.entry(uid).or_insert(stored);
        }
    }
    json!({ "version": 1, "sessions": sessions })
}

#[derive(Debug, Default, PartialEq)]
pub struct Joined {
    pub added: usize,
    /// This app can't use them, or their files did not come over.
    pub left_out: usize,
}

fn array<'a>(list: &'a mut Map<String, Value>, key: &str) -> Result<&'a mut Vec<Value>, String> {
    list.entry(key).or_insert_with(|| json!([])).as_array_mut().ok_or_else(|| "this app's list can't be read".to_owned())
}

/// A library's list (`library.json`) with the old app's entries that are not in it. `here`: this app's, None without one.
/// `usable`: this app's own type reads the entry, and its files are here.
pub fn join_library(kind: Kind, here: Option<Value>, old: &Value, usable: &dyn Fn(&Value) -> bool) -> Result<(Value, Joined), String> {
    let (entries, id) = match kind {
        Kind::Music => ("songs", "id"),
        _ => ("skins", "sha256"),
    };
    let Some(theirs) = old.get(entries).and_then(Value::as_array) else {
        return Err("the old app's list can't be read".to_owned());
    };
    let mut list = match here {
        None => Map::new(),
        Some(Value::Object(list)) => list,
        Some(_) => return Err("this app's list can't be read".to_owned()),
    };
    if kind == Kind::Skins {
        list.entry("v").or_insert_with(|| old.get("v").cloned().unwrap_or(json!(1)));
    }
    let mut joined = Joined::default();
    let mut added: Vec<String> = Vec::new();
    let ours = array(&mut list, entries)?;
    for entry in theirs {
        let Some(key) = entry.get(id).and_then(Value::as_str).filter(|_| usable(entry)) else {
            joined.left_out += 1;
            continue;
        };
        if ours.iter().any(|have| have.get(id).and_then(Value::as_str) == Some(key)) {
            continue;
        }
        let mut entry = entry.clone();
        if let (Kind::Skins, Some(fields)) = (kind, entry.as_object_mut()) {
            // Its places on the old app's card: a game's start gives it one on this app's.
            fields.remove("slot");
            fields.remove("fileNo");
        }
        ours.push(entry);
        added.push(key.to_owned());
    }
    joined.added = added.len();
    if kind == Kind::Stages {
        // This app checks them itself, and a layout that shows another of the player's keeps it.
        array(&mut list, "unchecked")?.extend(added.iter().map(|sha| json!(sha)));
        let on = list.entry("on").or_insert_with(|| json!({})).as_object_mut().ok_or("this app's list can't be read")?;
        for (layout, sha) in old.get("on").and_then(Value::as_object).into_iter().flatten() {
            if sha.as_str().is_some_and(|sha| added.iter().any(|a| a == sha)) {
                on.entry(layout).or_insert(sha.clone());
            }
        }
    }
    if kind == Kind::Music {
        let playlists = array(&mut list, "playlists")?;
        for playlist in old.get("playlists").and_then(Value::as_array).into_iter().flatten() {
            let new = playlist.get("id").is_some_and(|id| id.is_string() && !playlists.iter().any(|have| have.get("id") == Some(id)));
            if new {
                playlists.push(playlist.clone());
            }
        }
    }
    Ok((Value::Object(list), joined))
}
