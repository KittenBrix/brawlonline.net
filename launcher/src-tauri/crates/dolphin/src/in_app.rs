//! A game engine built into the launcher's own process, started in place of a program (iOS: an app
//! can't start another, so EmissaryRecomp is linked into it). The app registers it at start; a
//! DolphinInstance whose program the engine answers for starts it instead of spawning, and its exit
//! is the instance's close, as a process's would be.

use std::sync::{Arc, OnceLock};

/// Told the engine's exit code, once.
pub type OnExit = Box<dyn FnOnce(i64) + Send>;

pub trait InAppEngine: Send + Sync {
    /// This is the engine's program: the path a DolphinInstance would spawn.
    fn handles(&self, executable_path: &str) -> bool;
    /// Starts it as `executable_path` would be, with the environment and arguments a spawned
    /// program would have; `on_exit` is told when it ends. An Err is why it couldn't start (one
    /// runs already, say).
    fn start(&self, executable_path: &str, env: &[(String, String)], args: &[String], on_exit: OnExit) -> Result<(), String>;
    /// Ends it (the launcher closing the game); its exit follows. false: nothing ran.
    fn stop(&self) -> bool;
}

static ENGINE: OnceLock<Arc<dyn InAppEngine>> = OnceLock::new();

/// The app's engine, once at start.
pub fn register(engine: Arc<dyn InAppEngine>) {
    let _ = ENGINE.set(engine);
}

/// The registered engine, when it answers for `executable_path`.
pub fn engine_for(executable_path: &str) -> Option<Arc<dyn InAppEngine>> {
    ENGINE.get().filter(|engine| engine.handles(executable_path)).cloned()
}
