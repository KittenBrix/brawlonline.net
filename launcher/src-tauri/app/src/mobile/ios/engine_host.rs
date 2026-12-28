//! iOS: the host of the clients linked into the app. An app can't start another program, so a game runs in
//! this process, behind engine-abi/ppo_engine.h (gen/apple's EmissaryEngineAbi.c, over EmissaryGlue.swift,
//! and DragoonEngine.c).

use super::menu_input;
use ppo_engine_abi::{raw, Engine, Start, StartError};
use ppo_engines::{EngineHost, Launch, OnExit};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// The kind of host a manifest names for it (`host`, `hostAbi`): never a downloaded version's, as iOS
/// loads no code.
pub const HOST: (&str, u32) = ("linked", 1);

/// The engine's own data folder: RuntimePlatform::ApplicationDataDirectory("WiiCompiled"). Its
/// portable root is decided once per process (the app's bundle, which has none), so each start
/// points this at the data folder of the portable root the launcher prepared for it.
const ENGINE_DATA: &str = "Library/Application Support/WiiCompiled";

extern "C" {
    /// EmissaryEngineAbi.c: the linked engine's table.
    fn ppo_engine_emissary() -> *const raw::Api;
    /// DragoonEngine.c: Dragoon's table, null in an app without it.
    fn ppo_ios_dragoon() -> *const raw::Api;
}

pub const EMISSARY: &str = "emissary";
pub const DRAGOON: &str = "dragoon";

/// The linked engine of `backend`. (An Err: it isn't in this app, or the app was put together from parts that don't match.)
pub fn engine(backend: &str) -> Result<Engine, String> {
    // SAFETY: the app's own functions, which only return the address of a static table.
    let table = match backend {
        EMISSARY => unsafe { ppo_engine_emissary() },
        DRAGOON => unsafe { ppo_ios_dragoon() },
        _ => std::ptr::null(),
    };
    if table.is_null() {
        return Err(format!("the game client \"{backend}\" isn't in this app"));
    }
    // SAFETY: it follows the header and lives as long as the app.
    unsafe { Engine::from_table(table) }.map_err(|err| err.to_string())
}

fn linked() -> impl Iterator<Item = Engine> {
    [EMISSARY, DRAGOON].into_iter().filter_map(|backend| engine(backend).ok())
}

/// The folder in the app with an engine's own files (gen/apple/project.yml). None: they lie beside the program (Emissary's).
fn runtime_dir(backend: &str) -> Option<PathBuf> {
    let exe = (backend != EMISSARY).then(std::env::current_exe)?.ok()?;
    Some(exe.parent()?.join("bundled/engines").join(backend))
}

pub struct LinkedHost;

impl EngineHost for LinkedHost {
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String> {
        let emissary = launch.manifest.backend == EMISSARY;
        let name = if emissary { "EmissaryRecomp" } else { "Dragoon" };
        let engine = engine(&launch.manifest.backend)?;
        // One's game may still be closing when the other is asked: they share the screen and the sound.
        if linked().any(|other| other.running()) {
            return Err(format!("{name} could not start: a game is already running."));
        }
        point_engine_data(&launch.data_dir).map_err(|e| format!("the engine's data folder: {e}"))?;
        // The engine reports on the main thread, which is no thread of the async runtime's, and what the
        // launcher does then starts async work (Emissary's set_running spawns): a call from there panicked
        // ("there is no reactor running") and the panic, across the C call, ended the app. It runs on the
        // runtime's blocking pool, as a desktop program's exit is reported.
        let report: OnExit = Box::new(move |code| {
            tauri::async_runtime::spawn_blocking(move || {
                if !emissary {
                    menu_input::game_runs(false);
                }
                on_exit(code)
            });
        });
        if !emissary {
            menu_input::game_runs(true);
        }
        let started = start_on_main_thread(engine, launch, report);
        if !emissary && !matches!(started, Ok(Ok(()))) {
            menu_input::game_runs(false);
        }
        match started? {
            Ok(()) => Ok(()),
            Err(StartError::Unavailable) => Err(format!("{name} runs on an iPhone or iPad, not in the simulator.")),
            Err(StartError::Busy) => Err(format!("{name} could not start: a game is already running.")),
            Err(StartError::Failed(_)) => Err(format!("{name} could not start in this window.")),
        }
    }

    fn stop(&self) -> bool {
        linked().fold(false, |stopped, engine| engine.stop() || stopped)
    }

    fn running(&self) -> bool {
        linked().any(|engine| engine.running())
    }

    /// Dolphin's Sys folder (the rollback data, the online menus' fonts and art), which the core finds
    /// beside the program elsewhere: shipped in the app as <resources>/Sys (gen/apple/project.yml).
    fn default_env(&self, _launch: &Launch) -> Vec<(String, String)> {
        let sys = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("bundled").join("Sys")));
        sys.map(|sys| ("BRAWL_ONLINE_SYS_DIR".to_owned(), sys.to_string_lossy().into_owned())).into_iter().collect()
    }
}

/// How the main thread's start went: still to come, given up on (the start waited too long), done.
enum Attempt {
    Pending,
    Abandoned,
    Done(Result<(), StartError>),
}

/// The engine's answer; an Err when it was not asked.
fn start_on_main_thread(engine: Engine, launch: Launch, on_exit: OnExit) -> Result<Result<(), StartError>, String> {
    let (app, _) = crate::window::app().ok_or("the launcher has no window yet")?;
    let window = crate::window::main_window(app).ok_or("the launcher has no window")?;
    // Given up on after a while (the main thread busy), it is not started later: the start finds the
    // attempt abandoned.
    let attempt = Arc::new((Mutex::new(Attempt::Pending), Condvar::new()));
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
            let runtime_dir = runtime_dir(&launch.manifest.backend);
            let start = Start { surface: scene.cast(), data_dir: &launch.data_dir, runtime_dir: runtime_dir.as_deref(), touch: launch.touch };
            // SAFETY: a UIWindowScene (or null, which the engine refuses), on the main thread.
            *state = Attempt::Done(unsafe { engine.start(start, on_exit) });
            done.notify_all();
        })
        .map_err(|e| e.to_string())?;
    let (state, done) = &*attempt;
    // Waited for off the async runtime's work: block_in_place hands this worker's other tasks to another one
    // (started from no runtime thread, it just waits).
    let wait = || {
        done.wait_timeout_while(state.lock().unwrap(), Duration::from_secs(20), |s| matches!(s, Attempt::Pending)).unwrap().0
    };
    let mut state = match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(wait),
        _ => wait(),
    };
    match std::mem::replace(&mut *state, Attempt::Abandoned) {
        Attempt::Done(answer) => Ok(answer),
        _ => Err("The game could not start: the app was busy. Try again.".into()),
    }
}

/// The engine's data folder becomes a link to `user_data`. One the app had of its own before (the
/// launcher before Tauri) is kept aside, once.
fn point_engine_data(user_data: &Path) -> std::io::Result<()> {
    let link = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(ENGINE_DATA);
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
