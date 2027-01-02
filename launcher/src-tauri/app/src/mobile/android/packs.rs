//! Android: where the game clients that are not installed come from: this repository's releases (ppo-engine-seam's
//! download.rs). As the app's own updates (app_update.rs) they are asked for with the built-in certificates.

use crate::mobile::engine_ipc::{set_sources, Sources};
use ppo_engine_seam::download::{ReleasePacks, ReleasePacksOptions};
use ppo_http::Trust;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Android's name of the processor the app is built for.
pub const ABI: &str = if cfg!(target_arch = "aarch64") { "arm64-v8a" } else { "x86_64" };

/// (All of the repository's: the apps' own are among them.)
const RELEASES: &str = "https://api.github.com/repos/KittenBrix/brawlonline.net/releases?per_page=100";
const DOWNLOADS: &str = "https://github.com/KittenBrix/brawlonline.net/releases/download/";

/// Leads to the newest release that is no prerelease, without the API's limit.
const LATEST: &str = "https://github.com/KittenBrix/brawlonline.net/releases/latest";

/// `engines`: the store's folder.
pub fn register(engines: &Path) {
    let packs = ReleasePacks::new(ReleasePacksOptions {
        releases: RELEASES.into(),
        downloads: DOWNLOADS.into(),
        latest: LATEST.into(),
        folder: engines.join(".download"),
        abi: ABI.into(),
        trust: Trust::default(),
        ask_every: Duration::from_secs(300),
    });
    set_sources(Sources { packs: Arc::new(packs), abi: ABI, copies: Some(super::files().join("Imported")) });
}
