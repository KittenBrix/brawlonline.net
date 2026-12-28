//! Android: the web view's size and the window's insets, for the page's fit (../viewport.rs). MainActivity.kt reads the
//! insets (the system bars and the camera cut-out) from the window's WindowInsets and tells them here as they change.

use crate::mobile::viewport::Insets;
use jni::objects::JClass;
use jni::EnvUnowned;
use ppo_core::Scope;
use std::sync::Mutex;
use tauri::WebviewWindow;

const LOG: Scope = Scope::new("android/screen");

/// The window's insets in the page's points (CSS pixels at the system's density), as MainActivity.kt last told them.
static INSETS: Mutex<Insets> = Mutex::new(Insets { top: 0.0, left: 0.0, bottom: 0.0, right: 0.0 });

/// `Native.insets(top, left, bottom, right)`: a change of the window's insets (a turn, the bars shown or hidden).
/// The page fits again, which the first call from the window (its first fit) also does.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_Native_insets<'l>(_: EnvUnowned<'l>, _: JClass<'l>, top: f64, left: f64, bottom: f64, right: f64) {
    let now = Insets { top, left, bottom, right };
    let changed = {
        let mut insets = INSETS.lock().unwrap();
        let changed = (insets.top, insets.left, insets.bottom, insets.right) != (top, left, bottom, right);
        *insets = now;
        changed
    };
    if changed {
        crate::window::apply_zoom();
    }
}

/// Hands `then` the screen's width and height in the web view's points. The page is asked: tao's scale factor
/// is always 1 on Android, and the page's `screen` does not change with its viewport, as `innerWidth` does.
pub fn measure(window: &WebviewWindow, then: impl FnOnce(f64, f64, Insets) + Send + 'static) {
    let then = std::sync::Mutex::new(Some(then));
    let asked = window.eval_with_callback("[screen.width, screen.height]", move |answer| {
        let Some(then) = then.lock().unwrap().take() else { return };
        match serde_json::from_str::<[f64; 2]>(&answer) {
            Ok([width, height]) => then(width, height, *INSETS.lock().unwrap()),
            Err(err) => LOG.warn(format!("The page did not tell the screen's size ({answer}): {err}")),
        }
    });
    if let Err(err) = asked {
        LOG.warn(format!("The page could not be asked for the screen's size: {err}"));
    }
}
