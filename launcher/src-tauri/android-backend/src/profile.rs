//! The first start with this backend, on a phone that has the old one's files (docs/design/android-backend.md, Folders).
//!
//! The login (`sessions.json`), the skins, stages and music are in the same folder in the same format: nothing to do. The
//! settings are the same JSON under another name. They are copied once; the old file is only read, so the old backend
//! still finds everything as it left it.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Where the app keeps things.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Folders {
    /// `files/launcher`: the desktop's userData.
    pub launcher: PathBuf,
    /// The app's data folder (GameActivity.dataDir), with the game's `User` folder in it.
    pub data: PathBuf,
    pub cache: PathBuf,
    /// `files/launcher-settings.json`: the old backend's settings, only what the player changed.
    pub old_settings: PathBuf,
    pub replays: PathBuf,
    /// The extracted disc, "" for none yet.
    #[serde(default)]
    pub disc: String,
}

/// What a phone's settings are where the desktop's differ (src/android/default_settings.ts).
pub fn phone_defaults(folders: &Folders) -> Map<String, Value> {
    let disc = Some(&folders.disc).filter(|d| !d.is_empty());
    let Value::Object(defaults) = json!({
        "isoPath": disc,
        "rootSlpPath": folders.replays,
        // The desktop's game folder, whose `User` is then the phone's.
        "gameFilesFolder": folders.data,
        "brawlbackCrossplay": false,
        "hideBrawlbackOnHome": true,
        "matchMobile": true,
        "modCardStorage": "inPlace",
        "backgroundAudio": false,
        "clipOnLrz": false,
        // The app moves each video from here to the phone's Movies (host.rs).
        "clipsFolder": folders.launcher.join("videos"),
        "disableHighlightDetection": true,
        "autoUpdateLauncher": false,
        "interfaceZoom": 200,
        "discordActivity": false,
        "discordShowPlayers": false,
    }) else {
        unreachable!()
    };
    defaults
}

/// The settings file of this backend from the old one's: the player's changes over the phone's defaults.
fn settings(old: Value, folders: &Folders) -> Value {
    let mut all = match old {
        Value::Object(old) => old,
        _ => Map::new(),
    };
    let mut settings = phone_defaults(folders);
    if let Some(Value::Object(changed)) = all.remove("settings") {
        settings.extend(changed);
    }
    // (Never the player's: the old backend had no such choice, and the phone's files are there.)
    settings.insert("gameFilesFolder".into(), json!(folders.data));
    all.insert("settings".into(), Value::Object(settings));
    Value::Object(all)
}

/// Before the backend starts. Does nothing once its settings file is there. An old settings file that can't be read
/// stops the start: a player's settings are never replaced by the defaults without a word.
pub fn first_start(folders: &Folders) -> Result<(), String> {
    let at = |path: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = folders.launcher.join(ppo_settings::settings_file::FILE_NAME);
    std::fs::create_dir_all(&folders.launcher).map_err(|e| at(&folders.launcher, &e))?;
    if file.try_exists().map_err(|e| at(&file, &e))? {
        return Ok(());
    }
    let old = match std::fs::read(&folders.old_settings) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| at(&folders.old_settings, &e))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null,
        Err(e) => return Err(at(&folders.old_settings, &e)),
    };
    let text = serde_json::to_vec_pretty(&settings(old, folders)).map_err(|e| e.to_string())?;
    // Whole or not at all: a half-written file would be taken for the player's.
    let partial = file.with_extension("partial");
    std::fs::write(&partial, text).map_err(|e| at(&partial, &e))?;
    std::fs::rename(&partial, &file).map_err(|e| at(&file, &e))
}
