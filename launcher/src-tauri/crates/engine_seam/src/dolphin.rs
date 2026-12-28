//! Dolphin as a client of the app's own (Android): it is in the APK, and its screens run in a process of theirs. The
//! desktop starts it as a program with arguments; here [`stand_in`] is what upstream's launcher finds as that program,
//! and [`DolphinStart`] says the same start in the names of the app's Dolphin (gen/android, DolphinEngineActivity.kt).
//!
//! Nothing a start says is dropped: a setting goes along as it is, and an argument that the app's Dolphin has nothing
//! for is an error the player is shown, not a game that plays without it.

// As in engines.rs.
#![allow(clippy::disallowed_methods)]

use ppo_common::input_delay::{INPUT_DELAY_NORMAL, INPUT_DELAY_SMOOTH};
use ppo_dolphin_base::config::ini_file::IniFile;
use ppo_dolphin_base::dolphin_tool::dolphin_tool_next_to;
use ppo_engines::{EngineManifest, Launch, Version, MANIFEST_FILE};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// The kind of host its manifest names (`host`, `hostAbi`).
pub const DOLPHIN_HOST: (&str, u32) = ("android-dolphin", 1);

/// The empty file that upstream's launcher takes for Dolphin's program. Never run.
const PROGRAM: &str = "no-dolphin-program";

const CARD: &str = "Dolphin.General.WiiSDCardPath";
const CARD_LIST: &str = "Dolphin.Core.WiiSDCardList";
const DISC: &str = "Dolphin.Core.DefaultISO";
const INPUT_DELAY: &str = "Dolphin.Online.InputDelay";

/// The Dolphin for upstream's launcher to find, in `dir`: the program (PPO_DOLPHIN_PATH), beside it the "bundled
/// Dolphin"'s own manifest (PPO_BUNDLED_DOLPHIN is `dir`) and the one that makes the dispatcher answer for it.
pub fn stand_in(dir: &Path, version: &Version) -> io::Result<PathBuf> {
    let program = dir.join(PROGRAM);
    let bundled = serde_json::json!({ "version": version.to_string(), "executable": PROGRAM, "entries": [PROGRAM], "files": 1, "size": 0 });
    let manifest = EngineManifest {
        backend: "dolphin".into(),
        version: version.clone(),
        core: version.clone(),
        host: DOLPHIN_HOST.0.into(),
        host_abi: DOLPHIN_HOST.1,
        library: String::new(),
        // (Else a start would be told to be offline: EngineManifest::no_online.)
        features: [("core".into(), true)].into(),
        sha256: BTreeMap::new(),
    };
    std::fs::create_dir_all(dir)?;
    std::fs::write(&program, "")?;
    std::fs::write(dir.join("dolphin.json"), bundled.to_string())?;
    std::fs::write(dir.join(MANIFEST_FILE), manifest.to_json())?;
    // (The dispatcher keeps a start's files in the UserData beside it. Dolphin's own are in its User folder.)
    std::fs::write(dir.join("portable.txt"), "")?;
    Ok(program)
}

/// DolphinTool, where upstream's launcher looks for it: beside [`stand_in`]'s program. It is a link to `tool`, which
/// Android unpacks from the APK into a folder that is another one after each install, and which is the only kind of
/// folder an app can run a program from. false: this app has none.
pub fn link_tool(dir: &Path, tool: &Path) -> io::Result<bool> {
    let link = PathBuf::from(dolphin_tool_next_to(&dir.join(PROGRAM).to_string_lossy()));
    match std::fs::remove_file(&link) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    if !tool.is_file() {
        return Ok(false);
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(tool, &link)?;
    #[cfg(not(unix))]
    std::fs::copy(tool, &link)?;
    Ok(true)
}

/// Which of Dolphin's screens opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Screen {
    /// Project+ or a mod of it, from its card.
    Card,
    /// A disc image on its own.
    Disc,
    /// The controllers' settings.
    Controllers,
    /// Dolphin's main screen.
    Main,
}

/// One start, as the app's Dolphin is told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DolphinStart {
    pub screen: Screen,
    /// `-u`: its User folder.
    pub user: String,
    /// `-e`: what boots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boot: Option<String>,
    /// The disc that the boot file loads: the start's own (a mod's), else the User folder's DefaultISO.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// The player's skins on each card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_list: Option<String>,
    /// `-i`: what a replay or a spectated game plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comm: Option<String>,
    /// `--mods-room`'s JSON.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    /// `-C System.Section.Key=Value`, for this game alone. The last of two for one key counts, as in Dolphin.
    pub config: BTreeMap<String, String>,
    pub env: BTreeMap<String, String>,
}

impl DolphinStart {
    pub fn new(launch: &Launch) -> Result<DolphinStart, String> {
        let missing = |what: &str| format!("This isn't in the Android app yet ({what}).");
        let mut start = DolphinStart {
            screen: Screen::Main,
            user: String::new(),
            boot: None,
            disc: None,
            card: None,
            card_list: None,
            comm: None,
            room: None,
            config: BTreeMap::new(),
            env: launch.env.iter().cloned().collect(),
        };
        let mut args = launch.args.iter();
        while let Some(arg) = args.next() {
            if arg == "--controllers" {
                start.screen = Screen::Controllers;
                continue;
            }
            if arg == "--render" || arg == "-b" {
                return Err("Previews and videos aren't in this app yet.".into());
            }
            if !matches!(arg.as_str(), "-u" | "-e" | "-i" | "--mods-room" | "-C") {
                return Err(missing(arg));
            }
            let value = args.next().ok_or_else(|| missing(arg))?.clone();
            match arg.as_str() {
                "-u" => start.user = value,
                "-e" => start.boot = Some(value),
                "-i" => start.comm = Some(value),
                "--mods-room" => start.room = Some(value),
                _ => {
                    let (key, value) = value.split_once('=').ok_or_else(|| missing(&value))?;
                    if !is_setting(key) {
                        return Err(missing(key));
                    }
                    start.config.insert(key.into(), value.into());
                }
            }
        }
        if start.user.is_empty() {
            return Err(missing("no User folder"));
        }
        if start.boot.is_none() {
            return Ok(start);
        }
        let ini = dolphin_ini(Path::new(&start.user));
        let saved = |section: &str, key: &str| {
            ini.as_ref()?.get_section(section).map(|s| s.get(key, "")).filter(|value| !value.is_empty())
        };
        // Normal is played as Smooth, as in the older Android app (its game_settings.ts, phoneInputDelay): a phone takes
        // longer than a computer to run a frame again, so its rollbacks are to stay short. The setting itself stays.
        let normal = |delay: String| delay.trim().parse() == Ok(INPUT_DELAY_NORMAL);
        if start.comm.is_none()
            && !start.config.contains_key(INPUT_DELAY)
            && saved("Online", "InputDelay").is_none_or(normal)
        {
            start.config.insert(INPUT_DELAY.into(), INPUT_DELAY_SMOOTH.to_string());
        }
        start.card = start.config.remove(CARD);
        start.card_list = start.config.remove(CARD_LIST);
        if start.card.is_some() {
            start.screen = Screen::Card;
            let disc = start.config.remove(DISC).or_else(|| saved("Core", "DefaultISO"));
            start.disc = Some(disc.ok_or("No Brawl disc image set. Choose one in Settings > Game.")?);
        } else if start.room.is_some() || start.comm.is_some() {
            // The app's Dolphin plays a disc of its own offline.
            return Err(missing("a room of a game without a card"));
        } else {
            start.screen = Screen::Disc;
        }
        Ok(start)
    }
}

/// `System.Section.Key` of a system that the app's Dolphin sets by name.
fn is_setting(key: &str) -> bool {
    let mut parts = key.splitn(3, '.');
    matches!(parts.next(), Some("Dolphin" | "Graphics" | "Logger" | "SYSCONF"))
        && (0..2).all(|_| parts.next().is_some_and(|p| !p.is_empty()))
}

/// A User folder's settings, which upstream writes before each start.
fn dolphin_ini(user: &Path) -> Option<IniFile> {
    let file = user.join("Config").join("Dolphin.ini");
    Some(IniFile::from_text(&file.to_string_lossy(), &std::fs::read_to_string(&file).ok()?))
}
