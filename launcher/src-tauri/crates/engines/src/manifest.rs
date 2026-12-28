//! What an installed version says of itself (its folder's `ppo-engine.json`).

use crate::version::parse_tag;
use crate::Version;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The manifest's name in a version's folder, and in the marker folder upstream's launcher starts.
pub const MANIFEST_FILE: &str = "ppo-engine.json";

/// What the player is told as a version with [`EngineManifest::no_online`] starts.
pub const NO_ONLINE_NOTE: &str = "This client has no online play yet; playing offline.";

/// The file's format this launcher reads and writes (`v`).
const FORMAT: u32 = 1;

/// One installed version of a client. (The file's own format number, `v`, is its reader's.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineManifest {
    /// The [`crate::GameBackend::id`] it is a version of.
    pub backend: String,
    pub version: Version,
    /// The launcher version its game code goes with: matchmaking holds games to one.
    pub core: Version,
    /// How it is hosted: `android-sdl`, `abi`...
    pub host: String,
    pub host_abi: u32,
    /// Its library or program, from its folder. Empty when it is linked into the app.
    pub library: String,
    /// What it can do, under upstream's names (`EmissaryFeatures`: `core`, `readOnlyCard`, `playback`...).
    /// Upstream's launcher is told exactly these: without `core` and `readOnlyCard` it plays no one online.
    pub features: BTreeMap<String, bool>,
    /// The SHA-256 of its files, by their paths from its folder. A file it doesn't name isn't installed.
    pub sha256: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError(String);

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ManifestError {}

/// The file. Fields it has beyond these are left alone: the store keeps the file as it came.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestFile {
    v: u32,
    backend: String,
    version: String,
    core: String,
    host: String,
    host_abi: u32,
    #[serde(default)]
    library: String,
    #[serde(default)]
    features: BTreeMap<String, bool>,
    #[serde(default)]
    sha256: BTreeMap<String, String>,
}

impl EngineManifest {
    /// Reads a `ppo-engine.json`. Its names become paths, so one that would leave the version's folder
    /// is an error here, before anything uses it.
    pub fn parse(json: &[u8]) -> Result<EngineManifest, ManifestError> {
        let error = |what: String| ManifestError(format!("{MANIFEST_FILE}: {what}"));
        // The format first: another one may lack the fields of this one.
        let value: serde_json::Value = serde_json::from_slice(json).map_err(|e| error(e.to_string()))?;
        match value.get("v").and_then(serde_json::Value::as_u64) {
            Some(v) if v == u64::from(FORMAT) => {}
            Some(v) => return Err(error(format!("its format ({v}) isn't one this launcher reads"))),
            None => return Err(error("it has no format number".into())),
        }
        let file: ManifestFile = serde_json::from_value(value).map_err(|e| error(e.to_string()))?;
        if !is_id(&file.backend) {
            return Err(error(format!("\"{}\" is not a client's id", file.backend)));
        }
        // As a tag: a rebuild number left on one would read as a prerelease.
        let version = |text: &str| parse_tag(text).map(|(version, _)| version).map_err(|e| error(e.to_string()));
        let (engine, core) = (version(&file.version)?, version(&file.core)?);
        let mut sha256 = BTreeMap::new();
        for (path, hash) in file.sha256 {
            if !is_inner_path(&path) {
                return Err(error(format!("\"{path}\" is not a path in its folder")));
            }
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(error(format!("\"{path}\" has no SHA-256")));
            }
            sha256.insert(path, hash.to_ascii_lowercase());
        }
        if !file.library.is_empty() && !sha256.contains_key(&file.library) {
            return Err(error(format!("its library \"{}\" has no SHA-256", file.library)));
        }
        Ok(EngineManifest {
            backend: file.backend,
            version: engine,
            core,
            host: file.host,
            host_abi: file.host_abi,
            library: file.library,
            features: file.features,
            sha256,
        })
    }

    pub fn to_json(&self) -> String {
        let file = ManifestFile {
            v: FORMAT,
            backend: self.backend.clone(),
            version: self.version.to_string(),
            core: self.core.to_string(),
            host: self.host.clone(),
            host_abi: self.host_abi,
            library: self.library.clone(),
            features: self.features.clone(),
            sha256: self.sha256.clone(),
        };
        serde_json::to_string_pretty(&file).expect("strings and numbers are JSON") + "\n"
    }

    /// Built without Brawl Online's core, which `features` says (`core`): it plays, but no one online. Never
    /// Emissary, whose versions without it are its own old ones, which upstream's launcher refuses.
    pub fn no_online(&self) -> bool {
        self.backend != "emissary" && self.features.get("core") != Some(&true)
    }

    /// A version before its release: a preview.
    pub fn is_preview(&self) -> bool {
        !self.version.pre.is_empty()
    }
}

/// An id is also a folder's name.
pub(crate) fn is_id(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

/// A file below the folder, written with `/`, that isn't the manifest itself.
fn is_inner_path(path: &str) -> bool {
    path != MANIFEST_FILE && !path.contains(['\\', ':', '\0']) && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn example() -> Value {
        json!({
            "v": 1, "backend": "emissary", "version": "1.4.2", "core": "0.2.77", "host": "android-sdl", "hostAbi": 1,
            "library": "lib/libmain.so", "features": { "playback": true }, "sha256": { "lib/libmain.so": "AB".repeat(32) }
        })
    }

    fn parse(value: &Value) -> Result<EngineManifest, String> {
        EngineManifest::parse(value.to_string().as_bytes()).map_err(|e| e.to_string())
    }

    #[test]
    fn reads_the_designs_example_and_writes_it_back() {
        let manifest = parse(&example()).unwrap();
        assert_eq!((manifest.backend.as_str(), &manifest.version, &manifest.core), ("emissary", &Version::new(1, 4, 2), &Version::new(0, 2, 77)));
        assert_eq!((manifest.host.as_str(), manifest.host_abi, manifest.library.as_str()), ("android-sdl", 1, "lib/libmain.so"));
        assert!(manifest.features["playback"]);
        assert_eq!(manifest.sha256["lib/libmain.so"], "ab".repeat(32));
        assert_eq!(EngineManifest::parse(manifest.to_json().as_bytes()), Ok(manifest));
    }

    #[test]
    fn a_rebuild_number_is_no_preview() {
        let mut value = example();
        value["version"] = json!("v1.4.2-1");
        value["core"] = json!("android-v0.2.77-2");
        let manifest = parse(&value).unwrap();
        assert_eq!((&manifest.version, &manifest.core), (&Version::new(1, 4, 2), &Version::new(0, 2, 77)));
        assert!(!manifest.is_preview());
    }

    #[test]
    fn a_client_without_the_core_has_no_online_play() {
        let mut value = example();
        assert!(!parse(&value).unwrap().no_online(), "Emissary's versions are upstream's to judge");
        value["backend"] = json!("dragoon");
        assert!(parse(&value).unwrap().no_online());
        value["features"] = json!({ "core": false });
        assert!(parse(&value).unwrap().no_online());
        value["features"] = json!({ "core": true });
        assert!(!parse(&value).unwrap().no_online());
    }

    #[test]
    fn refuses_what_it_cannot_use() {
        let hash = "00".repeat(32);
        for (key, value, why) in [
            ("v", json!(2), "its format (2)"),
            ("v", json!(null), "no format number"),
            ("backend", json!("../emissary"), "is not a client's id"),
            ("backend", json!(""), "is not a client's id"),
            ("version", json!("newest"), "is not a version"),
            ("core", json!("x"), "is not a version"),
            ("hostAbi", json!("1"), "invalid type"),
            ("library", json!("lib/other.so"), "has no SHA-256"),
            ("sha256", json!({ "../../x": hash }), "is not a path in its folder"),
            ("sha256", json!({ "/etc/x": hash }), "is not a path in its folder"),
            ("sha256", json!({ "lib\\x": hash }), "is not a path in its folder"),
            ("sha256", json!({ "ppo-engine.json": hash }), "is not a path in its folder"),
            ("sha256", json!({ "lib/libmain.so": "abc" }), "has no SHA-256"),
        ] {
            let mut manifest = example();
            manifest[key] = value.clone();
            let error = parse(&manifest).unwrap_err();
            assert!(error.contains(why), "{key} = {value}: {error}");
        }
        assert!(EngineManifest::parse(b"{").is_err());
    }
}
