//! iOS: the controllers' states for the launcher's controller mode (../menu_input.rs), from
//! gen/apple's EmissaryGlue.swift over EmissaryBridge_MenuInput*.

use std::ffi::{c_char, CStr};
use std::sync::OnceLock;

extern "C" {
    /// EmissaryGlue.swift: reads the controllers while no game runs, `on_change` with each new state.
    fn ppo_ios_menu_input_start(on_change: extern "C" fn(*const c_char));
    fn ppo_ios_menu_input_stop();
}

static ON_CHANGE: OnceLock<fn(&str)> = OnceLock::new();

extern "C" fn changed(json: *const c_char) {
    if json.is_null() {
        return;
    }
    // SAFETY: Swift's NUL-terminated string, alive for this call.
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    if let Some(on_change) = ON_CHANGE.get() {
        on_change(&json);
    }
}

/// Reads the controllers until [`stop`]: `on_change` (the same one every time) with each new state's JSON.
pub fn start(on_change: fn(&str)) {
    let _ = ON_CHANGE.set(on_change);
    // SAFETY: a plain call into the app's Swift; `changed` lives as long as the program.
    unsafe { ppo_ios_menu_input_start(changed) }
}

pub fn stop() {
    // SAFETY: as in `start`.
    unsafe { ppo_ios_menu_input_stop() }
}
