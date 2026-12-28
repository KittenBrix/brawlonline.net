//! iOS: links open in the system's browser (UIApplication `openURL:`, on the main thread, where
//! UIKit wants it), and what is in the app's Documents in the Files app (files_app.rs); the rest of
//! the app's files no app shows, and there is no trash, so those are answered as failed.

use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSDictionary, NSString, NSURL};
use ppo_core::Scope;
use std::path::Path;

const LOG: Scope = Scope::new("ios/shell");

/// A folder opens in the Files app; a file has no app here that opens it.
pub fn open_path(path: &str) -> Option<String> {
    if Path::new(path).is_dir() && show_in_files(path) {
        return Some(String::new());
    }
    LOG.info(format!("no app opens the path {path}"));
    Some("Failed to open path".to_string())
}

pub fn open_external(url: &str) -> Result<(), String> {
    let spec = tauri::Url::parse(url).map(|u| u.to_string()).unwrap_or_default();
    if spec.is_empty() {
        return Err("Invalid URL".to_string());
    }
    open_url(spec)
}

fn open_url(spec: String) -> Result<(), String> {
    let Some((app, _)) = crate::window::app() else { return Err("Failed to open URL".to_string()) };
    app.run_on_main_thread(move || {
        let Some(ns_url) = NSURL::URLWithString(&NSString::from_str(&spec)) else { return };
        let Some(class) = AnyClass::get(c"UIApplication") else { return };
        unsafe {
            let shared: *mut AnyObject = msg_send![class, sharedApplication];
            if shared.is_null() {
                return;
            }
            let options = NSDictionary::<NSString, AnyObject>::new();
            let none: *const AnyObject = std::ptr::null();
            let _: () = msg_send![shared, openURL: &*ns_url, options: &*options, completionHandler: none];
        }
    })
    .map_err(|err| err.to_string())
}

pub fn trash_item(_path: &str) -> Result<(), String> {
    Err("There is no trash on iOS".to_string())
}

pub fn show_item_in_folder(path: &str) {
    if !show_in_files(path) {
        LOG.info(format!("the Files app can't show {path}"));
    }
}

/// Opens the Files app at a folder, or at the folder a file is in. false: it is not there, or not where Files looks.
fn show_in_files(path: &str) -> bool {
    let path = Path::new(path);
    let Some(home) = std::env::var_os("HOME") else { return false };
    if !path.exists() {
        return false;
    }
    super::files_app::address(path, Path::new(&home), path.is_dir()).is_some_and(|address| open_url(address).is_ok())
}
