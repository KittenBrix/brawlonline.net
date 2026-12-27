//! Android: links open in the system's browser (Links.kt). A phone's file manager can't show the app's own files, so
//! "show in folder" offers the file to other apps instead, in the system's share sheet; there is no trash.

use super::java::with_links;
use super::picked::is_shared;
use jni::objects::JValue;
use jni::strings::JNIStr;
use jni::{jni_sig, jni_str};
use ppo_core::Scope;

const LOG: Scope = Scope::new("android/shell");

pub fn open_path(path: &str) -> Option<String> {
    LOG.info(format!("no app opens the path {path}"));
    Some("Failed to open path".to_string())
}

pub fn open_external(url: &str) -> Result<(), String> {
    let Ok(url) = tauri::Url::parse(url) else { return Err("Invalid URL".to_string()) };
    // (A file of this phone's, the app's own among them, is no link.)
    let is_file = ["file", "content"].contains(&url.scheme());
    if !is_file && hand_over(jni_str!("open"), url.as_str()) {
        Ok(())
    } else {
        Err("Failed to open URL".to_string())
    }
}

pub fn trash_item(_path: &str) -> Result<(), String> {
    Err("There is no trash on Android".to_string())
}

pub fn show_item_in_folder(path: &str) {
    if super::save_dialog::finish(path) {
        return;
    }
    if !is_shared(path) || !std::path::Path::new(path).is_file() || !hand_over(jni_str!("share"), path) {
        LOG.info(format!("no file manager to show {path}"));
    }
}

/// `open` or `share`. false: no app takes it.
fn hand_over(name: &'static JNIStr, what: &str) -> bool {
    with_links(|env, class| {
        let what = env.new_string(what)?;
        env.call_static_method(class, name, jni_sig!((java.lang.String) -> boolean), &[JValue::from(&what)])?.z()
    })
    .unwrap_or(false)
}
