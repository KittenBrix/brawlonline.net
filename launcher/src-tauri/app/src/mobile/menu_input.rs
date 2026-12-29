//! iOS: the controllers for the launcher's controller mode come from EmissaryRecomp, the game's
//! own input (aurora's PADRead: the GameCube adapter, every pad SDL knows, the player's mappings), read
//! while no game runs (ios/menu_input.rs). On Android the web view reads them itself. The page
//! hears them as the desktop's adapter reader sends them (gamecube_adapter.rs): the
//! `ppo-gamecube-adapter` event, with the controller's `kind` and `source: "emissary"` added.

use crate::mobile::menu_input as system;
use std::sync::Mutex;
use tauri::WebviewWindow;

static WINDOW: Mutex<Option<WebviewWindow>> = Mutex::new(None);

fn changed(json: &str) {
    if let Some(window) = WINDOW.lock().unwrap().as_ref() {
        let _ = window.eval(&format!(
            "window.dispatchEvent(new CustomEvent('ppo-gamecube-adapter', {{ detail: {json} }}));"
        ));
    }
}

/// The page's controller mode (src/main/ipc.ts `setControllerMode`, as gamecube_adapter.rs answers it on the desktop): no
/// adapter of the launcher's own here. The page does not take this file's event since 0.2.65, so nothing starts it yet.
pub fn register(registry: &mut ppo_ipc::Registry, _events: ppo_ipc::Events) {
    // Settings > Game client: this is the one fork-only place main.rs gives the registry to (no upstream line for it).
    crate::mobile::engine_ipc::register(registry);
    #[cfg(target_os = "android")]
    crate::mobile::register_app_update(registry);
    #[cfg(target_os = "android")]
    crate::mobile::register_old_app_import(registry);
    #[cfg(target_os = "android")]
    crate::mobile::register_phone(registry);
    registry.handle("setControllerMode", |_mode: serde_json::Value| async move {
        Ok(serde_json::json!({ "gameOpen": false, "adapter": "none", "controllers": 0, "buttons": 0 }))
    });
}

pub fn start(window: WebviewWindow) {
    *WINDOW.lock().unwrap() = Some(window);
    system::start(changed);
}

pub fn stop() {
    system::stop();
    *WINDOW.lock().unwrap() = None;
}

/// The page is the app's whole screen: it has the controllers whenever no game runs.
pub fn set_focused(_focused: bool) {}
