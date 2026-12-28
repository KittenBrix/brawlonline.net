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

static PROGRAMS_ABSENT: AtomicBool = AtomicBool::new(cfg!(target_os = "ios"));

/// No program of Dolphin's can be run: neither DolphinTool nor a Dolphin without a window. Also of the Tauri Android app
/// that has a Dolphin, which is screens of the app's own.
pub fn dolphin_programs_absent() -> bool {
    dolphin_absent() || PROGRAMS_ABSENT.load(Ordering::Relaxed)
}

/// To be called before any module is set up.
pub fn set_dolphin_programs_absent() {
    PROGRAMS_ABSENT.store(true, Ordering::Relaxed);
}

static TOOL_THERE: AtomicBool = AtomicBool::new(false);

/// Nothing can read files out of a disc image: DolphinTool can't be run. The Tauri Android app that has a Dolphin has
/// this one program of it (gen/android, scripts/gradle-dolphin.sh).
pub fn dolphin_tool_absent() -> bool {
    dolphin_programs_absent() && !TOOL_THERE.load(Ordering::Relaxed)
}

/// To be called before any module is set up.
pub fn set_dolphin_tool_there() {
    TOOL_THERE.store(true, Ordering::Relaxed);
}
