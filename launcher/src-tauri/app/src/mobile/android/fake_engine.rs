//! Android, debug builds only: engine-abi/fake_engine.c as a version of a client called "fake", to try the game's
//! process with (docs/mobile-backends.md, section 8). FakeEngine.kt has it out of the APK, and plays it by hand:
//!
//!   adb shell am start -n net.brawlonline.tauri/.MainActivity --es fakeEngine <run|exit:7|crash|hang|stop>

use crate::mobile::engines::engines;
use jni::objects::{JClass, JString};
use jni::{errors::ThrowRuntimeExAndDefault, EnvUnowned};
use ppo_core::Scope;
use ppo_dolphin::instance::{DolphinInstance, SpawnOptions};
use ppo_engine_seam::EnginesOptions;
use ppo_engines::backends::DataBackend;
use ppo_engines::{Arch, Build, Os, StoreError, SystemCheck, Version, MARKER_PROGRAM};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// (Its lines are warnings: main.log of an installed app has no lesser ones.)
const LOG: Scope = Scope::new("engines/fake");
const ID: &str = "fake";

/// The folder in use (upstream's emissary-recomp), and whether the version was installed for it.
static ROOT: Mutex<Option<(PathBuf, bool)>> = Mutex::new(None);
static GAME: Mutex<Option<DolphinInstance>> = Mutex::new(None);

pub fn add(options: &mut EnginesOptions) {
    const BUILDS: &[Build] =
        &[Build { os: Os::Android, arch: Arch::Arm64, min_os: None }, Build { os: Os::Android, arch: Arch::X86_64, min_os: None }];
    let check = SystemCheck { builds: BUILDS, x86_64_v3: false, jit: false, interprets_on: &[] };
    let fake = DataBackend { id: ID, name: "Fake engine", min_version: Version::new(0, 0, 0), check };
    options.registry.register(Arc::new(fake)).expect("no other client has its id");
}

/// Installs what FakeEngine.kt unpacked, once for each folder, and selects it where nothing else is.
pub fn install(root: &Path) {
    let mut ready = ROOT.lock().unwrap();
    if *ready == Some((root.to_owned(), true)) {
        return;
    }
    *ready = Some((root.to_owned(), false));
    // (None while an earlier run's game goes on.)
    let Some(store) = engines().and_then(|engines| engines.store()) else { return };
    let installed = || -> Result<(), StoreError> {
        let id = store.install(&super::files().join("fake-engine"))?;
        if store.selected().is_none() {
            store.select(&id)?;
        }
        LOG.warn(format!("{} {} is installed; {:?} plays", id.backend, id.version, store.selected()));
        Ok(())
    };
    match installed() {
        Ok(()) => *ready = Some((root.to_owned(), true)),
        Err(err) => LOG.error(format!("not installed: {err}")),
    }
}

/// `FakeEngine.play(what)`: as Play does once the game is prepared, through the Dolphin manager's instance.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_FakeEngine_play<'l>(mut env: EnvUnowned<'l>, _: JClass<'l>, what: JString<'l>) {
    let what = env.with_env(|env| what.try_to_string(env)).resolve::<ThrowRuntimeExAndDefault>();
    tauri::async_runtime::spawn(async move {
        LOG.warn(format!("asked for: {what}"));
        if what == "stop" {
            // (Cloned: the lock is not held in the call.)
            let game = GAME.lock().unwrap().clone();
            match game {
                Some(game) => game.stop(),
                None => LOG.warn("this run of the launcher started no game"),
            }
            return;
        }
        let root = ROOT.lock().unwrap().clone();
        let (Some((root, _)), Some(engines)) = (root, engines()) else { return LOG.error("the launcher is not ready") };
        // As upstream's Play does, before anything else.
        let _ = engines.prepare(&root);
        install(&root);
        // (FakeEngine.kt's, or one that was added in Settings.)
        let Some(playing) = engines.store().and_then(|store| store.selected()).filter(|id| id.backend == ID) else {
            return LOG.error("another client is selected");
        };
        LOG.warn(format!("plays {} {}", playing.backend, playing.version));
        let program = root.join("versions").join(format!("v{}", playing.version)).join(MARKER_PROGRAM);
        let env = vec![("FAKE_ENGINE".to_owned(), what.clone()), ("FAKE_ENGINE_MS".to_owned(), "3000".to_owned())];
        let game = DolphinInstance::new(&program.to_string_lossy(), Vec::new(), SpawnOptions { env: Some(env), ..Default::default() });
        let name = what.clone();
        game.on_close(move |code, signal| {
            LOG.warn(format!("{name}: closed, code {code:?}, signal {signal:?}"));
            Box::pin(async {})
        });
        match game.start(None).await {
            Ok(()) => {
                LOG.warn(format!("{what}: started"));
                *GAME.lock().unwrap() = Some(game);
            }
            Err(err) => LOG.error(format!("{what}: not started: {err}")),
        }
    });
}
