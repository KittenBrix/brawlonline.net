//! The iOS app's EmissaryEngineAbi.c, over a stand-in for EmissaryGlue.swift (emissary_glue.c).
#![cfg(target_os = "macos")]

mod support;

use ppo_engine_abi::{raw, Engine, Info, OnExit, Start, StartError};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use support::{engine, exit, Library};

struct Shim {
    engine: Engine,
    library: Library,
}

impl Shim {
    fn new(name: &str) -> Shim {
        let files = [
            support::workspace().join("app/gen/apple/Sources/brawl-online-launcher/EmissaryEngineAbi.c"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/emissary_glue.c"),
        ];
        // A test's thread is never the main one: the stand-in says whether it is.
        let library = support::load(name, &["-Dpthread_main_np=glue_main_thread"], &files);
        Shim { engine: engine(library, "ppo_engine_emissary").unwrap(), library }
    }

    fn start(&self, surface: *mut c_void, touch: bool, on_exit: OnExit) -> Result<(), StartError> {
        let start = Start { surface, data_dir: Path::new("/data"), runtime_dir: None, touch };
        // SAFETY: the stand-in only notes the surface.
        unsafe { self.engine.start(start, on_exit) }
    }

    fn set(&self, name: &str, value: i32) {
        // SAFETY: the stand-in's ints.
        unsafe { *self.library.symbol(name).cast::<i32>() = value }
    }

    fn get(&self, name: &str) -> i32 {
        // SAFETY: as in set.
        unsafe { *self.library.symbol(name).cast::<i32>() }
    }

    /// The game ends, as the glue reports it (on the main thread, later than any stop).
    fn end(&self, code: i32) {
        // SAFETY: the stand-in's function.
        let end = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(i32)>(self.library.symbol("glue_end")) };
        end(code);
    }
}

fn scene() -> *mut c_void {
    std::ptr::without_provenance_mut(0x5ce)
}

#[test]
fn a_game_starts_stops_and_reports_its_exit() {
    let shim = Shim::new("shim_game");
    assert_eq!(shim.engine.info(), Some(Info { id: "emissary".into(), version: None, core: None }));
    assert!(!shim.engine.running() && !shim.engine.stop());
    for (code, touch) in [(0, true), (9, false)] {
        let (on_exit, exits) = exit();
        shim.start(scene(), touch, on_exit).unwrap();
        assert_eq!((shim.get("glue_scene"), shim.get("glue_touch")), (0x5ce, touch.into()));
        assert!(shim.engine.running());
        assert_eq!(shim.start(scene(), true, exit().0), Err(StartError::Busy));
        assert!(shim.engine.stop());
        assert!(exits.try_recv().is_err());
        shim.end(code);
        assert_eq!(exits.try_recv(), Ok(code.into()));
        assert!(!shim.engine.running());
    }
}

#[test]
fn an_exit_still_on_its_way_keeps_the_next_start_out() {
    let shim = Shim::new("shim_exit");
    let (on_exit, exits) = exit();
    shim.start(scene(), true, on_exit).unwrap();
    // The engine's thread is done; its end has not reached the main thread yet.
    shim.set("glue_running", 0);
    assert_eq!(shim.start(scene(), true, exit().0), Err(StartError::Busy));
    shim.end(3);
    assert_eq!(exits.try_recv(), Ok(3));
}

#[test]
fn a_start_that_cannot_work_is_refused() {
    let shim = Shim::new("shim_refused");
    let failed = Err(StartError::Failed(raw::FAILED));
    assert_eq!(shim.start(std::ptr::null_mut(), true, exit().0), failed);
    shim.set("glue_main", 0);
    assert_eq!(shim.start(scene(), true, exit().0), failed);
    shim.set("glue_main", 1);
    shim.set("glue_refuses", 1);
    assert_eq!(shim.start(scene(), true, exit().0), failed);
    // None of them is taken for a running game.
    shim.set("glue_refuses", 0);
    assert_eq!(shim.start(scene(), true, exit().0), Ok(()));
}

#[test]
fn a_disc_image_is_probed_by_the_engine() {
    let shim = Shim::new("shim_probe");
    assert_eq!(shim.engine.probe_disc(Path::new("/a.iso")), Some(0));
    assert_eq!(shim.engine.probe_disc(Path::new("")), Some(2));
    // SAFETY: no screen.
    assert!(!unsafe { shim.engine.set_surface(std::ptr::null_mut()) });
}
