//! iOS: EmissaryRecomp is built into the app (an app can't start another program), so Play starts
//! it in this process (ppo_dolphin::in_app) rather than spawning it. The rest of the launcher sees an
//! ordinary install: `<emissary-recomp>/current.json` names this app's version, whose program is an
//! empty `WiiCompiled` marker; starting that marker starts the engine (gen/apple's
//! EmissaryGlue.swift, over EmissaryBridge.h). There is no Dolphin either: PPO_DOLPHIN_PATH names a
//! marker, so Play gets past the netplay Dolphin's checks and on to EmissaryRecomp.

use ppo_core::Scope;
use ppo_dolphin::in_app::{InAppEngine, OnExit};
use ppo_emissary::emissary::{EmissaryRecomp, Probed};
use std::collections::HashSet;
use std::ffi::{c_char, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const LOG: Scope = Scope::new("emissary/ios");

/// The program's name in a version folder: Linux's, the platform this launcher reports on iOS.
const PROGRAM: &str = "WiiCompiled";

/// The engine's own data folder: RuntimePlatform::ApplicationDataDirectory("WiiCompiled"). Its
/// portable root is decided once per process (the app's bundle, which has none), so each start
/// points this at the UserData of the portable root the launcher prepared for it.
const ENGINE_DATA: &str = "Library/Application Support/WiiCompiled";

extern "C" {
    /// EmissaryGlue.swift: starts the engine in `scene` (with the touch controls when `touch`);
    /// false when it can't (one runs, or the simulator, which has no engine).
    fn ppo_ios_engine_start(scene: *mut c_void, touch: bool, on_exit: extern "C" fn(i32)) -> bool;
    /// Ends the game; false when none runs.
    fn ppo_ios_engine_stop() -> bool;
    /// A game runs (its thread has not ended its session).
    fn ppo_ios_engine_running() -> bool;
    /// FilePicker.swift: the folders picked in earlier runs reachable again (their bookmarks).
    fn ppo_ios_restore_folder_access();
    /// `WiiCompiled --probe-disc <image>`'s exit code (0: the engine reads the image in place).
    fn ppo_ios_engine_probe_disc(image: *const c_char) -> i32;
}

/// The running game's exit report: set by its start, taken by its end (engine_exited). Some while a
/// game runs or its end is still on its way to the main thread: no other start until it is taken,
/// so one session's end never reaches the next one's report (or hides its window).
static ON_EXIT: Mutex<Option<OnExit>> = Mutex::new(None);

/// The game ended: called on the main thread (EmissaryGlue.swift), which is no thread of the async
/// runtime's, and what the launcher does then starts async work (Emissary's set_running spawns): a
/// call from here panicked ("there is no reactor running") and the panic, across the C call, ended
/// the app. It runs on the runtime's blocking pool, as a desktop program's exit is reported.
extern "C" fn engine_exited(code: i32) {
    if let Some(on_exit) = ON_EXIT.lock().unwrap().take() {
        tauri::async_runtime::spawn_blocking(move || on_exit(i64::from(code)));
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Before the launcher starts: the Dolphin marker the netplay set-up finds in place of a Dolphin.
pub fn set_up_process() {
    // SAFETY: no arguments; it only reads the app's own list of bookmarks.
    unsafe { ppo_ios_restore_folder_access() };
    let marker = home().join("Library/Application Support/no-dolphin-on-ios");
    if let Some(dir) = marker.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if !marker.exists() {
        let _ = std::fs::write(&marker, b"");
    }
    std::env::set_var("PPO_DOLPHIN_PATH", &marker);
}

/// The app's version, which the built-in engine's install is named by.
/// The engine's release (EmissaryRecomp's tag, as a downloaded one's record has it), which the Xcode
/// build reads from the engine library's libEmissaryRecomp.json.
fn version() -> String {
    option_env!("PPO_IOS_EMISSARY_VERSION").map_or_else(|| format!("{}-ios", env!("CARGO_PKG_VERSION")), str::to_owned)
}

/// `em`'s install of the built-in engine, made once per folder (the netplay folder can move), and its
/// disc probe, which every EmissaryRecomp needs: the set-up makes a new one when the folder changes,
/// also for a folder it had before.
pub fn prepare(em: &EmissaryRecomp) {
    static DONE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let root = em.root().to_owned();
    if DONE.get_or_init(Default::default).lock().unwrap().insert(root.clone()) {
        install(&root);
    }
    set_probe(em);
}

fn install(root: &str) {
    if let Err(err) = write_install(Path::new(root)) {
        LOG.error(format!("EmissaryRecomp: the built-in engine's install in {root} could not be written: {err}"));
    }
    follow_container(&Path::new(root).join("game.json"));
}

fn set_probe(em: &EmissaryRecomp) {
    em.set_probe(Arc::new(|_program: String, image: String, _signal| {
        Box::pin(async move {
            let code = tokio::task::spawn_blocking(move || {
                let image = CString::new(image).unwrap_or_default();
                // SAFETY: a NUL-terminated path, read during the call.
                unsafe { ppo_ios_engine_probe_disc(image.as_ptr()) }
            })
            .await
            .unwrap_or(-1);
            Probed { code: Some(code), line: format!("disc-probe: {}", if code == 0 { "reads it" } else { "can't read it" }) }
        })
    }));
}

fn write_install(root: &Path) -> std::io::Result<()> {
    let version = version();
    let program_dir = root.join("versions").join(&version);
    std::fs::create_dir_all(&program_dir)?;
    let program = program_dir.join(PROGRAM);
    if !program.exists() {
        std::fs::write(&program, b"")?;
    }
    // Other versions' markers (an earlier build's engine, or the "<app version>-ios" ones before the
    // engine's release was known): never a downloaded release, which iOS has none of.
    if let Ok(entries) = std::fs::read_dir(root.join("versions")) {
        for entry in entries.flatten() {
            let marker = entry.path().join(PROGRAM);
            let is_marker = std::fs::metadata(&marker).is_ok_and(|m| m.len() == 0);
            if entry.file_name().to_string_lossy() != version && is_marker {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    // The portable root the engine's data is under (UserData beside it), as a download's install
    // makes it (emissary.rs ensure_portable_root): the launcher starts the engine from below it.
    let portable = root.join("portable.txt");
    if !portable.exists() {
        std::fs::write(&portable, "Brawl Online's EmissaryRecomp: settings, saves and logs stay in the UserData folder next to this file.\n")?;
    }
    std::fs::create_dir_all(root.join("UserData"))?;
    let current = root.join("current.json");
    let fresh = std::fs::read(&current)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|c| {
            c.get("version").and_then(|v| v.as_str()) == Some(version.as_str()) && c.get("v").and_then(|v| v.as_f64()) == Some(1.0)
        });
    if !fresh {
        // What the engine plays: the features of the release it is built from.
        // (`v`: the record's format, without which the launcher takes it for no install at all.)
        let record = serde_json::json!({
            "v": 1,
            "version": version,
            "program": PROGRAM,
            "installedAt": "",
            "programBytes": 0,
            "features": {
                "readOnlyCard": true, "core": true, "playback": true, "discImages": true, "plusFamily": true,
                "gameSwitch": false, "snapshotMaker": false, "saveContent": false, "switchSnapshots": false,
                "multiview": false,
            },
        });
        std::fs::write(&current, serde_json::to_vec_pretty(&record)?)?;
        let _ = std::fs::remove_file(root.join("staged.json"));
    }
    Ok(())
}

/// The portable root above `exe` (its `portable.txt`), as the engine looks for it.
fn portable_root(exe: &Path) -> Option<PathBuf> {
    exe.ancestors().skip(1).take(5).find(|dir| dir.join("portable.txt").is_file()).map(Path::to_path_buf)
}

/// The engine's data folder becomes a link to `user_data`. One the app had of its own before (the
/// launcher before Tauri) is kept aside, once.
fn point_engine_data(user_data: &Path) -> std::io::Result<()> {
    let link = home().join(ENGINE_DATA);
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::symlink_metadata(&link) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::remove_file(&link)?,
        Ok(_) => {
            let aside = link.with_file_name("WiiCompiled (before Tauri)");
            if !aside.exists() {
                std::fs::rename(&link, &aside)?;
            } else {
                std::fs::remove_dir_all(&link)?;
            }
        }
        Err(_) => {}
    }
    std::os::unix::fs::symlink(user_data, &link)
}

/// The variables of this start, in the process (the engine reads them) and in its launch.env.
/// Only written here: the engine sets them in the process when it starts (EmissaryBridge_Start,
/// on the main thread before its own thread), with the last start's names unset first, so they are
/// set once, at one place, and never left over from an earlier game.
fn apply_env(user_data: &Path, env: &[(String, String)]) -> std::io::Result<()> {
    let mut lines = String::new();
    for (name, value) in env {
        lines.push_str(&format!("{name}={value}\n"));
    }
    std::fs::write(user_data.join("launch.env"), lines)
}

/// Every game run writes a log folder (up to ~100 MB each): the newest `keep` stay.
fn prune_run_logs(logs: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(logs) else { return };
    let mut runs: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
        .collect();
    runs.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, dir) in runs.into_iter().skip(keep) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

struct Engine;

impl InAppEngine for Engine {
    fn handles(&self, executable_path: &str) -> bool {
        let path = Path::new(executable_path);
        path.file_name().is_some_and(|n| n == PROGRAM) && executable_path.contains(ppo_emissary::emissary::EMISSARY_FOLDER)
    }

    fn start(&self, executable_path: &str, env: &[(String, String)], _args: &[String], on_exit: OnExit) -> Result<(), String> {
        // Refused before anything is changed under a game that runs (its data folder, its launch.env).
        {
            let mut slot = ON_EXIT.lock().unwrap();
            // SAFETY: no arguments.
            if slot.is_some() || unsafe { ppo_ios_engine_running() } {
                return Err("EmissaryRecomp could not start: a game is already running.".into());
            }
            *slot = Some(on_exit);
        }
        let started = self.start_engine(executable_path, env);
        if started.is_err() {
            ON_EXIT.lock().unwrap().take();
        }
        started
    }

    fn stop(&self) -> bool {
        // SAFETY: no arguments; the glue hops to the engine's own calls.
        unsafe { ppo_ios_engine_stop() }
    }
}

/// How the main thread's start went: still to come, given up on (the start waited too long), done.
enum Attempt {
    Pending,
    Abandoned,
    Done(bool),
}

impl Engine {
    fn start_engine(&self, executable_path: &str, env: &[(String, String)]) -> Result<(), String> {
        let root = portable_root(Path::new(executable_path)).ok_or_else(|| format!("no portable root above {executable_path}"))?;
        let user_data = root.join("UserData");
        std::fs::create_dir_all(&user_data).map_err(|e| format!("{}: {e}", user_data.display()))?;
        point_engine_data(&user_data).map_err(|e| format!("the engine's data folder: {e}"))?;
        prune_run_logs(&user_data.join("Logs"), 5);
        // Dolphin's Sys folder (the rollback data, the online menus' fonts and art), which the core
        // finds beside the program elsewhere: shipped in the app as <resources>/Sys (gen/apple/project.yml).
        let mut env = env.to_vec();
        if !env.iter().any(|(name, _)| name == "BRAWL_ONLINE_SYS_DIR") {
            if let Some(sys) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("bundled").join("Sys"))) {
                env.push(("BRAWL_ONLINE_SYS_DIR".into(), sys.to_string_lossy().into_owned()));
            }
        }
        let env = env.as_slice();
        apply_env(&user_data, env).map_err(|e| format!("launch.env: {e}"))?;
        // No touch controls in a replay or a spectated game, as on Android: nothing is played.
        let touch = !env.iter().any(|(name, _)| name == "BRAWL_ONLINE_REPLAY_COMM");

        let Some((app, _)) = crate::window::app() else {
            return Err("the launcher has no window yet".into());
        };
        let window = crate::window::main_window(app).ok_or("the launcher has no window")?;
        // The main thread starts it. Given up on after a while (the main thread busy), it is not started
        // later: the start finds the attempt abandoned.
        let attempt = Arc::new((Mutex::new(Attempt::Pending), std::sync::Condvar::new()));
        let theirs = attempt.clone();
        window
            .with_webview(move |webview| {
                let (state, done) = &*theirs;
                let mut state = state.lock().unwrap();
                if !matches!(*state, Attempt::Pending) {
                    return;
                }
                use objc2::msg_send;
                use objc2::runtime::AnyObject;
                let view = webview.inner() as *mut AnyObject;
                // SAFETY: the page's WKWebView, on the main thread (with_webview's).
                let scene: *mut AnyObject = unsafe {
                    let window: *mut AnyObject = if view.is_null() { std::ptr::null_mut() } else { msg_send![view, window] };
                    if window.is_null() { std::ptr::null_mut() } else { msg_send![window, windowScene] }
                };
                // SAFETY: a UIWindowScene (or null, which the glue refuses), on the main thread.
                let started = !scene.is_null() && unsafe { ppo_ios_engine_start(scene.cast(), touch, engine_exited) };
                *state = Attempt::Done(started);
                done.notify_all();
            })
            .map_err(|e| e.to_string())?;
        let (state, done) = &*attempt;
        // Waited for off the async runtime's work: block_in_place hands this worker's other tasks to another one
        // (started from no runtime thread, it just waits).
        let wait = || {
            done.wait_timeout_while(state.lock().unwrap(), std::time::Duration::from_secs(20), |s| matches!(s, Attempt::Pending))
                .unwrap()
                .0
        };
        let mut state = match tokio::runtime::Handle::try_current() {
            Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(wait),
            _ => wait(),
        };
        match *state {
            Attempt::Done(true) => Ok(()),
            Attempt::Done(false) if cfg!(target_abi = "sim") || cfg!(target_arch = "x86_64") => {
                Err("EmissaryRecomp runs on an iPhone or iPad, not in the simulator.".into())
            }
            Attempt::Done(false) => Err("EmissaryRecomp could not start in this window.".into()),
            _ => {
                *state = Attempt::Abandoned;
                Err("EmissaryRecomp could not start: the app was busy. Try again.".into())
            }
        }
    }
}

/// The engine, for the Dolphin manager's starts.
pub fn register() {
    ppo_dolphin::in_app::register(Arc::new(Engine));
}

/// The game files' record names the disc image by its path, which iOS moves with the app's data
/// folder on each update: it is taken to this one, as Settings' paths are (settings_manager.rs),
/// or the image would be prepared again at every update.
fn follow_container(record: &Path) {
    let Ok(home) = std::env::var("HOME") else { return };
    let Some(mut value) = std::fs::read(record).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else {
        return;
    };
    let Some(iso) = value.get("iso").and_then(|v| v.as_str()) else { return };
    let own = ppo_settings::settings_manager::own_containers(&home);
    let Some(moved) = ppo_settings::settings_manager::path_in_container(iso, &home, own) else { return };
    value["iso"] = serde_json::Value::String(moved);
    if let Ok(bytes) = serde_json::to_vec_pretty(&value) {
        let _ = std::fs::write(record, bytes);
    }
}
