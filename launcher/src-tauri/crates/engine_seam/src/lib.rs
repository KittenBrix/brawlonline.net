//! The game clients' [`Dispatcher`] as the engine upstream's launcher asks before it spawns a program
//! (`ppo_dolphin::in_app`), and the versions' store behind the folder upstream takes for its own
//! install ([`Engines`]). Fork-only; the design is docs/mobile-backends.md, sections 3.2 and 3.3.

pub mod dolphin;
pub mod download;
mod engines;
pub mod pack;
pub mod releases;
pub mod settings;

pub use engines::{Engines, EnginesOptions};
use ppo_dolphin::in_app::{self, InAppEngine, OnExit};
use ppo_engines::Dispatcher;
use std::sync::Arc;

/// (Neither the trait nor the dispatcher is this crate's.)
struct Seam(Arc<Dispatcher>);

impl InAppEngine for Seam {
    fn handles(&self, executable_path: &str) -> bool {
        self.0.handles(executable_path)
    }

    fn start(&self, executable_path: &str, env: &[(String, String)], args: &[String], on_exit: OnExit) -> Result<(), String> {
        self.0.start(executable_path, env, args, on_exit)
    }

    fn stop(&self) -> bool {
        self.0.stop()
    }
}

/// Makes `dispatcher` the launcher's engine, once at start: upstream keeps the first one registered.
pub fn register(dispatcher: Arc<Dispatcher>) {
    in_app::register(Arc::new(Seam(dispatcher)));
}
