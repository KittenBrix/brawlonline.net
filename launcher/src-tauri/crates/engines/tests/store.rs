//! The version store over fixture version folders: choosing, previews, reverts, pins, refusals,
//! interruptions and clean-up.

// As in src/store.rs.
#![allow(clippy::disallowed_methods)]

mod support;

use ppo_engines::{
    parse_version, EngineId, EngineManifest, Origin, Registry, StartUp, Store, StoreError, StoreOptions, SystemInfo, Update, Version, MANIFEST_FILE,
    MARKER_PROGRAM,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use support::*;

/// The marker's version, `installedAt` and the backend its manifest names: what upstream would start.
#[derive(Debug, Clone, PartialEq)]
struct Marker {
    backend: String,
    version: String,
    installed_at: String,
}

struct Bench {
    dir: tempfile::TempDir,
    running: Arc<AtomicBool>,
}

impl Bench {
    fn new() -> Bench {
        Bench { dir: tempfile::tempdir().unwrap(), running: Arc::default() }
    }

    fn engines(&self) -> PathBuf {
        self.dir.path().join("engines")
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("emissary-recomp")
    }

    /// The store as a launcher whose "native" client needs `min` has it, on `system`.
    fn store_of(&self, min: &str, system: SystemInfo) -> Store {
        let mut registry = Registry::new();
        registry.register(Arc::new(FakeBackend { min_version: parse_version(min).unwrap(), ..native() })).unwrap();
        registry.register(Arc::new(emulator())).unwrap();
        registry.register(Arc::new(desktop())).unwrap();
        let running = self.running.clone();
        Store::new(StoreOptions {
            engines: self.engines(),
            marker: self.root(),
            registry,
            system,
            hosts: vec![("abi".into(), 1), ("android-sdl".into(), 2)],
            running: Arc::new(move || running.load(Ordering::SeqCst)),
        })
    }

    fn store(&self) -> Store {
        self.store_of("1.2.0", android())
    }

    /// A downloaded version, its manifest changed by `change`.
    fn source_with(&self, backend: &str, version: &str, change: impl FnOnce(&mut EngineManifest)) -> PathBuf {
        let folder = tempfile::tempdir_in(self.dir.path()).unwrap().keep();
        let mut manifest = installed(backend, version);
        manifest.features.insert("core".into(), true);
        for (file, text) in [("lib/libgame.so", format!("{backend} {version}")), ("runtime/Sys/data.bin", "data".into())] {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &text).unwrap();
            let hash: String = Sha256::digest(&text).iter().map(|b| format!("{b:02x}")).collect();
            manifest.sha256.insert(file.into(), hash);
        }
        change(&mut manifest);
        fs::write(folder.join(MANIFEST_FILE), manifest.to_json()).unwrap();
        folder
    }

    fn source(&self, backend: &str, version: &str) -> PathBuf {
        self.source_with(backend, version, |_| {})
    }

    /// A store with these versions of "native" installed, and the last one selected.
    fn with(&self, versions: &[&str]) -> Store {
        let store = self.store();
        for version in versions {
            store.install(&self.source("native", version)).unwrap();
        }
        store.select(&native_id(versions.last().unwrap())).unwrap();
        store
    }

    /// The version upstream would start now: what current.json names, with its program and manifest.
    fn marker(&self) -> Marker {
        let current: Value = serde_json::from_slice(&fs::read(self.root().join("current.json")).unwrap()).unwrap();
        assert_eq!((&current["v"], &current["program"]), (&json!(1), &json!(MARKER_PROGRAM)));
        // (A release's tag, as upstream's own records have it.)
        let tag = current["version"].as_str().unwrap();
        let version = tag.strip_prefix('v').unwrap().to_owned();
        let folder = self.root().join("versions").join(tag);
        assert_eq!(fs::read(folder.join(MARKER_PROGRAM)).unwrap(), b"");
        let manifest = EngineManifest::parse(&fs::read(folder.join(MANIFEST_FILE)).unwrap()).unwrap();
        assert_eq!(manifest.version.to_string(), version);
        Marker { backend: manifest.backend, version, installed_at: current["installedAt"].as_str().unwrap().to_owned() }
    }

    fn selected_json(&self) -> Value {
        serde_json::from_slice(&fs::read(self.engines().join("selected.json")).unwrap()).unwrap()
    }
}

fn id(backend: &str, version: &str) -> EngineId {
    EngineId::new(backend, parse_version(version).unwrap())
}

fn native_id(version: &str) -> EngineId {
    id("native", version)
}

fn versions(store: &Store) -> Vec<String> {
    store.list(None).iter().map(|i| i.manifest.version.to_string()).collect()
}

#[track_caller]
fn refused<T: std::fmt::Debug>(result: Result<T, StoreError>, why: &str) {
    match result {
        Err(StoreError::Refused(reason)) => assert!(reason.contains(why), "{reason}"),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn installs_and_selects() {
    let bench = Bench::new();
    let store = bench.store();
    assert_eq!(store.start_up(), Ok(StartUp::Nothing));
    let source = bench.source("native", "1.4.2");
    fs::write(source.join("lib/extra.so"), "not named").unwrap();
    assert_eq!(store.install(&source), Ok(native_id("1.4.2")));
    assert_eq!(store.selected(), None);
    assert!(!bench.root().exists());

    let folder = store.folder(&native_id("1.4.2"));
    assert_eq!(folder, bench.engines().join("native/1.4.2"));
    assert_eq!(fs::read_to_string(folder.join("lib/libgame.so")).unwrap(), "native 1.4.2");
    // The store marks files read-only with a unix mode (Android may refuse to load code that is still writable).
    #[cfg(unix)]
    assert!(fs::metadata(folder.join("lib/libgame.so")).unwrap().permissions().readonly());
    assert!(!folder.join("lib/extra.so").exists(), "a file its manifest doesn't name");

    store.select(&native_id("1.4.2")).unwrap();
    let marker = bench.marker();
    assert_eq!((marker.backend.as_str(), marker.version.as_str()), ("native", "1.4.2"));
    let current: Value = serde_json::from_slice(&fs::read(bench.root().join("current.json")).unwrap()).unwrap();
    assert_eq!(current["features"], json!({ "core": true }));
    assert_eq!(current["programBytes"], json!("native 1.4.2".len() + "data".len()));
    assert_eq!(
        bench.selected_json(),
        json!({ "backend": "native", "version": "1.4.2", "pinned": false, "previous": null, "pins": [] })
    );
}

#[test]
fn the_first_start_selects_the_newest_release() {
    let bench = Bench::new();
    let store = bench.store();
    for version in ["1.4.9", "1.4.10", "1.5.0-beta.1"] {
        store.install(&bench.source("native", version)).unwrap();
    }
    assert_eq!(store.start_up(), Ok(StartUp::Moved { from: None, to: native_id("1.4.10"), why: None }));
    assert_eq!(bench.marker().version, "1.4.10");
    let before = bench.marker();
    assert_eq!(store.start_up(), Ok(StartUp::Kept(native_id("1.4.10"))));
    assert_eq!(bench.marker(), before, "nothing to write again");
}

#[test]
fn lists_every_version_with_its_marks() {
    let bench = Bench::new();
    let store = bench.store();
    store.install(&bench.source("emulator", "5.1.0")).unwrap();
    store.install(&bench.source_with("native", "1.4.1", |m| m.core = Version::new(0, 2, 76))).unwrap();
    store.install(&bench.source("native", "1.4.2")).unwrap();
    store.install(&bench.source("native", "1.5.0-beta.1")).unwrap();
    store.select(&native_id("1.4.2")).unwrap();
    store.revert(&native_id("1.4.1")).unwrap();
    fs::create_dir_all(bench.engines().join("native/9.9.9")).unwrap();

    let marks = |store: &Store| -> Vec<String> {
        store
            .list(Some(&Version::new(0, 2, 77)))
            .iter()
            .map(|i| {
                let marks = [("selected", i.selected), ("pinned", i.pinned), ("preview", i.preview), ("offline", i.offline_only)];
                let marks: Vec<&str> = marks.iter().filter(|(_, on)| *on).map(|(mark, _)| *mark).collect();
                format!("{} {} [{}] {}", i.manifest.backend, i.manifest.version, marks.join(" "), i.usable.reason().unwrap_or("yes"))
            })
            .collect()
    };
    assert_eq!(
        marks(&store),
        ["native 1.5.0-beta.1 [preview] yes", "native 1.4.2 [] yes", "native 1.4.1 [selected pinned offline] yes", "emulator 5.1.0 [] yes"]
    );
    assert_eq!(marks(&bench.store_of("1.4.2", android()))[2], "native 1.4.1 [selected pinned offline] Native 1.4.1 is too old: this launcher needs 1.4.2 or newer.");
    assert!(store.list(None).iter().all(|i| !i.offline_only), "not known without matchmaking's version");
}

#[test]
fn every_select_writes_a_new_installed_at() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    let mut seen = HashSet::from([bench.marker().installed_at]);
    // Faster than the clock's milliseconds, and the same version again too.
    for n in 0..20 {
        store.select(&native_id(["1.4.1", "1.4.2", "1.4.2"][n % 3])).unwrap();
        assert!(seen.insert(bench.marker().installed_at), "{:?}", bench.marker());
    }
    // A clock set back since.
    let path = bench.root().join("current.json");
    let mut current: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    current["installedAt"] = json!("2099-01-01T00:00:00.000Z");
    fs::write(&path, current.to_string()).unwrap();
    store.select(&native_id("1.4.1")).unwrap();
    assert_eq!(bench.marker().installed_at, "2099-01-01T00:00:00.001Z");
}

/// What iOS has today: an empty `installedAt` and a marker without a manifest, linked into program/.
#[test]
fn takes_over_an_install_with_an_empty_installed_at() {
    let bench = Bench::new();
    let root = bench.root();
    for folder in ["versions/v1.4.2", "versions/v1.4.1", "versions/v1.3.0", "program"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join(MARKER_PROGRAM), if folder == "versions/v1.3.0" { "a real one" } else { "" }).unwrap();
    }
    fs::write(root.join("game.json"), "{}").unwrap();
    fs::write(root.join("staged.json"), r#"{"v":1,"version":"9.0.0"}"#).unwrap();
    fs::write(root.join("current.json"), r#"{"v":1,"version":"v1.4.2","program":"WiiCompiled","installedAt":""}"#).unwrap();

    let store = bench.store();
    store.install(&bench.source("native", "1.4.2")).unwrap();
    store.start_up().unwrap();
    assert_ne!(bench.marker().installed_at, "", "upstream links the folder, now with its manifest, again");
    assert!(!root.join("staged.json").exists(), "upstream would switch to it");
    assert!(root.join("game.json").exists());
    assert!(!root.join("versions/v1.4.1").exists(), "an earlier marker");
    assert!(root.join("versions/v1.3.0").exists(), "not a marker");

    // The same with the choice made already: a marker that isn't the store's is written again.
    fs::write(root.join("current.json"), r#"{"v":1,"version":"v1.4.2","program":"WiiCompiled","installedAt":""}"#).unwrap();
    assert_eq!(store.start_up(), Ok(StartUp::Kept(native_id("1.4.2"))));
    assert_ne!(bench.marker().installed_at, "");
}

/// program/ is hard links of the marker's folder: a switch must not change what it holds.
#[test]
fn a_switch_never_writes_through_upstreams_links() {
    let bench = Bench::new();
    let store = bench.with(&["5.1.0"]);
    let linked = bench.root().join("linked.json");
    fs::hard_link(bench.root().join("versions/v5.1.0").join(MANIFEST_FILE), &linked).unwrap();
    store.install(&bench.source("emulator", "5.1.0")).unwrap();
    store.select(&id("emulator", "5.1.0")).unwrap();
    assert_eq!(bench.marker().backend, "emulator");
    assert_eq!(EngineManifest::parse(&fs::read(linked).unwrap()).unwrap().backend, "native");
}

#[test]
fn a_revert_pins_and_updates_are_only_offered() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    assert_eq!(store.update_for(&native_id("1.4.3")), Update::Install);
    store.revert(&native_id("1.4.1")).unwrap();
    assert_eq!(bench.marker().version, "1.4.1");
    assert_eq!(bench.selected_json()["pinned"], true);
    assert_eq!(bench.selected_json()["previous"]["version"], "1.4.2");
    assert_eq!(store.update_for(&native_id("1.4.3")), Update::Offer);
    assert_eq!(bench.store().start_up(), Ok(StartUp::Kept(native_id("1.4.1"))), "a start doesn't undo it");

    refused(store.revert(&native_id("1.4.2")), "is not older than the selected version");
    refused(store.revert(&native_id("1.4.1")), "is not older than the selected version");
    refused(store.revert(&native_id("1.3.0")), "isn't installed");
    refused(store.revert(&id("emulator", "1.0.0")), "is not older than the selected version");

    store.unpin("native").unwrap();
    assert_eq!(store.update_for(&native_id("1.4.3")), Update::Install);
    store.pin(&native_id("1.4.1")).unwrap();
    // Choosing the newest again is an end to the pin's hold.
    store.select(&native_id("1.4.2")).unwrap();
    assert_eq!(bench.selected_json()["pinned"], false);
    assert_eq!(store.update_for(&native_id("1.4.3")), Update::Install);
    assert_eq!(store.update_for(&native_id("1.4.2")), Update::None);
    assert_eq!(store.update_for(&id("emulator", "9.0.0")), Update::None);
    refused(store.pin(&native_id("1.0.0")), "isn't installed");
}

#[test]
fn a_preview_is_selected_and_left_for_the_newest_release() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    refused(store.leave_preview(), "No preview is selected");
    refused(store.preview(&bench.source("native", "1.4.3")), "Native 1.4.3 is not a preview");
    assert_eq!(versions(&store), ["1.4.2", "1.4.1"]);
    assert_eq!(store.update_for(&native_id("1.5.0-beta.1")), Update::Offer);

    store.preview(&bench.source("native", "1.5.0-beta.1")).unwrap();
    assert_eq!(bench.marker().version, "1.5.0-beta.1");
    assert_eq!(store.update_for(&native_id("1.5.0-beta.2")), Update::Install);
    store.preview(&bench.source("native", "1.5.0-beta.2")).unwrap();
    // The release before the previews is still the one to go back to.
    assert_eq!(store.clean_up(), Ok(vec![native_id("1.5.0-beta.1"), native_id("1.4.1")]));
    assert_eq!(store.leave_preview(), Ok(native_id("1.4.2")));
    assert_eq!(bench.marker().version, "1.4.2");
}

#[test]
fn leaving_a_preview_passes_over_releases_that_cannot_be_used() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2", "1.5.0-beta.1"]);
    let library = store.folder(&native_id("1.4.2")).join("lib/libgame.so");
    fs::remove_file(library).unwrap();
    assert_eq!(store.leave_preview(), Ok(native_id("1.4.1")));

    store.select(&native_id("1.5.0-beta.1")).unwrap();
    refused(bench.store_of("1.5.0-beta.1", android()).leave_preview(), "Native 1.4.2 is too old");
    fs::remove_dir_all(store.folder(&native_id("1.4.2"))).unwrap();
    refused(bench.store_of("1.5.0-beta.1", android()).leave_preview(), "Native 1.4.1 is too old");
    fs::remove_dir_all(store.folder(&native_id("1.4.1"))).unwrap();
    refused(store.leave_preview(), "No release is installed");
}

#[test]
fn refuses_with_a_reason_and_changes_nothing() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    let before = (bench.marker(), bench.selected_json());

    let too_old = "Native 1.1.0 is too old: this launcher needs 1.2.0 or newer.";
    refused(store.install(&bench.source("native", "1.1.0")), too_old);
    refused(store.install(&bench.source("unknown", "1.0.0")), "doesn't know the game client \"unknown\"");
    refused(store.install(&bench.source("desktop", "1.0.0")), "Desktop doesn't run on this device's processor (arm64).");
    let next_abi = bench.source_with("native", "1.4.3", |m| m.host_abi = 2);
    refused(store.install(&next_abi), "Native 1.4.3 doesn't go with this version of the launcher (host abi 2).");
    let other_host = bench.source_with("native", "1.4.3", |m| m.host = "new".into());
    refused(store.install(&other_host), "(host new 1)");
    let changed = bench.source("native", "1.4.3");
    fs::write(changed.join("lib/libgame.so"), "something else").unwrap();
    refused(store.install(&changed), "Native 1.4.3 is damaged: lib/libgame.so isn't the file it came with.");
    fs::remove_file(changed.join("lib/libgame.so")).unwrap();
    refused(store.install(&changed), "lib/libgame.so is missing");
    assert_eq!(versions(&store), ["1.4.2", "1.4.1"]);
    assert_eq!(fs::read_dir(bench.engines().join("native")).unwrap().count(), 2, "nothing half installed");

    // The same of versions installed before: a raised minimum, an older system, a changed file.
    refused(bench.store_of("1.4.2", android()).select(&native_id("1.4.1")), "is too old");
    refused(bench.store_of("1.2.0", android_emulator()).select(&native_id("1.4.1")), "needs a newer processor");
    let library = store.folder(&native_id("1.4.1")).join("lib/libgame.so");
    fs::remove_file(&library).unwrap();
    fs::write(&library, "something else").unwrap();
    refused(store.select(&native_id("1.4.1")), "isn't the file it came with");
    refused(store.revert(&native_id("1.4.1")), "isn't the file it came with");
    refused(store.select(&native_id("1.0.0")), "Native 1.0.0 isn't installed.");
    refused(store.select(&EngineId::new("../native", Version::new(1, 4, 2))), "isn't installed");
    assert_eq!((bench.marker(), bench.selected_json()), before);

    // Installed again, it is whole again.
    store.install(&bench.source("native", "1.4.1")).unwrap();
    store.select(&native_id("1.4.1")).unwrap();
}

#[test]
fn nothing_is_switched_or_deleted_under_a_running_game() {
    let bench = Bench::new();
    let store = bench.with(&["1.3.0", "1.4.1", "1.5.0-beta.1"]);
    let before = (bench.marker(), bench.selected_json());
    bench.running.store(true, Ordering::SeqCst);
    let running = "A game is running";
    refused(store.select(&native_id("1.4.1")), running);
    refused(store.revert(&native_id("1.4.1")), running);
    refused(store.leave_preview(), running);
    refused(store.preview(&bench.source("native", "1.5.0-beta.2")), running);
    refused(store.clean_up(), running);
    refused(store.install(&bench.source_with("native", "1.5.0-beta.1", |m| m.core = Version::new(0, 2, 78))), running);
    assert_eq!(bench.store_of("2.0.0", android()).start_up(), Ok(StartUp::Kept(native_id("1.5.0-beta.1"))));
    assert_eq!((bench.marker(), bench.selected_json()), before);
    // Another version may be downloaded meanwhile.
    store.install(&bench.source("native", "1.4.2")).unwrap();
    bench.running.store(false, Ordering::SeqCst);
    store.select(&native_id("1.4.2")).unwrap();
}

#[test]
fn a_raised_minimum_moves_the_selection_to_the_newest_version_that_passes() {
    let bench = Bench::new();
    let store = bench.with(&["1.6.0-beta.1", "1.4.3", "1.4.2", "1.4.1"]);
    store.install(&bench.source("emulator", "9.0.0")).unwrap();
    store.pin(&native_id("1.4.1")).unwrap();

    let raised = bench.store_of("1.4.2", android());
    let why = Some("Native 1.4.1 is too old: this launcher needs 1.4.2 or newer.".to_owned());
    let moved = StartUp::Moved { from: Some(native_id("1.4.1")), to: native_id("1.4.3"), why };
    assert_eq!(raised.start_up(), Ok(moved));
    assert_eq!(bench.marker().version, "1.4.3");
    assert_eq!((&bench.selected_json()["pinned"], &bench.selected_json()["pins"]), (&json!(false), &json!([])));
    assert_eq!(raised.start_up(), Ok(StartUp::Kept(native_id("1.4.3"))));

    // Only a preview passes, then only another client's version, then none.
    let to = |store: Store| match store.start_up().unwrap() {
        StartUp::Moved { to, .. } => to,
        other => panic!("{other:?}"),
    };
    assert_eq!(to(bench.store_of("1.5.0", android())), native_id("1.6.0-beta.1"));
    assert_eq!(to(bench.store_of("2.0.0", android())), id("emulator", "9.0.0"));
    let before = (bench.marker(), bench.selected_json());
    let nothing_runs = bench.store_of("2.0.0", ios());
    assert_eq!(nothing_runs.start_up(), Ok(StartUp::Unusable { why: "Emulator needs JIT, which iOS doesn't allow.".into() }));
    assert_eq!((bench.marker(), bench.selected_json()), before);
}

#[test]
fn a_selected_version_that_is_gone_or_damaged_is_moved_from() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.0", "1.4.1", "1.4.2"]);
    // The newest of the others has changed files: passed over.
    let library = store.folder(&native_id("1.4.1")).join("lib/libgame.so");
    fs::remove_file(&library).unwrap();
    fs::write(&library, "something else").unwrap();
    fs::remove_dir_all(store.folder(&native_id("1.4.2"))).unwrap();
    let why = Some("Native 1.4.2 isn't installed.".to_owned());
    assert_eq!(store.start_up(), Ok(StartUp::Moved { from: Some(native_id("1.4.2")), to: native_id("1.4.0"), why }));
}

/// A folder where a file is about to be written stops the switch there, as a full disk or the app's end would.
#[test]
fn a_switch_interrupted_at_any_file_leaves_a_usable_selection() {
    let stops = ["marker.tmp", "ppo-engine.json.tmp", "current.json.tmp", "selected.json.tmp"];
    for stop in stops {
        // To another version, and to another client's of the same number (the same marker folder).
        for to in [native_id("5.0.0"), id("emulator", "5.1.0")] {
            let bench = Bench::new();
            let store = bench.with(&["5.0.0", "5.1.0"]);
            store.install(&bench.source("emulator", "5.1.0")).unwrap();
            let before = bench.selected_json();
            let folder = if stop.starts_with("selected") { bench.engines() } else { bench.root() };
            fs::create_dir(folder.join(stop)).unwrap();
            assert!(matches!(store.select(&to), Err(StoreError::Io(_))), "{stop}");
            assert_eq!(bench.selected_json(), before, "{stop}");
            bench.marker();

            fs::remove_dir(folder.join(stop)).unwrap();
            // What a write cut short leaves.
            fs::write(folder.join(stop), "{\"v\":").unwrap();
            assert_eq!(bench.store().start_up(), Ok(StartUp::Kept(native_id("5.1.0"))), "{stop}");
            let marker = bench.marker();
            assert_eq!((marker.backend.as_str(), marker.version.as_str()), ("native", "5.1.0"), "{stop}");
            store.select(&to).unwrap();
            assert_eq!(bench.marker().backend, to.backend);
        }
    }
}

/// The app ended between two of the switch's files: every mix of old and new ones is made whole.
#[test]
fn a_start_repairs_a_switch_cut_between_its_files() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    let files = [bench.root().join("current.json"), bench.engines().join("selected.json")];
    let old = files.clone().map(|f| fs::read(f).unwrap());
    let old_marker = bench.root().join("versions/v1.4.2");
    store.select(&native_id("1.4.1")).unwrap();
    let new = files.clone().map(|f| fs::read(f).unwrap());

    for written in 0..=2 {
        // The old marker is deleted only after the last file.
        fs::create_dir_all(&old_marker).unwrap();
        fs::write(old_marker.join(MARKER_PROGRAM), "").unwrap();
        fs::copy(store.folder(&native_id("1.4.2")).join(MANIFEST_FILE), old_marker.join(MANIFEST_FILE)).unwrap();
        for (n, file) in files.iter().enumerate() {
            fs::write(file, if n < written { &new[n] } else { &old[n] }).unwrap();
        }
        bench.marker();
        let expected = if written == 2 { "1.4.1" } else { "1.4.2" };
        assert_eq!(bench.store().start_up(), Ok(StartUp::Kept(native_id(expected))), "{written} files written");
        assert_eq!(bench.marker().version, expected);
        store.select(&native_id("1.4.1")).unwrap();
    }
}

/// The same version built again: the marker's manifest was replaced, current.json not yet. Upstream may
/// have linked the old manifest under the old `installedAt`.
#[test]
fn a_rebuild_is_linked_again_even_when_interrupted() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.2"]);
    let first = bench.marker();
    let rebuilt = bench.source_with("native", "1.4.2", |m| m.core = Version::new(0, 2, 78));
    fs::create_dir(bench.root().join("current.json.tmp")).unwrap();
    assert!(matches!(store.install(&rebuilt), Err(StoreError::Io(_))));
    assert_eq!(bench.marker(), first);
    fs::remove_dir(bench.root().join("current.json.tmp")).unwrap();
    bench.store().start_up().unwrap();
    let second = bench.marker();
    assert_ne!(second.installed_at, first.installed_at);
    assert_eq!(store.list(None)[0].manifest.core, Version::new(0, 2, 78));

    // Installed once more as it is, nothing changes.
    store.install(&rebuilt).unwrap();
    assert_eq!(bench.marker(), second);
}

#[test]
fn an_interrupted_install_is_finished_or_forgotten() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    let native = bench.engines().join("native");
    // Between the two renames that replace a version, and while a new one was copied.
    fs::rename(native.join("1.4.2"), native.join(".old-1.4.2")).unwrap();
    fs::create_dir_all(native.join(".partial-1.4.2/lib")).unwrap();
    fs::create_dir_all(native.join(".old-1.4.1")).unwrap();
    assert_eq!(store.start_up(), Ok(StartUp::Kept(native_id("1.4.2"))));
    assert_eq!(fs::read_dir(&native).unwrap().count(), 2);
    assert_eq!(versions(&store), ["1.4.2", "1.4.1"]);
}

#[test]
fn clean_up_keeps_the_selected_the_previous_and_the_pinned() {
    let bench = Bench::new();
    let store = bench.store();
    assert_eq!(store.clean_up(), Ok(vec![]));
    for version in ["1.3.0", "1.4.0", "1.4.1", "1.4.2", "1.4.3"] {
        store.install(&bench.source("native", version)).unwrap();
    }
    store.install(&bench.source("emulator", "5.0.0")).unwrap();
    assert_eq!(store.clean_up(), Ok(vec![]), "nothing is chosen yet");
    store.pin(&native_id("1.3.0")).unwrap();
    store.select(&native_id("1.4.1")).unwrap();
    store.select(&native_id("1.4.3")).unwrap();
    // (Another client's version stays: it was installed to be there.)
    let deleted = vec![native_id("1.4.2"), native_id("1.4.0")];
    assert_eq!(store.clean_up(), Ok(deleted));
    let left: Vec<_> = store.list(None).iter().map(|v| EngineId::from(&v.manifest)).collect();
    assert_eq!(left, [native_id("1.4.3"), native_id("1.4.1"), native_id("1.3.0"), id("emulator", "5.0.0")]);
    assert!(Path::new(&store.folder(&native_id("1.3.0"))).join("lib/libgame.so").exists());
    assert_eq!(store.clean_up(), Ok(vec![]));
}

#[test]
fn a_version_the_user_added_is_kept_and_only_replaced_when_they_agree() {
    let bench = Bench::new();
    let store = bench.with(&["1.4.1", "1.4.2"]);
    let added = |version: &str| store.list(None).into_iter().find(|v| v.manifest.version.to_string() == version).unwrap().sideloaded;
    let mine = bench.source_with("native", "1.4.0", |m| m.core = Version::new(0, 9, 9));
    store.install_as(&mine, Origin::Sideloaded).unwrap();
    assert!(added("1.4.0") && !added("1.4.1"));
    // Clean-up leaves it, though it is neither selected, pinned nor the one before.
    assert_eq!(store.clean_up(), Ok(vec![native_id("1.4.1")]));
    assert!(added("1.4.0"));

    // An offered one of the same version, another build.
    let offered = bench.source("native", "1.4.0");
    refused(store.install(&offered), "You added Native 1.4.0 yourself");
    assert!(added("1.4.0"));
    // The same build again changes nothing.
    store.install(&mine).unwrap();
    assert!(added("1.4.0"));
    store.install_as(&offered, Origin::Offered { replace: true }).unwrap();
    assert!(!added("1.4.0"));
    // The same build, by agreement: it is a downloaded one from then on. And back.
    store.install_as(&mine, Origin::Sideloaded).unwrap();
    assert!(added("1.4.0"));
    store.install_as(&mine, Origin::Offered { replace: true }).unwrap();
    assert!(!added("1.4.0"));
    assert_eq!(store.select(&native_id("1.4.0")), Ok(()));
}
