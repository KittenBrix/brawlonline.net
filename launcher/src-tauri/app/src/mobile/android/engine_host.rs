//! Android: the host of a client in a process of the game's own, which ends with the game. EngineHost.kt starts
//! it (EngineActivity.kt), and hears how it ends; this is its Rust side in the launcher's process. The game's
//! process has engine_process.rs.

use super::java::with_engine_host;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::{jni_sig, jni_str, Env, EnvUnowned};
use ppo_core::Scope;
use ppo_engine_seam::dolphin::{DolphinStart, DOLPHIN_HOST};
use ppo_engine_seam::pack::SDL_HOST;
use ppo_engines::{EngineHost, EngineManifest, Launch, OnExit, NO_ONLINE_NOTE};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

/// The kinds of host a manifest names for it (`host`, `hostAbi`): a library with engine-abi/ppo_engine.h's table
/// (EngineActivity.kt), an SDL program as a library, Emissary's (SdlEngineActivity.kt), and the APK's own Dolphin
/// (DolphinEngineActivity.kt). The number of the second is to rise with SDL's Java or the touch controls' in
/// EmissaryRecomp: an older library does not work with newer ones.
pub const HOSTS: [(&str, u32); 3] = [("abi", 1), SDL_HOST, DOLPHIN_HOST];

const LOG: Scope = Scope::new("engines/host");

pub struct ProcessHost;

/// The running game's. EngineHost.kt has one game at a time, and tells the end of one it started, once.
static ON_EXIT: Mutex<Option<OnExit>> = Mutex::new(None);

fn on_exit_slot() -> MutexGuard<'static, Option<OnExit>> {
    ON_EXIT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl EngineHost for ProcessHost {
    /// Returns when the game is on its way in its process, or with why it isn't.
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String> {
        let dolphin = is_dolphin(&launch.manifest).then(|| DolphinStart::new(&launch)).transpose()?;
        if dolphin.is_none() && launch.manifest.library.is_empty() {
            return Err("The game client has no library to load.".into());
        }
        #[cfg(debug_assertions)]
        super::try_engine::before_start(&launch)?;
        // (The dispatcher has one game at a time, so what may still lie here is of a start that failed.)
        *on_exit_slot() = Some(on_exit);
        let no_online = launch.manifest.no_online();
        let started = off_the_runtime(|| match &dolphin {
            Some(start) => start_dolphin(start),
            None => start_process(&launch),
        });
        match &started {
            Ok(()) if no_online => tell(NO_ONLINE_NOTE),
            Ok(()) => {}
            Err(_) => *on_exit_slot() = None,
        }
        started
    }

    fn stop(&self) -> bool {
        with_engine_host(|env, class| env.call_static_method(class, jni_str!("stop"), jni_sig!(() -> boolean), &[])?.z()).unwrap_or(false)
    }

    fn running(&self) -> bool {
        with_engine_host(|env, class| env.call_static_method(class, jni_str!("running"), jni_sig!(() -> boolean), &[])?.z()).unwrap_or(false)
    }

    /// What Emissary's app sets on a phone, besides the launcher's own: Dolphin's Sys folder, which its core finds
    /// beside the program elsewhere, and an input delay that follows an unsteady connection.
    fn default_env(&self, launch: &Launch) -> Vec<(String, String)> {
        if !is_sdl(&launch.manifest) {
            return Vec::new();
        }
        let sys = text(&launch.folder.join("runtime").join("Sys"));
        [("BRAWL_ONLINE_SYS_DIR", sys.as_str()), ("BRAWL_ONLINE_SWING_DELAY", "1"), ("BRAWL_ONLINE_STEADY_PATH", "1")]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .into()
    }
}

pub fn is_sdl(manifest: &EngineManifest) -> bool {
    manifest.host == SDL_HOST.0
}

fn is_dolphin(manifest: &EngineManifest) -> bool {
    manifest.host == DOLPHIN_HOST.0
}

/// Whether the SDL library at `library` reads a disc image in place, asked in a process of its own: its exit code, 0
/// for yes. None: no answer. Waits for it, up to a minute.
pub fn probe_disc(library: &Path, image: &str) -> Option<i32> {
    let code = with_engine_host(|env, class| {
        let [library, image] = [env.new_string(text(library))?, env.new_string(image)?];
        let args = [JValue::from(&library), JValue::from(&image)];
        env.call_static_method(class, jni_str!("probeDisc"), jni_sig!((java.lang.String, java.lang.String) -> int), &args)?.i()
    });
    code.filter(|code| *code >= 0)
}

fn start_process(launch: &Launch) -> Result<(), String> {
    let sdl = is_sdl(&launch.manifest);
    let runtime = launch.folder.join("runtime");
    let runtime = if runtime.is_dir() { text(&runtime) } else { String::new() };
    let paths = [text(&launch.folder.join(&launch.manifest.library)), text(&launch.data_dir), runtime];
    let answer = with_engine_host(|env, class| {
        let [library, data, runtime] = [env.new_string(&paths[0])?, env.new_string(&paths[1])?, env.new_string(&paths[2])?];
        let game_args = env.new_object_array(launch.args.len() as i32, jni_str!("java/lang/String"), JObject::null())?;
        for (at, arg) in launch.args.iter().enumerate() {
            let arg = env.new_string(arg)?;
            game_args.set_element(env, at, &arg)?;
        }
        let args = [
            JValue::from(sdl),
            JValue::from(&library),
            JValue::from(&data),
            JValue::from(&runtime),
            JValue::from(&game_args),
            JValue::from(launch.touch),
        ];
        let signature = jni_sig!((boolean, java.lang.String, java.lang.String, java.lang.String, [java.lang.String], boolean) -> java.lang.String);
        let refused = env.call_static_method(class, jni_str!("start"), signature, &args)?.l()?;
        why(env, refused)
    });
    told(answer)
}

fn start_dolphin(start: &DolphinStart) -> Result<(), String> {
    let start = serde_json::to_string(start).expect("a start is JSON");
    told(with_engine_host(|env, class| {
        let start = env.new_string(&start)?;
        let args = [JValue::from(&start)];
        let refused = env.call_static_method(class, jni_str!("startDolphin"), jni_sig!((java.lang.String) -> java.lang.String), &args)?.l()?;
        why(env, refused)
    }))
}

/// EngineHost.kt's answer to a start: null, or why there is none.
fn why(env: &mut Env, refused: JObject) -> jni::errors::Result<Option<String>> {
    if refused.is_null() {
        return Ok(None);
    }
    let refused = env.cast_local::<JString>(refused)?;
    refused.try_to_string(env).map(Some)
}

fn told(answer: Option<Option<String>>) -> Result<(), String> {
    match answer {
        Some(None) => Ok(()),
        Some(Some(why)) => Err(why),
        None => Err("The game could not be started.".into()),
    }
}

/// A line over the game for a few seconds.
fn tell(note: &str) {
    LOG.info(note);
    with_engine_host(|env, class| {
        let note = env.new_string(note)?;
        env.call_static_method(class, jni_str!("tell"), jni_sig!((java.lang.String) -> void), &[JValue::from(&note)])?.v()
    });
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `wait`, which waits for the other process, without holding up the async runtime's work: block_in_place hands
/// this worker's other tasks to another one (called from no runtime thread, it just waits).
fn off_the_runtime<T>(wait: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(wait),
        _ => wait(),
    }
}

/// `Native.gameEnded(code)`: the game's process is gone. Never inside [`ProcessHost::stop`]: EngineHost.kt calls it
/// from a thread of its own. What the launcher does then starts async work, so it runs on the runtime's blocking
/// pool, as a desktop program's exit is reported.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_Native_gameEnded<'l>(_: EnvUnowned<'l>, _: JClass<'l>, code: i32) {
    let on_exit = on_exit_slot().take();
    LOG.info(format!("The game's process ended (code {code})"));
    if let Some(on_exit) = on_exit {
        tauri::async_runtime::spawn_blocking(move || on_exit(i64::from(code)));
    }
}
