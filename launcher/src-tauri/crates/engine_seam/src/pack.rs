//! A client's pack, a zip or a folder, as a version the store installs.
//!
//! One made for this launcher has a `ppo-engine.json` and the files it names, at its top or in its only folder
//! (docs/adding-a-game-client.md), whichever client it is of.
//!
//! The other kind is Emissary's Android pack (`EmissaryRecomp-v<version>-Android-arm64.zip` of an `android-v*` release) as a version the
//! store installs: its files and a `ppo-engine.json` made here, as the pack has none. Its own manifest.json says what it
//! is; what it can do is read from its program, as upstream reads a download's.
//!
//! ```text
//! manifest.json, lib/libmain.so, runtime/...
//! ```
//!
//! Whether the zip is the one that was released (its SHA-256) is for whoever downloaded it to check, before this.

// As in engines.rs.
#![allow(clippy::disallowed_methods)]

use ppo_dolphin_install::stream_zip::{StreamZip, StreamZipEntry};
use ppo_emissary::emissary::FEATURE_MARKERS;
use ppo_engines::{parse_tag, EngineManifest, MANIFEST_FILE};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// How a pack's program is hosted: an SDL program as a library.
pub const SDL_HOST: (&str, u32) = ("android-sdl", 1);

const LIBRARY: &str = "lib/libmain.so";
const PACK_MANIFEST: &str = "manifest.json";
/// The format this reads: the program in lib/, its files in runtime/.
const PACK_FORMAT: u32 = 1;

/// What a pack may take, packed or unpacked: Emissary's has 250 MB.
pub const MOST_BYTES: u64 = 2 << 30;
const MOST_MANIFEST_BYTES: usize = 1 << 20;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackManifest {
    /// EmissaryRecomp's, "v0.7.40".
    version: String,
    /// The launcher version its core is of.
    brawl_online: String,
    pack_format: u32,
    abi: String,
    /// Of all files but manifest.json.
    unpacked_bytes: u64,
    #[serde(default)]
    commit: String,
}

/// Unpacks a pack of either kind into `folder`, which is emptied first: only the files its manifest names. `abi`:
/// Android's name of this device's processor. After an Err nothing is left there. The files' hashes are checked by
/// [`ppo_engines::Store::install`].
pub fn open(zip: &Path, folder: &Path, abi: &str) -> Result<EngineManifest, String> {
    let opened = remove(folder).and_then(|()| open_into(zip, folder, abi));
    if opened.is_err() {
        let _ = remove(folder);
    }
    opened
}

fn open_into(path: &Path, folder: &Path, abi: &str) -> Result<EngineManifest, String> {
    let zip = StreamZip::open(&path.to_string_lossy()).map_err(|err| format!("The file can't be read as a zip: {}", err.message))?;
    let manifests = zip.entries().iter().filter_map(|entry| entry.name.strip_suffix(MANIFEST_FILE));
    let tops: Vec<&str> = manifests.filter(|top| top.is_empty() || top.find('/') == Some(top.len() - 1)).collect();
    let Some(top) = tops.iter().find(|top| top.is_empty() || tops.len() == 1) else {
        if zip.entry(PACK_MANIFEST).is_some() {
            return unpack_into(path, folder, abi);
        }
        return Err(format!("The file is not a game client's pack: it has no {MANIFEST_FILE}."));
    };
    let json = read_small(&zip, &format!("{top}{MANIFEST_FILE}"), MOST_MANIFEST_BYTES)?;
    let manifest = EngineManifest::parse(&json).map_err(|err| err.to_string())?;
    let mut left = MOST_BYTES;
    for file in manifest.sha256.keys() {
        let entry = zip.entry(&format!("{top}{file}")).ok_or_else(|| format!("The game client's pack is damaged: {file} is missing."))?;
        left = left.checked_sub(entry.size).ok_or("The game client's pack is too large.")?;
        extract(&zip, entry, &folder.join(file))?;
    }
    fs::create_dir_all(folder).and_then(|()| fs::write(folder.join(MANIFEST_FILE), &json)).map_err(|err| format!("{MANIFEST_FILE}: {err}"))?;
    check_library(folder, &manifest, abi)?;
    Ok(manifest)
}

/// Where the manifest of the unpacked pack that the user chose lies: in the folder, or in the only one in it that has one.
pub fn folder_with_manifest(folder: &Path) -> Result<PathBuf, String> {
    let has = |folder: &Path| folder.join(MANIFEST_FILE).is_file();
    if has(folder) {
        return Ok(folder.to_owned());
    }
    let inner = fs::read_dir(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    let mut inner = inner.flatten().map(|entry| entry.path()).filter(|path| has(path));
    match (inner.next(), inner.next()) {
        (Some(one), None) => Ok(one),
        _ => Err(format!("The folder is not a game client's: it has no {MANIFEST_FILE}.")),
    }
}

/// Reads the manifest of an unpacked pack, whose library must be one for this device's processor.
pub fn read_folder(folder: &Path, abi: &str) -> Result<EngineManifest, String> {
    let json = fs::read(folder.join(MANIFEST_FILE)).map_err(|err| format!("{MANIFEST_FILE}: {err}"))?;
    let manifest = EngineManifest::parse(&json).map_err(|err| err.to_string())?;
    check_library(folder, &manifest, abi)?;
    Ok(manifest)
}

/// The manifest doesn't say which processor the library is for, the library itself does (its ELF header).
fn check_library(folder: &Path, manifest: &EngineManifest, abi: &str) -> Result<(), String> {
    if manifest.library.is_empty() {
        return Ok(());
    }
    let mut head = [0; 20];
    let read = fs::File::open(folder.join(&manifest.library)).and_then(|mut file| file.read_exact(&mut head));
    let (is_elf, machine) = (read.is_ok() && head.starts_with(b"\x7fELF"), u16::from_le_bytes([head[18], head[19]]));
    let wanted = if abi == "arm64-v8a" { 183 } else { 62 };
    match is_elf {
        true if machine == wanted => Ok(()),
        true => Err(format!("The game client's library is for another processor than this device's ({abi}).")),
        false => Err(format!("The game client's library ({}) is not a program for this device.", manifest.library)),
    }
}

/// One file of the zip, never larger than its list says.
fn extract(zip: &StreamZip, entry: &StreamZipEntry, to: &Path) -> Result<(), String> {
    let failed = |why: String| format!("{}: {why}", entry.name);
    let write = || {
        fs::create_dir_all(to.parent().unwrap_or(to))?;
        fs::File::create(to)
    };
    let mut out = write().map_err(|err| failed(err.to_string()))?;
    let mut stream = zip.stream(&entry.name).map_err(|err| failed(err.message))?;
    let mut left = entry.size;
    while let Some(piece) = stream.next().map_err(|err| failed(err.message))? {
        left = left.checked_sub(piece.len() as u64).ok_or_else(|| failed("it is larger than the zip says".into()))?;
        out.write_all(&piece).map_err(|err| failed(err.to_string()))?;
    }
    if left > 0 {
        return Err(failed("it is shorter than the zip says".into()));
    }
    Ok(())
}

/// Unpacks Emissary's `zip` into `folder`, which is emptied first, as [`ppo_engines::Store::install`] takes it. `abi`: Android's
/// name of this device's processor. After an Err nothing is left there.
pub fn unpack(zip: &Path, folder: &Path, abi: &str) -> Result<EngineManifest, String> {
    let unpacked = remove(folder).and_then(|()| unpack_into(zip, folder, abi));
    if unpacked.is_err() {
        let _ = remove(folder);
    }
    unpacked
}

fn remove(folder: &Path) -> Result<(), String> {
    match fs::remove_dir_all(folder) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {err}", folder.display())),
        _ => Ok(()),
    }
}

fn unpack_into(path: &Path, folder: &Path, abi: &str) -> Result<EngineManifest, String> {
    let zip = StreamZip::open(&path.to_string_lossy()).map_err(|err| err.message)?;
    let pack = read_manifest(&zip)?;
    if pack.pack_format != PACK_FORMAT {
        return Err(format!("This app can't read the game client's download (its format is {}). Update the app.", pack.pack_format));
    }
    if pack.abi != abi {
        return Err(format!("The game client's download is for another processor ({}).", pack.abi));
    }
    let files: Vec<_> = zip.entries().iter().filter(|entry| !entry.is_directory && entry.name != PACK_MANIFEST).collect();
    let bytes: u64 = files.iter().map(|entry| entry.size).sum();
    if bytes != pack.unpacked_bytes {
        return Err(format!("The game client's download is damaged: {bytes} bytes, not {}.", pack.unpacked_bytes));
    }
    if bytes > MOST_BYTES {
        return Err("The game client's download is too large.".into());
    }
    if let Some(other) = files.iter().find(|entry| entry.name != LIBRARY && !entry.name.starts_with("runtime/")) {
        return Err(format!("The game client's download has a file this app doesn't know: {}.", other.name));
    }
    fs::create_dir_all(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    for entry in &files {
        extract(&zip, entry, &folder.join(&entry.name))?;
    }

    let mut sha256 = BTreeMap::new();
    let mut features = BTreeMap::new();
    for entry in files {
        let marks: &[(&str, &str)] = if entry.name == LIBRARY { &FEATURE_MARKERS } else { &[] };
        let (hash, found) = read(&folder.join(&entry.name), marks).map_err(|err| format!("{}: {err}", entry.name))?;
        sha256.insert(entry.name.clone(), hash);
        features.extend(marks.iter().zip(found).map(|((name, _), found)| ((*name).to_owned(), found)));
    }
    if !sha256.contains_key(LIBRARY) {
        return Err(format!("The game client's download has no {LIBRARY}."));
    }
    let version = |text: &str| parse_tag(text).map(|(version, _)| version).map_err(|err| format!("The game client's download: {err}"));
    let manifest = EngineManifest {
        backend: "emissary".into(),
        version: version(&pack.version)?,
        core: version(&pack.brawl_online)?,
        host: SDL_HOST.0.into(),
        host_abi: SDL_HOST.1,
        library: LIBRARY.into(),
        features,
        sha256,
    };
    // (The commit is only to be read by people: a version can be built again from another one.)
    let mut json: serde_json::Value = serde_json::from_str(&manifest.to_json()).expect("it was just written");
    json["commit"] = pack.commit.into();
    fs::write(folder.join(MANIFEST_FILE), format!("{json:#}\n")).map_err(|err| format!("{MANIFEST_FILE}: {err}"))?;
    Ok(manifest)
}

fn read_manifest(zip: &StreamZip) -> Result<PackManifest, String> {
    let json = read_small(zip, PACK_MANIFEST, 1 << 16)?;
    let json = json.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&json);
    serde_json::from_slice(json).map_err(|err| format!("The game client's download: {PACK_MANIFEST}: {err}"))
}

fn read_small(zip: &StreamZip, name: &str, most: usize) -> Result<Vec<u8>, String> {
    let mut all = Vec::new();
    let mut stream = zip.stream(name).map_err(|err| format!("The game client's download has no {name}: {}", err.message))?;
    while let Some(piece) = stream.next().map_err(|err| err.message)? {
        all.extend(piece);
        if all.len() > most {
            return Err(format!("The game client's download: {name} is too large."));
        }
    }
    Ok(all)
}

/// The file's SHA-256, and which of `marks`' texts it has.
fn read(path: &Path, marks: &[(&str, &str)]) -> std::io::Result<(String, Vec<bool>)> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut found = vec![false; marks.len()];
    // A text can lie across two pieces: the end of one is kept in front of the next.
    let overlap = marks.iter().map(|(_, text)| text.len()).max().unwrap_or(1) - 1;
    let mut buffer = vec![0; 1 << 20];
    let mut kept = 0;
    loop {
        let n = file.read(&mut buffer[kept..])?;
        if n == 0 {
            return Ok((hash.finalize().iter().map(|b| format!("{b:02x}")).collect(), found));
        }
        hash.update(&buffer[kept..kept + n]);
        let have = kept + n;
        for (found, (_, text)) in found.iter_mut().zip(marks) {
            *found = *found || memchr::memmem::find(&buffer[..have], text.as_bytes()).is_some();
        }
        kept = overlap.min(have);
        buffer.copy_within(have - kept..have, 0);
    }
}
