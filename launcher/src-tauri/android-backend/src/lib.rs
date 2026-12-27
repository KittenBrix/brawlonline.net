//! The desktop launcher's whole backend in the Android app (docs/design/android-backend.md): the desktop's own
//! `install_modules.rs` and everything it sets up, unchanged, with the app in the place of the desktop's window.
//!
//! - `desktop.rs` (written by sync.py): the desktop's files taken in.
//! - `host.rs`: what those ask of the app around them.
//! - `engine.rs`: how a game starts and ends.
//! - `phone_play.rs`: a phone's own part in a start: its settings, and EmissaryRecomp.
//! - `profile.rs`: a phone's first start with it.
//! - `jni_api.rs`: the Java side.

include!("desktop.rs");
pub mod engine;
pub mod host;
mod jni_api;
pub mod own_settings;
pub mod phone_play;
pub mod profile;

use host::services::{Device, HostServices};
use host::{Host, Phone};
use profile::Folders;
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

const LOG: ppo_core::Scope = ppo_core::Scope::new("android");

/// What the app starts it with.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    /// The desktop version the app is (android.lock's appVersion).
    pub version: String,
    /// "en-US"
    pub locale: String,
    pub folders: Folders,
    /// The desktop's `resources` folder: what the app unpacked of it.
    pub resources: PathBuf,
    #[serde(default)]
    pub device: Device,
}

pub struct Backend {
    registry: ppo_ipc::Registry,
    engine: Arc<engine::Engine>,
    host: Arc<Host>,
    modules: Arc<install_modules::Modules>,
    runtime: tokio::runtime::Runtime,
    /// Dolphin's `User/Online`.
    online: PathBuf,
}

impl Backend {
    /// Once a process: it sets the process's environment, and the desktop's code keeps parts of itself in statics.
    pub fn new(start: Start, phone: Arc<dyn Phone>) -> Result<Backend, String> {
        use ppo_platform::startup::{prepare, StartInput, System};
        let folders = &start.folders;
        profile::first_start(folders)?;
        let made = |dir: PathBuf| std::fs::create_dir_all(&dir).map(|()| dir.clone()).map_err(|e| format!("{}: {e}", dir.display()));
        let (temp, documents) = (made(folders.cache.join("launcher"))?, made(folders.data.join("Documents"))?);

        let (bundle, dolphin) = engine::stand_in(&made(folders.launcher.join("engine"))?, &start.version)?;
        for (name, value) in [
            ("PPO_DOLPHIN_PATH", dolphin.as_os_str()),
            ("PPO_BUNDLED_DOLPHIN", bundle.as_os_str()),
            ("HOME", folders.data.as_os_str()),
            ("TMPDIR", temp.as_os_str()),
            // Skins never reach an online match (../android/src/lib.rs says how).
            ("PPO_SKINS_ONLINE", "0".as_ref()),
        ] {
            std::env::set_var(name, value);
        }

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("launcher")
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let _in = runtime.enter();
        let input = StartInput {
            identity: ppo_platform::AppIdentity { packaged: true, version: start.version.clone(), resources: Some(start.resources.clone()) },
            argv: vec!["BrawlOnline".into()],
            node_env_development: false,
            debug_prod: false,
        };
        let env = |name: &str| std::env::var(name).ok();
        let paths = ppo_platform::paths::SystemPaths {
            home: folders.data.clone(),
            app_data: temp.clone(),
            temp,
            desktop: documents.clone(),
            documents: documents.clone(),
            downloads: documents.clone(),
            videos: documents,
            exe: folders.launcher.join("engine").join("BrawlOnline"),
        };
        let cwd = folders.launcher.clone();
        let system = System { platform: ppo_core::Platform::current(), paths, locale: start.locale.clone(), cwd, env: &env, os_release_file: None };
        let mut prepared = prepare(&input, system).map_err(|e| e.to_string())?;
        // The desktop's own name for it is "<app data>/Brawl Online"; the phone's files are in this one already.
        prepared.app.paths.user_data = folders.launcher.clone();
        prepared.app.paths.logs = made(folders.launcher.join("logs"))?;

        let services = Arc::new(HostServices {
            app_info: prepared.app.clone(),
            phone: phone.clone(),
            device: start.device.clone(),
            test_mode_active: false,
            node_env_production: true,
            launcher_dir: folders.launcher.clone(),
            ready: host::ready::WhenReady::new(),
            art: Default::default(),
        });
        let engine = engine::Engine::new(phone.clone(), dolphin, runtime.handle().clone());
        ppo_dolphin::in_app::register(engine.clone());

        // As the desktop's main.rs: the modules, the events' way out, then ready.
        let mut registry = ppo_ipc::Registry::new();
        let events = Arc::new(install_modules::AppEvents::default());
        let to_pages = ppo_ipc::Events::new(events.clone());
        let modules = install_modules::install(&mut registry, to_pages, &services, prepared.flags, install_modules::Start::First);
        let modules = Arc::new(modules.map_err(|e| e.to_string())?);
        let nothing = phone_play::none_installed(folders.launcher.join("engine/emissary-recomp"));
        modules.dolphin.set_emissary(Arc::new(move || nothing.clone()));
        engine.set_play(phone_play::PhonePlay::new(phone.clone(), modules.settings.clone(), folders.data.clone()));
        let host = Arc::new(Host { shutdown: shutdown::Shutdown::new(), phone });
        events.set_host(&host);
        install_modules::add_quit_steps(&host, &modules);
        services.ready.set();
        ppo_database::start::MAIN_LOOP.release();
        ppo_database::start::DRIVER.release();
        // The changelog's version, as life.rs notes it before the window.
        if let Err(e) = runtime.block_on(ppo_platform::changelog_version::note_launch_version(&modules.settings, &start.version)) {
            LOG.error(format!("{}: {}", e.name, e.message));
        }
        drop(_in);
        Ok(Backend { registry, engine, host, modules, runtime, online: start.folders.data.join("User/Online") })
    }

    /// Whether it answers the call.
    pub fn answers(&self, name: &str) -> bool {
        self.registry.has(name) || self.registry.has_sync(name)
    }

    /// A call's answer. Blocks: the app calls it on a thread of its own. None: the desktop's backend knows no such call.
    pub fn invoke(&self, name: &str, payload: Value) -> Option<Result<Value, String>> {
        let _in = self.runtime.enter();
        // (The page's sendSync, which the app answers without it waiting for anything else.)
        if let Some(answer) = self.registry.invoke_sync(name) {
            return Some(answer.map_err(|e| e.message));
        }
        let payload = if name == "updateSettings" {
            if let Err(e) = own_settings::tell_game(&payload, &self.online) {
                LOG.warn(format!("the running game was not told of a setting: {e}"));
            }
            own_settings::placed(payload)
        } else {
            payload
        };
        let answer = self.registry.invoke(name, payload)?;
        let answer = self.runtime.block_on(answer).map_err(|e| e.message);
        Some(answer.map(|answer| match self.engine.play() {
            Some(play) => play.told(answer),
            None => answer,
        }))
    }

    /// The game that `startGame` named `run` ended.
    pub fn game_ended(&self, run: u64, code: i64) {
        self.engine.ended(run, code);
    }

    /// The app goes to the background, where Android may end it with no further word: what is on its way is written.
    pub fn save(&self) {
        let settings = self.modules.settings.clone();
        if settings.is_saving() {
            let saved = async { tokio::time::timeout(std::time::Duration::from_secs(5), settings.when_saved()).await };
            let _ = self.runtime.block_on(saved);
        }
    }

    pub fn host(&self) -> &Arc<Host> {
        &self.host
    }
}
