//! Android: what the page and the logs ask of the phone itself (Phone.kt). Registered with the controller channels
//! (menu_input.rs), so no upstream file names it.
//!
//! * `engines:notify` `{ channel, title, body, tag }`: a notification, unless one of the app's screens is in front.
//! * `engines:notifyPermission`: Android's question whether the app may notify, once.
//! * `engines:keepOnline` `{ on }`: the bell menu's switch.
//! * `engines:onWifi` -> `{ wifi }`: a download may start by itself.

use super::java::{text, with_phone};
use jni::objects::JValue;
use jni::strings::JNIStr;
use jni::{jni_sig, jni_str};
use ppo_core::Scope;
use ppo_ipc::{IpcError, IpcResult, Registry};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const LOG: Scope = Scope::new("android/phone");

/// Where "Download logs" takes every file from (ppo-main's setup.rs `log_files`).
static LOGS: OnceLock<PathBuf> = OnceLock::new();

#[derive(Deserialize)]
struct Alert {
    channel: String,
    title: String,
    body: String,
    tag: String,
}

#[derive(Deserialize)]
struct Switch {
    on: bool,
}

pub fn register(registry: &mut Registry) {
    registry.handle("engines:notify", |alert: Alert| async move { blocking(move || notify(&alert)).await });
    registry.handle("engines:notifyPermission", |_: Value| async move { blocking(|| plain(jni_str!("askNotifications"))).await });
    registry.handle("engines:keepOnline", |switch: Switch| async move {
        blocking(move || {
            with_phone(|env, class| env.call_static_method(class, jni_str!("keepOnline"), jni_sig!((boolean) -> void), &[JValue::from(switch.on)])?.v());
            json!({})
        })
        .await
    });
    registry.handle("engines:onWifi", |_: Value| async move {
        blocking(|| {
            let wifi = with_phone(|env, class| env.call_static_method(class, jni_str!("onWifi"), jni_sig!(() -> boolean), &[])?.z());
            json!({ "wifi": wifi.unwrap_or(false) })
        })
        .await
    });
}

/// Android's own services answer these calls, which may take a moment.
async fn blocking(work: impl FnOnce() -> Value + Send + 'static) -> IpcResult<Value> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|err| IpcError::new(err.to_string()))
}

fn plain(name: &'static JNIStr) -> Value {
    with_phone(|env, class| env.call_static_method(class, name, jni_sig!(() -> void), &[])?.v());
    json!({})
}

fn notify(alert: &Alert) -> Value {
    with_phone(|env, class| {
        let [channel, title] = [env.new_string(&alert.channel)?, env.new_string(&alert.title)?];
        let [body, tag] = [env.new_string(&alert.body)?, env.new_string(&alert.tag)?];
        let args = [JValue::from(&channel), JValue::from(&title), JValue::from(&body), JValue::from(&tag)];
        let signature = jni_sig!((java.lang.String, java.lang.String, java.lang.String, java.lang.String) -> void);
        env.call_static_method(class, jni_str!("notify"), signature, &args)?.v()
    });
    json!({})
}

/// At the start: how the last runs ended.
pub fn start(user_data: &str) {
    let _ = LOGS.set(Path::new(user_data).join("logs"));
    let _ = std::thread::Builder::new().name("android-exits".into()).spawn(save_exits);
}

/// After a game, which may have crashed: Android's record of it is there a moment later.
pub fn save_exits_soon() {
    std::thread::sleep(std::time::Duration::from_secs(2));
    save_exits();
}

/// Android's records of the app's ended processes, beside main.log.
fn save_exits() {
    let Some(logs) = LOGS.get() else { return };
    let exits = with_phone(|env, class| {
        let exits = env.call_static_method(class, jni_str!("exits"), jni_sig!(() -> java.lang.String), &[])?.l()?;
        text(env, exits)
    });
    let Some(exits) = exits.flatten() else { return };
    if let Err(err) = std::fs::create_dir_all(logs).and_then(|()| std::fs::write(logs.join("android-exits.txt"), exits)) {
        LOG.warn(format!("Android's records are not in the logs: {err}"));
    }
}
