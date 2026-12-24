//! iOS: the controllers for the launcher's controller mode come from EmissaryRecomp, the game's own
//! input (aurora's PADRead: the GameCube adapter, every pad SDL knows, the player's mappings), read
//! while no game runs (gen/apple's EmissaryGlue.swift over EmissaryBridge_MenuInput*). The page
//! hears them as the desktop's adapter reader sends them (gamecube_adapter.rs): the
//! `ppo-gamecube-adapter` event, with the controller's `kind` and `source: "emissary"` added.

use std::ffi::{c_char, CStr};
use std::sync::Mutex;
use tauri::WebviewWindow;

extern "C" {
    /// EmissaryGlue.swift: reads the controllers while no game runs, `on_change` with each new state.
    fn ppo_ios_menu_input_start(on_change: extern "C" fn(*const c_char));
    fn ppo_ios_menu_input_stop();
}

static WINDOW: Mutex<Option<WebviewWindow>> = Mutex::new(None);

extern "C" fn changed(json: *const c_char) {
    if json.is_null() {
        return;
    }
    // SAFETY: Swift's NUL-terminated string, alive for this call.
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    if let Some(window) = WINDOW.lock().unwrap().as_ref() {
        let _ = window.eval(&format!(
            "window.dispatchEvent(new CustomEvent('ppo-gamecube-adapter', {{ detail: {json} }}));"
        ));
    }
}

/// The page's controller mode (src/main/ipc.ts `setControllerMode`, as gamecube_adapter.rs answers it on the desktop): no
/// adapter of the launcher's own here. The page does not take this file's event since 0.2.65, so nothing starts it yet.
pub fn register(registry: &mut ppo_ipc::Registry, _events: ppo_ipc::Events) {
    registry.handle("setControllerMode", |_mode: serde_json::Value| async move {
        Ok(serde_json::json!({ "gameOpen": false, "adapter": "none", "controllers": 0, "buttons": 0 }))
    });
}

pub fn start(window: WebviewWindow) {
    *WINDOW.lock().unwrap() = Some(window);
    // SAFETY: a plain call into the app's Swift; `changed` lives as long as the program.
    unsafe { ppo_ios_menu_input_start(changed) }
}

pub fn stop() {
    // SAFETY: as in `start`.
    unsafe { ppo_ios_menu_input_stop() }
    *WINDOW.lock().unwrap() = None;
}

/// The page is the app's whole screen on iOS: it has the controllers whenever no game runs.
pub fn set_focused(_focused: bool) {}
