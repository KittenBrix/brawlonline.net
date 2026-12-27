//! Android, debug builds only: Emissary's pack by hand (Settings > Game client does it for the player). The zip of a
//! release, put in the app's files (as it is not in the APK), is installed and selected:
//!
//!   adb push <zip> /data/local/tmp/pack.zip
//!   adb shell run-as net.brawlonline.tauri cp /data/local/tmp/pack.zip files/try-pack.zip
//!   adb shell am start -n net.brawlonline.tauri/.MainActivity --es tryEngine install
//!
//! `launch`: what "Launch Project+" does, by the page's own call, up to the game's process, which is not started: the
//! page's call then fails with [`NOT_STARTED`].
//!
//! `probe`: whether the selected client reads the imported discs (files/Imported). `trust`: whether the system's
//! certificate check, which some of the requests use, takes brawlonline.net's. The answers go to main.log.

use super::packs::ABI;
use crate::mobile::engines::engines;
use jni::objects::{JClass, JString};
use jni::{errors::ThrowRuntimeExAndDefault, EnvUnowned};
use ppo_core::Scope;
use ppo_engine_seam::pack;
use ppo_http::chromium_net::{Api, NetCall, NetSession};
use ppo_engines::Launch;
use ppo_http::{Signal, Trust};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// (Warnings, as fake_engine.rs's.)
const LOG: Scope = Scope::new("engines/try");

const NOT_STARTED: &str = "a try: the game would start now";

/// The next start is a try, when it comes soon: one that failed before it got here must not take the player's own.
static TRY: Mutex<Option<Instant>> = Mutex::new(None);
const SOON: Duration = Duration::from_secs(600);

/// Before a game's process is started: an Err for a try, with what the game would get in main.log.
pub fn before_start(launch: &Launch) -> Result<(), String> {
    let asked = TRY.lock().unwrap().take();
    if !asked.is_some_and(|at| at.elapsed() < SOON) {
        return Ok(());
    }
    let library = launch.folder.join(&launch.manifest.library);
    LOG.warn(format!("{} {} ({}), library there: {}", launch.manifest.backend, launch.manifest.version, launch.manifest.host, library.is_file()));
    LOG.warn(format!("data folder {}, arguments {:?}, touch {}", launch.data_dir.display(), launch.args, launch.touch));
    for (name, value) in &launch.env {
        // (What is a path must be there.)
        let there = if value.starts_with('/') { format!(" (there: {})", std::path::Path::new(value).exists()) } else { String::new() };
        LOG.warn(format!("{name}={value}{there}"));
    }
    Err(NOT_STARTED.into())
}

/// `TryBox.engine(what)`.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_TryBox_engine<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, what: JString<'l>) {
    let what = env.with_env(|env| what.try_to_string(env)).resolve::<ThrowRuntimeExAndDefault>();
    LOG.warn(format!("asked for: {what}"));
    match what.as_str() {
        "install" => drop(std::thread::spawn(|| match install() {
            Ok(done) => LOG.warn(done),
            Err(why) => LOG.error(format!("not installed: {why}")),
        })),
        // (TryBox.kt makes the page's call.)
        "launch" => *TRY.lock().unwrap() = Some(Instant::now()),
        "probe" => drop(std::thread::spawn(probe)),
        "trust" => drop(tauri::async_runtime::spawn(trust())),
        _ => LOG.error("install, launch, probe or trust"),
    }
}

fn install() -> Result<String, String> {
    let store = engines().and_then(|engines| engines.store()).ok_or("the launcher is not ready")?;
    let (zip, folder) = (super::files().join("try-pack.zip"), super::files().join("try-pack"));
    let manifest = pack::unpack(&zip, &folder, ABI)?;
    let installed = store.install(&folder).and_then(|id| store.select(&id).map(|_| id));
    let _ = std::fs::remove_dir_all(&folder);
    let id = installed.map_err(|err| err.to_string())?;
    let _ = std::fs::remove_file(&zip);
    Ok(format!("{} {} is installed ({} files) and plays", id.backend, id.version, manifest.sha256.len()))
}

fn probe() {
    let discs = std::fs::read_dir(super::files().join("Imported")).into_iter().flatten().flatten();
    for (at, disc) in discs.filter(|entry| entry.path().is_file()).enumerate() {
        let answer = super::emissary::probe(&disc.path().to_string_lossy());
        LOG.warn(format!("disc {}: code {:?}, {}", at + 1, answer.code, answer.line));
    }
}

async fn trust() {
    for (name, trust) in [("system", Trust::System { extra: Vec::new() }), ("built-in", Trust::Mozilla { extra: Vec::new() })] {
        for url in ["https://brawlonline.net/", "https://github.com/"] {
            let call = NetCall { signal: Some(Signal::timeout(20_000)), ..Default::default() };
            let session = NetSession::new("BrawlOnline", "en", trust.clone());
            let answer = session.call(Api::Fetch, url, call, &mut Vec::new()).await;
            LOG.warn(match answer {
                Ok(Some(response)) => format!("{name} certificates, {url}: status {}", response.status),
                Ok(None) => format!("{name} certificates, {url}: redirected"),
                Err(err) => format!("{name} certificates, {url}: {} {:?}", err.message, err.cause),
            });
        }
    }
}
