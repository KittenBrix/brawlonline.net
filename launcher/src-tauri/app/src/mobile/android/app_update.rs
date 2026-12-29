//! Android: the app's own updates (docs/mobile-backends.md, 5.5), from this repository's `tauri-android-v*` releases.
//! releases.rs says which release and whether a download is it, AppUpdate.kt has Android's part. Neither the desktop's
//! updater nor the current Android app's is used. The player is asked once a run about a release, and by the system again.

use super::java::{text, with_app_update};
use super::message_box::{show, tell};
use super::releases::{newest, newest_on_page, of_tag, wrong_file, wrong_package, Package, Release};
use crate::host::message_box::MessageBox;
use jni::objects::JValue;
use jni::strings::JNIStr;
use jni::{jni_sig, jni_str};
use ppo_core::Scope;
use ppo_http::undici::{Fetch, HeadersInit, RequestInit, Response};
use ppo_http::Trust;
use std::future::Future;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// (Its lines are warnings: main.log of an installed app has no lesser ones.)
const LOG: Scope = Scope::new("android/update");

/// (All of the repository's: the current app's and iOS's releases are among them.)
const RELEASES: &str = "https://api.github.com/repos/KittenBrix/brawlonline.net/releases?per_page=100";
const DOWNLOADS: &str = "https://github.com/";
/// The same releases as a page, which has no such limit (newest_on_page).
const PAGE: &str = "https://github.com/KittenBrix/brawlonline.net/releases?q=tauri-android&expanded=true";
const FILES: &str = "https://github.com/KittenBrix/brawlonline.net/releases/download/";
/// GitHub answers 60 an hour to an address, which phones on mobile data share.
const CHECK_EVERY: Duration = Duration::from_secs(15 * 60);
const MOST_TEXT: usize = 16 << 20;
const ARCH: &str = if cfg!(target_arch = "x86_64") { "x86_64" } else { "arm64" };

/// The release that was asked about last in this run: one check at a time, too.
static ASKED: Mutex<Option<String>> = Mutex::new(None);

/// Checks as long as the app runs. Not in a debug build, whose key is not the releases': try_box.rs checks a list by hand.
pub fn start() {
    let _ = std::fs::remove_dir_all(folder());
    if cfg!(debug_assertions) {
        return;
    }
    let run = || loop {
        check(RELEASES, DOWNLOADS);
        std::thread::sleep(CHECK_EVERY);
    };
    if let Err(err) = std::thread::Builder::new().name("app-update".into()).spawn(run) {
        LOG.error(format!("no thread: {err}"));
    }
}

fn folder() -> PathBuf {
    std::env::temp_dir().join("app-update")
}

/// Looks for a newer release and goes on to its install, as far as the player wants. On a thread that can wait.
pub fn check(list: &str, downloads: &str) {
    let mut asked = ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match find(list, downloads) {
        Ok(Some((release, installed))) if asked.as_ref() != Some(&release.tag) => offer(&mut asked, &release, &installed),
        Ok(_) => {}
        Err(why) => LOG.warn(format!("not checked: {why}")),
    }
}

/// The page's call, for the logo's press (src/android/phone/shared/sidebar.tsx).
pub fn register(registry: &mut ppo_ipc::Registry) {
    registry.handle("engines:checkAppUpdate", |_: serde_json::Value| async move {
        let found = tauri::async_runtime::spawn_blocking(check_now).await.map_err(|err| ppo_ipc::IpcError::new(err.to_string()))?;
        let (found, message) = match found {
            Ok(found) => (found, None),
            Err(why) => (false, Some(why)),
        };
        Ok(serde_json::json!({ "found": found, "message": message }))
    });
}

/// The player looks for an update: true when there is one, which they are then asked about on another thread, also when
/// they put it off before.
fn check_now() -> Result<bool, String> {
    if cfg!(debug_assertions) {
        return Err("A debug build has no updates".to_owned());
    }
    let found = match ASKED.try_lock() {
        // (The question of a check under way is on the screen already, or its download.)
        Err(std::sync::TryLockError::WouldBlock) => return Err("An update check is already running".to_owned()),
        Err(std::sync::TryLockError::Poisoned(_)) | Ok(_) => find(RELEASES, DOWNLOADS),
    };
    let Some((release, installed)) = found.map_err(|why| {
        LOG.warn(format!("not checked: {why}"));
        "Could not look for updates. Check your connection and try again".to_owned()
    })?
    else {
        return Ok(false);
    };
    let run = move || offer(&mut ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), &release, &installed);
    std::thread::Builder::new().name("app-update-now".into()).spawn(run).map_err(|err| err.to_string())?;
    Ok(true)
}

/// The newest release that is newer than this app, and this app.
fn find(list: &str, downloads: &str) -> Result<Option<(Release, Package)>, String> {
    let installed = ask(jni_str!("installed")).and_then(|text| Package::parse(&text)).ok_or("this app's own version can't be read")?;
    let found = match text_of(list) {
        Ok(list) => newest(&list, installed.code, ARCH, downloads)?,
        Err(why) if limited(&why) => {
            LOG.warn(format!("{why}: the releases' page is read"));
            newest_on_page(&text_of(PAGE)?, installed.code).map(|tag| on_page(&tag)).transpose()?
        }
        Err(why) => return Err(why),
    };
    if found.is_none() {
        LOG.warn(format!("no release is newer than {}", installed.code));
    }
    Ok(found.map(|release| (release, installed)))
}

/// GitHub's API takes no more questions from this address for now ([`get`]'s words).
fn limited(why: &str) -> bool {
    why.ends_with("HTTP 403") || why.ends_with("HTTP 429")
}

/// The release that the page has. Its APK's size is the download's own word: the answer's head, without its body.
fn on_page(tag: &str) -> Result<Release, String> {
    let release = of_tag(tag, ARCH, FILES, 0).ok_or("the page's release has another tag")?;
    let answer = tauri::async_runtime::block_on(get(&release.apk_url))?;
    let apk_size = answer.header("content-length").and_then(|size| size.parse().ok()).ok_or("the release's APK has no size")?;
    Ok(Release { apk_size, ..release })
}

/// Asks the player about the release, and installs it when they want it.
fn offer(asked: &mut Option<String>, release: &Release, installed: &Package) {
    LOG.warn(format!("{} ({}) is newer than {}", release.tag, release.code, installed.code));
    wait_until_free();
    *asked = Some(release.tag.clone());
    let version = release.version();
    let size = release.apk_size.div_ceil(1_000_000);
    if !yes(
        &format!("BrawlOnline {version} is out"),
        &format!("Download it ({size} MB) and install it? The app closes for the install. Your settings and files stay."),
        "Update",
    ) || !allowed()
    {
        return LOG.warn(format!("{version}: later"));
    }
    let done = update(release, installed);
    let _ = std::fs::remove_dir_all(folder());
    match done {
        Ok(()) => LOG.warn(format!("{version}: stopped by the player")),
        Err(why) => {
            LOG.error(format!("{version} is not installed: {why}"));
            tell(&format!("BrawlOnline {version} was not installed"), &format!("{why}."));
        }
    }
}

/// Ok: the player stopped it. (An install that went on ends the app in here.)
fn update(release: &Release, installed: &Package) -> Result<(), String> {
    let path = folder().join("update.apk");
    let sums = text_of(&release.sums_url)?;
    if !download(release, &path)? {
        return Ok(());
    }
    // Nothing reads the file before its hash is right, and the installer gets only this app, signed with this app's key.
    let sha256 = ask_of(jni_str!("sha256"), &path).ok_or("The download can't be read")?;
    LOG.warn(format!("{}: SHA-256 {sha256}", release.apk));
    if let Some(why) = wrong_file(release, &sums, &sha256) {
        return Err(format!("The download is not the release's file: {why}"));
    }
    let package = ask_of(jni_str!("archive"), &path).and_then(|text| Package::parse(&text));
    if let Some(why) = wrong_package(release, installed, package.as_ref()) {
        return Err(format!("The download can't update this app: {why}"));
    }
    LOG.warn("it is signed with this app's key: to the system's installer");
    wait_until_free();
    match ask_of(jni_str!("install"), &path) {
        Some(why) if why.is_empty() => Ok(()),
        Some(why) => Err(why.trim_end_matches('.').to_owned()),
        None => Err("Android's installer can't be asked".to_owned()),
    }
}

/// false: the player stopped it.
fn download(release: &Release, path: &Path) -> Result<bool, String> {
    let io = |err: std::io::Error| format!("The download could not be written: {err}");
    let _ = std::fs::remove_dir_all(folder());
    std::fs::create_dir_all(folder()).map_err(io)?;
    let mut file = std::fs::File::create(path).map_err(io)?;
    let title = format!("Downloading BrawlOnline {}", release.version());
    with_app_update(|env, class| {
        let title = env.new_string(&title)?;
        let args = [JValue::from(&title), JValue::from(release.apk_size as i64)];
        env.call_static_method(class, jni_str!("downloading"), jni_sig!((java.lang.String, long) -> void), &args)?.v()
    });
    let done = tauri::async_runtime::block_on(async {
        let Some(answer) = unless_stopped(get(&release.apk_url)).await else { return Ok(false) };
        let (mut answer, mut left) = (answer?, release.apk_size);
        loop {
            let Some(piece) = unless_stopped(answer.chunk()).await else { return Ok(false) };
            let Some(piece) = piece.map_err(|_| "The connection was lost")? else { break };
            // (Never more than was announced: the phone's space.)
            left = left.checked_sub(piece.len() as u64).ok_or("The download is larger than the release's file")?;
            file.write_all(&piece).map_err(io)?;
            if !received(piece.len() as i32) {
                return Ok(false);
            }
        }
        if left > 0 {
            return Err(format!("The download stopped {left} bytes early"));
        }
        Ok(true)
    });
    with_app_update(|env, class| env.call_static_method(class, jni_str!("downloaded"), jni_sig!(() -> void), &[])?.v());
    done
}

/// None: the player stopped the download, which is looked at also while nothing comes.
async fn unless_stopped<T>(work: impl Future<Output = T>) -> Option<T> {
    let mut work = std::pin::pin!(work);
    loop {
        tokio::select! {
            done = &mut work => return Some(done),
            _ = tokio::time::sleep(Duration::from_millis(500)) => if !received(0) { return None },
        }
    }
}

/// false: the player stopped it.
fn received(bytes: i32) -> bool {
    with_app_update(|env, class| env.call_static_method(class, jni_str!("received"), jni_sig!((int) -> boolean), &[JValue::from(bytes)])?.z()).unwrap_or(true)
}

async fn get(url: &str) -> Result<Response, String> {
    let headers = HeadersInit::List(vec![("user-agent".into(), "BrawlOnline-Android".into())]);
    // Mozilla's roots: the system's check refuses a certificate whose list of revoked ones can't be had (the design's section 10).
    let answer = Fetch::new(Trust::default()).fetch(url, RequestInit { headers, ..Default::default() }).await;
    let answer = answer.map_err(|err| format!("{url}: {}", err.cause.as_ref().map_or(err.to_string(), |cause| cause.to_string())))?;
    if answer.ok() {
        Ok(answer)
    } else {
        Err(format!("{url}: HTTP {}", answer.status))
    }
}

fn text_of(url: &str) -> Result<String, String> {
    tauri::async_runtime::block_on(async {
        let (mut answer, mut all) = (get(url).await?, Vec::new());
        while let Some(piece) = answer.chunk().await.map_err(|err| format!("{url}: {err}"))? {
            all.extend(piece);
            if all.len() > MOST_TEXT {
                return Err(format!("{url}: too long"));
            }
        }
        String::from_utf8(all).map_err(|_| format!("{url}: no text"))
    })
}

/// Android lets an app ask for an install only after the player turned it on, once. Before the download: it may end the app.
fn allowed() -> bool {
    let is_allowed = || flag(jni_str!("allowed"));
    if is_allowed() {
        return true;
    }
    let message = "Android asks for your permission first. Turn on \"Allow from this source\" for BrawlOnline, then come back here. If the app closed, open it again.";
    if !yes("Allow updates", message, "Open settings") {
        return false;
    }
    with_app_update(|env, class| env.call_static_method(class, jni_str!("openSetting"), jni_sig!(() -> void), &[])?.v());
    // (The launcher leaves the screen a moment later.)
    std::thread::sleep(Duration::from_secs(3));
    wait_until_free();
    is_allowed()
}

/// Until the launcher is on the screen and no game runs.
fn wait_until_free() {
    while !flag(jni_str!("free")) {
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn yes(title: &str, message: &str, button: &str) -> bool {
    let options = MessageBox {
        kind: "question".into(),
        buttons: vec![button.to_owned(), "Later".to_owned()],
        default_id: 0,
        cancel_id: 1,
        title: Some(title.to_owned()),
        message: message.to_owned(),
        detail: String::new(),
    };
    show(&options, "") == 0
}

/// What a method without arguments says.
fn ask(name: &'static JNIStr) -> Option<String> {
    with_app_update(|env, class| {
        let answer = env.call_static_method(class, name, jni_sig!(() -> java.lang.String), &[])?.l()?;
        text(env, answer)
    })
    .flatten()
}

/// What one that is given a file says of it.
fn ask_of(name: &'static JNIStr, path: &Path) -> Option<String> {
    with_app_update(|env, class| {
        let path = env.new_string(path.to_string_lossy())?;
        let answer = env.call_static_method(class, name, jni_sig!((java.lang.String) -> java.lang.String), &[JValue::from(&path)])?.l()?;
        text(env, answer)
    })
    .flatten()
}

fn flag(name: &'static JNIStr) -> bool {
    with_app_update(|env, class| env.call_static_method(class, name, jni_sig!(() -> boolean), &[])?.z()).unwrap_or(false)
}
