//! iOS: links open in the system's browser (UIApplication `openURL:`, on the main thread, where
//! UIKit wants it); a phone has no file manager or trash, so those are answered as failed.

use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSDictionary, NSString, NSURL};
use ppo_core::Scope;

const LOG: Scope = Scope::new("ios/shell");

pub fn open_path(path: &str) -> Option<String> {
    LOG.info(format!("no app opens the path {path}"));
    Some("Failed to open path".to_string())
}

pub fn open_external(url: &str) -> Result<(), String> {
    let spec = tauri::Url::parse(url).map(|u| u.to_string()).unwrap_or_default();
    if spec.is_empty() {
        return Err("Invalid URL".to_string());
    }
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
    LOG.info(format!("no file manager to show {path}"));
}
