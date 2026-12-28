//! How a game is hosted: in the launcher's process (iOS), in one of its own (Android), as a program
//! (desktop). docs/mobile-backends.md, section 3.4.

use crate::EngineManifest;
use std::path::PathBuf;

/// Told the game's exit code, once. (The same type as upstream's `ppo_dolphin::in_app::OnExit`.)
pub type OnExit = Box<dyn FnOnce(i64) + Send>;

/// One start of a game, checked and prepared by the [`Dispatcher`](crate::Dispatcher).
#[derive(Debug, Clone)]
pub struct Launch {
    pub manifest: EngineManifest,
    /// The version's folder in the store, which the manifest's paths are from.
    pub folder: PathBuf,
    /// The portable root's UserData: settings, saves, logs, and this start's `launch.env`.
    pub data_dir: PathBuf,
    /// The variables in `launch.env`, for a host that passes them on itself.
    pub env: Vec<(String, String)>,
    pub args: Vec<String>,
    /// Show the touch controls: not in a replay or a spectated game, where nothing is played.
    pub touch: bool,
}

/// What starts and ends games on one platform. The dispatcher asks for one game at a time.
pub trait EngineHost: Send + Sync {
    /// Starts the game. After an Ok, `on_exit` is called once however the game ends (its own exit, a
    /// crash, [`stop`](Self::stop)), with a code other than 0 when it has none of its own. It is called
    /// from a thread the launcher's own work may run on (the app's: one of its async runtime). An Err is
    /// why the game couldn't start, as the user is shown it; `on_exit` is then dropped.
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String>;

    /// Ends the game; its exit follows. false: nothing ran. `on_exit` must not be called inside this
    /// call, nor waited for: upstream's DolphinInstance holds the lock its exit takes.
    fn stop(&self) -> bool;

    /// A game runs, also one an earlier run of the launcher started.
    fn running(&self) -> bool;

    /// Variables of the host's own for this start, each used where the launcher set none of that name.
    fn default_env(&self, _launch: &Launch) -> Vec<(String, String)> {
        Vec::new()
    }
}
