//! One app's game clients: the dispatcher and, for the netplay folder in use, the store.

// ppo_common::fs_stat (clippy.toml) is for Windows drives; what is here runs on phones.
#![allow(clippy::disallowed_methods)]

use ppo_engines::{
    BackendStatus, Dispatcher, DispatcherOptions, EngineHost, EngineId, EngineManifest, Registry, StartUp, Store, StoreError, StoreOptions, SystemInfo,
    Usable, Version, MANIFEST_FILE,
};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// As emissary.rs has it (`ensure_portable_root`).
const PORTABLE_TEXT: &str = "Brawl Online's EmissaryRecomp: settings, saves and logs stay in the UserData folder next to this file.\n";

pub struct EnginesOptions {
    /// `<userData>/engines`.
    pub engines: PathBuf,
    pub registry: Registry,
    pub system: SystemInfo,
    /// The kinds of host `host` is (a manifest's `host` and `hostAbi`).
    pub hosts: Vec<(String, u32)>,
    pub host: Arc<dyn EngineHost>,
    /// The versions built into the app (iOS), one of a client. Each is then the only one of its client: another
    /// one's manifest, an earlier build's, would start this one under a wrong name.
    pub linked: Vec<EngineManifest>,
}

pub struct Engines {
    engines: PathBuf,
    registry: Registry,
    system: SystemInfo,
    hosts: Vec<(String, u32)>,
    linked: Vec<EngineManifest>,
    dispatcher: Arc<Dispatcher>,
    /// The folder made ready last, and its store.
    current: Mutex<Option<(PathBuf, Arc<Store>)>>,
}

impl Engines {
    pub fn new(options: EnginesOptions) -> Engines {
        let EnginesOptions { engines, registry, system, hosts, host, linked } = options;
        let dispatcher = Arc::new(Dispatcher::new(DispatcherOptions {
            engines: engines.clone(),
            registry: registry.clone(),
            system: system.clone(),
            hosts: hosts.clone(),
            host,
        }));
        Engines { engines, registry, system, hosts, linked, dispatcher, current: Mutex::default() }
    }

    pub fn dispatcher(&self) -> &Arc<Dispatcher> {
        &self.dispatcher
    }

    /// The clients this app knows, and whether each runs on this device.
    pub fn clients(&self) -> Vec<BackendStatus> {
        self.registry.statuses(&self.system)
    }

    /// Whether a version that isn't here yet could be used: its client is known and runs on this device.
    pub fn check_offer(&self, backend: &str, version: &Version) -> Usable {
        self.registry.check_offer(backend, version, &self.system)
    }

    /// `<userData>/engines`.
    pub fn folder(&self) -> &Path {
        &self.engines
    }

    /// One version is built into the app (iOS): there is nothing to choose between.
    pub fn is_linked(&self) -> bool {
        self.linked.len() == 1
    }

    /// The app has its clients built in, one or more (iOS): it takes no others.
    pub fn takes_no_packs(&self) -> bool {
        !self.linked.is_empty()
    }

    /// The versions, once a folder was made ready.
    pub fn store(&self) -> Option<Arc<Store>> {
        self.current().as_ref().map(|(_, store)| store.clone())
    }

    /// Makes `root`, upstream's `<netplay>/emissary-recomp`, play the selected version. To be called
    /// before every use of it: only a folder other than the last one is looked at (the netplay folder
    /// can move). None: nothing to do, or a game runs. After that or an Err, the next call looks again.
    pub fn prepare(&self, root: &Path) -> Option<Result<StartUp, StoreError>> {
        let mut current = self.current();
        if current.as_ref().is_some_and(|(ready, _)| ready == root) || self.dispatcher.running() {
            return None;
        }
        let dispatcher = self.dispatcher.clone();
        let store = Arc::new(Store::new(StoreOptions {
            engines: self.engines.clone(),
            marker: root.to_owned(),
            registry: self.registry.clone(),
            system: self.system.clone(),
            hosts: self.hosts.clone(),
            running: Arc::new(move || dispatcher.running()),
        }));
        let ready = self.make_ready(root, &store);
        *current = ready.is_ok().then(|| (root.to_owned(), store));
        Some(ready)
    }

    fn make_ready(&self, root: &Path, store: &Store) -> Result<StartUp, StoreError> {
        portable_root(root).map_err(|e| StoreError::Io(format!("{}: {e}", root.display())))?;
        for linked in &self.linked {
            self.install_linked(store, linked)?;
        }
        store.start_up()
    }

    /// The app's own version takes the place of the one an earlier build of the app had. (The store's
    /// start-up then moves the choice to it.)
    fn install_linked(&self, store: &Store, linked: &EngineManifest) -> Result<(), StoreError> {
        let id = EngineId::from(linked);
        // It has no files of its own; no client's id starts with a dot.
        let source = self.engines.join(".linked");
        let write = || {
            for entry in fs::read_dir(self.engines.join(&id.backend)).into_iter().flatten().flatten() {
                if entry.file_name().to_str() != Some(&id.version.to_string()) {
                    fs::remove_dir_all(entry.path())?;
                }
            }
            fs::create_dir_all(&source)?;
            fs::write(source.join(MANIFEST_FILE), linked.to_json())
        };
        write().map_err(|e| StoreError::Io(format!("{}: {e}", self.engines.display())))?;
        let installed = store.install(&source);
        let _ = fs::remove_dir_all(&source);
        installed.map(|_| ())
    }

    fn current(&self) -> MutexGuard<'_, Option<(PathBuf, Arc<Store>)>> {
        self.current.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// `portable.txt` and UserData, as a download's install makes them: the client looks for its settings,
/// saves and logs below the first `portable.txt` above its program.
fn portable_root(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root.join("UserData"))?;
    match fs::File::create_new(root.join("portable.txt")) {
        Ok(mut file) => file.write_all(PORTABLE_TEXT.as_bytes()),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(err),
    }
}
