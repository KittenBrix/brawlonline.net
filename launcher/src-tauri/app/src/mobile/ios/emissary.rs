//! iOS: EmissaryRecomp (and Dragoon, once ios.lock says it is tested) is built into the app (an app can't start another program), so Play starts
//! it in this process (engine_host.rs) rather than spawning it. The rest of the launcher sees an
//! ordinary install, which the versions' store writes (../engines.rs): `<emissary-recomp>/current.json`
//! names this app's version, whose program is an empty `WiiCompiled` marker with a manifest beside it.
//! There is no Dolphin either: PPO_DOLPHIN_PATH names a marker, so Play gets past the netplay Dolphin's
//! checks and on to EmissaryRecomp.

use super::engine_host::{engine, LinkedHost, DRAGOON, EMISSARY, HOST};
use crate::mobile::engines;
use ppo_core::Scope;
use ppo_emissary::emissary::{EmissaryRecomp, Probed};
use ppo_engine_seam::EnginesOptions;
use ppo_engines::backends::ios_registry;
use ppo_engines::{parse_tag, parse_version, Arch, EngineManifest, Os, SystemInfo, Version, VersionError};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const LOG: Scope = Scope::new("emissary/ios");

extern "C" {
    /// FilePicker.swift: the folders picked in earlier runs reachable again (their bookmarks).
    fn ppo_ios_restore_folder_access();
}

/// Before the launcher starts: the Dolphin marker the netplay set-up finds in place of a Dolphin.
pub fn set_up_process() {
    // SAFETY: no arguments; it only reads the app's own list of bookmarks.
    unsafe { ppo_ios_restore_folder_access() };
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    engines::without_dolphin(&home.join("Library/Application Support/no-dolphin-on-ios"));
}

/// The game clients, for the Dolphin manager's starts: here those built into the app. Their record is
/// kept in `user_data`.
pub fn register(user_data: &str) {
    let linked = linked_manifest().inspect_err(|err| LOG.error(format!("EmissaryRecomp: the built-in engine's version: {err}")));
    let dragoon = dragoon_manifest();
    engines::register(EnginesOptions {
        engines: Path::new(user_data).join("engines"),
        registry: ios_registry(dragoon.is_some()),
        system: system(),
        hosts: vec![(HOST.0.into(), HOST.1)],
        host: Arc::new(LinkedHost),
        linked: linked.ok().into_iter().chain(dragoon).collect(),
    });
}

fn system() -> SystemInfo {
    // One that can't be read is no reason to refuse to play: the app runs, so it is at least its deployment target.
    let os_version = super::system::os_version().and_then(|v| parse_version(&v).ok()).unwrap_or(Version::new(15, 0, 0));
    // The simulator stands for the device, whatever the Mac: its engine says itself that it can't play there.
    SystemInfo { os: Os::Ios, os_version, arch: Arch::Arm64, cpu_missing: Vec::new(), jit: false }
}

/// What the built-in engine plays: the features of the release it is built from.
fn linked_manifest() -> Result<EngineManifest, VersionError> {
    // The engine's release (EmissaryRecomp's tag), which the Xcode build reads from the engine library's
    // libEmissaryRecomp.json.
    let release = option_env!("PPO_IOS_EMISSARY_VERSION").map_or_else(|| format!("{}-ios", env!("CARGO_PKG_VERSION")), str::to_owned);
    let features = [
        ("readOnlyCard", true),
        ("core", true),
        ("playback", true),
        ("discImages", true),
        ("plusFamily", true),
        ("gameSwitch", false),
        ("snapshotMaker", false),
        ("saveContent", false),
        ("switchSnapshots", false),
        ("multiview", false),
    ];
    Ok(EngineManifest {
        backend: "emissary".into(),
        version: parse_tag(&release)?.0,
        core: parse_version(ppo_common::constants::app_version())?,
        host: HOST.0.into(),
        host_abi: HOST.1,
        library: String::new(),
        features: features.map(|(name, on)| (name.to_owned(), on)).into(),
        sha256: Default::default(),
    })
}

/// Dragoon, when it is linked into the app. It has no online core there ("core") and none of what the launcher asks of a
/// client for a match or a replay, so it plays alone. Its `core` is what the launcher compares with the others' for
/// online play, which it never gets to: the app's version.
fn dragoon_manifest() -> Option<EngineManifest> {
    let info = engine(DRAGOON).ok()?.info();
    let version = info.and_then(|info| info.version).unwrap_or_default();
    match (parse_tag(&version), parse_version(ppo_common::constants::app_version())) {
        (Ok((version, _)), Ok(core)) => Some(EngineManifest {
            backend: DRAGOON.into(),
            version,
            core,
            host: HOST.0.into(),
            host_abi: HOST.1,
            library: String::new(),
            features: [("discImages".to_owned(), true)].into(),
            sha256: Default::default(),
        }),
        (Err(err), _) | (_, Err(err)) => {
            LOG.error(format!("Dragoon: the built-in engine's version: {err}"));
            None
        }
    }
}

/// `em`'s install of the built-in engine, made once per folder (the netplay folder can move), and its
/// disc probe, which every EmissaryRecomp needs: the set-up makes a new one when the folder changes,
/// also for a folder it had before.
pub fn prepare(em: &EmissaryRecomp) {
    if engines::prepare(em) {
        follow_container(&Path::new(em.root()).join("game.json"));
    }
    em.set_probe(Arc::new(|_program: String, image: String, _signal| {
        Box::pin(async move {
            let probe = move || engine(EMISSARY).ok()?.probe_disc(Path::new(&image));
            let code = tokio::task::spawn_blocking(probe).await.ok().flatten().unwrap_or(-1);
            Probed { code: Some(code), line: format!("disc-probe: {}", if code == 0 { "reads it" } else { "can't read it" }) }
        })
    }));
}

/// The game files' record names the disc image by its path, which iOS moves with the app's data
/// folder on each update: it is taken to this one, as Settings' paths are (settings_manager.rs),
/// or the image would be prepared again at every update.
fn follow_container(record: &Path) {
    let Ok(home) = std::env::var("HOME") else { return };
    let Some(mut value) = std::fs::read(record).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else {
        return;
    };
    let Some(iso) = value.get("iso").and_then(|v| v.as_str()) else { return };
    let own = ppo_settings::settings_manager::own_containers(&home);
    let Some(moved) = ppo_settings::settings_manager::path_in_container(iso, &home, own) else { return };
    value["iso"] = serde_json::Value::String(moved);
    if let Ok(bytes) = serde_json::to_vec_pretty(&value) {
        let _ = std::fs::write(record, bytes);
    }
}
