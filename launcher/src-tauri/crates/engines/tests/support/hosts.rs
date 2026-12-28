//! Hosts for the dispatcher's tests: one that only notes what it is told, and one that spawns a program.

use ppo_engines::{EngineHost, Launch, OnExit};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Starts nothing: the test ends the game itself.
#[derive(Default)]
pub struct FakeHost {
    /// What it was asked to start, also when it refused.
    pub launches: Mutex<Vec<Launch>>,
    /// The next starts fail for this reason.
    pub refuse: Mutex<Option<String>>,
    /// A refused start's `on_exit` is kept here, as by a host whose start was given up on too late.
    pub abandoned: Mutex<Option<OnExit>>,
    /// A game the dispatcher didn't start runs.
    pub leftover: AtomicBool,
    pub env: Vec<(String, String)>,
    pub on_exit: Mutex<Option<OnExit>>,
}

impl FakeHost {
    /// The running game ends with `code`.
    pub fn end(&self, code: i64) {
        let on_exit = self.on_exit.lock().unwrap().take().expect("a game runs");
        on_exit(code);
    }

    pub fn last(&self) -> Launch {
        self.launches.lock().unwrap().last().expect("a start").clone()
    }
}

impl EngineHost for FakeHost {
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String> {
        self.launches.lock().unwrap().push(launch);
        if let Some(why) = self.refuse.lock().unwrap().clone() {
            *self.abandoned.lock().unwrap() = Some(on_exit);
            return Err(why);
        }
        *self.on_exit.lock().unwrap() = Some(on_exit);
        Ok(())
    }

    fn stop(&self) -> bool {
        let on_exit = self.on_exit.lock().unwrap().take();
        on_exit.map(|on_exit| std::thread::spawn(move || on_exit(15))).is_some()
    }

    fn running(&self) -> bool {
        self.leftover.load(Ordering::SeqCst) || self.on_exit.lock().unwrap().is_some()
    }

    fn default_env(&self, _launch: &Launch) -> Vec<(String, String)> {
        self.env.clone()
    }
}

/// Where the spawned program finds its `launch.env`.
pub const DATA_DIR: &str = "PPO_TEST_DATA_DIR";
/// A program that ended without a code (a signal).
pub const NO_CODE: i64 = -1;

/// Spawns a program. (The program and its arguments are the test's, not the version's library.)
pub struct SpawnHost {
    program: std::path::PathBuf,
    args: Vec<String>,
    child: Arc<Mutex<Option<Child>>>,
}

impl SpawnHost {
    pub fn new(program: std::path::PathBuf, args: &[&str]) -> SpawnHost {
        SpawnHost { program, args: args.iter().map(|a| (*a).to_owned()).collect(), child: Arc::default() }
    }
}

impl EngineHost for SpawnHost {
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String> {
        let mut command = Command::new(&self.program);
        command.args(&self.args).env(DATA_DIR, &launch.data_dir);
        let child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        *self.child.lock().unwrap() = Some(child);
        let running = self.child.clone();
        std::thread::spawn(move || {
            let code = loop {
                let mut child = running.lock().unwrap();
                if let Some(status) = child.as_mut().unwrap().try_wait().unwrap() {
                    *child = None;
                    break status.code().map_or(NO_CODE, i64::from);
                }
                drop(child);
                std::thread::sleep(Duration::from_millis(5));
            };
            on_exit(code);
        });
        Ok(())
    }

    fn stop(&self) -> bool {
        self.child.lock().unwrap().as_mut().is_some_and(|child| child.kill().is_ok())
    }

    fn running(&self) -> bool {
        self.child.lock().unwrap().is_some()
    }
}
