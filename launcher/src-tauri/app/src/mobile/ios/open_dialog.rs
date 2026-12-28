//! iOS: the system's document picker (gen/apple's FilePicker.swift). A chosen file is copied into
//! the app's Documents/Imported and that copy is the path; a folder is used where it is.

use crate::dialog::{OpenDialogOptions, OpenDialogReturn};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::mpsc::Sender;

extern "C" {
    fn ppo_ios_pick(
        extensions: *const c_char,
        folders: bool,
        multiple: bool,
        context: *mut c_void,
        done: extern "C" fn(*mut c_void, *const c_char),
    );
}

extern "C" fn picked(context: *mut c_void, paths: *const c_char) {
    // SAFETY: the Box ppo_ios_pick was given, answered once.
    let tx = unsafe { Box::from_raw(context.cast::<Sender<Vec<String>>>()) };
    let paths = if paths.is_null() {
        Vec::new()
    } else {
        // SAFETY: a NUL-terminated text, valid during the call.
        unsafe { CStr::from_ptr(paths) }.to_string_lossy().lines().map(str::to_owned).collect()
    };
    let _ = tx.send(paths);
}

/// On the dialog's own thread: waits for the player's answer.
pub fn show(options: &OpenDialogOptions) -> OpenDialogReturn {
    let has = |property: &str| options.properties.iter().any(|p| p == property);
    let endings: Vec<String> = options.filters.iter().flat_map(|f| f.extensions.iter().cloned()).collect();
    let endings = CString::new(endings.join("\n")).unwrap_or_default();
    let (tx, rx) = std::sync::mpsc::channel::<Vec<String>>();
    let context = Box::into_raw(Box::new(tx)).cast::<c_void>();
    // SAFETY: the texts live through the call; `picked` takes the context back once.
    unsafe { ppo_ios_pick(endings.as_ptr(), has("openDirectory"), has("multiSelections"), context, picked) };
    OpenDialogReturn::chosen(rx.recv().unwrap_or_default())
}
