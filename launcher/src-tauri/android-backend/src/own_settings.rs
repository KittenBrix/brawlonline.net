//! This repository's own settings (`matchMobile`), which the desktop's code does not know: it takes a setting it has no
//! name for as one beside "settings", where no page looks. Here they get their place under "settings", the pages are told
//! the name they know, and a running game hears of a change.

use ppo_settings::ipc::SETTING_CHANGED_EVENT;
use ppo_settings::types::{ROOT_KEYS, SETTINGS_KEYS};
use serde_json::{json, Value};
use std::path::Path;

const UNDER: &str = "settings.";

fn ours(key: &str) -> bool {
    !key.contains('.') && !SETTINGS_KEYS.contains(&key) && !ROOT_KEYS.contains(&key)
}

fn updates(payload: &mut Value) -> impl Iterator<Item = &mut Value> {
    payload.get_mut("updates").and_then(Value::as_array_mut).into_iter().flatten()
}

/// `updateSettings`' payload with our settings where they belong.
pub fn placed(mut payload: Value) -> Value {
    for update in updates(&mut payload) {
        if let Some(key) = update["key"].as_str().filter(|key| ours(key)) {
            update["key"] = json!(format!("{UNDER}{key}"));
        }
    }
    payload
}

/// An event for the pages, with [`placed`]'s names as they were.
pub fn told(channel: &str, mut payload: Value) -> Value {
    if channel == SETTING_CHANGED_EVENT {
        for update in updates(&mut payload) {
            if let Some(key) = update["key"].as_str().and_then(|key| key.strip_prefix(UNDER)).filter(|key| ours(key)) {
                update["key"] = json!(key);
            }
        }
    }
    payload
}

/// "Match with mobile players" changed in `payload`: the file a running game takes it from for its next search (core's
/// Rooms.cpp PollMatchmakingSettings). A game that starts later has it from phone_play.rs.
pub fn tell_game(payload: &Value, online: &Path) -> std::io::Result<()> {
    let changed = payload["updates"].as_array().into_iter().flatten().rfind(|update| update["key"] == "matchMobile");
    let Some(on) = changed.and_then(|update| update["value"].as_bool()) else { return Ok(()) };
    std::fs::create_dir_all(online)?;
    let (file, partial) = (online.join("matchmaking-settings.json"), online.join("matchmaking-settings.json.partial"));
    std::fs::write(&partial, json!({ "version": 1, "matchMobile": on }).to_string())?;
    std::fs::rename(partial, file)
}
