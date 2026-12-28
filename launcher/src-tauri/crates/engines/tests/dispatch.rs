//! The dispatcher over fixture installs, with a host that only notes what it is told and one that
//! spawns a program (this test program itself: `the_fake_game`).

// As in src/store.rs.
#![allow(clippy::disallowed_methods)]

mod support;

use ppo_engines::{
    Dispatcher, DispatcherOptions, EngineHost, EngineId, EngineManifest, OnExit, Registry, Store, StoreOptions, SystemInfo, Usable, LAUNCH_ENV,
    MANIFEST_FILE, MARKER_PROGRAM,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use support::hosts::{FakeHost, SpawnHost, DATA_DIR};
use support::*;

const LIBRARY: &str = "lib/libgame.so";

/// A user's folders, with the portable root upstream makes.
struct Bench(tempfile::TempDir);

impl Bench {
    fn new() -> Bench {
        let bench = Bench(tempfile::tempdir().unwrap());
        fs::create_dir_all(bench.root()).unwrap();
        fs::write(bench.root().join("portable.txt"), "").unwrap();
        bench
    }

    fn engines(&self) -> PathBuf {
        self.0.path().join("engines")
    }

    fn root(&self) -> PathBuf {
        self.0.path().join("emissary-recomp")
    }

    fn user_data(&self) -> PathBuf {
        self.root().join("UserData")
    }

    fn launch_env(&self) -> String {
        fs::read_to_string(self.user_data().join(LAUNCH_ENV)).unwrap()
    }

    fn dispatcher_on(&self, system: SystemInfo, host: Arc<dyn EngineHost>) -> Dispatcher {
        Dispatcher::new(DispatcherOptions { engines: self.engines(), registry: registry(), system, hosts: hosts(), host })
    }

    fn dispatcher(&self, host: &Arc<FakeHost>) -> Dispatcher {
        self.dispatcher_on(android(), host.clone())
    }

    /// A version in the store and a marker for it in `program/`; the marker's path.
    fn program(&self, backend: &str, version: &str) -> String {
        self.program_with(backend, version, |_| {})
    }

    fn program_with(&self, backend: &str, version: &str, change: impl FnOnce(&mut EngineManifest)) -> String {
        let folder = self.engines().join(backend).join(version);
        let mut manifest = game(&folder, backend, version);
        change(&mut manifest);
        fs::write(folder.join(MANIFEST_FILE), manifest.to_json()).unwrap();
        self.marker(manifest.to_json().as_bytes())
    }

    /// `program/` with this manifest beside the program.
    fn marker(&self, manifest: &[u8]) -> String {
        let folder = self.root().join("program");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(MARKER_PROGRAM), "").unwrap();
        fs::write(folder.join(MANIFEST_FILE), manifest).unwrap();
        text(&folder.join(MARKER_PROGRAM))
    }
}

/// The files of a version of `backend`, and their manifest.
fn game(folder: &Path, backend: &str, version: &str) -> EngineManifest {
    let library = folder.join(LIBRARY);
    fs::create_dir_all(library.parent().unwrap()).unwrap();
    fs::write(&library, version).unwrap();
    let mut manifest = installed(backend, version);
    manifest.sha256.insert(LIBRARY.into(), Sha256::digest(version).iter().map(|b| format!("{b:02x}")).collect());
    manifest
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(Arc::new(native())).unwrap();
    registry.register(Arc::new(desktop())).unwrap();
    registry
}

fn hosts() -> Vec<(String, u32)> {
    vec![("abi".into(), 1)]
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

/// An `on_exit` and what it is told (a test may not care). The channel closes when `on_exit` is called or dropped.
fn exit() -> (OnExit, Receiver<i64>) {
    let (send, receive) = channel();
    let on_exit = move |code| {
        let _ = send.send(code);
    };
    (Box::new(on_exit), receive)
}

/// Every exit reported, once there can be no more.
#[track_caller]
fn exits(receive: &Receiver<i64>) -> Vec<i64> {
    let mut codes = Vec::new();
    loop {
        match receive.recv_timeout(Duration::from_secs(30)) {
            Ok(code) => codes.push(code),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return codes,
            Err(err) => panic!("{err}, after {codes:?}"),
        }
    }
}

#[test]
fn only_a_program_with_a_manifest_beside_it_is_handled() {
    let bench = Bench::new();
    let dispatcher = bench.dispatcher(&Arc::default());
    let program = bench.program("native", "1.4.0");
    assert!(dispatcher.handles(&program));

    let plain = bench.root().join("versions/1.4.0");
    fs::create_dir_all(&plain).unwrap();
    fs::write(plain.join(MARKER_PROGRAM), "").unwrap();
    assert!(!dispatcher.handles(&text(&plain.join(MARKER_PROGRAM))));
    assert!(!dispatcher.handles("/nowhere/WiiCompiled"));
    assert!(!dispatcher.handles(""));
    // A folder of that name is no manifest.
    fs::create_dir(plain.join(MANIFEST_FILE)).unwrap();
    assert!(!dispatcher.handles(&text(&plain.join(MARKER_PROGRAM))));

    let error = dispatcher.start("/nowhere/WiiCompiled", &[], &[], exit().0).unwrap_err();
    assert!(error.contains(MANIFEST_FILE), "{error}");
}

#[test]
fn what_cannot_be_used_says_why_and_changes_nothing() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let refused = |system: SystemInfo, program: &str, why: &str| {
        let dispatcher = bench.dispatcher_on(system, host.clone());
        assert!(dispatcher.handles(program), "{why}");
        let (on_exit, told) = exit();
        assert_eq!(dispatcher.start(program, &[], &[], on_exit), Err(why.to_owned()));
        assert_eq!(exits(&told), Vec::<i64>::new());
        assert!(!dispatcher.running());
    };
    // The client, then the version, then what the launcher itself needs of it.
    refused(android(), &bench.program("desktop", "1.0.0"), "Desktop doesn't run on this device's processor (arm64).");
    refused(android(), &bench.program("native", "1.0.0"), "Native 1.0.0 is too old: this launcher needs 1.2.0 or newer.");
    refused(system(ppo_engines::Os::Android, "13", ppo_engines::Arch::Arm64), &bench.program("native", "2.0.0"), "Native 2.0.0 needs Android 14 or newer.");
    refused(android(), &bench.program("other", "1.0.0"), "This version of the launcher doesn't know the game client \"other\".");
    refused(
        android(),
        &bench.program_with("native", "1.4.0", |m| m.host_abi = 9),
        "Native 1.4.0 doesn't go with this version of the launcher (host abi 9).",
    );
    refused(android(), &bench.marker(br#"{ "v": 2 }"#), "ppo-engine.json: its format (2) isn't one this launcher reads");
    let program = bench.program("native", "1.4.0");
    fs::remove_file(bench.engines().join("native/1.4.0").join(LIBRARY)).unwrap();
    refused(android(), &program, "Native 1.4.0 is damaged: lib/libgame.so is missing. Install it again.");

    assert!(host.launches.lock().unwrap().is_empty());
    assert!(!bench.user_data().exists());
}

#[test]
fn the_host_is_told_the_version_its_folders_and_the_arguments() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = bench.dispatcher(&host);
    let env = vars(&[("BRAWL_ONLINE_ROOM", "a=b c")]);
    dispatcher.start(&bench.program("native", "1.4.0"), &env, &["--windowed".into()], exit().0).unwrap();
    let launch = host.last();
    assert_eq!(EngineId::from(&launch.manifest), id("1.4.0"));
    assert!(launch.folder.join(&launch.manifest.library).is_file());
    assert_eq!((launch.data_dir, launch.env, launch.args), (bench.user_data(), env, vec!["--windowed".to_owned()]));
    assert!(launch.touch);
}

#[test]
fn a_second_start_is_refused_while_a_game_runs_and_changes_nothing() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = bench.dispatcher(&host);
    let program = bench.program("native", "1.4.0");
    let (on_exit, first) = exit();
    dispatcher.start(&program, &vars(&[("GAME", "first")]), &[], on_exit).unwrap();
    assert!(dispatcher.running());

    let already = Err("Native 1.4.0 could not start: a game is already running.".to_owned());
    let (on_exit, second) = exit();
    assert_eq!(dispatcher.start(&program, &vars(&[("GAME", "second")]), &[], on_exit), already);
    assert_eq!(bench.launch_env(), "GAME=first\n");
    assert_eq!(host.launches.lock().unwrap().len(), 1);

    host.end(0);
    assert_eq!((exits(&first), exits(&second)), (vec![0], vec![]));
    assert!(!dispatcher.running());

    // One that an earlier run of the launcher left counts too.
    host.leftover.store(true, Ordering::SeqCst);
    assert!(dispatcher.running());
    assert_eq!(dispatcher.start(&program, &vars(&[("GAME", "third")]), &[], exit().0), already);
    assert_eq!(bench.launch_env(), "GAME=first\n");
    host.leftover.store(false, Ordering::SeqCst);
    assert!(!dispatcher.running());
    dispatcher.start(&program, &[], &[], exit().0).unwrap();
}

#[test]
fn a_start_that_failed_reports_no_exit_then_or_during_the_next_game() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = bench.dispatcher(&host);
    let program = bench.program("native", "1.4.0");
    *host.refuse.lock().unwrap() = Some("no window".into());
    let (on_exit, failed) = exit();
    assert_eq!(dispatcher.start(&program, &[], &[], on_exit), Err("no window".to_owned()));
    assert!(!dispatcher.running());

    *host.refuse.lock().unwrap() = None;
    let (on_exit, next) = exit();
    dispatcher.start(&program, &[], &[], on_exit).unwrap();
    let late = host.abandoned.lock().unwrap().take().unwrap();
    late(3);
    assert!(dispatcher.running());
    assert!(next.try_recv().is_err());
    host.end(4);
    assert_eq!((exits(&failed), exits(&next)), (vec![], vec![4]));
}

#[test]
fn the_next_game_can_start_from_the_exits_report() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = Arc::new(bench.dispatcher(&host));
    let program = bench.program("native", "1.4.0");
    let (again, path) = (dispatcher.clone(), program.clone());
    let (told, result) = channel();
    let on_exit = Box::new(move |_| told.send(again.start(&path, &[], &[], Box::new(|_| {}))).unwrap());
    dispatcher.start(&program, &[], &[], on_exit).unwrap();
    host.end(0);
    assert_eq!(result.recv().unwrap(), Ok(()));
    assert!(dispatcher.running());
}

#[test]
fn launch_env_holds_only_this_starts_variables() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost { env: vars(&[("SYS_DIR", "/app/Sys"), ("CARD", "host's")]), ..FakeHost::default() });
    let dispatcher = bench.dispatcher(&host);
    let program = bench.program("native", "1.4.0");
    dispatcher.start(&program, &vars(&[("ROOM", "1"), ("CARD", "launcher's")]), &[], exit().0).unwrap();
    assert_eq!(bench.launch_env(), "ROOM=1\nCARD=launcher's\nSYS_DIR=/app/Sys\n");
    assert_eq!(host.last().env, vars(&[("ROOM", "1"), ("CARD", "launcher's"), ("SYS_DIR", "/app/Sys")]));
    host.end(0);
    dispatcher.start(&program, &vars(&[("NAME", "x")]), &[], exit().0).unwrap();
    assert_eq!(bench.launch_env(), "NAME=x\nSYS_DIR=/app/Sys\nCARD=host's\n");
    host.end(0);

    let error = dispatcher.start(&program, &vars(&[("NAME", "x\nROOM=2")]), &[], exit().0).unwrap_err();
    assert_eq!(error, "launch.env: \"NAME\" can't be written on one line");
    assert!(!dispatcher.running());
}

#[test]
fn touch_is_off_in_a_playback() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = bench.dispatcher(&host);
    dispatcher.start(&bench.program("native", "1.4.0"), &vars(&[("BRAWL_ONLINE_REPLAY_COMM", "/tmp/comm.json")]), &[], exit().0).unwrap();
    assert!(!host.last().touch);
}

#[test]
fn old_run_logs_go_and_the_newest_five_stay() {
    let bench = Bench::new();
    let logs = bench.user_data().join("Logs");
    // (Made in another order than their times.)
    for age in [3, 0, 6, 1, 5, 2, 4] {
        let run = logs.join(format!("run-{age}"));
        fs::create_dir_all(&run).unwrap();
        #[cfg(unix)]
        fs::File::open(&run).unwrap().set_modified(SystemTime::now() - Duration::from_secs(60 * age)).unwrap();
    }
    fs::write(logs.join("notes.txt"), "").unwrap();
    bench.dispatcher(&Arc::default()).start(&bench.program("native", "1.4.0"), &[], &[], exit().0).unwrap();
    let mut left: Vec<String> = fs::read_dir(&logs).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left.len(), 6);
    // (A folder's time can't be set this way on Windows.)
    #[cfg(unix)]
    assert_eq!(left, ["notes.txt", "run-0", "run-1", "run-2", "run-3", "run-4"]);
}

#[test]
fn a_program_without_a_portable_root_is_not_started() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = bench.dispatcher(&host);
    let program = bench.program("native", "1.4.0");
    fs::remove_file(bench.root().join("portable.txt")).unwrap();
    assert!(dispatcher.start(&program, &[], &[], exit().0).unwrap_err().starts_with("no portable root above "));
    assert!(!dispatcher.running() && host.launches.lock().unwrap().is_empty());
}

#[test]
fn starts_what_the_store_selected_and_holds_the_store_while_it_runs() {
    let bench = Bench::new();
    let host = Arc::new(FakeHost::default());
    let dispatcher = Arc::new(bench.dispatcher(&host));
    let running = dispatcher.clone();
    let store = Store::new(StoreOptions {
        engines: bench.engines(),
        marker: bench.root(),
        registry: registry(),
        system: android(),
        hosts: hosts(),
        running: Arc::new(move || running.running()),
    });
    for version in ["1.3.0", "1.4.0"] {
        let source = tempfile::tempdir().unwrap();
        let manifest = game(source.path(), "native", version);
        fs::write(source.path().join(MANIFEST_FILE), manifest.to_json()).unwrap();
        store.install(source.path()).unwrap();
    }
    store.select(&id("1.4.0")).unwrap();
    // As upstream does: it plays from hard links of the marker's folder.
    let (marker, program) = (bench.root().join("versions/v1.4.0"), bench.root().join("program"));
    fs::create_dir(&program).unwrap();
    for file in [MARKER_PROGRAM, MANIFEST_FILE] {
        fs::hard_link(marker.join(file), program.join(file)).unwrap();
    }
    for folder in [&marker, &program] {
        let program = text(&folder.join(MARKER_PROGRAM));
        assert!(dispatcher.handles(&program));
        dispatcher.start(&program, &[], &[], exit().0).unwrap();
        assert_eq!(host.last().folder, store.folder(&id("1.4.0")));
        assert_eq!(store.select(&id("1.3.0")).unwrap_err().to_string(), "A game is running. Close it first.");
        host.end(0);
    }
    store.select(&id("1.3.0")).unwrap();
    assert!(store.list(None).iter().all(|i| i.usable == Usable::Yes));
}

fn id(version: &str) -> EngineId {
    EngineId::new("native", ppo_engines::parse_version(version).unwrap())
}

// A real program.

/// Not a test unless SpawnHost started it: the game, which does what its launch.env says.
#[test]
fn the_fake_game() {
    let Some(data) = std::env::var_os(DATA_DIR) else { return };
    let env = fs::read_to_string(Path::new(&data).join(LAUNCH_ENV)).unwrap();
    match env.trim().strip_prefix("FAKE_GAME=").unwrap() {
        "crash" => std::process::abort(),
        // (Not for ever, should the test end without stopping it.)
        "hang" => std::thread::sleep(Duration::from_secs(60)),
        code => std::process::exit(code.parse().unwrap()),
    }
}

/// Plays `how` to its end; the exits reported.
fn play(how: &str, stop: bool) -> Vec<i64> {
    let bench = Bench::new();
    let host = Arc::new(SpawnHost::new(std::env::current_exe().unwrap(), &["--exact", "the_fake_game", "--nocapture"]));
    let dispatcher = bench.dispatcher_on(android(), host);
    assert!(!dispatcher.stop());
    let (on_exit, told) = exit();
    dispatcher.start(&bench.program("native", "1.4.0"), &vars(&[("FAKE_GAME", how)]), &[], on_exit).unwrap();
    if stop {
        assert!(dispatcher.running());
        assert!(dispatcher.stop());
    }
    let codes = exits(&told);
    assert!(!dispatcher.running() && !dispatcher.stop());
    codes
}

#[test]
fn an_exit_a_crash_and_a_stop_are_each_reported_once() {
    assert_eq!(play("0", false), [0]);
    assert_eq!(play("7", false), [7]);
    // (A signal has no code; Windows gives both a code of their own.)
    let crash = play("crash", false);
    assert!(crash.len() == 1 && crash[0] != 0, "{crash:?}");
    let stopped = play("hang", true);
    assert!(stopped.len() == 1 && stopped[0] != 0, "{stopped:?}");
}
