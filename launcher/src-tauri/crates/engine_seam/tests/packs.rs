//! The packs of the releases (src/releases.rs, src/download.rs) from a server on this computer into a real store, and
//! the user's own (`settings::sideload`).

// As in src/engines.rs.
#![allow(clippy::disallowed_methods)]

mod support;

use ppo_engine_seam::download::{ClientReleases, ReleasePacks, ReleasePacksOptions};
use ppo_engine_seam::releases::{self, listed_sha256, Track};
use ppo_engine_seam::settings::{self, NoPacks, Outcome, Packs, Phase, Pick};
use ppo_engine_seam::{Engines, EnginesOptions};
use ppo_engines::backends::{default_registry, DataBackend};
use ppo_engines::{parse_version, Arch, Build, EngineHost, EngineManifest, Launch, OnExit, Os, SystemCheck, SystemInfo, Version, MANIFEST_FILE};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::{library, sha256, zip};

const ABI: &str = "arm64-v8a";
const ARM64: u16 = 183;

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

/// An arm64 phone whose launcher knows a client more, "extra", by nothing but its entry in the registry.
fn engines(dir: &Path) -> Engines {
    const BUILDS: &[Build] = &[Build { os: Os::Android, arch: Arch::Arm64, min_os: None }];
    let mut registry = default_registry();
    let check = SystemCheck { builds: BUILDS, x86_64_v3: false, jit: false, interprets_on: &[] };
    registry.register(Arc::new(DataBackend { id: "extra", name: "Extra", min_version: Version::new(1, 0, 0), check })).unwrap();
    const PC: &[Build] = &[Build { os: Os::Linux, arch: Arch::X86_64, min_os: None }];
    let check = SystemCheck { builds: PC, x86_64_v3: true, jit: true, interprets_on: &[] };
    registry.register(Arc::new(DataBackend { id: "pc", name: "PC client", min_version: Version::new(0, 0, 0), check })).unwrap();
    let engines = Engines::new(EnginesOptions {
        engines: dir.join("engines"),
        registry,
        system: SystemInfo { os: Os::Android, os_version: Version::new(16, 0, 0), arch: Arch::Arm64, cpu_missing: Vec::new(), jit: true },
        hosts: vec![("android-sdl".into(), 1), ("abi".into(), 1)],
        host: Arc::new(Host),
        linked: Vec::new(),
    });
    engines.prepare(&dir.join("emissary-recomp")).unwrap().unwrap();
    engines
}

/// What a file's request is answered with: the bytes, and the size it is announced with.
#[derive(Clone)]
struct Answer {
    bytes: Vec<u8>,
    announced: usize,
    /// After the bytes nothing more comes, and the connection stays.
    hangs: bool,
}

/// A server of files by their path.
struct Site {
    url: String,
    files: Arc<Mutex<HashMap<String, Answer>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Site {
    fn new() -> Site {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (files, asked) = (Arc::new(Mutex::new(HashMap::<String, Answer>::new())), Arc::new(Mutex::new(Vec::new())));
        let site = Site { url, files: files.clone(), asked: asked.clone() };
        std::thread::spawn(move || {
            for mut socket in listener.incoming().flatten() {
                let (files, asked) = (files.clone(), asked.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(socket.try_clone().unwrap());
                    let (mut first, mut line) = (String::new(), String::new());
                    let _ = reader.read_line(&mut first);
                    while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                        line.clear();
                    }
                    let path = first.split(' ').nth(1).unwrap_or("/")[1..].to_owned();
                    asked.lock().unwrap().push(path.clone());
                    let answer = files.lock().unwrap().get(&path).cloned();
                    let Some(answer) = answer else {
                        let _ = socket.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                        return;
                    };
                    let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", answer.announced);
                    let _ = socket.write_all(head.as_bytes()).and_then(|()| socket.write_all(&answer.bytes)).and_then(|()| socket.flush());
                    if answer.hangs {
                        std::thread::sleep(Duration::from_secs(20));
                    }
                });
            }
        });
        site
    }

    fn put(&self, path: &str, bytes: impl Into<Vec<u8>>) {
        let bytes = bytes.into();
        self.files.lock().unwrap().insert(path.into(), Answer { announced: bytes.len(), bytes, hangs: false });
    }

    fn change(&self, path: &str, change: impl FnOnce(&mut Answer)) {
        change(self.files.lock().unwrap().get_mut(path).unwrap());
    }

    fn zips_asked(&self) -> usize {
        self.asked.lock().unwrap().iter().filter(|path| path.ends_with(".zip")).count()
    }

    /// Puts a release's files, with a SHA256SUMS of them; its entry in GitHub's list.
    fn release(&self, tag: &str, published: &str, files: &[(&str, Vec<u8>)]) -> Value {
        let sums: String = files.iter().map(|(name, bytes)| format!("{}  {name}\n", sha256(bytes))).collect();
        let core = tag.rsplit_once("-v").unwrap().1;
        let mut all = files.to_vec();
        all.push(("SHA256SUMS", sums.into_bytes()));
        all.push(("manifest-android.json", format!("\u{feff}{{ \"brawlOnline\": \"{core}\" }}").into_bytes()));
        all.push(("app.apk", b"apk".to_vec()));
        let assets: Vec<Value> = all
            .iter()
            .map(|(name, bytes)| {
                self.put(&format!("{tag}/{name}"), bytes.clone());
                json!({ "name": name, "size": bytes.len(), "browser_download_url": format!("{}{tag}/{name}", self.url) })
            })
            .collect();
        json!({ "tag_name": tag, "draft": false, "prerelease": false, "published_at": published, "assets": assets })
    }

    fn packs(&self, dir: &Path) -> ReleasePacks {
        ReleasePacks::new(ReleasePacksOptions {
            releases: format!("{}releases", self.url),
            downloads: self.url.clone(),
            clients: vec![ClientReleases { backend: "dragoon", releases: format!("{}dragoon", self.url), downloads: self.url.clone() }],
            folder: dir.join("engines/.download"),
            abi: ABI.into(),
            trust: Default::default(),
            ask_every: Duration::ZERO,
        })
    }
}

/// Emissary's pack as android.yml makes it.
fn emissary_pack(version: &str, core: &str) -> Vec<u8> {
    let program = library(ARM64, &format!("BRAWL_ONLINE_CORE {version}"));
    let about = json!({
        "version": format!("v{version}"), "brawlOnline": core, "protocol": 1, "packFormat": 1, "abi": ABI,
        "unpackedBytes": program.len() + 3, "commit": "a7b0975",
    });
    zipped(&[("manifest.json", about.to_string().as_bytes()), ("lib/libmain.so", &program), ("runtime/Sys/a.txt", b"abc")])
}

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    zip(&dir.path().join("z"), files);
    fs::read(dir.path().join("z")).unwrap()
}

type Files = Vec<(String, Vec<u8>)>;

/// The files of a pack made for this launcher, its manifest first, changed by `change`.
fn own_pack(backend: &str, version: &str, change: impl FnOnce(&mut EngineManifest)) -> Files {
    let files = vec![("lib/libengine.so".to_owned(), library(ARM64, version)), ("runtime/data.bin".to_owned(), b"data".to_vec())];
    let mut manifest = EngineManifest {
        backend: backend.into(),
        version: parse_version(version).unwrap(),
        core: Version::new(0, 2, 77),
        host: "abi".into(),
        host_abi: 1,
        library: "lib/libengine.so".into(),
        features: BTreeMap::from([("core".to_owned(), true)]),
        sha256: files.iter().map(|(name, bytes)| (name.clone(), sha256(bytes))).collect(),
    };
    change(&mut manifest);
    let mut all = vec![(MANIFEST_FILE.to_owned(), manifest.to_json().into_bytes())];
    all.extend(files);
    all
}

fn zip_of(files: &[(String, Vec<u8>)], top: &str) -> Vec<u8> {
    let named: Vec<(String, &[u8])> = files.iter().map(|(name, bytes)| (format!("{top}{name}"), bytes.as_slice())).collect();
    zipped(&named.iter().map(|(name, bytes)| (name.as_str(), *bytes)).collect::<Vec<_>>())
}

fn pick(backend: &str, version: &str) -> Pick {
    Pick { backend: backend.into(), version: Some(version.into()), replace: false }
}

fn refused(outcome: &Outcome) -> &str {
    assert!(!outcome.ok, "{outcome:?}");
    outcome.message.as_deref().unwrap()
}

fn selected(outcome: &Outcome) -> Option<String> {
    outcome.state.versions.iter().find(|v| v.selected).map(|v| format!("{} {}", v.backend, v.version))
}

/// Nothing of a download is left: neither its file nor a version.
fn nothing_left(dir: &Path, packs: &ReleasePacks) {
    let left: Vec<_> = fs::read_dir(dir.join("engines/.download")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(!dir.join("engines/emissary").exists());
    assert_eq!(packs.progress(), None);
}

const PACK: &str = "EmissaryRecomp-v0.7.41-Android-arm64.zip";

/// A site with one release, which a phone with nothing installed has looked at.
fn with_one() -> (tempfile::TempDir, Engines, Site, ReleasePacks) {
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    let list = json!([site.release("android-v0.2.78", "2026-12-28T00:00:00Z", &[(PACK, emissary_pack("0.7.41", "0.2.78"))])]);
    site.put("releases", list.to_string());
    let (engines, packs) = (engines(dir.path()), site.packs(dir.path()));
    let outcome = settings::refresh(&engines, &packs);
    assert!(outcome.ok && outcome.state.offers.len() == 1, "{outcome:?}");
    (dir, engines, site, packs)
}

/// GitHub's own answer of 2026-12-27, cut down to a few releases and the fields read.
#[test]
fn githubs_list_is_read() {
    let list = include_str!("fixtures/releases.json");
    let found = releases::read(list, Track::App, ABI, "https://github.com/").unwrap();
    let offers: Vec<_> =
        found.packs.iter().map(|p| (p.offer.backend.as_str(), p.offer.version.to_string(), p.offer.core.to_string(), p.offer.bytes)).collect();
    // 0.7.36 was built several times: the last one that is no prerelease (-4 is one).
    assert_eq!(
        offers,
        [
            ("emissary", "0.7.40".to_owned(), "0.2.77".to_owned(), 85_405_652),
            ("emissary", "0.7.39".to_owned(), "0.2.76".to_owned(), 85_399_852),
            ("emissary", "0.7.36".to_owned(), "0.2.69".to_owned(), 85_478_710),
        ]
    );
    assert!(found.packs[2].url.contains("/android-v0.2.69-3/") && found.packs[2].sums_url.ends_with("/android-v0.2.69-3/SHA256SUMS"));
    assert_eq!(found.newest_core, Some(Version::new(0, 2, 77)));
    assert!(found.newest_manifest.unwrap().ends_with("/android-v0.2.77/manifest-android.json"));
    // Another processor has none, nor do files from elsewhere.
    assert!(releases::read(list, Track::App, "x86_64", "https://github.com/").unwrap().packs.is_empty());
    assert!(releases::read(list, Track::App, ABI, "https://example.com/").unwrap().packs.is_empty());
    assert!(releases::read(r#"{"message":"API rate limit exceeded"}"#, Track::App, ABI, "").is_err());
}

#[test]
fn any_clients_pack_is_read_from_a_release_and_only_the_newest_ones_are_offered() {
    let site = Site::new();
    let one = |tag: &str, day: u8, file: &str| site.release(tag, &format!("2026-01-0{day}T00:00:00Z"), &[(file, vec![0]), ("other.zip", vec![0])]);
    let mut list: Vec<Value> =
        (1..=14).map(|n| one(&format!("android-v0.2.{n}"), 1, &format!("EmissaryRecomp-v0.7.{n}-Android-arm64.zip"))).collect();
    list.push(one("android-v0.2.15", 2, "ppo-engine-extra-v1.2.0-beta.1-android-arm64.zip"));
    // Another app's release, and one without its checksums.
    list.push(one("tauri-android-v0.2.16", 3, "EmissaryRecomp-v0.8.0-Android-arm64.zip"));
    let mut uploading = one("android-v0.2.17", 4, "EmissaryRecomp-v0.9.0-Android-arm64.zip");
    uploading["assets"].as_array_mut().unwrap().retain(|asset| asset["name"] != "SHA256SUMS");
    list.push(uploading);
    let found = releases::read(&json!(list).to_string(), Track::App, ABI, &site.url).unwrap();
    let of = |backend: &str| found.packs.iter().filter(|p| p.offer.backend == backend).map(|p| p.offer.version.to_string()).collect::<Vec<_>>();
    assert_eq!(of("extra"), ["1.2.0-beta.1"]);
    assert_eq!((of("emissary").len(), of("emissary")[0].as_str(), of("emissary")[9].as_str()), (10, "0.7.14", "0.7.5"));
    assert_eq!(found.newest_core, Some(Version::new(0, 2, 15)));
}

#[test]
fn checksums_are_found_by_the_files_name() {
    let hash = "AB".repeat(32);
    let sums = format!("{}  other.zip\n{hash} *a.zip\nxyz  b.zip\n", "cd".repeat(32));
    assert_eq!(listed_sha256(&sums, "a.zip"), Some("ab".repeat(32)));
    assert_eq!((listed_sha256(&sums, "b.zip"), listed_sha256(&sums, "c.zip")), (None, None));
}

#[test]
fn a_released_client_is_installed_where_nothing_was_and_updated() {
    let (dir, engines, site, packs) = with_one();
    assert_eq!(packs.online_core(), Some(Version::new(0, 2, 78)));
    let state = settings::list(&engines, &packs);
    assert!(state.versions.is_empty() && state.offers[0].bytes > 100 && !state.offers[0].offline_only);
    let done = settings::install(&engines, &packs, &pick("emissary", "0.7.41"));
    assert!(done.ok, "{done:?}");
    assert_eq!((selected(&done).as_deref(), done.state.offers.len()), (Some("emissary 0.7.41"), 0));
    assert!(dir.path().join("engines/emissary/0.7.41/runtime/Sys/a.txt").is_file());
    assert_eq!(fs::read_dir(dir.path().join("engines/.download")).unwrap().count(), 0);

    // Another client is only installed until it is chosen.
    let newer = "EmissaryRecomp-v0.7.42-Android-arm64.zip";
    let extra = zip_of(&own_pack("extra", "1.0.0", |_| {}), "");
    let files = [(newer, emissary_pack("0.7.42", "0.2.79")), ("ppo-engine-extra-v1.0.0-android-arm64.zip", extra)];
    site.put("releases", json!([site.release("android-v0.2.79", "2026-12-29T00:00:00Z", &files)]).to_string());
    let looked = settings::refresh(&engines, &packs);
    assert!(looked.state.versions[0].offline_only && looked.state.offers.len() == 2, "{looked:?}");
    let other = settings::install(&engines, &packs, &pick("extra", "1.0.0"));
    assert!(other.ok && other.state.clients.iter().any(|c| c.id == "extra" && c.installed == 1), "{other:?}");
    assert_eq!(selected(&other).as_deref(), Some("emissary 0.7.41"));
    // The update plays, and the other client stays.
    let updated = settings::install(&engines, &packs, &pick("emissary", "0.7.42"));
    assert_eq!((selected(&updated).as_deref(), updated.state.versions.len()), (Some("emissary 0.7.42"), 3));
    let chosen = settings::select(&engines, &packs, &Pick { backend: "extra".into(), version: None, replace: false });
    assert_eq!(selected(&chosen).as_deref(), Some("extra 1.0.0"));
    // Nothing was downloaded but what was asked for.
    assert_eq!(site.zips_asked(), 3);
}

#[test]
fn a_download_that_is_not_the_releases_file_is_deleted() {
    let (dir, engines, site, packs) = with_one();
    let file = format!("android-v0.2.78/{PACK}");
    let tried = |why: &str| {
        let outcome = settings::install(&engines, &packs, &pick("emissary", "0.7.41"));
        assert!(refused(&outcome).contains(why), "{outcome:?}");
        nothing_left(dir.path(), &packs);
    };
    let whole = site.files.lock().unwrap()[&file].bytes.clone();
    site.change(&file, |answer| *answer.bytes.last_mut().unwrap() ^= 1);
    tried("SHA-256");
    // More than the list announced, less, and a connection that breaks.
    let mut longer = whole.clone();
    longer.push(0);
    site.put(&file, longer);
    tried("larger than the release's file");
    site.put(&file, &whole[1..]);
    tried("ended too early");
    site.change(&file, |answer| answer.announced += 100);
    tried("connection was lost");
    // No checksum, no file.
    site.put(&file, whole.clone());
    site.put("android-v0.2.78/SHA256SUMS", format!("{}  other.zip\n", sha256(&whole)));
    tried("no checksum");
    site.put("android-v0.2.78/SHA256SUMS", format!("{}  {PACK}\n", sha256(&whole)));
    site.files.lock().unwrap().remove(&file);
    tried("error (404)");
    // The release's file, but another version than its name says.
    let list = json!([site.release("android-v0.2.78", "2026-12-28T00:00:00Z", &[(PACK, emissary_pack("0.7.40", "0.2.78"))])]);
    site.put("releases", list.to_string());
    packs.refresh().unwrap();
    tried("another version (emissary 0.7.40)");
    assert!(refused(&settings::install(&engines, &packs, &pick("emissary", "9.9.9"))).contains("can't be downloaded"));
}

#[test]
fn a_file_too_large_for_a_client_is_not_asked_for() {
    let (dir, engines, site, packs) = with_one();
    let mut list = json!([site.release("android-v0.2.78", "2026-12-28T00:00:00Z", &[(PACK, vec![0])])]);
    list[0]["assets"][0]["size"] = json!(3_000_000_000_u64);
    site.put("releases", list.to_string());
    packs.refresh().unwrap();
    assert!(refused(&settings::install(&engines, &packs, &pick("emissary", "0.7.41"))).contains("too large"));
    assert_eq!(site.zips_asked(), 0);
    nothing_left(dir.path(), &packs);
}

#[test]
fn a_stopped_download_leaves_nothing_and_can_be_made_again() {
    let (dir, engines, site, packs) = with_one();
    let file = format!("android-v0.2.78/{PACK}");
    let whole = site.files.lock().unwrap()[&file].bytes.clone();
    site.change(&file, |answer| {
        answer.bytes.truncate(40);
        answer.hangs = true;
    });
    std::thread::scope(|scope| {
        let install = scope.spawn(|| settings::install(&engines, &packs, &pick("emissary", "0.7.41")));
        let started = Instant::now();
        while packs.progress().is_none_or(|now| now.done < 40) {
            assert!(started.elapsed() < Duration::from_secs(10), "{:?}", packs.progress());
            std::thread::sleep(Duration::from_millis(10));
        }
        let now = packs.progress().unwrap();
        assert_eq!((now.version.as_str(), now.total, now.phase), ("0.7.41", whole.len() as u64, Phase::Downloading));
        // One at a time.
        assert!(refused(&settings::install(&engines, &packs, &pick("emissary", "0.7.41"))).contains("Another download"));
        packs.cancel();
        let outcome = install.join().unwrap();
        // It is no error to tell: the player did it.
        assert!(!outcome.ok && outcome.message.is_none(), "{outcome:?}");
        assert!(started.elapsed() < Duration::from_secs(10));
    });
    nothing_left(dir.path(), &packs);
    site.put(&file, whole);
    assert!(settings::install(&engines, &packs, &pick("emissary", "0.7.41")).ok);
}

#[test]
fn a_look_that_fails_keeps_what_was_known() {
    let (_dir, engines, site, packs) = with_one();
    site.put("releases", "<html>");
    let outcome = settings::refresh(&engines, &packs);
    assert!(refused(&outcome).contains("can't be read"));
    assert_eq!(outcome.state.offers.len(), 1);
    site.files.lock().unwrap().remove("releases");
    assert!(refused(&settings::refresh(&engines, &packs)).contains("404"));
}

/// The user's folder.
fn given(dir: &Path, name: &str, files: &[(String, Vec<u8>)]) -> PathBuf {
    let folder = dir.join("given").join(name);
    for (file, bytes) in files {
        let path = folder.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    folder
}

#[test]
fn a_zip_and_a_folder_of_the_users_are_installed() {
    let dir = tempfile::tempdir().unwrap();
    let engines = engines(dir.path());
    let zip = dir.path().join("mine.zip");
    // A file the manifest doesn't name is not installed.
    let mut files = own_pack("extra", "1.0.0", |_| {});
    files.push(("notes.txt".into(), b"hello".to_vec()));
    fs::write(&zip, zip_of(&files, "")).unwrap();
    let first = settings::sideload(&engines, &NoPacks, &zip, ABI);
    assert!(first.ok, "{first:?}");
    assert_eq!(first.message.as_deref(), Some("Extra 1.0.0 was added and is in use."));
    assert_eq!(selected(&first).as_deref(), Some("extra 1.0.0"));
    assert!(first.state.versions[0].sideloaded);
    let folder = dir.path().join("engines/extra/1.0.0");
    assert!(folder.join("runtime/data.bin").is_file() && !folder.join("notes.txt").exists());

    // Zipped with its folder, as a computer does it; the one in use stays.
    fs::write(&zip, zip_of(&own_pack("extra", "1.1.0", |_| {}), "extra-1.1.0/")).unwrap();
    let second = settings::sideload(&engines, &NoPacks, &zip, ABI);
    assert_eq!(second.message.as_deref(), Some("Extra 1.1.0 was added. Choose Use to play with it."));
    assert_eq!(selected(&second).as_deref(), Some("extra 1.0.0"));
    // An unpacked folder, and one around it.
    assert!(settings::sideload(&engines, &NoPacks, &given(dir.path(), "a", &own_pack("extra", "1.2.0", |_| {})), ABI).ok);
    given(dir.path(), "b/inner", &own_pack("extra", "1.3.0", |_| {}));
    assert!(settings::sideload(&engines, &NoPacks, &dir.path().join("given/b"), ABI).ok);
    // Emissary's released pack, from a download of the user's.
    fs::write(&zip, emissary_pack("0.7.41", "0.2.78")).unwrap();
    let last = settings::sideload(&engines, &NoPacks, &zip, ABI);
    assert!(last.ok && last.state.versions.iter().all(|v| v.sideloaded) && last.state.versions.len() == 5, "{last:?}");
    assert!(!dir.path().join("engines/.sideload").exists() && zip.exists());
}

#[test]
fn what_is_no_client_for_this_launcher_or_device_is_refused_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let engines = engines(dir.path());
    let zip = dir.path().join("mine.zip");
    let tried = |files: &[(String, Vec<u8>)], why: &str| {
        fs::write(&zip, zip_of(files, "")).unwrap();
        for path in [zip.clone(), given(dir.path(), &sha256(why.as_bytes()), files)] {
            let outcome = settings::sideload(&engines, &NoPacks, &path, ABI);
            assert!(refused(&outcome).contains(why), "{outcome:?}");
            assert!(outcome.state.versions.is_empty() && !dir.path().join("engines/.sideload").exists());
        }
    };
    let hash = |of: &'static str| move |m: &mut EngineManifest| drop(m.sha256.insert(of.into(), "00".repeat(32)));
    tried(&own_pack("future", "1.0.0", |_| {}), "This version of the launcher doesn't know the game client \"future\".");
    tried(&own_pack("pc", "1.0.0", |_| {}), "PC client doesn't run on this device's processor (arm64).");
    tried(&own_pack("extra", "0.9.0", |_| {}), "Extra 0.9.0 is too old: this launcher needs 1.0.0 or newer.");
    tried(&own_pack("extra", "1.0.0", |m| m.host = "spawn".into()), "(host spawn 1)");
    tried(&own_pack("extra", "1.0.0", |m| m.host_abi = 9), "(host abi 9)");
    tried(&own_pack("extra", "1.0.0", hash("runtime/data.bin")), "runtime/data.bin isn't the file");
    tried(&own_pack("extra", "1.0.0", hash("runtime/more.bin")), "runtime/more.bin is missing");
    tried(&[("readme.txt".into(), b"x".to_vec())], "it has no ppo-engine.json");
    tried(&[(MANIFEST_FILE.into(), b"{}".to_vec())], "no format number");
    for (bytes, why) in [(library(62, "x"), "another processor"), (b"#!/bin/sh".to_vec(), "is not a program")] {
        let mut files = own_pack("extra", "1.0.0", |m| drop(m.sha256.insert("lib/libengine.so".into(), sha256(&bytes))));
        files[1].1 = bytes;
        tried(&files, why);
    }
    fs::write(&zip, b"no zip at all").unwrap();
    assert!(refused(&settings::sideload(&engines, &NoPacks, &zip, ABI)).contains("can't be read as a zip"));
    // A name that leads out of the folder.
    fs::write(&zip, zipped(&[(MANIFEST_FILE, b"{}"), ("../x", b"x")])).unwrap();
    assert!(refused(&settings::sideload(&engines, &NoPacks, &zip, ABI)).contains("Malicious"));
}

#[test]
fn a_client_the_user_added_is_only_replaced_when_they_agree() {
    let (dir, engines, site, packs) = with_one();
    let zip = dir.path().join("mine.zip");
    fs::write(&zip, emissary_pack("0.7.41", "0.2.70")).unwrap();
    let added = settings::sideload(&engines, &packs, &zip, ABI);
    // The released one of the same version stays on offer.
    assert!(added.state.versions[0].sideloaded && added.state.offers.len() == 1, "{added:?}");
    let mut wanted = pick("emissary", "0.7.41");
    assert!(refused(&settings::install(&engines, &packs, &wanted)).contains("You added Emissary 0.7.41 yourself"));
    assert_eq!(site.zips_asked(), 0, "it was downloaded in vain");
    wanted.replace = true;
    let replaced = settings::install(&engines, &packs, &wanted);
    assert!(replaced.ok && replaced.state.offers.is_empty(), "{replaced:?}");
    let now = &replaced.state.versions[0];
    assert_eq!((now.sideloaded, now.core.as_str(), now.selected), (false, "0.2.78", true));
}

fn dragoon_file(version: &str) -> String {
    format!("ppo-engine-dragoon-v{version}-android-arm64.zip")
}

fn dragoon_pack(version: &str, core: &str) -> Vec<u8> {
    let core = parse_version(core).unwrap();
    zip_of(&own_pack("dragoon", version, |m| (m.core, m.host) = (core, "android-sdl".into())), "")
}

/// A release of Dragoon's own repository, as its workflow makes it.
fn dragoon_release(site: &Site, tag: &str, core: &str, files: &[(&str, Vec<u8>)]) -> Value {
    let mut release = site.release(tag, "2026-12-29T00:00:00Z", files);
    release["body"] = json!(format!("Dragoon for Android.\r\n\r\nCore: {core}\r\n"));
    release
}

fn offered(packs: &ReleasePacks) -> Vec<String> {
    packs.offered().iter().map(|o| format!("{} {} {}", o.backend, o.version, o.core)).collect()
}

#[test]
fn emissarys_pack_is_never_taken_for_dragoons_nor_dragoons_for_emissarys() {
    let site = Site::new();
    let (emissary, dragoon) = ("EmissaryRecomp-v0.7.41-Android-arm64.zip", dragoon_file("0.7.41"));
    // Names that are neither's: another case, another ending, no version, another processor.
    let others = [
        "ppo-engine-dragoon-v0.7.41-Android-arm64.zip",
        "ppo-engine-dragoon-v0.7.41-arm64.zip",
        "ppo-engine-dragoon-android-arm64.zip",
        "ppo-engine-dragoon-v0.7.41-android-x86_64.zip",
        "Dragoon-v0.7.41-Android-arm64.zip",
        "EmissaryRecomp-v0.7.41-android-arm64.zip",
    ];
    let mut files = vec![(emissary, vec![0]), (dragoon.as_str(), vec![0])];
    files.extend(others.map(|name| (name, vec![0])));
    let read = |tag: &str, track| {
        let list = json!([dragoon_release(&site, tag, "0.2.78", &files)]).to_string();
        let found = releases::read(&list, track, ABI, &site.url).unwrap();
        let mut named: Vec<_> = found.packs.iter().map(|p| (p.offer.backend.clone(), p.file.clone())).collect();
        named.sort();
        (named, found.newest_core)
    };
    let of = |backend: &str, file: &str| (backend.to_owned(), file.to_owned());
    // Each file is one client's, by its name; the tag says whose releases are read.
    let both = vec![of("dragoon", &dragoon), of("emissary", emissary)];
    assert_eq!(read("android-v0.2.78", Track::App), (both, Some(Version::new(0, 2, 78))));
    let own = Track::Client("dragoon");
    // Dragoon's releases say nothing of matchmaking's core.
    assert_eq!(read("dragoon-android-v0.7.41", own), (vec![of("dragoon", &dragoon)], None));
    for tag in ["android-v0.7.41", "dragoon-ios-v0.7.41", "dragoon-android-v0.7.42", "tauri-android-v0.7.41"] {
        assert_eq!(read(tag, own), (vec![], None), "{tag}");
    }
    assert_eq!(read("dragoon-android-v0.7.41", Track::App), (vec![], None));
    // The older Android app takes any file with this ending for Emissary's.
    assert!(!dragoon.ends_with("-Android-arm64.zip"));
}

#[test]
fn a_clients_own_releases_need_their_core_and_checksums_and_the_last_rebuild_counts() {
    let site = Site::new();
    let release = |tag: &str, version: &str, core: &str| dragoon_release(&site, tag, core, &[(&dragoon_file(version), vec![0])]);
    let mut no_core = release("dragoon-android-v0.7.44", "0.7.44", "");
    no_core["body"] = json!(null);
    let mut no_sums = release("dragoon-android-v0.7.45", "0.7.45", "0.2.79");
    no_sums["assets"].as_array_mut().unwrap().retain(|asset| asset["name"] != "SHA256SUMS");
    let mut soaking = release("dragoon-android-v0.7.46", "0.7.46", "0.2.79");
    soaking["prerelease"] = json!(true);
    let list = json!([
        release("dragoon-android-v0.7.41", "0.7.41", "0.2.77"),
        release("dragoon-android-v0.7.41-10", "0.7.41", "0.2.79"),
        release("dragoon-android-v0.7.41-9", "0.7.41", "0.2.78"),
        release("dragoon-android-v0.7.42-dev.1", "0.7.42-dev.1", "0.2.79"),
        no_core,
        no_sums,
        soaking,
    ]);
    let found = releases::read(&list.to_string(), Track::Client("dragoon"), ABI, &site.url).unwrap();
    let offers: Vec<_> = found.packs.iter().map(|p| (p.offer.version.to_string(), p.offer.core.to_string())).collect();
    assert_eq!(offers, [("0.7.42-dev.1".to_owned(), "0.2.79".to_owned()), ("0.7.41".to_owned(), "0.2.79".to_owned())]);
    assert!(found.packs[1].url.contains("/dragoon-android-v0.7.41-10/") && found.packs[1].sums_url.contains("/dragoon-android-v0.7.41-10/"));
}

#[test]
fn dragoon_comes_from_its_own_releases_and_can_be_previewed_and_reverted() {
    let (_dir, engines, site, packs) = with_one();
    // Dragoon's pack in an Android release doesn't count, and Emissary's in Dragoon's doesn't either.
    let stray = dragoon_file("9.0.0");
    let list = json!([site.release(
        "android-v0.2.78",
        "2026-12-28T00:00:00Z",
        &[(PACK, emissary_pack("0.7.41", "0.2.78")), (&stray, dragoon_pack("9.0.0", "0.2.78"))]
    )]);
    site.put("releases", list.to_string());
    let release = |version: &str| {
        let files = [(dragoon_file(version), dragoon_pack(version, "0.2.78")), ("EmissaryRecomp-v9.0.0-Android-arm64.zip".into(), vec![0])];
        dragoon_release(
            &site,
            &format!("dragoon-android-v{version}"),
            "0.2.78",
            &files.each_ref().map(|(name, bytes)| (name.as_str(), bytes.clone())),
        )
    };
    site.put("dragoon", json!([release("0.7.40"), release("0.7.41"), release("0.7.42-dev.1")]).to_string());
    packs.refresh().unwrap();
    assert_eq!(offered(&packs), ["emissary 0.7.41 0.2.78", "dragoon 0.7.42-dev.1 0.2.78", "dragoon 0.7.41 0.2.78", "dragoon 0.7.40 0.2.78"]);
    assert_eq!(packs.online_core(), Some(Version::new(0, 2, 78)));

    let of = |version: &str| pick("dragoon", version);
    assert!(settings::install(&engines, &packs, &pick("emissary", "0.7.41")).ok);
    let old = settings::install(&engines, &packs, &of("0.7.40"));
    assert!(old.ok, "{old:?}");
    // Emissary stays in use until the player chooses.
    assert_eq!(selected(&old).as_deref(), Some("emissary 0.7.41"));
    assert_eq!(selected(&settings::select(&engines, &packs, &of("0.7.40"))).as_deref(), Some("dragoon 0.7.40"));
    assert_eq!(selected(&settings::install(&engines, &packs, &of("0.7.41"))).as_deref(), Some("dragoon 0.7.41"));
    let preview = settings::preview(&engines, &packs, &of("0.7.42-dev.1"));
    assert_eq!(selected(&preview).as_deref(), Some("dragoon 0.7.42-dev.1"), "{preview:?}");
    let left = settings::leave_preview(&engines, &packs);
    assert_eq!(selected(&left).as_deref(), Some("dragoon 0.7.41"), "{left:?}");
    let reverted = settings::revert(&engines, &packs, &of("0.7.40"));
    assert_eq!(selected(&reverted).as_deref(), Some("dragoon 0.7.40"), "{reverted:?}");
    assert!(reverted.state.versions.iter().any(|v| v.backend == "emissary"));
}

#[test]
fn dragoons_download_is_checked_with_its_own_releases_checksums() {
    let (dir, engines, site, packs) = with_one();
    let (tag, file) = ("dragoon-android-v0.7.41", dragoon_file("0.7.41"));
    let release = |bytes: Vec<u8>| {
        site.put("dragoon", json!([dragoon_release(&site, tag, "0.2.78", &[(&file, bytes)])]).to_string());
        packs.refresh().unwrap();
    };
    let tried = |why: &str| {
        let outcome = settings::install(&engines, &packs, &pick("dragoon", "0.7.41"));
        assert!(refused(&outcome).contains(why), "{outcome:?}");
        assert!(!dir.path().join("engines/dragoon").exists());
        nothing_left(dir.path(), &packs);
    };
    release(dragoon_pack("0.7.41", "0.2.78"));
    site.change(&format!("{tag}/{file}"), |answer| *answer.bytes.last_mut().unwrap() ^= 1);
    tried("SHA-256");
    release(dragoon_pack("0.7.41", "0.2.78"));
    site.put(&format!("{tag}/SHA256SUMS"), format!("{}  other.zip\n", "ab".repeat(32)));
    tried("no checksum");
    // Released under Dragoon's name, with a right checksum, but Emissary's inside.
    release(emissary_pack("0.7.41", "0.2.78"));
    tried("another version (emissary 0.7.41)");
    // And the other way round.
    let list = json!([site.release("android-v0.2.78", "2026-12-28T00:00:00Z", &[(PACK, dragoon_pack("0.7.41", "0.2.78"))])]);
    site.put("releases", list.to_string());
    packs.refresh().unwrap();
    let outcome = settings::install(&engines, &packs, &pick("emissary", "0.7.41"));
    assert!(refused(&outcome).contains("another version (dragoon 0.7.41)"), "{outcome:?}");
    nothing_left(dir.path(), &packs);
}

#[test]
fn dragoons_releases_out_of_reach_change_nothing_for_emissary() {
    // (with_one's site has no list of Dragoon's: 404.)
    let (_dir, engines, site, packs) = with_one();
    assert_eq!(offered(&packs), ["emissary 0.7.41 0.2.78"]);
    site.put("dragoon", "[]");
    assert!(settings::refresh(&engines, &packs).ok && packs.offered().len() == 1);
    let release = dragoon_release(&site, "dragoon-android-v0.7.41", "0.2.78", &[(&dragoon_file("0.7.41"), dragoon_pack("0.7.41", "0.2.78"))]);
    site.put("dragoon", json!([release]).to_string());
    assert!(settings::refresh(&engines, &packs).ok && packs.offered().len() == 2);
    // What was known stays.
    site.put("dragoon", "<html>");
    assert!(settings::refresh(&engines, &packs).ok && packs.offered().len() == 2);
    assert!(settings::install(&engines, &packs, &pick("emissary", "0.7.41")).ok);
}
