//! Android: the game's process. It has this library too, but nothing of the launcher runs there: EngineActivity.kt
//! has loaded the client's library and calls it here, through engine-abi/ppo_engine.h.

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::{jni_sig, jni_str, Env, EnvUnowned};
use ppo_engine_abi::{raw, Engine, Start, StartError};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock};

/// The client this process runs: one game, once.
static ENGINE: OnceLock<Engine> = OnceLock::new();

/// The game's screen, null while it has none. Held while the client is told of one: it must hear of every change.
struct Window(*mut c_void);

// SAFETY: an ANativeWindow is used from any thread.
unsafe impl Send for Window {}

static WINDOW: Mutex<Window> = Mutex::new(Window(std::ptr::null_mut()));

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_release(window: *mut c_void);
    fn ANativeWindow_fromSurface(env: *mut jni::sys::JNIEnv, surface: jni::sys::jobject) -> *mut c_void;
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// `EngineProcess.start(library, dataDir, runtimeDir, touch)`: null once the game is on its way, else why it
/// isn't. `library` is loaded already (System.load, so that its JNI_OnLoad ran). `EngineProcess.ended` is called, on
/// a thread of the client's, when the game ends.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_EngineProcess_start<'l>(
    mut env: EnvUnowned<'l>,
    class: JClass<'l>,
    library: JString<'l>,
    data_dir: JString<'l>,
    runtime_dir: JString<'l>,
    touch: bool,
) -> JObject<'l> {
    env.with_env(|env| -> jni::errors::Result<JObject<'l>> {
        let [library, data_dir, runtime_dir] = [library.try_to_string(env)?, data_dir.try_to_string(env)?, runtime_dir.try_to_string(env)?];
        match start(env, &class, &library, &data_dir, &runtime_dir, touch) {
            Ok(()) => Ok(JObject::null()),
            Err(why) => env.new_string(why).map(Into::into),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

fn start(env: &mut Env, class: &JClass, library: &str, data_dir: &str, runtime_dir: &str, touch: bool) -> Result<(), String> {
    let engine = load(library)?;
    if ENGINE.set(engine).is_err() {
        return Err("A game ran in this process already.".into());
    }
    engine.set_log(Some(to_logcat));
    let java = |err: jni::errors::Error| err.to_string();
    let (vm, class) = (env.get_java_vm().map_err(java)?, env.new_global_ref(class).map_err(java)?);
    let on_exit = Box::new(move |code: i64| {
        let told = vm.attach_current_thread(|env| {
            env.call_static_method(&class, jni_str!("ended"), jni_sig!((int) -> void), &[JValue::from(code as i32)]).map(|_| ())
        });
        if let Err(err) = told {
            to_logcat(0, &format!("The game's end could not be told: {err}"));
        }
    });
    let runtime_dir = Some(runtime_dir).filter(|dir| !dir.is_empty()).map(Path::new);
    let window = WINDOW.lock().unwrap();
    let start = Start { surface: window.0, data_dir: Path::new(data_dir), runtime_dir, touch };
    // SAFETY: the window of the activity's surface, or null. set_surface tells when it is no more.
    unsafe { engine.start(start, on_exit) }.map_err(|err| match err {
        StartError::Busy => "The game client could not start: a game is already running.".to_owned(),
        StartError::Unavailable => "The game client does not run on this device.".to_owned(),
        StartError::Failed(code) => format!("The game client could not start (error {code})."),
    })
}

fn load(library: &str) -> Result<Engine, String> {
    let get = symbol(library, raw::GET)?.ok_or_else(|| ppo_engine_abi::AbiError::NoTable.to_string())?;
    // SAFETY: ppo_engine.h's getter and table, of a library that stays loaded.
    unsafe {
        let get: raw::GetFn = std::mem::transmute(get.as_ptr());
        Engine::from_table(get())
    }
    .map_err(|err| err.to_string())
}

/// `name` in `library`, which is loaded already. None: it has no such function.
fn symbol(library: &str, name: &str) -> Result<Option<NonNull<c_void>>, String> {
    let path = CString::new(library).map_err(|err| err.to_string())?;
    // SAFETY: the library is loaded already, so this only gives its handle; it is never closed.
    let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        // SAFETY: after a failure, a message (or null).
        let why = unsafe { libc::dlerror() };
        // SAFETY: as above.
        return Err(if why.is_null() { format!("{library} can't be loaded") } else { unsafe { CStr::from_ptr(why) }.to_string_lossy().into_owned() });
    }
    let name = CString::new(name).expect("a name");
    // SAFETY: an open library and a NUL-terminated name.
    Ok(NonNull::new(unsafe { libc::dlsym(handle, name.as_ptr()) }))
}

/// `EngineProbe.run(library, image)`, in the probe's process: what an SDL library's program answers to
/// `--probe-disc <image>` (it starts nothing and writes nothing), or -1 when it can't be asked.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_EngineProbe_run<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, library: JString<'l>, image: JString<'l>) -> i32 {
    let ask = |env: &mut Env| -> jni::errors::Result<i32> {
        let (library, image) = (library.try_to_string(env)?, image.try_to_string(env)?);
        let (main, image) = match (symbol(&library, "SDL_main"), CString::new(image)) {
            (Ok(Some(main)), Ok(image)) => (main, image),
            (main, _) => {
                to_logcat(0, &format!("The disc probe: {}", main.err().unwrap_or_else(|| "nothing to call".into())));
                return Ok(-1);
            }
        };
        let mut args = [c"WiiCompiled".as_ptr().cast_mut(), c"--probe-disc".as_ptr().cast_mut(), image.as_ptr().cast_mut(), std::ptr::null_mut()];
        // SAFETY: SDL's main function, with a program's arguments, which live as long as the call.
        Ok(unsafe {
            let main: extern "C" fn(c_int, *mut *mut c_char) -> c_int = std::mem::transmute(main.as_ptr());
            main(3, args.as_mut_ptr())
        })
    };
    env.with_env(ask).resolve::<ThrowRuntimeExAndDefault>()
}

/// `EngineProcess.setSurface(surface)`: the game's screen, null when it is gone, which nothing draws in any more after
/// this. Also before the client was started.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_EngineProcess_setSurface<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, surface: JObject<'l>) {
    env.with_env(|env| -> jni::errors::Result<()> {
        // SAFETY: a Surface, which the activity gave.
        let new = if surface.is_null() { std::ptr::null_mut() } else { unsafe { ANativeWindow_fromSurface(env.get_raw(), surface.as_raw()) } };
        let mut window = WINDOW.lock().unwrap();
        if let Some(engine) = ENGINE.get() {
            // SAFETY: held in WINDOW until the next call.
            if !unsafe { engine.set_surface(new) } {
                to_logcat(1, "The game client can't change its screen");
            }
        }
        let old = std::mem::replace(&mut window.0, new);
        if !old.is_null() {
            // SAFETY: fromSurface's, which the client has let go of.
            unsafe { ANativeWindow_release(old) };
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `EngineProcess.stop()`: asks the game to end; `ended` follows. false: nothing runs.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_EngineProcess_stop<'l>(_: EnvUnowned<'l>, _: JClass<'l>) -> bool {
    ENGINE.get().is_some_and(|engine| engine.stop())
}

/// The client's lines, under the tag "BrawlOnlineGame".
fn to_logcat(level: i32, line: &str) {
    // android/log.h: ERROR 6, WARN 5, INFO 4, DEBUG 3.
    let priority = (6 - level).clamp(3, 6);
    if let Ok(line) = CString::new(line) {
        // SAFETY: two NUL-terminated strings.
        unsafe { __android_log_write(priority, c"BrawlOnlineGame".as_ptr(), line.as_ptr()) };
    }
}
