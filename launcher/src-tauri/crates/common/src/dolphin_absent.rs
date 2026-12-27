//! Fork-only: whether this launcher has no Dolphin to run (docs/mobile-backends.md, section 4). Always on iOS,
//! where an app can't start one; the Tauri Android app says so as it starts, before the settings are read
//! (app/src/mobile/engines.rs). Nobody else sets it, so the desktop and the older Android app's library, which
//! is built from these crates too, have their Dolphin as before.

use std::sync::atomic::{AtomicBool, Ordering};

static ABSENT: AtomicBool = AtomicBool::new(cfg!(target_os = "ios"));

/// EmissaryRecomp plays whatever the settings say, and nothing looks for a Dolphin or its tools.
pub fn dolphin_absent() -> bool {
    ABSENT.load(Ordering::Relaxed)
}

/// To be called before any module is set up.
pub fn set_dolphin_absent() {
    ABSENT.store(true, Ordering::Relaxed);
}
