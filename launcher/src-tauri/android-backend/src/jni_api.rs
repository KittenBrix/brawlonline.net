//! net.brawlonline.emissary.BackendNative's native methods. Nothing is decided here (lib.rs).
//!
//! ```java
//! static native void start(String startJson, Listener listener) throws IOException;     // lib.rs Start
//! static native String invoke(String name, String payloadJson) throws IOException;      // null: no such call
//! static native void gameEnded(long run, long code);
//! static native void save();
//! interface Listener {
//!     void onEvent(String channel, String payloadJson);
//!     void onLog(String level, String line);
//!     String ask(String what, String withJson);   // the answer's JSON; throws: its message is the error
//! }
//! ```

use crate::host::Phone;
use crate::Backend;
use jni::objects::{GlobalRef, JClass, JObject, JString, JThrowable, JValue};
use jni::sys::{jlong, jstring};
use jni::{JNIEnv, JavaVM};
use ppo_core::log::{set_sink, Level, Line, Sink};
use serde_json::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, OnceLock};

static BACKEND: OnceLock<Backend> = OnceLock::new();
/// One start at a time: a second one waits, and finds it started.
static STARTING: Mutex<()> = Mutex::new(());

struct Listener {
    vm: JavaVM,
    object: GlobalRef,
}

impl Listener {
    /// `call` with the listener, or the message of what it threw.
    fn with<T>(&self, call: impl FnOnce(&mut JNIEnv, &GlobalRef) -> jni::errors::Result<T>) -> Result<T, String> {
        // (The backend's threads stay attached until they end.)
        let mut env = self.vm.attach_current_thread_as_daemon().map_err(|e| e.to_string())?;
        env.with_local_frame(16, |env| -> jni::errors::Result<Result<T, String>> {
            Ok(call(env, &self.object).map_err(|e| match env.exception_occurred() {
                Ok(thrown) if !thrown.is_null() => {
                    let _ = env.exception_clear();
                    message(env, &thrown).unwrap_or_else(|| e.to_string())
                }
                _ => e.to_string(),
            }))
        })
        .unwrap_or_else(|e| Err(e.to_string()))
    }

    fn call(&self, method: &str, first: &str, second: &str) {
        let _ = self.with(|env, object| {
            let (a, b) = (env.new_string(first)?, env.new_string(second)?);
            env.call_method(object, method, "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::Object(&a), JValue::Object(&b)])?;
            Ok(())
        });
    }
}

/// `thrown.getMessage()`.
fn message(env: &mut JNIEnv, thrown: &JThrowable) -> Option<String> {
    let text = env.call_method(thrown, "getMessage", "()Ljava/lang/String;", &[]).and_then(|v| v.l());
    if text.is_err() {
        let _ = env.exception_clear();
    }
    let text = text.ok().filter(|t| !t.is_null())?;
    env.get_string(&text.into()).ok().map(Into::into)
}

impl Phone for Listener {
    fn event(&self, channel: &str, payload: Value) {
        self.call("onEvent", channel, &payload.to_string());
    }
    fn ask(&self, what: &str, with: Value) -> Result<Value, String> {
        let answer: Option<String> = self.with(|env, object| {
            let (a, b) = (env.new_string(what)?, env.new_string(with.to_string())?);
            let signature = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
            let answer = env.call_method(object, "ask", signature, &[JValue::Object(&a), JValue::Object(&b)])?.l()?;
            Ok(if answer.is_null() { None } else { Some(env.get_string(&answer.into())?.into()) })
        })?;
        answer.map_or(Ok(Value::Null), |a| serde_json::from_str(&a).map_err(|e| e.to_string()))
    }
}

/// The backend's log, in the app's.
struct AppLog(Arc<Listener>);

impl Sink for AppLog {
    fn write(&self, line: &Line) {
        if line.level <= Level::Info {
            self.0.call("onLog", line.level.name(), &format!("({}) {}", line.scope, line.text));
        }
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s).map(Into::into).map_err(|e| e.to_string())
}

/// `run`'s answer as a Java string, or an IOException with its error; a panic is one too.
fn answer(mut env: JNIEnv, run: impl FnOnce(&mut JNIEnv) -> Result<Option<String>, String>) -> jstring {
    let result = catch_unwind(AssertUnwindSafe(|| run(&mut env))).unwrap_or_else(|_| Err("The launcher's code failed.".into()));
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

/// Once a process; again it does nothing. After a failed start it can be tried again.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_BackendNative_start(env: JNIEnv, _: JClass, start: JString, listener: JObject) {
    answer(env, |env| {
        let _one = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        if BACKEND.get().is_some() {
            return Ok(None);
        }
        let start = serde_json::from_str(&text(env, &start)?).map_err(|e| e.to_string())?;
        let object = env.new_global_ref(listener).map_err(|e| e.to_string())?;
        let listener = Arc::new(Listener { vm: env.get_java_vm().map_err(|e| e.to_string())?, object });
        set_sink(Arc::new(AppLog(listener.clone())));
        let _ = BACKEND.set(Backend::new(start, listener)?);
        Ok(None)
    });
}

#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_BackendNative_invoke(env: JNIEnv, _: JClass, name: JString, payload: JString) -> jstring {
    answer(env, |env| {
        let backend = BACKEND.get().ok_or("The launcher's code has not started.")?;
        let (name, payload) = (text(env, &name)?, text(env, &payload)?);
        let payload = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
        backend.invoke(&name, payload).map(|a| a.map(|v| v.to_string())).transpose()
    })
}

#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_BackendNative_gameEnded(env: JNIEnv, _: JClass, run: jlong, code: jlong) {
    answer(env, |_| {
        if let (Some(backend), Ok(run)) = (BACKEND.get(), u64::try_from(run)) {
            backend.game_ended(run, code);
        }
        Ok(None)
    });
}

#[no_mangle]
pub extern "system" fn Java_net_brawlonline_emissary_BackendNative_save(env: JNIEnv, _: JClass) {
    answer(env, |_| {
        BACKEND.get().inspect(|b| b.save());
        Ok(None)
    });
}
