//! The whole backend, started once on a made-up phone that has the old backend's files: the player's things are there, the
//! pages' calls are all answered, and Play and a replay become the app's message with the game's end told back.
//! (One test: the desktop's code keeps parts of itself in statics, so a process can have one backend.)

use brawlbackend::host::Phone;
use brawlbackend::{Backend, Start};
use ppo_brawl_assets::fat32_writer::Fat32Volume;
use ppo_brawl_assets::testing::fat_image::{make_empty_fat32_image, EmptyFat32};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The app around it: starts any game, and writes down what it was asked and told.
#[derive(Default)]
struct App {
    asked: Mutex<Vec<(String, Value)>>,
    events: Mutex<Vec<(String, Value)>>,
    /// Its answer to `emissary`.
    emissary: Mutex<Value>,
}

impl Phone for App {
    fn event(&self, channel: &str, payload: Value) {
        self.events.lock().unwrap().push((channel.into(), payload));
    }
    fn ask(&self, what: &str, with: Value) -> Result<Value, String> {
        self.asked.lock().unwrap().push((what.into(), with));
        Ok(if what == "emissary" { self.emissary.lock().unwrap().clone() } else { Value::Null })
    }
}

impl App {
    /// The games it was asked to start, once.
    fn starts(&self) -> Vec<Value> {
        std::mem::take(&mut *self.asked.lock().unwrap()).into_iter().filter(|(what, _)| what == "startGame").map(|(_, with)| with).collect()
    }
    fn wait_for(&self, what: &str, wanted: impl Fn(&str, &Value) -> bool) {
        let began = Instant::now();
        while !self.events.lock().unwrap().iter().any(|(channel, payload)| wanted(channel, payload)) {
            assert!(began.elapsed() < Duration::from_secs(20), "no {what}: {:?}", self.events.lock().unwrap());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

struct Log;
impl ppo_core::log::Sink for Log {
    fn write(&self, line: &ppo_core::log::Line) {
        eprintln!("[{}] ({}) {}", line.level.name(), line.scope, line.text);
    }
}

fn write(path: PathBuf, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A Project+ card, as far as the launcher looks at one.
fn make_card(card: &Path) {
    std::fs::create_dir_all(card.parent().unwrap()).unwrap();
    make_empty_fat32_image(card, EmptyFat32::default()).unwrap();
    let mut volume = Fat32Volume::open_with(card, true).unwrap();
    volume.write_file("/Project+/pf/info/costumeslots/00.masq", &[0; 16]).unwrap();
    volume.close().unwrap();
}

const SESSIONS: &str = r#"{"version":1,"sessions":[]}"#;
/// (sha256 of "plugin".)
const PLUGIN_SHA256: &str = "5e689e2b01672bf33996e75d5e372ff60c536ce1599a1458e867cd8f4bef5160";

#[test]
fn the_desktops_backend_on_a_phone() {
    let dir = std::env::temp_dir().join(format!("brawlbackend-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (launcher, data, resources) = (dir.join("files/launcher"), dir.join("data"), dir.join("resources"));
    let old_settings = json!({ "settings": { "launchGameOnPlay": true, "inputDelay": 3, "interfaceZoom": 150 }, "aNewKey": 1 }).to_string();
    write(dir.join("files/launcher-settings.json"), &old_settings);
    write(launcher.join("sessions.json"), SESSIONS);
    write(data.join("game/DATA/sys/main.dol"), "disc");
    write(data.join("User/Launcher/Project+ Netplay Launcher.dol"), "dol");
    write(data.join("User/Launcher/Project+ Offline Launcher.dol"), "dol");
    write(data.join("User/Replays/one.ppr"), "replay");
    write(resources.join("plugins/PPOnline.rel"), "plugin");
    write(resources.join("plugins/PPOnline.json"), json!({ "file": "PPOnline.rel", "size": 6, "sha256": PLUGIN_SHA256 }).to_string());
    write(data.join("pplus/NetplaySave/banner.bin"), "save");
    let project_plus = &ppo_dolphin_install::pplus_release::pplus_release().version;
    write(data.join("pplus/pplus.json"), json!({ "version": project_plus, "sha256": "", "installedAt": "" }).to_string());
    make_card(&data.join("User/Wii/sd.raw"));

    ppo_core::log::set_sink(Arc::new(Log));
    let app = Arc::new(App::default());
    let start: Start = serde_json::from_value(json!({
        "version": "0.2.76",
        "locale": "en-US",
        "resources": resources,
        "folders": {
            "launcher": launcher,
            "data": data,
            "cache": dir.join("cache"),
            "oldSettings": dir.join("files/launcher-settings.json"),
            "replays": data.join("User/Replays"),
            "disc": data.join("game/DATA/sys/main.dol"),
        },
    }))
    .unwrap();
    let backend = Backend::new(start, app.clone()).unwrap();
    let call = |name: &str, payload: Value| backend.invoke(name, payload).unwrap_or_else(|| panic!("nobody answers {name}"));

    // The player's settings over the phone's over the desktop's, in the phone's folders.
    let settings = call("getAppSettingsSync", Value::Null).unwrap()["settings"].clone();
    assert_eq!((&settings["inputDelay"], &settings["interfaceZoom"]), (&json!(3), &json!(150)));
    assert_eq!((&settings["matchMobile"], &settings["autoUpdateLauncher"]), (&json!(true), &json!(false)));
    assert_eq!(settings["rootSlpPath"], json!(data.join("User/Replays")));

    // Play: the player's card with this version's plugin on it, in Dolphin.
    assert_eq!(call("launchNetplayDolphin", json!({ "bootGame": true })).unwrap()["status"], "started");
    let [play] = &app.starts()[..] else { panic!("one game") };
    let card = data.join("User/Wii/sd.raw");
    assert_eq!((&play["game"], &play["user"]), (&json!("dolphin"), &json!(data.join("User"))));
    assert_eq!(play["boot"], json!(data.join("User/Launcher/Project+ Netplay Launcher.dol")));
    assert_eq!(play["config"]["Dolphin.General.WiiSDCardPath"], json!(card));
    assert_eq!(play["rest"], json!([]), "arguments that the app does not know");
    let mut volume = Fat32Volume::open_with(&card, false).unwrap();
    assert_eq!(volume.read_file("/Project+/pf/plugins/PPOnline.rel").unwrap(), b"plugin");
    volume.close().unwrap();
    // No second one while it is on. Its end is the launcher's "closed", with the game's own code; a late word about an
    // older game says nothing.
    assert!(call("launchNetplayDolphin", json!({ "bootGame": true })).is_err() || app.starts().is_empty());
    let run = play["run"].as_u64().unwrap();
    backend.game_ended(run + 7, 1);
    backend.game_ended(run, 3);
    app.wait_for("game's end", |channel, event| channel == "dolphin_dolphinEvent" && event["type"] == "CLOSED" && event["exitCode"] == 3);

    // A replay: its request is in the file that Dolphin gets.
    let replay = data.join("User/Replays/one.ppr");
    let played = call("viewSlpReplay", json!({ "files": [{ "path": replay }] })).unwrap();
    assert_eq!(played["status"], "playing", "{played}");
    let [playback] = &app.starts()[..] else { panic!("one playback") };
    let comm: Value = serde_json::from_slice(&std::fs::read(playback["comm"].as_str().unwrap()).unwrap()).unwrap();
    assert!(comm.to_string().contains(replay.to_str().unwrap()), "{comm}");
    backend.game_ended(playback["run"].as_u64().unwrap(), 0);

    // The one Dolphin.ini of a phone. Normal is played as Smooth, and a replay has its own input display.
    let online = |key: &str| {
        let text = std::fs::read_to_string(data.join("User/Config/Dolphin.ini")).unwrap();
        let online = text.split("[Online]").nth(1).unwrap().split("\n[").next().unwrap().to_owned();
        online.lines().find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().to_owned()))
    };
    let set = |key: &str, value: Value| call("updateSettings", json!({ "updates": [{ "key": key, "value": value }] })).unwrap();
    let end = |start: &Value| {
        backend.game_ended(start["run"].as_u64().unwrap(), 0);
        app.wait_for("the end", |channel, event| channel == "dolphin_dolphinEvent" && event["type"] == "CLOSED");
        app.events.lock().unwrap().clear();
        std::thread::sleep(Duration::from_millis(300));
    };
    app.events.lock().unwrap().clear();
    set("inputDelay", json!(0));
    set("inputDisplay", json!({ "enabled": false, "replays": true, "x": 1, "y": 2, "width": 3 }));
    set("playProjectPlusWith", json!("emissary"));
    let start = |name: &str, payload: Value| {
        let answer = call(name, payload).unwrap();
        let [start] = &app.starts()[..] else { panic!("one game: {answer}") };
        (answer, start.clone())
    };
    let play = json!({ "bootGame": true });

    // EmissaryRecomp picked, and the app does not have it: Dolphin, and the player is told why.
    let (answer, dolphin) = start("launchNetplayDolphin", play.clone());
    assert_eq!((&dolphin["game"], dolphin.get("emissary")), (&json!("dolphin"), None));
    assert_eq!(answer["emissaryFallback"]["status"], "notInstalled", "{answer}");
    assert_eq!((online("InputDelay").as_deref(), online("InputDisplay").as_deref()), (Some("-2"), Some("False")));
    end(&dolphin);

    // It has: the same start in EmissaryRecomp, and no word of Dolphin.
    *app.emissary.lock().unwrap() = json!({ "installed": true, "mods": true });
    let (answer, recomp) = start("launchNetplayDolphin", play.clone());
    assert_eq!((&recomp["game"], &recomp["emissary"]), (&json!("emissary"), &json!({})));
    assert_eq!(answer, json!({ "status": "started" }));
    assert_eq!(recomp["config"]["Dolphin.General.WiiSDCardPath"], json!(card));
    end(&recomp);

    // A picture that is a frame late takes a frame off Match Offline.
    set("inputDelay", json!(-4));
    let (_, plain) = start("launchNetplayDolphin", play.clone());
    let without = online("InputDelay").unwrap();
    end(&plain);
    write(data.join("Config.toml"), "[video]\nframe_interpolation_fps = 120\nframe_interpolation_mode = \"interpolate\"\n");
    let (_, late) = start("launchNetplayDolphin", play.clone());
    assert_eq!((without.as_str(), online("InputDelay").as_deref()), ("2", Some("1")));
    end(&late);

    // A replay there too; then a game has the player's own settings again, all of them.
    let settings = || {
        let text = std::fs::read_to_string(data.join("User/Config/Dolphin.ini")).unwrap();
        let mut lines: Vec<String> = text.split("[Online]").nth(1).unwrap().split("\n[").next().unwrap().lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };
    let before = settings();
    let (_, watched) = start("viewSlpReplay", json!({ "files": [{ "path": replay }] }));
    assert_eq!((&watched["game"], &watched["emissary"]), (&json!("emissary"), &json!({})));
    assert_eq!((online("InputDisplay").as_deref(), online("RankedOpponent").as_deref()), (Some("True"), Some("Full")));
    end(&watched);
    let (_, after) = start("launchNetplayDolphin", play.clone());
    assert_eq!(settings(), before);
    end(&after);

    // A video: Dolphin's, whatever plays Project+, at the size asked for. The finished file goes to the phone's Movies.
    let clip = json!({ "path": replay, "startFrame": 0, "endFrame": 60 });
    let request = json!({ "request": { "items": [clip], "names": ["One"], "music": true, "combo": false } });
    let queued = call("renderHighlights", request).unwrap();
    assert_eq!(queued["status"], "queued", "{queued}");
    let began = Instant::now();
    let render = loop {
        if let Some(start) = app.starts().pop() {
            break start;
        }
        assert!(began.elapsed() < Duration::from_secs(20), "no render: {}", call("getRenderJobs", Value::Null).unwrap());
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((&render["game"], &render["rest"]), (&json!("dolphin"), &json!(["-b", "--render"])));
    let comm = render["comm"].as_str().unwrap();
    let asked: Value = serde_json::from_slice(&std::fs::read(comm).unwrap()).unwrap();
    assert_eq!(asked["mode"], "render", "{asked}");
    app.asked.lock().unwrap().clear();
    write(PathBuf::from(asked["output"].as_str().unwrap()), "a video");
    write(PathBuf::from(format!("{comm}.status.json")), json!({ "commandId": asked["commandId"], "state": "ended" }).to_string());
    app.wait_for("the video", |_, event| event["type"] == "RENDER_PROGRESS" && event["job"]["state"] == "done" && event["job"]["output"].is_null());
    let asks = std::mem::take(&mut *app.asked.lock().unwrap());
    let kept: Vec<_> = asks.iter().filter(|(what, _)| what == "saveVideo").map(|(_, with)| with).collect();
    assert_eq!(kept, [&json!({ "path": asked["output"], "name": "One" })]);
    end(&render);
    let (_, after) = start("launchNetplayDolphin", play.clone());
    assert_eq!(settings(), before);
    end(&after);

    // A setting is kept in the desktop's file; the old backend's files are as it left them.
    call("updateSettings", json!({ "updates": [{ "key": "inputDelay", "value": 2 }] })).unwrap();
    backend.save();
    let saved: Value = serde_json::from_slice(&std::fs::read(launcher.join("Settings")).unwrap()).unwrap();
    assert_eq!((&saved["settings"]["inputDelay"], &saved["aNewKey"]), (&json!(2), &json!(1)));
    assert_eq!(std::fs::read_to_string(dir.join("files/launcher-settings.json")).unwrap(), old_settings);

    // This repository's own setting: under "settings" too, told to the pages by its name, and to a running game.
    call("updateSettings", json!({ "updates": [{ "key": "matchMobile", "value": false }] })).unwrap();
    app.wait_for("our setting", |channel, event| {
        channel == "settings_settingChanged" && event["updates"] == json!([{ "key": "matchMobile", "value": false }])
    });
    let now = call("getAppSettingsSync", Value::Null).unwrap();
    assert_eq!((&now["settings"]["matchMobile"], now.get("matchMobile")), (&json!(false), None));
    let told: Value = serde_json::from_slice(&std::fs::read(data.join("User/Online/matchmaking-settings.json")).unwrap()).unwrap();
    assert_eq!(told, json!({ "version": 1, "matchMobile": false }));
    let (_, unmatched) = start("launchNetplayDolphin", play);
    assert_eq!(online("MatchMobile").as_deref(), Some("False"));
    end(&unmatched);

    // The pages' calls. A new one of the desktop's that is only for the app around the backend fails here by name.
    let calls = page_calls(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src"));
    assert!(calls.len() > 200, "only {} calls found in the pages' code", calls.len());
    let nobody: BTreeSet<_> = calls.into_iter().filter(|name| !backend.answers(name)).collect();
    assert_eq!(nobody, THE_APPS_OWN.iter().map(|name| name.to_string()).collect(), "calls that the app has to answer itself");

    std::fs::remove_dir_all(&dir).unwrap();
}

/// What the desktop's window answers, not its backend: here the app does.
const THE_APPS_OWN: [&str; 8] = [
    "music_start",
    "music_stop",
    "music_volume",
    "openInNewBrowserWindow",
    "playSound",
    "setControllerMode",
    "showOpenDialog",
    "takeBrawlLinks",
];

/// The names in every `makeEndpoint.main("name"` of the pages' code.
fn page_calls(dir: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(page_calls(&path));
        } else if path.extension().is_some_and(|e| e == "ts") && !path.to_string_lossy().ends_with(".test.ts") {
            let text = std::fs::read_to_string(&path).unwrap();
            let after = text.split("makeEndpoint.main").skip(1);
            found.extend(after.filter_map(|rest| Some(rest.split_once('(')?.1.trim_start().strip_prefix('"')?.split_once('"')?.0.to_owned())));
        }
    }
    found
}
