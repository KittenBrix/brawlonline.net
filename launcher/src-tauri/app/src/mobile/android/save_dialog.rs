//! Android: the save dialog (host/save_dialog.rs), the system's picker for a new document (FilePicker.kt). A document has
//! no path to write to, so the answer is a file of the app's cache, and its writer's `showItemInFolder`, which every
//! caller ends with (ppo-main's logs), puts it into the document ([`finish`], from shell.rs).

use super::java::{text, with_file_picker};
use super::message_box::tell;
use super::picked::{documents, file_name};
use jni::objects::JValue;
use jni::{jni_sig, jni_str};
use ppo_main::setup::SaveDialogOptions;
use std::path::Path;
use std::sync::Mutex;

/// The file being written and its document's address: the last one asked for.
static SAVING: Mutex<Option<(String, String)>> = Mutex::new(None);

/// On the dialog's own thread.
pub fn show(options: &SaveDialogOptions, _title: Option<&str>, _owner: isize) -> Option<String> {
    let name = Path::new(&options.default_path).file_name().unwrap_or_default().to_string_lossy();
    let answer = with_file_picker(|env, class| {
        let name = env.new_string(&name)?;
        let signature = jni_sig!((java.lang.String) -> java.lang.String);
        let answer = env.call_static_method(class, jni_str!("create"), signature, &[JValue::from(&name)])?.l()?;
        text(env, answer)
    });
    let document = documents(&answer.flatten()?).pop()?;
    let folder = std::env::temp_dir().join("saving");
    if let Err(err) = std::fs::create_dir_all(&folder) {
        tell("The file could not be saved", &err.to_string());
        return None;
    }
    let path = folder.join(file_name(&document.name)).to_string_lossy().into_owned();
    *SAVING.lock().unwrap() = Some((path.clone(), document.uri));
    Some(path)
}

/// `path` is written: into its document, and gone from the cache. false: it is no file of the save dialog's.
pub fn finish(path: &str) -> bool {
    let Some((_, uri)) = SAVING.lock().unwrap().take_if(|(saving, _)| saving == path) else { return false };
    let failed = with_file_picker(|env, class| {
        let [path, uri] = [env.new_string(path)?, env.new_string(&uri)?];
        let signature = jni_sig!((java.lang.String, java.lang.String) -> java.lang.String);
        let failed = env.call_static_method(class, jni_str!("export"), signature, &[JValue::from(&path), JValue::from(&uri)])?.l()?;
        text(env, failed)
    });
    if let Some(why) = failed.unwrap_or(Some("The copy failed.".to_owned())) {
        tell("The file could not be saved", &why);
    }
    let _ = std::fs::remove_file(path);
    true
}
