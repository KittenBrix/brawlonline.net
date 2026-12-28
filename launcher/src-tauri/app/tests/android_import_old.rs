//! What is brought over from the old Android app, without Android (src/mobile/android/import_old.rs), on a computer: the
//! picked folder is one in the temp folder.

#[path = "../src/mobile/android/import_old.rs"]
mod import_old;

use import_old::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::io::Read;
use std::path::{Path, PathBuf};

/// A folder of the computer's as the picked one. It notes what was opened.
#[derive(Default)]
struct Disk {
    opened: RefCell<Vec<String>>,
    /// Files whose reading breaks off after a few bytes.
    broken: Vec<String>,
}

impl Source for Disk {
    fn children(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let mut list: Vec<Entry> = std::fs::read_dir(folder)
            .map_err(|err| err.to_string())?
            .flatten()
            .map(|entry| {
                let is = entry.metadata().unwrap();
                Entry {
                    id: entry.path().to_string_lossy().into_owned(),
                    name: entry.file_name().to_string_lossy().into_owned(),
                    folder: is.is_dir(),
                    bytes: is.is_file().then_some(is.len()),
                }
            })
            .collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(list)
    }

    fn open(&self, file: &str) -> Result<Box<dyn Read>, String> {
        self.opened.borrow_mut().push(file.to_owned());
        let from = std::fs::File::open(file).map_err(|err| err.to_string())?;
        Ok(if self.broken.iter().any(|name| file.ends_with(name)) { Box::new(from.take(2)) } else { Box::new(from) })
    }
}

/// An empty folder of the test's own.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ppo-import-old-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn put(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// Every file under a folder, by its path.
fn files(root: &Path) -> Vec<String> {
    fn walk(at: &Path, root: &Path, all: &mut Vec<String>) {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, all);
            } else {
                all.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut all = Vec::new();
    walk(root, root, &mut all);
    all.sort();
    all
}

fn id(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn scanned(root: &Path) -> Vec<Found> {
    let disk = Disk::default();
    scan(&disk, &roots(&disk, &id(root)).unwrap()).unwrap()
}

fn paths(found: &[Found], kind: Kind) -> Vec<String> {
    let of = found.iter().find(|found| found.kind == kind);
    of.map(|found| found.items.iter().map(|item| item.path.to_string_lossy().replace('\\', "/")).collect()).unwrap_or_default()
}

/// What the old app shows to the picker today (AppFilesProvider.java).
const GAME_DATA: [(&str, &str); 14] = [
    ("Config.toml", "x"),
    ("sd.raw", "card"),
    ("logs/a.zip", "x"),
    ("User/Online/user.json", "key"),
    ("User/Replays/2026-12/b.brep", "bb"),
    ("User/Replays/a.brep", "aaa"),
    ("User/Replays/c.brep.partial", "x"),
    ("User/Replays/note.txt", "x"),
    ("User/Load/Textures/RSBE01/Pack/a.png", "png"),
    ("User/Load/Textures/RSBE01-pplus/.skins/abc/b.dds", "dds"),
    ("User/Load/TexturesOff/RSBE01/Old/c.png", "off"),
    ("User/Load/Other/d.png", "x"),
    ("game/sys/main.dol", "dol"),
    ("game/files/a.pac", "pac"),
];

#[test]
fn the_java_sides_answer_is_four_lines_an_entry() {
    assert_eq!(entries(""), vec![]);
    let all = entries("content://a/1\nUser\nfolder\n-1\ncontent://a/2\nb.brep\nfile\n12");
    assert_eq!(all[0], Entry { id: "content://a/1".into(), name: "User".into(), folder: true, bytes: None });
    assert_eq!(all[1], Entry { id: "content://a/2".into(), name: "b.brep".into(), folder: false, bytes: Some(12) });
}

#[test]
fn todays_folder_has_replays_texture_packs_and_the_disc_only() {
    let root = folder("today");
    put(&root, &GAME_DATA);
    let found = scanned(&root);
    assert_eq!(found.iter().map(|found| found.kind).collect::<Vec<_>>(), [Kind::Replays, Kind::Textures, Kind::Disc]);
    assert_eq!(paths(&found, Kind::Replays), ["2026-12/b.brep", "a.brep"]);
    assert_eq!(
        paths(&found, Kind::Textures),
        ["Textures/RSBE01/Pack/a.png", "Textures/RSBE01-pplus/.skins/abc/b.dds", "TexturesOff/RSBE01/Old/c.png"]
    );
    assert_eq!(paths(&found, Kind::Disc), ["files/a.pac", "sys/main.dol"]);
    assert_eq!(found[0].bytes(), 5);
    let disk = Disk::default();
    assert!(!roots(&disk, &id(&root)).unwrap().has_launcher());
    // A folder in it does as well.
    assert_eq!(paths(&scanned(&root.join("User")), Kind::Replays).len(), 2);
}

#[test]
fn the_launchers_folder_needs_nothing_else_once_it_is_shown() {
    let root = folder("launcher");
    put(
        &root,
        &[
            ("launcher-settings.json", "{}"),
            ("launcher/sessions.json", "{}"),
            ("launcher/skins/library.json", "{}"),
            ("launcher/skins/library/aa.pac", "x"),
            ("launcher/skins/library/aa.csp.png", "x"),
            ("launcher/skins/library/aa.pac.tmp", "x"),
            ("launcher/skins/card/b", "x"),
            ("launcher/stages/library.json", "{}"),
            ("launcher/stages/files/bb.pac", "x"),
            ("launcher/stages/made/bb.pac", "x"),
            ("launcher/music/library.json", "{}"),
            ("launcher/music/pictures.json", "{}"),
            ("launcher/music/pplus.json", "{}"),
            ("launcher/music/songs/c.brstm", "x"),
        ],
    );
    let found = scanned(&root);
    assert_eq!(
        found.iter().map(|found| found.kind).collect::<Vec<_>>(),
        [Kind::Settings, Kind::SignIn, Kind::Skins, Kind::Stages, Kind::Music]
    );
    assert_eq!(paths(&found, Kind::Skins), ["library/aa.csp.png", "library/aa.pac"]);
    assert_eq!(paths(&found, Kind::Stages), ["files/bb.pac"]);
    assert_eq!(paths(&found, Kind::Music), ["songs/c.brstm", "pplus.json"]);
    // The folder itself, without the settings beside it.
    assert_eq!(scanned(&root.join("launcher")).len(), 4);
}

#[test]
fn another_folder_has_nothing_of_the_old_app() {
    let root = folder("other");
    put(&root, &[("Photos/a.jpg", "x")]);
    assert!(roots(&Disk::default(), &id(&root)).unwrap().is_empty());
}

#[test]
fn a_name_is_never_a_way_out() {
    struct Bad;
    impl Source for Bad {
        fn children(&self, folder: &str) -> Result<Vec<Entry>, String> {
            let entry = |id: &str, name: &str, folder| Entry { id: id.into(), name: name.into(), folder, bytes: Some(1) };
            Ok(match folder {
                "root" => vec![entry("user", "User", true)],
                "user" => vec![entry("replays", "Replays", true)],
                "replays" => vec![
                    entry("1", "../a.brep", false),
                    entry("2", "/a.brep", false),
                    entry("3", "a\u{0}.brep", false),
                    entry("up", "..", true),
                    entry("4", "good.brep", false),
                    // Itself, without end.
                    entry("replays", "again", true),
                ],
                _ => vec![entry("5", "b.brep", false)],
            })
        }
        fn open(&self, _: &str) -> Result<Box<dyn Read>, String> {
            unreachable!()
        }
    }
    let found = scan(&Bad, &roots(&Bad, "root").unwrap()).unwrap();
    assert!(found[0].items.iter().all(|item| item.id == "4" && !item.path.to_string_lossy().contains("..")));
    assert!(found[0].items.len() < 100);
}

fn replays(from: &Path) -> Vec<Item> {
    scanned(from).remove(0).items
}

#[test]
fn a_copy_is_whole_and_a_second_one_copies_nothing() {
    let (from, to) = (folder("copy-from"), folder("copy-to"));
    put(&from, &GAME_DATA);
    let items = replays(&from);
    assert_eq!(needed(&items, &to, Taken::Rename), 5);
    let mut bytes = 0;
    let mut going = |more| {
        bytes += more;
        true
    };
    let done = copy(&Disk::default(), &items, &to, Taken::Rename, &mut going).unwrap();
    assert_eq!((done.copied, done.kept, done.failed, bytes), (2, 0, 0, 5));
    assert_eq!(files(&to), ["2026-12/b.brep", "a.brep"]);
    assert_eq!(std::fs::read_to_string(to.join("a.brep")).unwrap(), "aaa");

    let disk = Disk::default();
    let again = copy(&disk, &items, &to, Taken::Rename, &mut |_| true).unwrap();
    assert_eq!((again.copied, again.kept), (0, 2));
    assert!(disk.opened.borrow().is_empty());
    assert_eq!(needed(&items, &to, Taken::Rename), 0);
    // The old app's are as they were.
    assert_eq!(files(&from).len(), GAME_DATA.len());
}

#[test]
fn a_file_of_this_apps_is_never_replaced() {
    let (from, to) = (folder("taken-from"), folder("taken-to"));
    put(&from, &GAME_DATA);
    put(&to, &[("a.brep", "of this app")]);
    let items = replays(&from);
    let left = copy(&Disk::default(), &items, &to, Taken::Leave, &mut |_| true).unwrap();
    assert_eq!((left.copied, left.kept), (1, 1));
    let renamed = copy(&Disk::default(), &items, &to, Taken::Rename, &mut |_| true).unwrap();
    assert_eq!((renamed.copied, renamed.kept), (1, 1));
    assert_eq!(files(&to), ["2026-12/b.brep", "a (old app).brep", "a.brep"]);
    assert_eq!(std::fs::read_to_string(to.join("a.brep")).unwrap(), "of this app");
    // The renamed one is known the next time.
    assert_eq!(copy(&Disk::default(), &items, &to, Taken::Rename, &mut |_| true).unwrap().copied, 0);
}

#[test]
fn a_stopped_copy_leaves_no_part_of_a_file_and_goes_on_the_next_time() {
    let (from, to) = (folder("stop-from"), folder("stop-to"));
    put(&from, &GAME_DATA);
    let items = replays(&from);
    let mut calls = 0;
    // (Each file: asked before it, and told of its bytes.)
    let mut going = |_| {
        calls += 1;
        calls < 4
    };
    assert_eq!(copy(&Disk::default(), &items, &to, Taken::Rename, &mut going), Err(Stop::Cancelled));
    assert_eq!(files(&to), ["2026-12/b.brep"]);
    let done = copy(&Disk::default(), &items, &to, Taken::Rename, &mut |_| true).unwrap();
    assert_eq!((done.copied, done.kept), (1, 1));
}

#[test]
fn a_part_that_a_killed_app_left_is_made_again() {
    let (from, to) = (folder("part-from"), folder("part-to"));
    put(&from, &GAME_DATA);
    put(&to, &[("a.brep.partial", "longer than the file itself")]);
    copy(&Disk::default(), &replays(&from), &to, Taken::Rename, &mut |_| true).unwrap();
    assert_eq!(files(&to), ["2026-12/b.brep", "a.brep"]);
    assert_eq!(std::fs::read_to_string(to.join("a.brep")).unwrap(), "aaa");
}

#[test]
fn a_file_that_breaks_off_is_counted_and_the_others_come() {
    let (from, to) = (folder("broken-from"), folder("broken-to"));
    put(&from, &GAME_DATA);
    let disk = Disk { broken: vec!["a.brep".into()], ..Default::default() };
    let done = copy(&disk, &replays(&from), &to, Taken::Rename, &mut |_| true).unwrap();
    assert_eq!((done.copied, done.failed, done.why.is_some()), (1, 1, true));
    assert_eq!(files(&to), ["2026-12/b.brep"]);
}

#[test]
fn a_place_that_cant_be_written_ends_the_copy() {
    let (from, to) = (folder("full-from"), folder("full-to"));
    put(&from, &GAME_DATA);
    // A file where a folder should be.
    put(&to, &[("2026-12", "x")]);
    assert!(matches!(copy(&Disk::default(), &replays(&from), &to, Taken::Rename, &mut |_| true), Err(Stop::Failed(_))));
}

#[test]
fn a_copy_needs_its_space_and_some_to_spare() {
    assert_eq!(fits(1, Some(SPARE_BYTES + 1)), Ok(()));
    assert_eq!(fits(1, Some(SPARE_BYTES)).unwrap_err(), "It needs 201 MB of free space on this device, which has 200 MB.");
    assert_eq!(fits(7_800_000_000, Some(5_000_000_000)).unwrap_err(), "It needs 8.0 GB of free space on this device, which has 5.0 GB.");
    // Nothing to copy, or no answer from the system.
    assert_eq!(fits(0, Some(0)), Ok(()));
    assert_eq!(fits(u64::MAX, None), Ok(()));
}

#[test]
fn settings_come_over_by_name_and_never_over_this_apps() {
    let old = json!({ "lastRunVersion": "0.2.43", "accounts": {}, "settings": {
        "isoPath": "/data/user/0/net.brawlonline.emissary/files/game", "rootSlpPath": "/storage/emulated/0/x",
        "interfaceZoom": 200, "autoUpdateLauncher": false, "unknown": 1,
        "themeColor": "#ff0000", "enableMusic": false, "potatoMode": "yes", "launcherFont": null,
        "quickChat": ["gg", "/storage/emulated/0/a"], "inputDelay": 2, "disableChat": true,
    }});
    let stored = json!({ "disableChat": false });
    let defaults = json!({ "enableMusic": true, "potatoMode": false, "quickChat": [], "inputDelay": 0, "disableChat": false, "themeColor": null });
    let mut bring = settings_to_bring(&old, &stored, &defaults);
    bring.sort_by(|a, b| a.0.cmp(&b.0));
    // (2 frames was Match Offline then.)
    assert_eq!(bring, [("enableMusic".into(), json!(false)), ("inputDelay".into(), json!(-4)), ("themeColor".into(), json!("#ff0000"))]);
    let split = json!({ "settings": { "inputDelay": 2, "matchOfflineSplit": true } });
    assert_eq!(settings_to_bring(&split, &Value::Null, &defaults), [("inputDelay".into(), json!(2))]);
    assert_eq!(settings_to_bring(&json!([]), &Value::Null, &defaults), []);
}

const SECRET: &str = "s3cret-token";

#[test]
fn a_sign_in_is_read_and_never_shown() {
    let sessions = json!({ "version": 1, "sessions": { "a": format!("plain:{SECRET}"), "b": "enc:AAAA", "c": "plain:", "d": 4, "": "plain:x" } });
    let found = sign_ins(&sessions);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].0.as_str(), found[0].1.secret()), ("a", SECRET));
    assert!(!format!("{found:?}").contains(SECRET));
    assert!(sign_ins(&json!({ "version": 2, "sessions": { "a": "plain:x" } })).is_empty());

    // Nor in the error for a file that is cut short.
    let root = folder("secret");
    put(&root, &[("sessions.json", &format!("{{\"sessions\":{{\"a\":\"plain:{SECRET}\" oops"))]);
    let why = read_json(&Disk::default(), &id(&root.join("sessions.json"))).unwrap_err();
    assert!(!why.contains(SECRET), "{why}");
}

#[test]
fn a_sign_in_joins_this_apps_sealed_and_replaces_none() {
    let here = json!({ "version": 1, "sessions": { "a": "enc:mine" } });
    let sealed = json!({ "version": 1, "sessions": { "a": "enc:theirs", "b": "enc:b", "c": "plain:c" } });
    assert_eq!(join_sessions(Some(&here), &sealed), json!({ "version": 1, "sessions": { "a": "enc:mine", "b": "enc:b" } }));
    assert_eq!(join_sessions(None, &sealed)["sessions"].as_object().unwrap().len(), 2);
}

#[test]
fn accounts_join_this_apps_and_the_active_one_stays() {
    let account = |id: &str, name: &str| json!({ "id": id, "displayName": name });
    let old = json!({ "activeId": "b", "list": [account("a", "old"), account("b", "B"), account("c", "C")] });
    let ids = ["a".to_owned(), "b".to_owned()];
    let here = json!({ "activeId": "a", "list": [account("a", "mine")] });
    assert_eq!(join_accounts(Some(&here), &old, &ids), json!({ "activeId": "a", "list": [account("a", "mine"), account("b", "B")] }));
    // (c has no sign-in that works.)
    assert_eq!(join_accounts(None, &old, &ids), json!({ "activeId": "b", "list": [account("a", "old"), account("b", "B")] }));
    assert_eq!(join_accounts(None, &old, &ids[..1])["activeId"], "a");
    assert_eq!(join_accounts(None, &json!({}), &ids), json!({ "activeId": null, "list": [] }));
}

#[test]
fn skins_join_this_apps_by_their_file() {
    let skin = |sha: &str, name: &str| json!({ "sha256": sha, "name": name, "slot": 60, "fileNo": 61, "enabled": true });
    let old = json!({ "v": 1, "skins": [skin("a", "old"), skin("b", "B"), skin("gone", "G"), { "name": "none" }] });
    let usable = |skin: &Value| skin["sha256"] != "gone";
    let here = json!({ "v": 1, "skins": [skin("a", "mine")] });
    let (list, joined) = join_library(Kind::Skins, Some(here), &old, &usable).unwrap();
    assert_eq!(joined, Joined { added: 1, left_out: 2 });
    // This app's keeps its name and its places; the new one gets its own places here.
    assert_eq!(list, json!({ "v": 1, "skins": [skin("a", "mine"), { "sha256": "b", "name": "B", "enabled": true }] }));
    assert_eq!(join_library(Kind::Skins, None, &old, &usable).unwrap().1.added, 2);
}

#[test]
fn stages_are_checked_again_and_a_layout_keeps_its_stage() {
    let old = json!({ "skins": [{ "sha256": "a" }, { "sha256": "b" }], "on": { "fd": "a", "bf": "b", "ps2": "x" }, "checked": "1" });
    let here = json!({ "skins": [{ "sha256": "z" }], "on": { "fd": "z" }, "checked": "2" });
    let (list, _) = join_library(Kind::Stages, Some(here), &old, &|_| true).unwrap();
    assert_eq!(list["on"], json!({ "fd": "z", "bf": "b" }));
    assert_eq!(list["unchecked"], json!(["a", "b"]));
    assert_eq!(list["checked"], "2");
}

#[test]
fn songs_and_playlists_join_this_apps() {
    let old = json!({ "songs": [{ "id": "a" }, { "id": "b" }], "playlists": [{ "id": "p", "name": "old" }, { "id": "q" }] });
    let here = json!({ "songs": [{ "id": "a", "name": "mine" }], "playlists": [{ "id": "p", "name": "mine" }] });
    let (list, joined) = join_library(Kind::Music, Some(here), &old, &|_| true).unwrap();
    assert_eq!(joined.added, 1);
    assert_eq!(list, json!({ "songs": [{ "id": "a", "name": "mine" }, { "id": "b" }], "playlists": [{ "id": "p", "name": "mine" }, { "id": "q" }] }));
}

#[test]
fn a_list_that_cant_be_read_is_left_alone() {
    let old = json!({ "skins": [] });
    assert!(join_library(Kind::Skins, Some(json!([])), &old, &|_| true).is_err());
    assert!(join_library(Kind::Skins, Some(json!({ "skins": 1 })), &old, &|_| true).is_err());
    assert!(join_library(Kind::Skins, None, &json!({}), &|_| true).is_err());
}

#[test]
fn the_page_and_the_app_have_one_name_for_each_kind() {
    for kind in Kind::ALL {
        assert_eq!(Kind::of(kind.id()), Some(kind));
    }
    assert_eq!(Kind::of("x"), None);
    assert!("content://net.brawlonline.emissary.files/tree/root/document/root".starts_with(OLD_APP));
    assert!(!"content://net.brawlonline.emissary.files.evil/tree/root".starts_with(OLD_APP));
}
