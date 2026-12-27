//! Android: nothing to read here for the launcher's controller mode (../menu_input.rs). The web view has every controller
//! itself (its Gamepad API), and MainActivity.kt sees that it hears of them.

pub fn start(_on_change: fn(&str)) {}

pub fn stop() {}
