//! net.brawlonline.emissary.SkinsNative's native methods. Nothing is decided here (lib.rs).

use crate::{Backend, HostState, Paths, PreviewHost};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jstring};
use jni::{JNIEnv, JavaVM};
use ppo_core::log::{set_sink, Level, Line, Sink};
use ppo_ipc::EventSink;
use serde_json::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Arc, OnceLock};

static BACKEND: OnceLock<Backend> = OnceLock::new();

/// The app's SkinsNative.Listener.
struct Listener {
    vm: JavaVM,
    object: GlobalRef,
}

impl Listener {
    /// `ask` with the listener; None: it threw.
    fn with<T>(&self, ask: impl FnOnce(&mut JNIEnv, &GlobalRef) -> jni::errors::Result<T>) -> Option<T> {
        // (The backend's threads stay attached until they end.)
        let mut env = self.vm.attach_current_thread_as_daemon().ok()?;
        let answer = env.with_local_frame(8, |env| ask(env, &self.object));
        if answer.is_err() {
            let _ = env.exception_clear();
        }
        answer.ok()
    }

    fn call(&self, method: &str, first: &str, second: &str) {
        self.with(|env, object| {
            let (a, b) = (env.new_string(first)?, env.new_string(second)?);
            env.call_method(object, method, "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&a), JValue::Object(&b)])?;
            Ok(())
        });
    }
}

/// The app's PreviewEngine.
impl PreviewHost for Listener {
    fn open(&self, comm: &Path, overlay: &Path, other_driver: bool) -> Result<(), String> {
        let refused = self.with(|env, object| {
            let (a, b) = (env.new_string(comm.to_string_lossy())?, env.new_string(overlay.to_string_lossy())?);
            let args = [JValue::Object(&a), JValue::Object(&b), JValue::Bool(other_driver.into())];
            let why = env.call_method(object, "previewOpen", "(Ljava/lang/String;Ljava/lang/String;Z)Ljava/lang/String;", &args)?.l()?;
            Ok(if why.is_null() { None } else { Some(String::from(env.get_string(&why.into())?)) })
        });
        refused.unwrap_or_else(|| Some("The preview could not start.".into())).map_or(Ok(()), Err)
    }
    fn state(&self) -> HostState {
        match self.with(|env, object| env.call_method(object, "previewState", "()I", &[])?.i()) {
            Some(1) => HostState::Open,
            Some(2) => HostState::Died,
            _ => HostState::Closed,
        }
    }
    fn close(&self) {
        self.with(|env, object| env.call_method(object, "previewClose", "()V", &[])?.v());
    }
}

impl EventSink for Listener {
    fn emit(&self, channel: &str, payload: Value) {
        self.call("onEvent", channel, &payload.to_string());
    }
}

impl Sink for Listener {
    fn write(&self, line: &Line) {
        if line.level <= Level::Info {
            self.call("onLog", line.level.name(), &format!("({}) {}", line.scope, line.text));
        }
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s).map(Into::into).map_err(|e| e.to_string())
}

/// `run`'s answer as a Java string, or an IOException with its error; a panic is one too.
fn answer(mut env: JNIEnv, run: impl FnOnce(&mut JNIEnv) -> Result<Option<String>, String>) -> jstring {
    let result = catch_unwind(AssertUnwindSafe(|| run(&mut env))).unwrap_or_else(|_| Err("The skins' code failed.".into()));
    let thrown = match result {
        Ok(None) => return std::ptr::null_mut(),
        Ok(Some(s)) => match env.new_string(s) {
            Ok(s) => return s.into_raw(),
            Err(e) => e.to_string(),
        },
        Err(e) => e,
    };
    let _ = env.throw_new("java/io/IOException", thrown);
    std::ptr::null_mut()
}

/// `static native String start(String pathsJson, Listener listener)`: null. Once a process; again it does nothing.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_SkinsNative_start(env: JNIEnv, _: JClass, paths: JString, listener: JObject) -> jstring {
    answer(env, |env| {
        if BACKEND.get().is_some() {
            return Ok(None);
        }
        let paths: Paths = serde_json::from_str(&text(env, &paths)?).map_err(|e| e.to_string())?;
        let object = env.new_global_ref(listener).map_err(|e| e.to_string())?;
        let listener = Arc::new(Listener { vm: env.get_java_vm().map_err(|e| e.to_string())?, object });
        set_sink(listener.clone());
        let _ = BACKEND.set(Backend::new(paths, listener.clone(), listener)?);
        Ok(None)
    })
}

/// `static native String invoke(String name, String payloadJson)`: the endpoint's answer as JSON.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_SkinsNative_invoke(env: JNIEnv, _: JClass, name: JString, payload: JString) -> jstring {
    answer(env, |env| {
        let backend = BACKEND.get().ok_or("The skins' code has not started.")?;
        let (name, payload) = (text(env, &name)?, text(env, &payload)?);
        let payload = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
        backend.invoke(&name, payload).map(|v| Some(v.to_string()))
    })
}

/// `static native String playCards(boolean running)`: `<Dolphin's list>\n<EmissaryRecomp's>\n<EmissaryRecomp's list of
/// textures>`, the last two empty for none; null when nothing of the player's is on.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_SkinsNative_playCards(env: JNIEnv, _: JClass, running: jboolean) -> jstring {
    answer(env, |_| {
        let backend = BACKEND.get().ok_or("The skins' code has not started.")?;
        let path = |p: Option<std::path::PathBuf>| p.map(|p| p.display().to_string()).unwrap_or_default();
        Ok(backend.play_cards(running != 0)?.map(|c| format!("{}\n{}\n{}", c.dolphin.display(), path(c.recomp), path(c.textures))))
    })
}
