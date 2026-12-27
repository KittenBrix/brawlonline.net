//! Emissary's Android pack, made into a version the store installs and selects.

// As in engines.rs.
#![allow(clippy::disallowed_methods)]

mod support;

use ppo_engine_seam::pack::{unpack, SDL_HOST};
use ppo_engines::backends::default_registry;
use ppo_engines::{Arch, Os, Store, StoreOptions, SystemInfo, Version, MANIFEST_FILE};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use support::zip;

const ABI: &str = "arm64-v8a";

fn about(bytes: usize) -> String {
    format!(
        "\u{feff}{{ \"version\": \"v0.7.40\", \"brawlOnline\": \"0.2.77\", \"protocol\": 1, \"packFormat\": 1, \"abi\": \"{ABI}\", \
         \"unpackedBytes\": {bytes}, \"commit\": \"a7b0975\" }}"
    )
}

/// A program larger than one piece of reading, with a mark across the border.
fn program() -> Vec<u8> {
    let mut program = vec![b'.'; (1 << 20) - 8];
    program.extend(b"BRAWL_ONLINE_CORE ... BRAWL_SD_VOLATILE_WRITES");
    program
}

struct Try {
    dir: tempfile::TempDir,
    zip: PathBuf,
}

impl Try {
    fn new(about: &str, files: &[(&str, &[u8])]) -> Try {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack.zip");
        let mut all = vec![("manifest.json", about.as_bytes())];
        all.extend(files);
        zip(&path, &all);
        Try { dir, zip: path }
    }
    fn folder(&self) -> PathBuf {
        self.dir.path().join("unpacked")
    }
    fn refused(&self, abi: &str) -> String {
        let why = unpack(&self.zip, &self.folder(), abi).unwrap_err();
        assert!(!self.folder().exists(), "something is left after: {why}");
        why
    }
}

#[test]
fn a_pack_is_installed_and_selected() {
    let program = program();
    let made = Try::new(&about(program.len() + 3), &[("lib/libmain.so", &program), ("runtime/Sys/a.txt", b"abc")]);
    // (What an interrupted one left goes.)
    std::fs::create_dir_all(made.folder().join("old")).unwrap();
    let manifest = unpack(&made.zip, &made.folder(), ABI).unwrap();
    assert!(!made.folder().join("old").exists());
    assert_eq!((manifest.host.as_str(), manifest.host_abi, manifest.library.as_str()), (SDL_HOST.0, SDL_HOST.1, "lib/libmain.so"));
    assert_eq!((&manifest.version, &manifest.core), (&Version::new(0, 7, 40), &Version::new(0, 2, 77)));
    let can: Vec<&str> = manifest.features.iter().filter(|(_, on)| **on).map(|(name, _)| name.as_str()).collect();
    assert_eq!(can, ["core", "readOnlyCard"]);
    assert_eq!(manifest.features.len(), ppo_emissary::emissary::FEATURE_MARKERS.len());
    assert_eq!(manifest.sha256["runtime/Sys/a.txt"], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(manifest.sha256.len(), 2);
    assert!(std::fs::read_to_string(made.folder().join(MANIFEST_FILE)).unwrap().contains("\"commit\": \"a7b0975\""));

    let store = Store::new(StoreOptions {
        engines: made.dir.path().join("engines"),
        marker: made.dir.path().join("emissary-recomp"),
        registry: default_registry(),
        system: SystemInfo { os: Os::Android, os_version: Version::new(16, 0, 0), arch: Arch::Arm64, cpu_missing: Vec::new(), jit: true },
        hosts: vec![(SDL_HOST.0.into(), SDL_HOST.1)],
        running: Arc::new(|| false),
    });
    let id = store.install(&made.folder()).unwrap();
    store.select(&id).unwrap();
    assert_eq!(store.selected(), Some(id.clone()));
    assert!(store.folder(&id).join("runtime/Sys/a.txt").is_file());
}

#[test]
fn what_is_no_pack_for_this_app_is_refused() {
    let files: &[(&str, &[u8])] = &[("lib/libmain.so", b"abc")];
    assert!(Try::new(&about(3), files).refused("x86_64").contains("another processor (arm64-v8a)"));
    assert!(Try::new(&about(4), files).refused(ABI).contains("damaged: 3 bytes, not 4"));
    assert!(Try::new(&about(3).replace("\"packFormat\": 1", "\"packFormat\": 2"), files).refused(ABI).contains("its format is 2"));
    assert!(Try::new(&about(3), &[("lib/other.so", b"abc")]).refused(ABI).contains("doesn't know: lib/other.so"));
    assert!(Try::new(&about(3), &[("runtime/x", b"abc")]).refused(ABI).contains("has no lib/libmain.so"));
    assert!(Try::new("{}", files).refused(ABI).contains("manifest.json"));
    assert!(Try::new(&about(3), &[("runtime/../../x", b"abc")]).refused(ABI).contains("Malicious"));

    let made = Try::new(&about(3), files);
    let mut bytes = std::fs::read(&made.zip).unwrap();
    let at = bytes.windows(17).position(|part| part == b"lib/libmain.soabc").unwrap() + 14;
    bytes[at] = b'x';
    std::fs::write(&made.zip, bytes).unwrap();
    made.refused(ABI);
}

/// The released pack in PPO_TEST_PACK: `cargo test -p ppo-engine-seam --test pack -- --ignored --nocapture`.
#[test]
#[ignore = "needs a released pack"]
fn a_released_pack_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let pack = std::env::var_os("PPO_TEST_PACK").expect("PPO_TEST_PACK names the zip");
    let manifest = unpack(Path::new(&pack), &dir.path().join("unpacked"), ABI).unwrap();
    assert!(["core", "readOnlyCard", "playback", "discImages"].iter().all(|name| manifest.features[*name]), "{:?}", manifest.features);
    println!("{}", std::fs::read_to_string(dir.path().join("unpacked").join(MANIFEST_FILE)).unwrap());
}
