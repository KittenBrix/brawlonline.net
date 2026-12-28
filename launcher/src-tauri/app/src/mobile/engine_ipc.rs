//! iOS and Android: Settings > Game client's channels (docs/mobile-backends.md, section 7). The page asks, the
//! store ([`engines`]) answers; what each channel says is ppo-engine-seam's `settings` module, whose tests run
//! on any machine. Registered with the controller channels (menu_input.rs), so no upstream file names it.
//!
//! * `engines:list` -> the state: clients (usable or not, why), installed versions, offers.
//! * `engines:select`, `engines:preview`, `engines:leavePreview`, `engines:revert`, `engines:pin`,
//!   `engines:unpin`, `engines:install`, `engines:refresh` -> `{ ok, message, state }`: a refusal is an answer, with
//!   the reason and the state.
//! * `engines:sideload` `{ folder }` -> the same, after the system's picker: a pack of the player's own.
//! * `engines:progress` -> `{ download }`: the one under way, or null. `engines:cancel` stops it.

use crate::dialog::{show_open_dialog, FileFilter, OpenDialogOptions};
use crate::mobile::engines::engines;
use ppo_engine_seam::settings::{self, NoPacks, Outcome, Packs, Pick};
use ppo_ipc::{IpcError, IpcResult, Registry};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Where versions that are not installed come from.
pub struct Sources {
    pub packs: Arc<dyn Packs>,
    /// The system's name of this device's processor.
    pub abi: &'static str,
    /// Where the picker leaves its copies of what the player chose, which are of no use once installed.
    pub copies: Option<PathBuf>,
}

static SOURCES: OnceLock<Sources> = OnceLock::new();

/// Until they are set, there are none (iOS: its client is built in).
pub fn set_sources(sources: Sources) {
    let _ = SOURCES.set(sources);
}

fn packs() -> Arc<dyn Packs> {
    SOURCES.get().map_or_else(|| Arc::new(NoPacks) as Arc<dyn Packs>, |sources| sources.packs.clone())
}

/// Off the async threads: the store reads and writes files, and a pack's download takes a while.
async fn run<T: Send + 'static>(work: impl FnOnce(&ppo_engine_seam::Engines, &dyn Packs) -> T + Send + 'static) -> IpcResult<T> {
    let Some(engines) = engines() else {
        return Err(IpcError::new("The game clients are not set up yet."));
    };
    let packs = packs();
    tauri::async_runtime::spawn_blocking(move || work(engines, packs.as_ref()))
        .await
        .map_err(|e| IpcError::new(format!("The game client's settings failed: {e}")))
}

#[derive(serde::Deserialize)]
struct Sideload {
    /// An unpacked pack, not a zip.
    folder: bool,
}

async fn sideload(what: Sideload) -> IpcResult<Outcome> {
    let Some(sources) = SOURCES.get() else {
        // (It says that the client is built in.)
        return run(|e, p| settings::sideload(e, p, Path::new(""), "")).await;
    };
    let mut options = OpenDialogOptions { title: Some("Add a game client".into()), ..Default::default() };
    if what.folder {
        options.properties = vec!["openDirectory".into()];
    } else {
        options.properties = vec!["openFile".into()];
        options.filters = vec![FileFilter { name: "Game client".into(), extensions: vec!["zip".into()] }];
    }
    let Some(path) = show_open_dialog(options).await.file_paths.into_iter().next().map(PathBuf::from) else {
        return run(|e, p| Outcome { ok: true, message: None, state: settings::list(e, p) }).await;
    };
    run(move |e, p| {
        let outcome = settings::sideload(e, p, &path, sources.abi);
        if sources.copies.as_deref().is_some_and(|copies| path.parent() == Some(copies)) {
            let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        }
        outcome
    })
    .await
}

pub fn register(registry: &mut Registry) {
    registry.handle("engines:list", |_: serde_json::Value| async move { run(|e, p| settings::list(e, p)).await });
    type Apply = fn(&ppo_engine_seam::Engines, &dyn Packs, &Pick) -> Outcome;
    let changes: [(&str, Apply); 6] = [
        ("engines:select", settings::select),
        ("engines:preview", settings::preview),
        ("engines:revert", settings::revert),
        ("engines:pin", settings::pin),
        ("engines:unpin", settings::unpin),
        ("engines:install", settings::install),
    ];
    for (name, apply) in changes {
        registry.handle(name, move |pick: Pick| async move { run(move |e, p| apply(e, p, &pick)).await });
    }
    registry.handle("engines:leavePreview", |_: serde_json::Value| async move { run(|e, p| settings::leave_preview(e, p)).await });
    registry.handle("engines:refresh", |_: serde_json::Value| async move { run(|e, p| settings::refresh(e, p)).await });
    registry.handle("engines:sideload", |what: Sideload| async move { sideload(what).await });
    // (These two neither wait nor touch the store, which the download's end holds.)
    registry.handle("engines:progress", |_: serde_json::Value| async move { Ok(serde_json::json!({ "download": packs().progress() })) });
    registry.handle("engines:cancel", |_: serde_json::Value| async move {
        packs().cancel();
        Ok(serde_json::json!({}))
    });
}
