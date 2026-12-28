//! Android, debug builds only: what is tried by hand. A message box as the crates ask for one (host/try_services.rs does not run in a
//! packaged build, which this always is). The answer goes to main.log:
//!
//!   adb shell am start -n net.brawlonline.tauri/.MainActivity --es tryBox Yes,Cancel --ei cancel 1
//!
//! And the app's update from a list of releases on a computer (`adb reverse tcp:8765 tcp:8765`), whose files have
//! addresses there too:
//!
//!   adb shell am start -n net.brawlonline.tauri/.MainActivity --es tryUpdate http://127.0.0.1:8765/releases.json

use crate::host::message_box::{show_message_box, MessageBox};
use jni::objects::{JClass, JString};
use jni::{errors::ThrowRuntimeExAndDefault, EnvUnowned};
use ppo_core::Scope;

const LOG: Scope = Scope::new("android/try");
const HERE: &str = "http://127.0.0.1:";

/// `TryBox.show(buttons, cancel)`.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_TryBox_show<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, buttons: JString<'l>, cancel: i32) {
    let buttons = env.with_env(|env| buttons.try_to_string(env)).resolve::<ThrowRuntimeExAndDefault>();
    let options = MessageBox {
        kind: "question".into(),
        buttons: buttons.split(',').filter(|label| !label.is_empty()).map(str::to_owned).collect(),
        default_id: 0,
        cancel_id: cancel.unsigned_abs(),
        title: None,
        message: "This folder already has game files.".into(),
        detail: "Use them? The game files in the old folder are deleted.".into(),
    };
    tauri::async_runtime::spawn(async move {
        let answer = show_message_box(options, "Brawl Online".into(), None).await;
        LOG.warn(format!("try box {buttons:?}: {answer}"));
    });
}

/// `TryBox.update(list)`.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_TryBox_update<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, list: JString<'l>) {
    let list = env.with_env(|env| list.try_to_string(env)).resolve::<ThrowRuntimeExAndDefault>();
    // (Any app can send the intent: a computer's list only, never one of the network's.)
    let Some(rest) = list.strip_prefix(HERE) else { return LOG.error(format!("{list} does not start with {HERE}")) };
    LOG.warn(format!("try update: {rest}"));
    std::thread::spawn(move || super::app_update::check(&list, HERE));
}
