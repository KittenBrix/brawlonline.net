//! Android: Settings > "Bring data from the old app" (src/android/phone/shared/old_app_import.tsx). The player picks the
//! old app's folder in the system's picker, which is their leave to read it; import_old.rs says what is wanted of it,
//! OldAppImport.kt reads it. Registered with the controller channels (menu_input.rs), so no upstream file names it.
//!
//! * `engines:oldApp` -> `{ installed, fresh, waiting }`: `fresh`: nothing of the player's is here yet; `waiting`: a
//!   sign-in joins this app's at its next start.
//! * `engines:oldAppPick` -> `{ ok, message, parts, launcher, free }`: what is in the folder; without `ok` and without a
//!   message, the player closed the picker. `launcher`: the old launcher's own folder is in it.
//! * `engines:oldAppRun` `{ parts }` -> `{ ok, message, parts, restart }`: what became of each.
//!
//! How far it is and its Cancel are Android's own dialog, over the page. A sign-in is sealed with this app's key as it is
//! read, and is never in a log, a message or a file in the clear.

use super::import_old::{self as old, Copied, Found, Item, Kind, Roots, Source, Stop, Taken};
use super::java::{text, with_old_app_import};
use crate::host::Host;
use crate::install_modules::Modules;
use jni::objects::JValue;
use jni::{jni_sig, jni_str};
use ppo_accounts::accounts_manager::AccountsManager;
use ppo_accounts::client::AccountsHttpClient;
use ppo_accounts::session_store::SessionStore;
use ppo_common::js_value::JsValue;
use ppo_core::Scope;
use ppo_ipc::{IpcError, IpcResult, Registry};
use ppo_settings::settings_file::{SettingsFile, SettingsStore};
use ppo_settings::types::SettingUpdate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

const LOG: Scope = Scope::new("android/import-old");

/// What the last pick found, which a run brings over. Held by a pick or a run: one at a time.
static PICKED: Mutex<Option<Picked>> = Mutex::new(None);

struct Picked {
    /// The picker's address of the folder.
    folder: String,
    /// The accounts of its settings, for the names of its sign-ins.
    settings: Option<String>,
    found: Vec<Found>,
}

pub fn register(registry: &mut Registry) {
    // (Here, before the settings and the accounts read their files.)
    finish_sign_in();
    registry.handle("engines:oldApp", |_: Value| async move { blocking(|host, modules| Ok(state(host, modules))).await });
    registry.handle("engines:oldAppPick", |_: Value| async move { blocking(|host, _| pick(host)).await });
    registry.handle("engines:oldAppRun", |what: What| async move { blocking(move |host, modules| run(host, modules, &what.parts)).await });
}

#[derive(Deserialize)]
struct What {
    parts: Vec<String>,
}

/// Off the async threads: the picker waits for the player, and a copy takes its time.
async fn blocking<T: Send + 'static>(work: impl FnOnce(&Host, &Modules) -> Result<T, String> + Send + 'static) -> IpcResult<T> {
    let run = move || {
        let host = crate::window::app().map(|(_, host)| host);
        let modules = host.and_then(|host| host.modules());
        let (Some(host), Some(modules)) = (host, modules) else { return Err("The app is still starting.".to_owned()) };
        work(host, modules)
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|err| IpcError::new(err.to_string()))?.map_err(IpcError::new)
}

fn one_at_a_time() -> Result<MutexGuard<'static, Option<Picked>>, String> {
    match PICKED.try_lock() {
        Ok(picked) => Ok(picked),
        Err(std::sync::TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => Err("The old app's data is being read already.".to_owned()),
    }
}

fn state(host: &Host, modules: &Modules) -> Value {
    let installed = with_old_app_import(|env, class| env.call_static_method(class, jni_str!("installed"), jni_sig!(() -> boolean), &[])?.z());
    let settings = modules.settings.get();
    let user_data = &host.env.user_data_dir;
    let libraries = ["skins", "stages", "music"].iter().any(|name| user_data.join(name).join("library.json").exists());
    let fresh = settings.accounts.list.is_empty() && !libraries && !has_replays(Path::new(&settings.settings.root_slp_path), 0);
    json!({ "installed": installed == Some(true), "fresh": fresh, "waiting": waiting().join(ACCOUNTS).exists() })
}

fn has_replays(folder: &Path, depth: usize) -> bool {
    std::fs::read_dir(folder).into_iter().flatten().flatten().any(|entry| {
        let path = entry.path();
        path.extension().is_some_and(|ending| ending == "brep") || (depth < 2 && path.is_dir() && has_replays(&path, depth + 1))
    })
}

/// The picked folder, through Android.
struct Documents;

impl Source for Documents {
    fn children(&self, folder: &str) -> Result<Vec<old::Entry>, String> {
        let answer = with_old_app_import(|env, class| {
            let folder = env.new_string(folder)?;
            let signature = jni_sig!((java.lang.String) -> java.lang.String);
            let answer = env.call_static_method(class, jni_str!("children"), signature, &[JValue::from(&folder)])?.l()?;
            text(env, answer)
        });
        let answer = answer.flatten().ok_or("a folder can't be read")?;
        // (A long scan is stopped here too.)
        if !going(0) {
            return Err(STOPPED.to_owned());
        }
        Ok(old::entries(&answer))
    }

    fn open(&self, file: &str) -> Result<Box<dyn Read>, String> {
        let opened = with_old_app_import(|env, class| {
            let file = env.new_string(file)?;
            env.call_static_method(class, jni_str!("open"), jni_sig!((java.lang.String) -> int), &[JValue::from(&file)])?.i()
        });
        let descriptor = opened.filter(|descriptor| *descriptor >= 0).ok_or("a file can't be read")?;
        // SAFETY: OldAppImport.open detached it for this: nothing else has it or closes it.
        Ok(Box::new(unsafe { std::fs::File::from_raw_fd(descriptor) }))
    }
}

const STOPPED: &str = "stopped by the player";

/// Android's dialog with how far the work is, until it is dropped.
struct Shown;

impl Shown {
    fn new(title: &str, total: u64) -> Self {
        with_old_app_import(|env, class| {
            let title = env.new_string(title)?;
            let args = [JValue::from(&title), JValue::from(i64::try_from(total).unwrap_or(0))];
            env.call_static_method(class, jni_str!("begin"), jni_sig!((java.lang.String, long) -> void), &args)?.v()
        });
        Shown
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        with_old_app_import(|env, class| env.call_static_method(class, jni_str!("end"), jni_sig!(() -> void), &[])?.v());
    }
}

/// `bytes` more are done. false: the player stopped it.
fn going(bytes: usize) -> bool {
    let bytes = JValue::from(i32::try_from(bytes).unwrap_or(i32::MAX));
    with_old_app_import(|env, class| env.call_static_method(class, jni_str!("going"), jni_sig!((int) -> boolean), &[bytes])?.z()).unwrap_or(true)
}

#[derive(Serialize)]
struct Offer {
    id: &'static str,
    count: usize,
    bytes: u64,
}

#[derive(Default, Serialize)]
struct Looked {
    ok: bool,
    message: Option<String>,
    parts: Vec<Offer>,
    launcher: bool,
    free: Option<u64>,
}

fn pick(host: &Host) -> Result<Looked, String> {
    let mut picked = one_at_a_time()?;
    *picked = None;
    let refused = |message: String| Ok(Looked { message: Some(message), ..Default::default() });
    let Some(folder) = super::open_dialog::pick(true, false).into_iter().next().map(|document| document.uri) else {
        return Ok(Looked::default());
    };
    let shown = Shown::new("Looking at the old app's data", 0);
    let looked = old::roots(&Documents, &folder).and_then(|roots| old::scan(&Documents, &roots).map(|found| (roots, found)));
    drop(shown);
    let (roots, mut found): (Roots, Vec<Found>) = match looked {
        Ok(looked) => looked,
        Err(why) if why == STOPPED => return Ok(Looked::default()),
        Err(why) => return refused(format!("That folder could not be read: {why}.")),
    };
    // A sign-in is the old app's own word or none: a folder from anywhere could sign the player in as somebody else.
    if !folder.starts_with(old::OLD_APP) {
        found.retain(|found| found.kind != Kind::SignIn);
    }
    if roots.is_empty() || found.is_empty() {
        return refused("Nothing of the old app is in that folder.".to_owned());
    }
    let mut parts = Vec::new();
    for found in &found {
        // Of a list, what it lists; else its files.
        let count = match (found.kind, &found.list) {
            (Kind::SignIn, Some(file)) => old::read_json(&Documents, file).map_or(0, |sessions| old::sign_ins(&sessions).len()),
            _ => found.items.len(),
        };
        parts.push(Offer { id: found.kind.id(), count, bytes: found.bytes() });
    }
    parts.retain(|part| part.id != Kind::SignIn.id() || part.count > 0);
    let kinds: Vec<&str> = parts.iter().map(|part| part.id).collect();
    LOG.warn(format!("the picked folder has {}", kinds.join(", ")));
    let free = free(&host.env.user_data_dir);
    *picked = Some(Picked { folder, settings: roots_settings(&found), found });
    Ok(Looked { ok: true, message: None, parts, launcher: roots.has_launcher(), free })
}

fn roots_settings(found: &[Found]) -> Option<String> {
    found.iter().find(|found| found.kind == Kind::Settings).and_then(|found| found.list.clone())
}

fn free(folder: &Path) -> Option<u64> {
    ppo_dolphin_install::disk_space::free_disk_bytes_now(&folder.to_string_lossy()).map(|bytes| bytes as u64)
}

#[derive(Default, Serialize)]
struct Outcome {
    id: &'static str,
    /// Came over.
    done: usize,
    /// Were here already, or this app's own stays.
    kept: usize,
    failed: usize,
    message: Option<String>,
}

#[derive(Default, Serialize)]
struct Ran {
    /// false without a message: the player stopped it.
    ok: bool,
    message: Option<String>,
    parts: Vec<Outcome>,
    restart: bool,
}

fn run(host: &Host, modules: &Modules, wanted: &[String]) -> Result<Ran, String> {
    let picked = one_at_a_time()?;
    let picked = picked.as_ref().ok_or("Choose the old app's folder again.")?;
    if crate::mobile::engines::engines().is_some_and(|engines| engines.dispatcher().running()) {
        return Ok(Ran { message: Some("Close the game first.".to_owned()), ..Default::default() });
    }
    let kinds: Vec<Kind> = wanted.iter().filter_map(|id| Kind::of(id)).collect();
    let chosen: Vec<&Found> = picked.found.iter().filter(|found| kinds.contains(&found.kind)).collect();
    let places = Places { user_data: host.env.user_data_dir.clone(), user: modules.dolphin.netplay_user_folder().into(), replays: modules.settings.get().settings.root_slp_path.into() };

    // All of it, before the first byte.
    let need = chosen.iter().map(|found| old::needed(&found.items, &places.of(found.kind), taken(found.kind))).sum();
    if let Err(why) = old::fits(need, free(&places.user_data)) {
        return Ok(Ran { message: Some(why), ..Default::default() });
    }
    let shown = Shown::new("Copying from the old app", need);
    let mut ran = Ran { ok: true, ..Default::default() };
    for found in chosen {
        match bring(host, modules, picked, found, &places) {
            Ok(outcome) => ran.parts.push(outcome),
            Err(Stop::Cancelled) => {
                ran.ok = false;
                break;
            }
            // (What is left would fail for the same reason: the disk.)
            Err(Stop::Failed(why)) => {
                LOG.error(format!("{}: {why}", found.kind.id()));
                ran.ok = false;
                ran.message = Some(why);
                break;
            }
        }
    }
    drop(shown);
    ran.restart = waiting().join(ACCOUNTS).exists();
    for part in &ran.parts {
        LOG.warn(format!("{}: {} came over, {} stayed as they are, {} failed", part.id, part.done, part.kept, part.failed));
    }
    Ok(ran)
}

/// Where each kind goes.
struct Places {
    user_data: PathBuf,
    /// The game's User folder.
    user: PathBuf,
    replays: PathBuf,
}

impl Places {
    fn of(&self, kind: Kind) -> PathBuf {
        match kind {
            Kind::Replays => self.replays.clone(),
            Kind::Textures => self.user.join("Load"),
            Kind::Skins => self.user_data.join("skins"),
            Kind::Stages => self.user_data.join("stages"),
            Kind::Music => self.user_data.join("music"),
            // Its files are not a disc image, which is all the launcher starts a game with: kept for the player.
            Kind::Disc => super::files().join("Imported").join("Disc of the old app"),
            Kind::Settings | Kind::SignIn => self.user_data.clone(),
        }
    }
}

/// Two replays of one name are two games. The rest is named by what is in it, or is a pack that the player has here.
fn taken(kind: Kind) -> Taken {
    if kind == Kind::Replays {
        Taken::Rename
    } else {
        Taken::Leave
    }
}

fn bring(host: &Host, modules: &Modules, picked: &Picked, found: &Found, places: &Places) -> Result<Outcome, Stop> {
    let id = found.kind.id();
    let not = |why: String| Outcome { id, failed: 1, message: Some(why), ..Default::default() };
    match (found.kind, &found.list) {
        (Kind::Settings, Some(file)) => Ok(bring_settings(modules, file, places).unwrap_or_else(not)),
        (Kind::SignIn, Some(file)) => Ok(bring_sign_ins(host, picked, file, places).unwrap_or_else(not)),
        (_, None) => {
            let copied = copy(&found.items, found.kind, places)?;
            Ok(Outcome { id, done: copied.copied, kept: copied.kept, failed: copied.failed, message: copied.why })
        }
        (kind, Some(file)) => {
            // The list first: files that it does not explain are of no use.
            let list = match old::read_json(&Documents, file) {
                Ok(list) => list,
                Err(why) => return Ok(not(why)),
            };
            let copied = copy(&found.items, kind, places)?;
            let folder = places.of(kind);
            Ok(match join(kind, &folder, &list) {
                Ok(joined) => Outcome { id, done: joined.added, kept: copied.kept, failed: joined.left_out, message: copied.why },
                Err(why) => not(why),
            })
        }
    }
}

fn copy(items: &[Item], kind: Kind, places: &Places) -> Result<Copied, Stop> {
    old::copy(&Documents, items, &places.of(kind), taken(kind), &mut going)
}

/// The library's list with the old one's. An entry that this app's own type does not read, or without its file, stays out.
fn join(kind: Kind, folder: &Path, list: &Value) -> Result<old::Joined, String> {
    fn is<T: serde::de::DeserializeOwned>(entry: &Value) -> bool {
        T::deserialize(entry).is_ok()
    }
    let named = |entry: &Value, key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    // (Its name is another app's word, never a path.)
    let there = |in_folder: &str, name: String| !name.contains(['/', '\\']) && folder.join(in_folder).join(name).is_file();
    let usable = |entry: &Value| match kind {
        Kind::Skins => is::<ppo_skins::library::LibrarySkin>(entry) && there("library", format!("{}.pac", named(entry, "sha256"))),
        Kind::Stages => is::<ppo_stages::library::StageSkin>(entry) && there("files", format!("{}.pac", named(entry, "sha256"))),
        _ => is::<ppo_music::library::Song>(entry) && there("songs", named(entry, "file")),
    };
    let file = folder.join("library.json");
    let here = match std::fs::read(&file) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(|_| "this app's list can't be read".to_owned())?),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(err.to_string()),
    };
    let (joined, count) = old::join_library(kind, here, list, &usable)?;
    if count.added > 0 {
        write(&file, &joined).map_err(|err| err.to_string())?;
    }
    Ok(count)
}

/// Whole or not at all, and for this app alone.
fn write(file: &Path, value: &Value) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut making = file.as_os_str().to_owned();
    making.push(".tmp");
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut to = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&making)?;
    to.write_all(&serde_json::to_vec_pretty(value)?)?;
    to.sync_all()?;
    std::fs::rename(&making, file)
}

fn bring_settings(modules: &Modules, file: &str, places: &Places) -> Result<Outcome, String> {
    let theirs = old::read_json(&Documents, file)?;
    let stored = SettingsFile::new(&places.user_data).get_sync().map_err(|err| err.message)?.to_plain();
    let defaults = serde_json::to_value(&modules.settings.defaults().settings).unwrap_or_default();
    let bring = old::settings_to_bring(&theirs, stored.get("settings").unwrap_or(&Value::Null), &defaults);
    let done = bring.len();
    if done > 0 {
        let updates = bring.into_iter().map(|(key, value)| SettingUpdate::new(key, value)).collect();
        tauri::async_runtime::block_on(modules.settings.update_settings(updates)).map_err(|err| err.message)?;
    }
    Ok(Outcome { id: Kind::Settings.id(), done, ..Default::default() })
}

/// The sign-ins that wait for the next start: sealed ones in a store of their own, and whose they are. (The accounts
/// keep theirs in memory: one that is put in their file under them would be lost at their next change.)
fn waiting() -> PathBuf {
    super::files().join("import-old")
}
const SESSIONS: &str = "sessions.json";
const ACCOUNTS: &str = "accounts.json";

fn bring_sign_ins(host: &Host, picked: &Picked, file: &str, places: &Places) -> Result<Outcome, String> {
    if !picked.folder.starts_with(old::OLD_APP) {
        return Err("A sign-in is taken from the old app itself only.".to_owned());
    }
    let cipher = host.services.safe_storage().filter(|cipher| cipher.is_encryption_available());
    let cipher = cipher.ok_or("This device can't store a sign-in safely now. Sign in again instead.")?;
    let sign_ins = old::sign_ins(&old::read_json(&Documents, file)?);
    let accounts = match &picked.settings {
        Some(file) => old::read_json(&Documents, file)?.get("accounts").cloned().unwrap_or_default(),
        None => return Err("The old app's accounts are not in that folder. Sign in again instead.".to_owned()),
    };
    let have = read(&SessionStore::default_path(&places.user_data));
    let has = |uid: &str| have.as_ref().and_then(|have| have.get("sessions")?.get(uid)).is_some();
    let listed = |uid: &str| accounts.get("list").and_then(Value::as_array).is_some_and(|list| list.iter().any(|a| a.get("id").and_then(Value::as_str) == Some(uid)));

    let folder = waiting();
    let _ = std::fs::remove_dir_all(&folder);
    let store = Arc::new(SessionStore::new(folder.join(SESSIONS), Some(cipher)));
    let urls = ppo_accounts::config::resolve_service_urls(&ppo_common::test_mode::process_env);
    let agent = format!("{}-launcher/{}", ppo_common::product::PRODUCT_SLUG, ppo_common::constants::app_version());
    let manager = AccountsManager::new(AccountsHttpClient::new(urls.accounts_api, agent), store.clone());
    let mut outcome = Outcome { id: Kind::SignIn.id(), ..Default::default() };
    let mut signed_in = Vec::new();
    let sealed: Result<(), String> = tauri::async_runtime::block_on(async {
        for (uid, token) in sign_ins {
            if has(&uid) {
                outcome.kept += 1;
                continue;
            }
            if !listed(&uid) {
                outcome.failed += 1;
                continue;
            }
            store.set(&uid, token.secret()).await?;
            // The server's word: one that has ended is not kept. Without a connection it is, and the launcher asks later.
            if manager.me(&uid).await.is_err_and(|err| err.http_status() == Some(401)) {
                store.delete(&uid).await?;
                outcome.failed += 1;
                continue;
            }
            signed_in.push(uid);
        }
        Ok(())
    });
    let kept = sealed.and_then(|()| match signed_in.is_empty() {
        true => Ok(false),
        false => {
            let accounts = old::join_accounts(None, &accounts, &signed_in);
            write(&folder.join(ACCOUNTS), &json!({ "userData": places.user_data, "accounts": accounts })).map_err(|err| err.to_string())?;
            Ok(true)
        }
    });
    if !matches!(kept, Ok(true)) {
        let _ = std::fs::remove_dir_all(&folder);
    }
    kept?;
    outcome.done = signed_in.len();
    if outcome.failed > 0 {
        outcome.message = Some("A sign-in of the old app has ended. Sign in again.".to_owned());
    }
    Ok(outcome)
}

fn read(file: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// The sign-ins of the last run join this app's, as it starts. One that this app has is never replaced.
fn finish_sign_in() {
    let folder = waiting();
    let Some(accounts) = read(&folder.join(ACCOUNTS)) else { return };
    match join_sign_ins(&folder, &accounts) {
        Ok(()) => LOG.warn("the old app's sign-ins are here now"),
        // (They would fail again: the player signs in.)
        Err(why) => LOG.error(format!("the old app's sign-ins could not be stored: {why}")),
    }
    let _ = std::fs::remove_dir_all(&folder);
}

fn join_sign_ins(folder: &Path, accounts: &Value) -> Result<(), String> {
    let user_data = accounts.get("userData").and_then(Value::as_str).ok_or("no profile")?;
    let theirs = accounts.get("accounts").ok_or("no accounts")?;
    let sealed = read(&folder.join(SESSIONS)).ok_or("no sign-ins")?;
    let file = SessionStore::default_path(Path::new(user_data));
    let here = read(&file);
    if here.is_none() && file.exists() {
        return Err("this app's own can't be read".to_owned());
    }
    let settings = SettingsFile::new(user_data);
    let stored = settings.get_sync().map_err(|err| err.message)?.to_plain();
    let ids: Vec<String> = sealed.get("sessions").and_then(Value::as_object).into_iter().flat_map(|sessions| sessions.keys().cloned()).collect();
    write(&file, &old::join_sessions(here.as_ref(), &sealed)).map_err(|err| err.to_string())?;
    let accounts = old::join_accounts(stored.get("accounts"), theirs, &ids);
    settings.set_sync("accounts", &JsValue::from_wire(&accounts)).map_err(|err| err.message)
}
