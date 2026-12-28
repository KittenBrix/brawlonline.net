//! Android: the system's document picker (FilePicker.kt). What is chosen, a file or a folder, is copied into the app's
//! files/Imported and that copy is the path: Android gives no path to another app's file. (iOS copies a file too, and
//! uses a folder where it is.) A copy takes the space of what was chosen; one of the same name makes way for it.

use super::java::{text, with_file_picker};
use super::message_box::tell;
use super::picked::{documents, file_name, has_ending, list_of, Document};
use crate::dialog::{OpenDialogOptions, OpenDialogReturn};
use jni::objects::JValue;
use jni::{jni_sig, jni_str};

/// On the dialog's own thread: waits for the player's answer, and for the copy.
pub fn show(options: &OpenDialogOptions) -> OpenDialogReturn {
    let has = |property: &str| options.properties.iter().any(|p| p == property);
    let folders = has("openDirectory");
    let chosen = pick(folders, has("multiSelections"));
    if !folders {
        // Before gigabytes are copied: the picker shows every file, whatever the filters are.
        let endings: Vec<String> = options.filters.iter().flat_map(|f| f.extensions.iter().cloned()).collect();
        if let Some(wrong) = chosen.iter().find(|document| !has_ending(&document.name, &endings)) {
            tell(&format!("{} can't be used here", wrong.name), &format!("Choose a file that ends in {}.", list_of(&endings)));
            return OpenDialogReturn::chosen(Vec::new());
        }
    }
    let mut paths = Vec::new();
    for document in &chosen {
        match bring_in(document, folders) {
            Ok(Some(path)) => paths.push(path),
            // Stopped by the player: the dialog is cancelled.
            Ok(None) => return OpenDialogReturn::chosen(Vec::new()),
            Err(why) => tell(&format!("{} could not be copied", document.name), &why),
        }
    }
    OpenDialogReturn::chosen(paths)
}

/// The picker alone: what was chosen stays where it is.
pub(super) fn pick(folders: bool, multiple: bool) -> Vec<Document> {
    let answer = with_file_picker(|env, class| {
        let signature = jni_sig!((boolean, boolean) -> java.lang.String);
        let answer = env.call_static_method(class, jni_str!("pick"), signature, &[JValue::from(folders), JValue::from(multiple)])?.l()?;
        text(env, answer)
    });
    documents(&answer.flatten().unwrap_or_default())
}

/// The copy's path. None: the player stopped it.
fn bring_in(document: &Document, folder: bool) -> Result<Option<String>, String> {
    let path = super::files().join("Imported").join(file_name(&document.name)).to_string_lossy().into_owned();
    let refused = with_file_picker(|env, class| {
        let [uri, name, target] = [env.new_string(&document.uri)?, env.new_string(&document.name)?, env.new_string(&path)?];
        let args = [JValue::from(&uri), JValue::from(&name), JValue::from(folder), JValue::from(&target)];
        let signature = jni_sig!((java.lang.String, java.lang.String, boolean, java.lang.String) -> java.lang.String);
        let refused = env.call_static_method(class, jni_str!("bringIn"), signature, &args)?.l()?;
        text(env, refused)
    });
    match refused {
        Some(None) => Ok(Some(path)),
        Some(Some(why)) if why.is_empty() => Ok(None),
        Some(Some(why)) => Err(why),
        None => Err("The copy failed.".to_owned()),
    }
}
