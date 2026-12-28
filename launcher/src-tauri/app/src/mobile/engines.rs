//! iOS and Android: the game clients the app hosts itself (docs/mobile-backends.md): which there are,
//! the versions of them, and the one engine upstream's launcher sees. The system's own folder says how
//! a game is hosted and what is built in; the work is ppo-engine-seam's, whose tests run on any machine.

use ppo_core::Scope;
use ppo_emissary::emissary::EmissaryRecomp;
use ppo_engine_seam::{Engines, EnginesOptions};
use ppo_engines::StartUp;
use std::path::Path;
use std::sync::OnceLock;

const LOG: Scope = Scope::new("engines");

static ENGINES: OnceLock<Engines> = OnceLock::new();

/// The clients, once the app started ([`register`]).
pub fn engines() -> Option<&'static Engines> {
    ENGINES.get()
}

/// This app has no Dolphin. To be called before the launcher starts. The netplay set-up still checks that there
/// is one before it goes on to EmissaryRecomp: it finds an empty file, `marker`.
pub fn without_dolphin(marker: &Path) {
    ppo_common::constants::dolphin_absent::set_dolphin_absent();
    if let Some(dir) = marker.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if !marker.exists() {
        let _ = std::fs::write(marker, b"");
    }
    std::env::set_var("PPO_DOLPHIN_PATH", marker);
}

/// This app has a Dolphin, as a client of its own: `dir` is where the launcher finds it (ppo_engine_seam::dolphin). To
/// be called before the launcher starts. `tool`: its DolphinTool, the one program of it that can be run, which reads
/// files out of a disc image.
#[cfg(target_os = "android")]
pub fn with_dolphin(dir: &Path, version: &ppo_engines::Version, tool: &Path) -> std::io::Result<()> {
    let program = ppo_engine_seam::dolphin::stand_in(dir, version)?;
    ppo_common::constants::dolphin_absent::set_dolphin_programs_absent();
    match ppo_engine_seam::dolphin::link_tool(dir, tool) {
        Ok(true) => ppo_common::constants::dolphin_absent::set_dolphin_tool_there(),
        // (No log yet.)
        Ok(false) => eprintln!("[warn] This app has no DolphinTool at {}", tool.display()),
        Err(err) => eprintln!("[error] The app's DolphinTool can't be used: {err}"),
    }
    std::env::set_var("PPO_DOLPHIN_PATH", program);
    std::env::set_var("PPO_BUNDLED_DOLPHIN", dir);
    Ok(())
}

/// Makes the clients the Dolphin manager's in-app engine, once, before anything can be played.
pub fn register(options: EnginesOptions) {
    let engines = ENGINES.get_or_init(|| Engines::new(options));
    ppo_engine_seam::register(engines.dispatcher().clone());
}

/// `em`'s folder plays the selected version, and `em` looks for no releases of its own (they would undo
/// a pin). To be called for every EmissaryRecomp before it is used. true: the folder is new to this run.
pub fn prepare(em: &EmissaryRecomp) -> bool {
    em.set_releases_managed_outside(true);
    let root = em.root();
    let Some(ready) = engines().and_then(|engines| engines.prepare(Path::new(root))) else { return false };
    match ready {
        Ok(StartUp::Moved { from, to, why }) => {
            let from = from.map_or("none".to_owned(), |from| format!("{} {}", from.backend, from.version));
            LOG.info(format!("{root} plays {} {} (before: {from}; {})", to.backend, to.version, why.unwrap_or_default()));
        }
        Ok(StartUp::Unusable { why }) => LOG.error(format!("{root}: no installed game client can be used: {why}")),
        Ok(StartUp::Nothing | StartUp::Kept(_)) => {}
        Err(err) => LOG.error(format!("{root}: the game client's install could not be written: {err}")),
    }
    true
}
