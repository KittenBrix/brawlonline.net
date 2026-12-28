//! Fork-only: whether this launcher has no Dolphin to run (docs/mobile-backends.md, section 4). Always on iOS,
//! where an app can't start one; the Tauri Android app says so as it starts, before the settings are read
//! (app/src/mobile/engines.rs). Nobody else sets it, so the desktop and the older Android app's library, which
//! is built from these crates too, have their Dolphin as before.

use serde_json::Value;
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

/// What the player is told when the game client did not start and there is no Dolphin to play instead. `fallback`: why, as
/// ppo-emissary's `EmissaryFallback` is written; None when there was no SD card to play from.
pub fn could_not_start(fallback: Option<&Value>) -> String {
    let text = |key: &str| fallback.and_then(|f| f[key].as_str()).unwrap_or_default();
    let why = match (text("reason"), text("status")) {
        _ if fallback.is_none() => "Project+'s SD card is missing. Restart the app to download it again.",
        ("noOnline", _) => "this version of the game client can't play online with this app. Choose another one in Settings > Game client.",
        ("noMods", _) => "this version of the game client can't play mods of Project+. Choose another one in Settings > Game client.",
        ("updateFailed", _) => return format!("The game could not start: the game client's update failed. {}", text("message")).trim_end().to_owned(),
        (_, "needsDisc") => "it needs your Brawl disc image. Choose it in Settings > Game.",
        (_, "needsFiles") => "the game client can't read your Brawl disc image. Choose the image again in Settings > Game.",
        (_, "notInstalled") => "no game client is installed. Get one in Settings > Game client.",
        (_, "needsNewerCpu" | "unavailable") => "the game client doesn't run on this device. Choose another one in Settings > Game client.",
        (_, "downloading" | "preparingFiles") => "the game client is still being set up. Try again in a moment.",
        (_, "running") => "a game is already running. Close it first.",
        _ => "the game client isn't ready. Check it in Settings > Game client.",
    };
    format!("The game could not start: {why}")
}

#[cfg(test)]
mod tests {
    use super::could_not_start;
    use serde_json::json;

    #[test]
    fn a_failed_start_is_told_in_words() {
        for (fallback, words) in [
            (json!({ "reason": "noOnline" }), "can't play online"),
            (json!({ "reason": "noMods" }), "can't play mods"),
            (json!({ "reason": "updateFailed", "message": "No connection." }), "update failed. No connection."),
            (json!({ "reason": "status", "status": "needsDisc" }), "needs your Brawl disc image"),
            (json!({ "reason": "status", "status": "notInstalled" }), "no game client is installed"),
            (json!({ "reason": "status", "status": "one of later" }), "isn't ready"),
            (json!({ "reason": "one of later" }), "isn't ready"),
        ] {
            let text = could_not_start(Some(&fallback));
            assert!(text.starts_with("The game could not start: ") && text.contains(words) && text.ends_with('.'), "{text}");
            assert!(!text.contains(['{', '"']), "{text}");
        }
        assert!(could_not_start(None).contains("SD card"));
    }
}
