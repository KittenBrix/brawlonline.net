//! Settings > Game client over a real store and fixture packs: what the page lists, and what each change
//! answers (the reason of a refusal, the state after it).

// As in src/engines.rs.
#![allow(clippy::disallowed_methods)]

use ppo_engine_seam::settings::{self, Download, FetchError, NoPacks, Offer, Outcome, PackFolder, Packs, Pick};
use ppo_engine_seam::{Engines, EnginesOptions};
use ppo_engines::backends::{default_registry, ios_registry};
use ppo_engines::{parse_version, Arch, EngineHost, EngineManifest, Launch, OnExit, Os, SystemInfo, Version, MANIFEST_FILE};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

struct Host;

impl EngineHost for Host {
    fn start(&self, _launch: Launch, _on_exit: OnExit) -> Result<(), String> {
        Ok(())
    }
    fn stop(&self) -> bool {
        false
    }
    fn running(&self) -> bool {
        false
    }
}

fn manifest(backend: &str, version: &str, core: &str, host: &str) -> EngineManifest {
    EngineManifest {
        backend: backend.into(),
        version: parse_version(version).unwrap(),
        core: parse_version(core).unwrap(),
        host: host.into(),
        host_abi: 1,
        library: String::new(),
        features: BTreeMap::from([("core".to_owned(), true)]),
        sha256: BTreeMap::new(),
    }
}

/// Fake packs: a folder with a manifest for every offer, and a core matchmaking wants.
struct Fake {
    dir: PathBuf,
    offers: Vec<(String, String, String)>,
    online: Option<Version>,
    fetched: Mutex<Vec<String>>,
}

impl Packs for Fake {
    fn offered(&self) -> Vec<Offer> {
        self.offers
            .iter()
            .map(|(b, v, c)| Offer { backend: b.clone(), version: parse_version(v).unwrap(), core: parse_version(c).unwrap(), bytes: 5 })
            .collect()
    }
    fn online_core(&self) -> Option<Version> {
        self.online.clone()
    }
    fn fetch(&self, backend: &str, version: &Version) -> Result<PackFolder, FetchError> {
        let (_, _, core) = self.offers.iter().find(|(b, v, _)| b == backend && *v == version.to_string()).ok_or("not offered")?;
        self.fetched.lock().unwrap().push(format!("{backend} {version}"));
        let folder = self.dir.join(format!("pack-{backend}-{version}"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(MANIFEST_FILE), manifest(backend, &version.to_string(), core, "android-sdl").to_json()).unwrap();
        Ok(PackFolder::new(folder))
    }
    fn refresh(&self) -> Result<(), String> {
        Err("no network".into())
    }
    fn progress(&self) -> Option<Download> {
        None
    }
    fn cancel(&self) {}
}

fn pick(version: &str) -> Pick {
    Pick { backend: "emissary".into(), version: Some(version.into()), replace: false }
}

fn engines(dir: &Path, os: Os, arch: Arch, linked: Vec<EngineManifest>) -> Engines {
    let hosts = vec![("android-sdl".to_owned(), 1), ("linked".to_owned(), 1)];
    let system = SystemInfo { os, os_version: Version::new(if os == Os::Ios { 18 } else { 14 }, 0, 0), arch, cpu_missing: Vec::new(), jit: false };
    let engines = Engines::new(EnginesOptions {
        engines: dir.join("engines"),
        registry: ios_registry(linked.iter().any(|m| m.backend == "dragoon")),
        system,
        hosts,
        host: Arc::new(Host),
        linked,
    });
    engines.prepare(&dir.join("emissary-recomp")).unwrap().unwrap();
    engines
}

fn android() -> (tempfile::TempDir, Engines, Fake) {
    let dir = tempfile::tempdir().unwrap();
    let engines = engines(dir.path(), Os::Android, Arch::Arm64, Vec::new());
    let fake = Fake {
        dir: dir.path().join("packs"),
        offers: vec![
            ("emissary".into(), "1.0.0".into(), "0.2.70".into()),
            ("emissary".into(), "1.1.0".into(), "0.2.77".into()),
            ("emissary".into(), "1.2.0-beta.1".into(), "0.2.77".into()),
        ],
        online: Some(parse_version("0.2.77").unwrap()),
        fetched: Mutex::default(),
    };
    (dir, engines, fake)
}

/// Installs and selects 1.1.0 (the new release the store finds on a first run).
fn with_release(engines: &Engines, fake: &Fake) {
    let store = engines.store().unwrap();
    let source = fake.fetch("emissary", &parse_version("1.1.0").unwrap()).unwrap();
    store.install(&source).unwrap();
    store.start_up().unwrap();
}

fn refused(outcome: &Outcome) -> &str {
    assert!(!outcome.ok, "{outcome:?}");
    outcome.message.as_deref().unwrap()
}

#[test]
fn lists_clients_with_their_reasons_and_the_installed_versions() {
    let (_dir, engines, fake) = android();
    with_release(&engines, &fake);
    let state = settings::list(&engines, &fake);
    assert!(state.ready && !state.linked && !state.game_running);
    let ids: Vec<&str> = state.clients.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["emissary", "dragoon", "dolphin"]);
    let emissary = &state.clients[0];
    assert!(emissary.usable && emissary.selected && emissary.installed == 1 && emissary.reason.is_none());
    // Dragoon interprets on Android, so it can be used without JIT. Dolphin can't, and says so.
    let (dragoon, dolphin) = (&state.clients[1], &state.clients[2]);
    assert!(dragoon.usable && !dragoon.selected && dragoon.installed == 0 && dragoon.reason.is_none());
    assert!(!dolphin.usable && !dolphin.selected);
    assert_eq!(dolphin.reason.as_deref(), Some("Dolphin needs JIT, which Android doesn't allow."));
    assert_eq!(state.versions.len(), 1);
    assert!(state.versions[0].selected && !state.versions[0].offline_only && !state.versions[0].preview);
    // Not installed, so offered: the older one is offline only, the beta is a preview.
    let offers: Vec<_> = state.offers.iter().map(|o| (o.version.as_str(), o.preview, o.offline_only)).collect();
    assert_eq!(offers, [("1.0.0", false, true), ("1.2.0-beta.1", true, false)]);
}

#[test]
fn a_client_built_without_online_play_is_listed_so() {
    let (dir, engines, fake) = android();
    with_release(&engines, &fake);
    let source = dir.path().join("dragoon");
    fs::create_dir_all(&source).unwrap();
    let dragoon = EngineManifest { features: BTreeMap::new(), ..manifest("dragoon", "0.7.40-dev.1", "0.2.77", "android-sdl") };
    fs::write(source.join(MANIFEST_FILE), dragoon.to_json()).unwrap();
    engines.store().unwrap().install(&source).unwrap();
    let state = settings::list(&engines, &fake);
    let marks: Vec<_> = state.versions.iter().map(|v| (v.backend.as_str(), v.no_online, v.offline_only)).collect();
    assert_eq!(marks, [("emissary", false, false), ("dragoon", true, false)]);
}

#[test]
fn preview_and_leaving_it() {
    let (_dir, engines, fake) = android();
    with_release(&engines, &fake);
    let outcome = settings::preview(&engines, &fake, &pick("1.2.0-beta.1"));
    assert!(outcome.ok, "{outcome:?}");
    let selected: Vec<_> = outcome.state.versions.iter().filter(|v| v.selected).collect();
    assert_eq!((selected.len(), selected[0].version.as_str(), selected[0].preview), (1, "1.2.0-beta.1", true));
    assert!(outcome.state.offers.iter().all(|o| o.version != "1.2.0-beta.1"));
    // A release is no preview.
    assert!(refused(&settings::preview(&engines, &fake, &pick("1.1.0"))).contains("not a preview"));
    let back = settings::leave_preview(&engines, &fake);
    assert!(back.ok, "{back:?}");
    assert_eq!(back.state.versions.iter().find(|v| v.selected).unwrap().version, "1.1.0");
    assert!(refused(&settings::leave_preview(&engines, &fake)).contains("No preview"));
}

#[test]
fn revert_installs_an_offered_version_and_pins_it() {
    let (_dir, engines, fake) = android();
    with_release(&engines, &fake);
    let outcome = settings::revert(&engines, &fake, &pick("1.0.0"));
    assert!(outcome.ok, "{outcome:?}");
    let now = outcome.state.versions.iter().find(|v| v.selected).unwrap();
    assert_eq!((now.version.as_str(), now.pinned, now.offline_only), ("1.0.0", true, true));
    assert_eq!(fake.fetched.lock().unwrap().last().unwrap(), "emissary 1.0.0");
    // Only an older version is a revert.
    let newer = settings::revert(&engines, &fake, &pick("1.1.0"));
    assert!(refused(&newer).contains("is not older"));
    assert!(newer.state.versions.iter().find(|v| v.selected).unwrap().pinned);
    assert!(settings::unpin(&engines, &fake, &pick("1.0.0")).state.versions.iter().all(|v| !v.pinned));
    let pinned = settings::pin(&engines, &fake, &pick("1.0.0"));
    assert!(pinned.ok && pinned.state.versions.iter().any(|v| v.pinned));
}

#[test]
fn select_a_client_or_a_version_and_a_refused_choice() {
    let (_dir, engines, fake) = android();
    with_release(&engines, &fake);
    // Greyed client: its reason, nothing changed.
    let dolphin = settings::select(&engines, &fake, &Pick { backend: "dolphin".into(), version: None, replace: false });
    assert_eq!(refused(&dolphin), "Dolphin needs JIT, which Android doesn't allow.");
    assert!(dolphin.state.versions.iter().find(|v| v.selected).unwrap().backend == "emissary");
    // A usable client with nothing installed.
    let dragoon = settings::select(&engines, &fake, &Pick { backend: "dragoon".into(), version: None, replace: false });
    assert!(!dragoon.ok);
    assert!(refused(&settings::select(&engines, &fake, &Pick { backend: "nope".into(), version: None, replace: false })).contains("doesn't know"));
    // A version that isn't installed, and one that isn't a version.
    assert!(!settings::select(&engines, &fake, &pick("9.9.9")).ok);
    assert!(refused(&settings::select(&engines, &fake, &pick("x"))).contains("not a version"));
    // The client without a version: its newest release, not a preview.
    settings::preview(&engines, &fake, &pick("1.2.0-beta.1"));
    let newest = settings::select(&engines, &fake, &Pick { backend: "emissary".into(), version: None, replace: false });
    assert!(newest.ok, "{newest:?}");
    assert_eq!(newest.state.versions.iter().find(|v| v.selected).unwrap().version, "1.1.0");
}

#[test]
fn a_download_that_fails_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let engines = engines(dir.path(), Os::Android, Arch::Arm64, Vec::new());
    let outcome = settings::revert(&engines, &NoPacks, &pick("1.0.0"));
    assert_eq!(refused(&outcome), "Game clients can't be downloaded in this version of the app.");
    assert!(outcome.state.versions.is_empty() && outcome.state.offers.is_empty());
}

#[test]
fn the_ios_app_has_one_version() {
    let dir = tempfile::tempdir().unwrap();
    let linked = manifest("emissary", "1.1.0", "0.2.77", "linked");
    let engines = engines(dir.path(), Os::Ios, Arch::Arm64, vec![linked]);
    let state = settings::list(&engines, &NoPacks);
    assert!(state.linked && state.ready);
    assert_eq!(state.versions.len(), 1);
    assert!(state.versions[0].selected && state.versions[0].usable);
    assert!(state.offers.is_empty());
    assert!(state.clients.iter().filter(|c| c.usable).map(|c| c.id.as_str()).eq(["emissary"]));
}

#[test]
fn an_ios_app_with_dragoon_linked_too_starts_with_emissary_and_goes_back_to_it_without_dragoon() {
    let dir = tempfile::tempdir().unwrap();
    let emissary = manifest("emissary", "1.1.0", "0.2.77", "linked");
    let both = vec![emissary.clone(), manifest("dragoon", "0.7.40", "0.2.77", "linked")];
    let app = |linked: Vec<EngineManifest>| engines(dir.path(), Os::Ios, Arch::Arm64, linked);
    let chosen = |state: &settings::State| state.versions.iter().find(|v| v.selected).unwrap().backend.clone();
    let first = app(both.clone());
    let state = settings::list(&first, &NoPacks);
    assert!(!state.linked && state.versions.len() == 2);
    assert_eq!(chosen(&state), "emissary");
    let dragoon = Pick { backend: "dragoon".into(), version: None, replace: false };
    let outcome = settings::select(&first, &NoPacks, &dragoon);
    assert!(outcome.ok, "{outcome:?}");
    // It takes no packs for all that.
    assert_eq!(refused(&settings::sideload(&first, &NoPacks, dir.path(), "arm64-v8a")), "This app has its game client built in.");
    // The next run of the app keeps the choice.
    assert_eq!(chosen(&settings::list(&app(both), &NoPacks)), "dragoon");
    // A later build without it (its new pin isn't tested yet) plays Emissary, and says why Dragoon can't be used.
    let later = app(vec![emissary]);
    assert_eq!(chosen(&settings::list(&later, &NoPacks)), "emissary");
    assert!(refused(&settings::select(&later, &NoPacks, &dragoon)).contains("hasn't passed its test"));
}

#[test]
fn before_the_app_is_ready() {
    let dir = tempfile::tempdir().unwrap();
    let engines = Engines::new(EnginesOptions {
        engines: dir.path().join("engines"),
        registry: default_registry(),
        system: SystemInfo { os: Os::Android, os_version: Version::new(14, 0, 0), arch: Arch::Arm64, cpu_missing: Vec::new(), jit: false },
        hosts: Vec::new(),
        host: Arc::new(Host),
        linked: Vec::new(),
    });
    let state = settings::list(&engines, &NoPacks);
    assert!(!state.ready && state.versions.is_empty() && state.clients.len() == 3);
    assert!(refused(&settings::select(&engines, &NoPacks, &pick("1.0.0"))).contains("isn't ready"));
}

#[test]
fn install_puts_an_update_in_use_and_only_that() {
    let (_dir, engines, mut fake) = android();
    fake.offers.push(("dolphin".into(), "5.0.0".into(), "0.2.77".into()));
    fake.offers.push(("dragoon".into(), "1.0.0".into(), "0.2.77".into()));
    fake.offers.push(("future".into(), "1.0.0".into(), "0.2.77".into()));
    let selected = |outcome: &Outcome| outcome.state.versions.iter().find(|v| v.selected).map(|v| format!("{} {}", v.backend, v.version));
    let install = |fake: &Fake, backend: &str, version: &str| {
        settings::install(&engines, fake, &Pick { backend: backend.into(), version: Some(version.into()), replace: false })
    };
    // Nothing was installed: it plays.
    let first = install(&fake, "emissary", "1.0.0");
    assert!(first.ok, "{first:?}");
    assert_eq!(selected(&first).as_deref(), Some("emissary 1.0.0"));
    // What this device can't use is neither offered nor downloaded (Dolphin needs JIT, which this one has not).
    let offered: Vec<_> = first.state.offers.iter().map(|o| format!("{} {}", o.backend, o.version)).collect();
    assert_eq!(offered, ["emissary 1.1.0", "emissary 1.2.0-beta.1", "dragoon 1.0.0"]);
    let before = fake.fetched.lock().unwrap().len();
    assert!(refused(&install(&fake, "dolphin", "5.0.0")).contains("JIT"));
    assert!(refused(&install(&fake, "future", "1.0.0")).contains("doesn't know the game client \"future\""));
    assert_eq!(fake.fetched.lock().unwrap().len(), before);
    // A kept version stays in use; without that an update is.
    settings::pin(&engines, &fake, &pick("1.0.0"));
    assert_eq!(selected(&install(&fake, "emissary", "1.1.0")).as_deref(), Some("emissary 1.0.0"));
    settings::unpin(&engines, &fake, &pick("1.0.0"));
    fake.offers.push(("emissary".into(), "1.3.0".into(), "0.2.78".into()));
    let update = install(&fake, "emissary", "1.3.0");
    assert_eq!(selected(&update).as_deref(), Some("emissary 1.3.0"));
    // Of the others the one before it stays; and the unpacked downloads are gone.
    let left: Vec<_> = update.state.versions.iter().map(|v| v.version.as_str()).collect();
    assert_eq!(left, ["1.3.0", "1.0.0"]);
    assert_eq!(fs::read_dir(&fake.dir).unwrap().count(), 0);
}

#[test]
fn another_build_of_an_installed_version_is_offered_when_its_core_is_newer() {
    let (_dir, engines, mut fake) = android();
    with_release(&engines, &fake);
    fake.offers = vec![("emissary".into(), "1.1.0".into(), "0.2.77".into())];
    assert!(settings::list(&engines, &fake).offers.is_empty());
    fake.offers = vec![("emissary".into(), "1.1.0".into(), "0.2.78".into())];
    assert_eq!(settings::list(&engines, &fake).offers.len(), 1);
    let newer = settings::install(&engines, &fake, &pick("1.1.0"));
    assert!(newer.ok && newer.state.offers.is_empty(), "{newer:?}");
    assert_eq!((newer.state.versions[0].core.as_str(), newer.state.versions[0].selected), ("0.2.78", true));
}

#[test]
fn a_look_for_versions_that_fails_leaves_the_state() {
    let (_dir, engines, fake) = android();
    let outcome = settings::refresh(&engines, &fake);
    assert_eq!(refused(&outcome), "no network");
    assert_eq!(outcome.state, settings::list(&engines, &fake));
}
