//! Android: the game clients are libraries of the versions' store (../engines.rs), which run in a process of the
//! game's own (engine_host.rs). A Dolphin that was built into the APK is one more; without it, PPO_DOLPHIN_PATH names a
//! marker, as on iOS.

use super::engine_host::{is_sdl, probe_disc, ProcessHost, HOSTS};
use crate::mobile::engines;
use ppo_emissary::emissary::{EmissaryRecomp, Probed};
use ppo_emissary::host_cpu::host_missing_cpu_features_here;
use ppo_engine_seam::EnginesOptions;
use ppo_engines::backends::default_registry;
use ppo_engines::{parse_version, HostProbe, SystemInfo, SystemProbe, Version};
use std::path::Path;
use std::sync::Arc;

/// Before the launcher starts. PPO_ANDROID_DOLPHIN: the version of the Dolphin in this APK, PPO_ANDROID_DOLPHIN_TOOL: its
/// DolphinTool (LauncherStart.kt).
pub fn set_up_process() {
    let files = super::files();
    if let Some(version) = std::env::var("PPO_ANDROID_DOLPHIN").ok().and_then(|version| parse_version(&version).ok()) {
        let tool = std::env::var_os("PPO_ANDROID_DOLPHIN_TOOL").unwrap_or_default();
        match engines::with_dolphin(&files.join("dolphin"), &version, Path::new(&tool)) {
            Ok(()) => return,
            // (No log yet.)
            Err(err) => eprintln!("[error] The app's Dolphin can't be used: {err}"),
        }
    }
    engines::without_dolphin(&files.join("no-dolphin"));
}

/// The game clients, for the Dolphin manager's starts. Their versions are kept in `user_data`.
pub fn register(user_data: &str) {
    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut options = EnginesOptions {
        engines: Path::new(user_data).join("engines"),
        registry: default_registry(),
        system: system(),
        hosts: HOSTS.map(|(kind, abi)| (kind.to_owned(), abi)).into(),
        host: Arc::new(ProcessHost),
        linked: Vec::new(),
    };
    #[cfg(debug_assertions)]
    super::fake_engine::add(&mut options);
    super::packs::register(&options.engines);
    engines::register(options);
}

fn system() -> SystemInfo {
    // One that can't be read is no reason to refuse to play: the app runs, so it is at least its minSdk (30).
    let os_version = super::system::os_version().and_then(|v| parse_version(&v).ok()).unwrap_or(Version::new(11, 0, 0));
    HostProbe { os_version, cpu_missing: host_missing_cpu_features_here() }.read()
}

/// `em` plays the selected version, whose library is asked whether it reads a disc image in place.
pub fn prepare(em: &EmissaryRecomp) {
    engines::prepare(em);
    #[cfg(debug_assertions)]
    super::fake_engine::install(Path::new(em.root()));
    em.set_probe(Arc::new(|_marker: String, image: String, _signal| {
        Box::pin(async move { tokio::task::spawn_blocking(move || probe(&image)).await.unwrap_or_else(|_| unanswered("the question failed")) })
    }));
}

pub fn probe(image: &str) -> Probed {
    let Some(store) = engines::engines().and_then(|engines| engines.store()) else { return unanswered("no client is set up") };
    let Some(selected) = store.list(None).into_iter().find(|version| version.selected) else { return unanswered("no client is installed") };
    if !is_sdl(&selected.manifest) {
        return Probed { code: Some(-1), line: "disc-probe: this client can't be asked".to_owned() };
    }
    let library = store.folder(&(&selected.manifest).into()).join(&selected.manifest.library);
    match probe_disc(&library, image) {
        Some(code) => Probed { code: Some(code), line: format!("disc-probe: {}", if code == 0 { "reads it" } else { "can't read it" }) },
        None => unanswered("no answer"),
    }
}

/// (No code: it is asked again the next time.)
fn unanswered(why: &str) -> Probed {
    Probed { code: None, line: format!("disc-probe: {why}") }
}
