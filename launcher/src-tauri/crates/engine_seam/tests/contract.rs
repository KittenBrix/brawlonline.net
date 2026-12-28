//! The store's marker read by the real EmissaryRecomp (ppo-emissary): the program it gives Play and a
//! replay is one the dispatcher starts, also from its links (`program/`), and an install of the iOS app
//! from before the store is taken over. An upstream change of what it reads there fails here.

// As in src/engines.rs.
#![allow(clippy::disallowed_methods)]

use futures::future::BoxFuture;
use ppo_common::fetch_error::JsError;
use ppo_emissary::emissary::{EmissaryOptions, EmissaryRecomp, PlayPrepared, Prepared, Probed};
use ppo_emissary::types::EmissaryFallback;
use ppo_emissary::fetch::{Fetch, FetchInit, Response};
use ppo_engine_seam::{Engines, EnginesOptions};
use ppo_engines::backends::default_registry;
use ppo_engines::{
    parse_version, Arch, EngineHost, EngineId, EngineManifest, Launch, OnExit, Os, StartUp, SystemInfo, Version, LAUNCH_ENV, MANIFEST_FILE,
};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Notes the start; the test ends the game.
#[derive(Default)]
struct Host(Mutex<Option<(Launch, OnExit)>>);

impl EngineHost for Host {
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String> {
        *self.0.lock().unwrap() = Some((launch, on_exit));
        Ok(())
    }
    fn stop(&self) -> bool {
        false
    }
    fn running(&self) -> bool {
        self.0.lock().unwrap().is_some()
    }
}

impl Host {
    fn end(&self) -> Launch {
        let (launch, on_exit) = self.0.lock().unwrap().take().unwrap();
        on_exit(0);
        launch
    }
}

/// Releases managed outside are never asked for.
struct NoFetch;

impl Fetch for NoFetch {
    fn fetch(&self, url: String, _init: FetchInit) -> BoxFuture<'static, Result<Response, JsError>> {
        panic!("asked for {url}")
    }
}

/// The iOS app's record (app/src/mobile/ios/emissary.rs).
fn manifest(version: &str) -> EngineManifest {
    EngineManifest {
        backend: "emissary".into(),
        version: parse_version(version).unwrap(),
        core: Version::new(0, 2, 77),
        host: "linked".into(),
        host_abi: 1,
        library: String::new(),
        features: features().as_object().unwrap().iter().map(|(name, on)| (name.clone(), on.as_bool().unwrap())).collect(),
        sha256: Default::default(),
    }
}

fn features() -> Value {
    json!({
        "readOnlyCard": true, "core": true, "playback": true, "discImages": true, "plusFamily": true,
        "gameSwitch": false, "snapshotMaker": false, "saveContent": false, "switchSnapshots": false, "multiview": false,
    })
}

struct Bench {
    dir: tempfile::TempDir,
    host: Arc<Host>,
    probes: Arc<AtomicUsize>,
}

impl Bench {
    fn new() -> Bench {
        let bench = Bench { dir: tempfile::tempdir().unwrap(), host: Arc::default(), probes: Arc::default() };
        fs::write(bench.iso(), "disc").unwrap();
        bench
    }

    fn iso(&self) -> PathBuf {
        self.dir.path().join("brawl.iso")
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("emissary-recomp")
    }

    /// A run of the app with this version built in (None: versions are only installed).
    fn app(&self, linked: Option<EngineManifest>) -> Engines {
        Engines::new(EnginesOptions {
            engines: self.dir.path().join("engines"),
            registry: default_registry(),
            system: SystemInfo { os: Os::Ios, os_version: Version::new(18, 1, 0), arch: Arch::Arm64, cpu_missing: Vec::new(), jit: false },
            hosts: vec![("linked".into(), 1)],
            host: self.host.clone(),
            linked: linked.into_iter().collect(),
        })
    }

    /// Upstream's launcher over the folder, as it is on a phone (which it takes for Linux).
    fn emissary(&self) -> EmissaryRecomp {
        let iso = self.iso().to_str().unwrap().to_owned();
        let probes = self.probes.clone();
        let mut options = EmissaryOptions::new(
            self.root().to_str().unwrap(),
            Arc::new(move || Some(iso.clone())),
            Arc::new(|| true),
            Arc::new(|| panic!("no DolphinTool on a phone")),
        );
        options.platform = Some("linux".into());
        options.arch = Some("arm64".into());
        options.fetch = Some(Arc::new(NoFetch));
        options.probe = Some(Arc::new(move |_program, _image, _signal| {
            probes.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Probed { code: Some(0), line: "disc-probe: reads it".into() } })
        }));
        let em = EmissaryRecomp::new(options);
        em.set_releases_managed_outside(true);
        em
    }

    fn json(&self, name: &str) -> Value {
        serde_json::from_slice(&fs::read(self.root().join(name)).unwrap()).unwrap()
    }

    /// Plays `program`; what the host was told, and the version it is.
    fn play(&self, app: &Engines, program: &str) -> (Launch, Version) {
        let dispatcher = app.dispatcher();
        assert!(dispatcher.handles(program), "{program}");
        dispatcher.start(program, &[("ROOM".into(), "1".into())], &[], Box::new(|_| {})).unwrap();
        let launch = self.host.end();
        assert_eq!(fs::read_to_string(launch.data_dir.join(LAUNCH_ENV)).unwrap(), "ROOM=1\n");
        let version = launch.manifest.version.clone();
        (launch, version)
    }

    /// An install as the iOS app made it before the store: an empty marker, no manifest, an empty `installedAt`.
    fn old_install(&self, version: &str) {
        let folder = self.root().join("versions").join(version);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("WiiCompiled"), "").unwrap();
        fs::write(self.root().join("portable.txt"), "as it was").unwrap();
        fs::create_dir_all(self.root().join("UserData")).unwrap();
        fs::write(self.root().join("UserData/Config.toml"), "[audio]").unwrap();
        let record = json!({
            "v": 1, "version": version, "program": "WiiCompiled", "installedAt": "", "programBytes": 0, "features": features(),
        });
        fs::write(self.root().join("current.json"), record.to_string()).unwrap();
    }
}

async fn play_program(em: &EmissaryRecomp) -> (String, String) {
    match em.prepare_for_play(None, true).await.unwrap() {
        PlayPrepared::Exe { exe, version } => (exe, version),
        PlayPrepared::Fallback { fallback } => panic!("Dolphin plays: {fallback:?}"),
    }
}

async fn playback_program(em: &EmissaryRecomp) -> (String, String) {
    match em.prepare_for_playback(true).await.unwrap() {
        Prepared::Exe { exe, version } => (exe, version),
        Prepared::Why { why } => panic!("{why}"),
    }
}

fn is(path: &str, expected: &Path) {
    assert_eq!(Path::new(path), expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_built_in_version_plays_and_shows_replays() {
    let bench = Bench::new();
    let app = bench.app(Some(manifest("v0.7.34")));
    let id = EngineId::new("emissary", Version::new(0, 7, 34));
    assert_eq!(app.prepare(&bench.root()), Some(Ok(StartUp::Moved { from: None, to: id, why: None })));
    let em = bench.emissary();

    let (program, version) = play_program(&em).await;
    is(&program, &bench.root().join("program/WiiCompiled"));
    // As upstream shows a release's, and as the iOS app showed its own.
    assert_eq!(version, "v0.7.34");
    let (launch, played) = bench.play(&app, &program);
    assert_eq!((launch.data_dir, played), (bench.root().join("UserData"), Version::new(0, 7, 34)));

    // A replay has a portable root of its own.
    let (program, version) = playback_program(&em).await;
    is(&program, &bench.root().join("playback/program/WiiCompiled"));
    assert_eq!((version.as_str(), bench.play(&app, &program).0.data_dir), ("v0.7.34", bench.root().join("playback/UserData")));

    // The version folder's own marker, which upstream starts where it can't link.
    let marker = bench.root().join("versions/v0.7.34/WiiCompiled");
    bench.play(&app, marker.to_str().unwrap());

    // The next run of the same app changes nothing.
    let before = bench.json("current.json");
    let app = bench.app(Some(manifest("v0.7.34")));
    assert!(matches!(app.prepare(&bench.root()), Some(Ok(StartUp::Kept(_)))));
    assert_eq!(app.prepare(&bench.root()), None);
    assert_eq!(bench.json("current.json"), before);
}

/// The trap: upstream links `program/` again only when the version or `installedAt` changes, so a new
/// manifest under the old record would never reach it, and Play would find no engine.
#[tokio::test(flavor = "multi_thread")]
async fn an_install_from_before_the_store_is_taken_over() {
    for (old, new) in [("v0.7.34", "v0.7.34"), ("v0.7.33", "v0.7.34"), ("0.1.0-ios", "v0.7.34")] {
        let bench = Bench::new();
        bench.old_install(old);
        // The old app played and showed a replay: both are linked, without a manifest.
        let em = bench.emissary();
        let (program, version) = play_program(&em).await;
        assert_eq!(version, old);
        let (replay, _) = playback_program(&em).await;
        let game = bench.json("game.json");
        let probes = bench.probes.load(Ordering::SeqCst);
        assert_eq!(probes, 1);

        let app = bench.app(Some(manifest(new)));
        for program in [&program, &replay] {
            assert!(!app.dispatcher().handles(program));
        }
        assert!(matches!(app.prepare(&bench.root()), Some(Ok(StartUp::Moved { from: None, .. }))));
        let em = bench.emissary();
        // Nothing to set up again: ready at once, the disc not looked at anew.
        assert_eq!(em.state(false).await.status.as_str(), "ready", "{old}");
        assert_eq!(play_program(&em).await, (program.clone(), new.to_owned()));
        assert_eq!(playback_program(&em).await, (replay.clone(), new.to_owned()));
        assert_eq!((bench.json("game.json"), bench.probes.load(Ordering::SeqCst)), (game, probes));
        for program in [&program, &replay] {
            assert!(Path::new(program).with_file_name(MANIFEST_FILE).is_file());
            assert_eq!(bench.play(&app, program).1, parse_version(new).unwrap());
        }
        assert_eq!(fs::read_to_string(bench.root().join("UserData/Config.toml")).unwrap(), "[audio]");
        assert_eq!(fs::read_to_string(bench.root().join("portable.txt")).unwrap(), "as it was");
        let versions: Vec<_> = fs::read_dir(bench.root().join("versions")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(versions, [new]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_updated_app_plays_its_own_version_only() {
    let bench = Bench::new();
    let rebuilt = EngineManifest { core: Version::new(0, 2, 78), ..manifest("v0.7.34") };
    // The same client for a newer core, a newer client, and an older app put back.
    for linked in [manifest("v0.7.34"), rebuilt, manifest("v0.7.35"), manifest("v0.7.34")] {
        let app = bench.app(Some(linked.clone()));
        app.prepare(&bench.root()).unwrap().unwrap();
        let (program, _) = play_program(&bench.emissary()).await;
        assert_eq!(bench.play(&app, &program).0.manifest, linked);
        let store = app.store().unwrap();
        let listed: Vec<_> = store.list(None).into_iter().map(|i| (i.manifest, i.selected)).collect();
        assert_eq!(listed, [(linked, true)]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_chosen_in_the_store_is_the_one_upstream_starts() {
    let bench = Bench::new();
    let app = bench.app(None);
    assert_eq!(app.prepare(&bench.root()), Some(Ok(StartUp::Nothing)));
    let store = app.store().unwrap();
    let em = bench.emissary();
    assert!(matches!(em.prepare_for_play(None, false).await.unwrap(), PlayPrepared::Fallback { .. }));
    for version in ["1.4.1", "1.4.2"] {
        let source = tempfile::tempdir().unwrap();
        fs::write(source.path().join(MANIFEST_FILE), manifest(version).to_json()).unwrap();
        store.install(source.path()).unwrap();
    }
    for version in ["1.4.2", "1.4.1", "1.4.2"] {
        let wanted = parse_version(version).unwrap();
        store.select(&EngineId::new("emissary", wanted.clone())).unwrap();
        let (program, told) = play_program(&em).await;
        assert_eq!((told, bench.play(&app, &program).1), (format!("v{version}"), wanted.clone()));
        assert_eq!(bench.play(&app, &playback_program(&em).await.0).1, wanted);
    }
}

/// A client built without Brawl Online's core plays offline: Play starts it, and says to the page that it isn't online.
/// Emissary's own versions without the core are refused as before.
#[tokio::test(flavor = "multi_thread")]
async fn another_client_without_online_play_starts_offline() {
    let bench = Bench::new();
    let without_core = |backend: &str, version: &str| EngineManifest {
        backend: backend.into(),
        features: [("discImages".to_owned(), true)].into(),
        ..manifest(version)
    };
    // (iOS takes Dragoon only when it is built in.)
    let app = Engines::new(EnginesOptions {
        engines: bench.dir.path().join("engines"),
        registry: default_registry(),
        system: SystemInfo { os: Os::Android, os_version: Version::new(16, 0, 0), arch: Arch::Arm64, cpu_missing: Vec::new(), jit: false },
        hosts: vec![("linked".into(), 1)],
        host: bench.host.clone(),
        linked: Vec::new(),
    });
    app.prepare(&bench.root()).unwrap().unwrap();
    let store = app.store().unwrap();
    let em = bench.emissary();
    let select = |manifest: &EngineManifest| {
        let source = tempfile::tempdir().unwrap();
        fs::write(source.path().join(MANIFEST_FILE), manifest.to_json()).unwrap();
        store.select(&store.install(source.path()).unwrap()).unwrap();
    };

    let dragoon = without_core("dragoon", "0.7.40-dev.1");
    select(&dragoon);
    let played = em.prepare_for_play(None, false).await.unwrap();
    let PlayPrepared::Exe { exe, .. } = played else { panic!("{played:?}") };
    assert_eq!(bench.play(&app, &exe).0.manifest, dragoon);
    assert!(!em.state(false).await.installed.unwrap().plays_online);
    assert!(matches!(em.prepare_for_playback(false).await.unwrap(), Prepared::Why { .. }));

    // Chosen under an app that did not write it down: the next start does, and Play links it again.
    let mut old = bench.json("current.json");
    old.as_object_mut().unwrap().remove("playsOffline").unwrap();
    fs::write(bench.root().join("current.json"), old.to_string()).unwrap();
    assert_eq!(em.prepare_for_play(None, false).await.unwrap(), PlayPrepared::Fallback { fallback: EmissaryFallback::NoOnline });
    store.start_up().unwrap();
    assert!(matches!(em.prepare_for_play(None, false).await.unwrap(), PlayPrepared::Exe { .. }));

    select(&without_core("emissary", "0.7.1"));
    assert_eq!(em.prepare_for_play(None, false).await.unwrap(), PlayPrepared::Fallback { fallback: EmissaryFallback::NoOnline });
    select(&manifest("0.7.2"));
    assert!(bench.json("current.json").get("playsOffline").is_none());
    assert!(matches!(em.prepare_for_play(None, false).await.unwrap(), PlayPrepared::Exe { .. }));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_netplay_folder_is_made_ready_once_no_game_runs() {
    let bench = Bench::new();
    let app = bench.app(Some(manifest("v0.7.34")));
    app.prepare(&bench.root()).unwrap().unwrap();
    let (program, _) = play_program(&bench.emissary()).await;
    app.dispatcher().start(&program, &[], &[], Box::new(|_| {})).unwrap();
    let moved = bench.dir.path().join("moved/emissary-recomp");
    assert_eq!(app.prepare(&moved), None);
    assert!(!moved.exists());
    bench.host.end();
    assert!(matches!(app.prepare(&moved), Some(Ok(StartUp::Kept(_)))));
    // (Its folder can't be written: looked at again by the next call.)
    let blocked = bench.dir.path().join("blocked");
    fs::write(&blocked, "").unwrap();
    assert!(app.prepare(&blocked).unwrap().is_err());
    fs::remove_file(&blocked).unwrap();
    assert!(app.prepare(&blocked).unwrap().is_ok());
    assert!(app.dispatcher().handles(moved.join("versions/v0.7.34/WiiCompiled").to_str().unwrap()));
}
