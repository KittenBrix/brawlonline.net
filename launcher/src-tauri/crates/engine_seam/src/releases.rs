//! Which game clients the fork's GitHub releases have for this device, read from GitHub's list of them. Nothing of the
//! network: download.rs asks.
//!
//! The Android releases (`android-v<core>[-<rebuild>]`) carry Emissary's pack, `EmissaryRecomp-v<version>-Android-arm64.zip`,
//! and may carry others as `ppo-engine-<client>-v<version>-android-arm64.zip` (docs/adding-a-game-client.md). A release's
//! tag names the core its clients were built with, and its SHA256SUMS its files.
//!
//! A client may have releases of its own instead, in its own repository ([`Track::Client`]): `dragoon-android-v<version>
//! [-<rebuild>]`, with its one pack `ppo-engine-dragoon-v<version>-android-arm64.zip`. The core is a line of their notes,
//! "Core: 0.2.77". Nothing else is taken from them, and nothing of that client from anywhere else.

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

/// Whose releases a list is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    /// The Android app's own (`android-v<core>`), with any client's packs.
    App,
    /// One client's own, by its id (`<id>-android-v<version>`).
    Client(&'static str),
}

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

/// `list`: GitHub's answer, of `track`'s releases. `abi`: Android's name of this device's processor. Files whose address
/// doesn't start with `downloads` are left out, as are drafts, prereleases and releases that are still uploading.
pub fn read(list: &str, track: Track, abi: &str, downloads: &str) -> Result<Releases, String> {
    let list: Value = serde_json::from_str(list).map_err(|err| format!("the list of releases can't be read: {err}"))?;
    let mut releases: Vec<Release> =
        list.as_array().ok_or("the list of releases is no list")?.iter().filter_map(|release| Release::read(release, track, downloads)).collect();
    let newest = releases.iter().filter(|release| release.has_app).max_by(|a, b| a.published.cmp(&b.published));
    let mut found =
        Releases { packs: Vec::new(), newest_core: newest.map(|r| r.core.clone()), newest_manifest: newest.and_then(|r| r.manifest.clone()) };
    releases.sort_by(|a, b| b.tag.cmp(&a.tag));
    for release in &releases {
        for (name, url, bytes) in &release.files {
            let Some(EngineId { backend, version }) = pack_id(name, abi) else { continue };
            if matches!(track, Track::Client(own) if backend != own || version != release.tag.0) {
                continue;
            }
            if !found.packs.iter().any(|pack| pack.offer.backend == backend && pack.offer.version == version) {
                let offer = Offer { backend, version, core: release.core.clone(), bytes: *bytes };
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

struct Release {
    /// The tag's version (the core's, or the client's in releases of its own) and the rebuild number.
    tag: (Version, u32),
    core: Version,
    /// "2026-12-21T17:10:41Z": sorts as text.
    published: String,
    has_app: bool,
    sums: String,
    manifest: Option<String>,
    /// Name, address, size.
    files: Vec<(String, String, u64)>,
}

impl Release {
    fn read(release: &Value, track: Track, downloads: &str) -> Option<Release> {
        // (Without the two marks it is not what GitHub sends.)
        if release["draft"].as_bool()? || release["prerelease"].as_bool()? {
            return None;
        }
        let name = release["tag_name"].as_str()?;
        let tag = match track {
            Track::App => parse_tag(name.strip_prefix(TAG)?),
            Track::Client(id) => parse_tag(name.strip_prefix(id)?.strip_prefix("-")?.strip_prefix(TAG)?),
        }
        .ok()?;
        let core = match track {
            Track::App => tag.0.clone(),
            Track::Client(_) => notes_core(release["body"].as_str()?)?,
        };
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
            tag,
            core,
            published: release["published_at"].as_str()?.to_owned(),
            has_app: track == Track::App && files.iter().any(|(name, ..)| name.ends_with(".apk")),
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

/// The core that the notes of a client's own release name, in a line "Core: 0.2.77" that its workflow writes.
fn notes_core(notes: &str) -> Option<Version> {
    notes.lines().find_map(|line| parse_version(line.trim().strip_prefix("Core:")?).ok())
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
