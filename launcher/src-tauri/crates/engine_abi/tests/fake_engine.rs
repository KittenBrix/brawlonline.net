//! The interface end to end, with engine-abi/fake_engine.c built and loaded as an engine is.
#![cfg(unix)]

mod support;

use ppo_engine_abi::{raw, AbiError, Engine, Info, OnExit, Start, StartError};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{exit, fake, LONG};

/// A data folder whose game does this.
fn data(launch_env: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("launch.env"), launch_env).unwrap();
    dir
}

fn start(engine: &Engine, data_dir: &Path, on_exit: OnExit) -> Result<(), StartError> {
    let start = Start { surface: std::ptr::null_mut(), data_dir, runtime_dir: None, touch: false };
    // SAFETY: the fake engine uses no surface and starts on any thread.
    unsafe { engine.start(start, on_exit) }
}

#[test]
fn tells_what_it_is() {
    let engine = fake("info", &[r#"-DFAKE_ENGINE_VERSION="2.1.0-rc.1""#, r#"-DFAKE_ENGINE_CORE="0.2.77""#]).unwrap();
    let expected = Info { id: "fake".into(), version: Some("2.1.0-rc.1".into()), core: Some("0.2.77".into()) };
    assert_eq!(engine.info(), Some(expected));
}

#[test]
fn an_exit_comes_back_with_its_code_and_the_next_game_starts() {
    let engine = fake("exits", &[]).unwrap();
    for code in [7, 0, -3] {
        let data = data(&format!("OTHER=1\nFAKE_ENGINE=exit:{code}\n"));
        let (on_exit, exits) = exit();
        start(&engine, data.path(), on_exit).unwrap();
        assert_eq!(exits.recv_timeout(LONG), Ok(code));
        assert!(!engine.running());
        // Its report is gone after the one call.
        assert!(exits.recv_timeout(LONG).is_err());
    }
}

#[test]
fn stop_neither_reports_the_exit_nor_waits_for_it() {
    let engine = fake("stop", &[]).unwrap();
    let data = data("FAKE_ENGINE=run\n");
    let (report, exits) = exit();
    // As upstream's DolphinInstance: stop is called under the lock that its exit takes.
    let instance = Arc::new(Mutex::new(()));
    let theirs = instance.clone();
    let on_exit: OnExit = Box::new(move |code| {
        let _instance = theirs.lock().unwrap();
        report(code);
    });
    start(&engine, data.path(), on_exit).unwrap();
    assert!(engine.running());
    {
        let _instance = instance.lock().unwrap();
        assert!(engine.stop());
        assert!(exits.recv_timeout(Duration::from_millis(100)).is_err());
    }
    assert_eq!(exits.recv_timeout(LONG), Ok(0));
    assert!(!engine.running());
    assert!(!engine.stop());
}

#[test]
fn a_second_start_is_refused_and_leaves_the_first_alone() {
    let engine = fake("busy", &[]).unwrap();
    let data = data("");
    let (on_exit, first) = exit();
    start(&engine, data.path(), on_exit).unwrap();
    let (on_exit, second) = exit();
    assert_eq!(start(&engine, data.path(), on_exit), Err(StartError::Busy));
    // (Dropped, not called.)
    assert_eq!(second.recv_timeout(LONG), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
    assert!(engine.stop());
    assert_eq!(first.recv_timeout(LONG), Ok(0));
}

#[test]
fn a_failed_start_reports_no_exit() {
    let engine = fake("failed", &[]).unwrap();
    let no_launch_env = tempfile::tempdir().unwrap();
    let (on_exit, exits) = exit();
    assert_eq!(start(&engine, no_launch_env.path(), on_exit), Err(StartError::Failed(raw::FAILED)));
    assert!(!engine.running());
    assert_eq!(exits.recv_timeout(LONG), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
}

#[test]
fn a_game_that_hangs_goes_on_after_stop() {
    let engine = fake("hang", &[]).unwrap();
    let data = data("FAKE_ENGINE=hang\n");
    let (on_exit, exits) = exit();
    start(&engine, data.path(), on_exit).unwrap();
    assert!(engine.stop());
    assert!(exits.recv_timeout(Duration::from_millis(100)).is_err());
    assert!(engine.running());
}

/// A crash takes the process with it: the test runs itself again, as that process.
#[test]
fn a_crash_ends_the_process() {
    const CHILD: &str = "PPO_TEST_CRASHES";
    if std::env::var_os(CHILD).is_some() {
        let engine = fake("crash", &[]).unwrap();
        let data = data("FAKE_ENGINE=crash\nFAKE_ENGINE_MS=20\n");
        let (on_exit, exits) = exit();
        start(&engine, data.path(), on_exit).unwrap();
        let _ = exits.recv_timeout(LONG);
        return;
    }
    let child =
        Command::new(std::env::current_exe().unwrap()).args(["--exact", "a_crash_ends_the_process"]).env(CHILD, "1").output().unwrap();
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&child.status), Some(6), "{child:?}");
}

#[test]
fn log_lines_are_heard_until_they_are_turned_off() {
    static LINES: Mutex<Vec<(i32, String)>> = Mutex::new(Vec::new());
    let engine = fake("log", &[]).unwrap();
    let data = data("FAKE_ENGINE=exit:0\n");
    let play = || {
        let (on_exit, exits) = exit();
        let start = Start { surface: std::ptr::null_mut(), data_dir: data.path(), runtime_dir: None, touch: true };
        // SAFETY: as in start.
        unsafe { engine.start(start, on_exit) }.unwrap();
        exits.recv_timeout(LONG).unwrap();
    };
    engine.set_log(Some(|level, line| LINES.lock().unwrap().push((level, line.to_owned()))));
    play();
    engine.set_log(None);
    play();
    let expected = [(2, "a game starts, with touch controls".to_owned()), (2, "the game ended".to_owned())];
    assert_eq!(*LINES.lock().unwrap(), expected);
}

#[test]
fn a_disc_image_is_probed() {
    let engine = fake("probe", &[]).unwrap();
    let image = tempfile::NamedTempFile::new().unwrap();
    assert_eq!(engine.probe_disc(image.path()), Some(0));
    assert_eq!(engine.probe_disc(Path::new("/no/such/disc.iso")), Some(4));
    // SAFETY: no screen.
    assert!(unsafe { engine.set_surface(std::ptr::null_mut()) });
}

#[test]
fn an_unknown_abi_is_refused() {
    let error = fake("abi", &["-DFAKE_ENGINE_ABI=99"]).err().unwrap();
    assert_eq!(error, AbiError::UnknownAbi(99));
    assert_eq!(error.to_string(), "the game client uses version 99 of the launcher's interface; this launcher knows version 1");
}

#[test]
fn a_table_that_misses_something_is_refused() {
    let library = support::load("incomplete", &[], &[support::workspace().join("engine-abi/fake_engine.c")]);
    // SAFETY: the engine's own table, and changed copies of it that outlive the calls.
    unsafe {
        let table = *support::table(library, raw::GET);
        let refused = |table: raw::Api| Engine::from_table(&table).err();
        assert_eq!(refused(table), None);
        assert_eq!(refused(raw::Api { probe_disc: None, ..table }), None);
        assert_eq!(refused(raw::Api { size: table.size + 8, ..table }), None);
        assert_eq!(refused(raw::Api { size: table.size - 8, ..table }), Some(AbiError::Incomplete));
        assert_eq!(refused(raw::Api { stop: None, ..table }), Some(AbiError::Incomplete));
        assert_eq!(Engine::from_table(std::ptr::null()).err(), Some(AbiError::NoTable));
    }
}

/// An engine that breaks the rules: it reports every exit twice, also of a start it then refuses.
#[test]
fn an_exit_reported_again_is_not_heard() {
    unsafe extern "C" fn start(args: *const raw::StartArgs) -> i32 {
        // SAFETY: Engine::start's arguments.
        unsafe {
            let args = &*args;
            for _ in 0..2 {
                args.on_exit.unwrap()(5, args.user);
            }
            if args.flags & raw::TOUCH != 0 {
                raw::FAILED
            } else {
                raw::STARTED
            }
        }
    }
    let library = support::load("twice", &[], &[support::workspace().join("engine-abi/fake_engine.c")]);
    // SAFETY: the engine's own table, with another start.
    let engine = unsafe { Engine::from_table(&raw::Api { start: Some(start), ..*support::table(library, raw::GET) }) }.unwrap();
    for touch in [false, true] {
        let (on_exit, exits) = exit();
        let start = Start { surface: std::ptr::null_mut(), data_dir: Path::new("/"), runtime_dir: None, touch };
        // SAFETY: the start above uses nothing of it.
        assert_eq!(unsafe { engine.start(start, on_exit) }.is_ok(), !touch);
        assert_eq!(exits.iter().collect::<Vec<_>>(), [5]);
    }
}
