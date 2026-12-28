//! The one engine upstream's launcher sees (its `in_app` seam) in front of every client.
//! docs/mobile-backends.md, section 3.3.
//!
//! [`Dispatcher`] has the methods of upstream's `InAppEngine` with their signatures; the trait itself is
//! implemented where that crate is known (ppo-engine-seam), not here.

// As in store.rs.
#![allow(clippy::disallowed_methods)]

use crate::store::version_folder;
use crate::{EngineHost, EngineManifest, Launch, OnExit, Registry, SystemInfo, Usable, MANIFEST_FILE};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

/// The start's variables, in the data folder: a game that isn't spawned can't be given them.
pub const LAUNCH_ENV: &str = "launch.env";

/// Set when a replay or a spectated game is played (upstream's emissary_launch.rs).
const PLAYBACK_VARIABLE: &str = "BRAWL_ONLINE_REPLAY_COMM";

/// How many runs' log folders stay when a game starts; each can be ~100 MB.
const KEPT_RUN_LOGS: usize = 5;

pub struct DispatcherOptions {
    /// `<userData>/engines`, as the store's.
    pub engines: PathBuf,
    pub registry: Registry,
    pub system: SystemInfo,
    /// The kinds of host `host` is (a manifest's `host` and `hostAbi`), as the store's.
    pub hosts: Vec<(String, u32)>,
    pub host: Arc<dyn EngineHost>,
}

pub struct Dispatcher {
    options: DispatcherOptions,
    session: Arc<Mutex<Session>>,
}

/// The game that runs, from its start until its exit is reported.
#[derive(Default)]
struct Session {
    /// Counts the starts, so the exit of one that failed is never taken for a later one's.
    number: u64,
    on_exit: Option<OnExit>,
}

impl Session {
    fn take(&mut self, number: u64) -> Option<OnExit> {
        if self.number == number {
            self.on_exit.take()
        } else {
            None
        }
    }
}

impl Dispatcher {
    pub fn new(options: DispatcherOptions) -> Dispatcher {
        Dispatcher { options, session: Arc::default() }
    }

    /// The program stands for an installed version: a manifest that can be read lies beside it. One this
    /// launcher doesn't understand counts too, so that `start` says why instead of upstream spawning the
    /// empty marker.
    pub fn handles(&self, executable_path: &str) -> bool {
        fs::File::open(manifest_beside(executable_path)).is_ok_and(|f| f.metadata().is_ok_and(|m| m.is_file()))
    }

    /// Starts the version `executable_path` stands for. `on_exit` is told once when the game ends; never
    /// after an Err, which is why it couldn't start, as the user is shown it.
    pub fn start(&self, executable_path: &str, env: &[(String, String)], args: &[String], on_exit: OnExit) -> Result<(), String> {
        let path = manifest_beside(executable_path);
        let json = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest = EngineManifest::parse(&json).map_err(|e| e.to_string())?;
        let DispatcherOptions { engines, registry, system, hosts, host } = &self.options;
        let folder = version_folder(engines, &(&manifest).into());
        let usable = registry.check_hosted(&manifest, system, hosts).and_then(|| registry.check_files(&manifest, &folder));
        if let Usable::No(why) = usable {
            return Err(why);
        }

        // Claimed before anything is changed under a game that runs (its data folder, its launch.env).
        // (No lock is held while the host is called: it may report an exit while it starts.)
        let title = registry.title(&manifest.backend, &manifest.version);
        let already = || format!("{title} could not start: a game is already running.");
        let number = {
            let mut session = lock(&self.session);
            if session.on_exit.is_some() {
                return Err(already());
            }
            session.number += 1;
            session.on_exit = Some(on_exit);
            session.number
        };
        let started = if host.running() {
            Err(already())
        } else {
            prepare(host.as_ref(), executable_path, manifest, folder, env, args).and_then(|launch| {
                let session = self.session.clone();
                let report = move |code| {
                    // (Taken first, and the lock let go of: the launcher may start the next game from it.)
                    let on_exit = lock(&session).take(number);
                    if let Some(on_exit) = on_exit {
                        on_exit(code);
                    }
                };
                host.start(launch, Box::new(report))
            })
        };
        if started.is_err() {
            lock(&self.session).take(number);
        }
        started
    }

    /// Ends the game; its exit follows through `on_exit`. false: nothing ran.
    pub fn stop(&self) -> bool {
        self.options.host.stop()
    }

    /// A game runs, or its exit is still to be reported. (The store's `running`.)
    pub fn running(&self) -> bool {
        let claimed = lock(&self.session).on_exit.is_some();
        claimed || self.options.host.running()
    }
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn manifest_beside(executable_path: &str) -> PathBuf {
    Path::new(executable_path).with_file_name(MANIFEST_FILE)
}

/// The data folder made ready for this start, and what the host is told.
fn prepare(
    host: &dyn EngineHost,
    executable_path: &str,
    manifest: EngineManifest,
    folder: PathBuf,
    env: &[(String, String)],
    args: &[String],
) -> Result<Launch, String> {
    let root = portable_root(Path::new(executable_path)).ok_or_else(|| format!("no portable root above {executable_path}"))?;
    let data_dir = root.join("UserData");
    fs::create_dir_all(&data_dir).map_err(|e| format!("{}: {e}", data_dir.display()))?;
    prune_run_logs(&data_dir.join("Logs"), KEPT_RUN_LOGS);
    let touch = !env.iter().any(|(name, _)| name == PLAYBACK_VARIABLE);
    let mut launch = Launch { manifest, folder, data_dir, env: env.to_vec(), args: args.to_vec(), touch };
    for (name, value) in host.default_env(&launch) {
        if !launch.env.iter().any(|(set, _)| *set == name) {
            launch.env.push((name, value));
        }
    }
    write_launch_env(&launch.data_dir, &launch.env).map_err(|e| format!("{LAUNCH_ENV}: {e}"))?;
    Ok(launch)
}

/// The portable root above `program` (its `portable.txt`), looked for as far up as the engine looks.
fn portable_root(program: &Path) -> Option<&Path> {
    program.ancestors().skip(1).take(5).find(|dir| dir.join("portable.txt").is_file())
}

/// A line for each variable, in place of the last start's.
fn write_launch_env(data_dir: &Path, env: &[(String, String)]) -> io::Result<()> {
    let mut lines = String::new();
    for (name, value) in env {
        // It would set another variable.
        if name.contains(['\n', '\r', '=']) || value.contains(['\n', '\r']) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{name:?} can't be written on one line")));
        }
        lines.push_str(&format!("{name}={value}\n"));
    }
    fs::write(data_dir.join(LAUNCH_ENV), lines)
}

/// Every run writes a log folder: the newest `keep` stay. One that can't be deleted is left.
fn prune_run_logs(logs: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(logs) else { return };
    let mut runs: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), e.path()))
        .collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.0));
    for (_, dir) in runs.into_iter().skip(keep) {
        let _ = fs::remove_dir_all(dir);
    }
}
