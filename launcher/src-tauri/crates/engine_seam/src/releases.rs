//! Which game clients the fork's GitHub releases have for this device, read from GitHub's list of them. Nothing of the
//! network: download.rs asks.
//!
//! The Android releases (`android-v<core>[-<rebuild>]`) carry Emissary's pack, `EmissaryRecomp-v<version>-Android-arm64.zip`,
//! and may carry others as `ppo-engine-<client>-v<version>-android-arm64.zip` (docs/adding-a-game-client.md). A release's
//! tag names the core its clients were built with, and its SHA256SUMS its files.

use crate::settings::Offer;
use ppo_engines::{parse_tag, parse_version, EngineId, Version};
use serde_json::Value;

const TAG: &str = "android-v";
const SUMS: &str = "SHA256SUMS";
const MANIFEST: &str = "manifest-android.json";
const EMISSARY: &str = "EmissaryRecomp-v";
const OTHERS: &str = "ppo-engine-";
/// Of each client: the newest ones. Older ones than that go with an older launcher.
const MOST_VERSIONS: usize = 10;

/// A pack of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub offer: Offer,
    pub file: String,
    pub url: String,
    pub sums_url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Releases {
    /// The newest version first; of a version built more than once, the last build.
    pub packs: Vec<Pack>,
    /// The core of the release published last, which matchmaking holds Android's games to (server/crates/mm
    /// `versions.rs`), as its tag has it.
    pub newest_core: Option<Version>,
    /// That release's manifest-android.json, whose word on the core is the one matchmaking takes.
    pub newest_manifest: Option<String>,
}

/// `list`: GitHub's answer. `abi`: Android's name of this device's processor. Files whose address doesn't start with
/// `downloads` are left out, as are drafts, prereleases and releases that are still uploading.
pub fn read(list: &str, abi: &str, downloads: &str) -> Result<Releases, String> {
    let list: Value = serde_json::from_str(list).map_err(|err| format!("the list of releases can't be read: {err}"))?;
    let mut releases: Vec<Release> =
        list.as_array().ok_or("the list of releases is no list")?.iter().filter_map(|release| Release::read(release, downloads)).collect();
    let newest = releases.iter().filter(|release| release.has_app).max_by(|a, b| a.published.cmp(&b.published));
    let mut found =
        Releases { packs: Vec::new(), newest_core: newest.map(|r| r.core.0.clone()), newest_manifest: newest.and_then(|r| r.manifest.clone()) };
    releases.sort_by(|a, b| b.core.cmp(&a.core));
    for release in &releases {
        for (name, url, bytes) in &release.files {
            let Some(EngineId { backend, version }) = pack_id(name, abi) else { continue };
            if !found.packs.iter().any(|pack| pack.offer.backend == backend && pack.offer.version == version) {
                let offer = Offer { backend, version, core: release.core.0.clone(), bytes: *bytes };
                found.packs.push(Pack { offer, file: name.clone(), url: url.clone(), sums_url: release.sums.clone() });
            }
        }
    }
    found.packs.sort_by(|a, b| b.offer.version.cmp(&a.offer.version));
    let mut kept: Vec<Pack> = Vec::new();
    for pack in found.packs {
        if kept.iter().filter(|has| has.offer.backend == pack.offer.backend).count() < MOST_VERSIONS {
            kept.push(pack);
        }
    }
    found.packs = kept;
    Ok(found)
}

fn listed(sums: &str) -> impl Iterator<Item = &str> {
    sums.lines().filter_map(|line| Some(line.trim().split_once(char::is_whitespace)?.1.trim_start().trim_start_matches('*')))
}

/// The names of a release's packs for `abi`, by its SHA256SUMS.
pub fn listed_packs(sums: &str, abi: &str) -> Vec<String> {
    listed(sums).filter(|name| pack_id(name, abi).is_some()).map(str::to_owned).collect()
}

/// GitHub's list with one release that is no prerelease, as [`read`] takes it, made of the release's own SHA256SUMS: for
/// when the API answers no more. `folder`: where its files are. `sizes`: of its packs; one without is left out.
pub fn list_of_one(tag: &str, sums: &str, folder: &str, sizes: &[(String, u64)]) -> String {
    let asset = |name: &str, size: u64| serde_json::json!({ "name": name, "size": size, "browser_download_url": format!("{folder}{name}") });
    let mut assets: Vec<Value> = sizes.iter().map(|(name, size)| asset(name, *size)).collect();
    assets.extend(listed(sums).filter(|name| name.ends_with(".apk")).chain([SUMS, MANIFEST]).map(|name| asset(name, 0)));
    serde_json::json!([{ "tag_name": tag, "draft": false, "prerelease": false, "published_at": "", "assets": assets }]).to_string()
}

struct Release {
    /// The core's version and the rebuild number.
    core: (Version, u32),
    /// "2026-12-21T17:10:41Z": sorts as text.
    published: String,
    has_app: bool,
    sums: String,
    manifest: Option<String>,
    /// Name, address, size.
    files: Vec<(String, String, u64)>,
}

impl Release {
    fn read(release: &Value, downloads: &str) -> Option<Release> {
        // (Without the two marks it is not what GitHub sends.)
        if release["draft"].as_bool()? || release["prerelease"].as_bool()? {
            return None;
        }
        let tag = release["tag_name"].as_str()?.strip_prefix(TAG)?;
        let files: Vec<(String, String, u64)> = release["assets"]
            .as_array()?
            .iter()
            .filter_map(|asset| {
                let url = asset["browser_download_url"].as_str().filter(|url| url.starts_with(downloads))?;
                Some((asset["name"].as_str()?.to_owned(), url.to_owned(), asset["size"].as_u64()?))
            })
            .collect();
        let url_of = |name: &str| files.iter().find(|(file, ..)| file == name).map(|(_, url, _)| url.clone());
        Some(Release {
            core: parse_tag(tag).ok()?,
            published: release["published_at"].as_str()?.to_owned(),
            has_app: files.iter().any(|(name, ..)| name.ends_with(".apk")),
            sums: url_of(SUMS)?,
            manifest: url_of(MANIFEST),
            files,
        })
    }
}

/// Which version of which client a release's file is, if it is a pack for `abi`.
fn pack_id(name: &str, abi: &str) -> Option<EngineId> {
    let arch = if abi == "arm64-v8a" { "arm64" } else { abi };
    let (backend, version) = match name.strip_prefix(EMISSARY) {
        Some(rest) => ("emissary", rest.strip_suffix(&format!("-Android-{arch}.zip"))?),
        // (Lower case: a file ending "-Android-arm64.zip" would be Emissary's pack to the older Android app.)
        None => name.strip_prefix(OTHERS)?.strip_suffix(&format!("-android-{arch}.zip"))?.split_once("-v")?,
    };
    Some(EngineId::new(backend, parse_version(version).ok()?))
}

/// The SHA-256 that a SHA256SUMS has for `file`, in lower case.
pub fn listed_sha256(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.trim().split_once(char::is_whitespace)?;
        let is_hash = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        (is_hash && name.trim_start().trim_start_matches('*') == file).then(|| hash.to_ascii_lowercase())
    })
}

/// `brawlOnline` of a manifest-android.json.
pub fn manifest_core(json: &str) -> Option<Version> {
    let json: Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    parse_version(json["brawlOnline"].as_str()?).ok()
}
