//! The game clients offered by the fork's GitHub releases (releases.rs), downloaded, checked against the release's
//! SHA256SUMS and unpacked for the store. Nothing is asked for before [`Packs::refresh`], and nothing downloaded before
//! [`Packs::fetch`], which the page calls only after the player agreed. What a download leaves behind when it fails or is
//! stopped is deleted.

// As in engines.rs.
#![allow(clippy::disallowed_methods)]

use crate::pack::{self, MOST_BYTES};
use crate::releases::{self, Releases};
use crate::settings::{Download, FetchError, Offer, PackFolder, Packs, Phase};
use ppo_engines::Version;
use ppo_http::undici::{Fetch, HeadersInit, Redirect, RequestInit, Response};
use ppo_http::Trust;
use sha2::{Digest, Sha256};
use std::fs;
use std::future::Future;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// GitHub's API answers an address no more for a while.
const LIMITED: &str = "GitHub takes no more questions from this connection for now. Try again in an hour.";
const MOST_TEXT: usize = 16 << 20;
/// How often a download that gets nothing looks whether it was stopped.
const LOOK: Duration = Duration::from_millis(200);

pub struct ReleasePacksOptions {
    /// GitHub's list of the repository's releases.
    pub releases: String,
    /// How the address of every file must start.
    pub downloads: String,
    /// The page that leads to the newest release (no prerelease is), which has no limit: for when the list can't be asked for.
    pub latest: String,
    /// For the downloads, on the store's disk. It is this one's alone, and emptied at the start.
    pub folder: PathBuf,
    /// Android's name of this device's processor.
    pub abi: String,
    pub trust: Trust,
    /// GitHub isn't asked again before this has passed: it answers 60 an hour to an address, which phones on mobile
    /// data share.
    pub ask_every: Duration,
}

pub struct ReleasePacks {
    options: ReleasePacksOptions,
    known: Mutex<Known>,
    /// The one download there may be.
    now: Arc<Mutex<Option<Download>>>,
    stop: AtomicBool,
}

#[derive(Default)]
struct Known {
    releases: Releases,
    online_core: Option<Version>,
    asked: Option<Instant>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl ReleasePacks {
    pub fn new(options: ReleasePacksOptions) -> ReleasePacks {
        // (What an app that was ended in a download left.)
        let _ = fs::remove_dir_all(&options.folder);
        ReleasePacks { options, known: Mutex::default(), now: Arc::default(), stop: AtomicBool::new(false) }
    }

    async fn get(&self, url: &str) -> Result<Response, String> {
        let answer = self.ask(url, Redirect::Follow).await?;
        match answer.status {
            _ if answer.ok() => Ok(answer),
            403 | 429 => Err(LIMITED.into()),
            status => Err(format!("GitHub answered with an error ({status}).")),
        }
    }

    async fn ask(&self, url: &str, redirect: Redirect) -> Result<Response, String> {
        let headers = HeadersInit::List(vec![("user-agent".into(), "BrawlOnline-Android".into())]);
        let answer = Fetch::new(self.options.trust.clone()).fetch(url, RequestInit { headers, redirect, ..Default::default() }).await;
        answer.map_err(|err| {
            let cause = err.cause.as_ref().map_or_else(|| err.to_string(), |cause| cause.to_string());
            format!("GitHub can't be reached ({cause}). Check your connection.")
        })
    }

    /// The releases there are, as GitHub lists them, and true; when its API takes no more questions, the newest one by its
    /// page, and false.
    async fn list(&self) -> Result<(String, bool), String> {
        match self.text(&self.options.releases).await {
            Err(why) if why == LIMITED => self.newest().await.map(|one| (one, false)).ok_or(why),
            list => Ok((list?, true)),
        }
    }

    async fn newest(&self) -> Option<String> {
        let answer = self.ask(&self.options.latest, Redirect::Manual).await.ok()?;
        let tag = answer.header("location")?.rsplit_once("/releases/tag/")?.1.to_owned();
        let folder = format!("{}{tag}/", self.options.downloads);
        let sums = self.text(&format!("{folder}SHA256SUMS")).await.ok()?;
        let mut sizes = Vec::new();
        for name in releases::listed_packs(&sums, &self.options.abi) {
            // (Only the answer's head: its body is dropped.)
            let size = self.get(&format!("{folder}{name}")).await.ok()?.header("content-length")?.parse().ok()?;
            sizes.push((name, size));
        }
        (!sizes.is_empty()).then(|| releases::list_of_one(&tag, &sums, &folder, &sizes))
    }

    async fn text(&self, url: &str) -> Result<String, String> {
        let (mut answer, mut all) = (self.get(url).await?, Vec::new());
        while let Some(piece) = answer.chunk().await.map_err(|_| "The connection was lost.")? {
            all.extend(piece);
            if all.len() > MOST_TEXT {
                return Err("GitHub's answer is too long.".into());
            }
        }
        String::from_utf8(all).map_err(|_| "GitHub's answer is no text.".into())
    }

    /// None: the player stopped it.
    async fn unless_stopped<T>(&self, work: impl Future<Output = T>) -> Result<T, FetchError> {
        let mut work = std::pin::pin!(work);
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err(FetchError::Stopped);
            }
            tokio::select! {
                done = &mut work => return Ok(done),
                () = tokio::time::sleep(LOOK) => {}
            }
        }
    }

    /// The pack's file at `path`, which is the one its release's SHA256SUMS names.
    async fn download(&self, pack: &releases::Pack, path: &Path) -> Result<(), FetchError> {
        let sums = self.unless_stopped(self.text(&pack.sums_url)).await??;
        let listed = releases::listed_sha256(&sums, &pack.file).ok_or("The release has no checksum for this download, so it can't be checked.")?;
        let mut answer = self.unless_stopped(self.get(&pack.url)).await??;
        let mut file = fs::File::create(path).map_err(not_written)?;
        let (mut hash, mut left) = (Sha256::new(), pack.offer.bytes);
        while let Some(piece) = self.unless_stopped(answer.chunk()).await?.map_err(|_| "The connection was lost. Try again.")? {
            // (Never more than was announced: the phone's space.)
            left = left.checked_sub(piece.len() as u64).ok_or("The download is larger than the release's file.")?;
            hash.update(&piece);
            file.write_all(&piece).map_err(not_written)?;
            if let Some(now) = lock(&self.now).as_mut() {
                now.done += piece.len() as u64;
            }
        }
        if left > 0 {
            return Err("The download ended too early. Try again.".into());
        }
        let sha256: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if sha256 != listed {
            return Err("The download is not the release's file (its SHA-256 is another one), so it was deleted.".into());
        }
        Ok(())
    }
}

fn not_written(err: io::Error) -> String {
    if err.kind() == io::ErrorKind::StorageFull {
        return "There is not enough space on this device.".into();
    }
    format!("The download could not be written: {err}")
}

/// The request's own small runtime: [`Packs`] is called on threads that may wait.
fn wait<T>(work: impl Future<Output = Result<T, FetchError>>) -> Result<T, FetchError> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|err| err.to_string())?;
    runtime.block_on(work)
}

/// Deletes the file, however the download ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// While there is one, there is no other download.
struct UnderWay(Arc<Mutex<Option<Download>>>);

impl Drop for UnderWay {
    fn drop(&mut self) {
        *lock(&self.0) = None;
    }
}

impl Packs for ReleasePacks {
    fn offered(&self) -> Vec<Offer> {
        lock(&self.known).releases.packs.iter().map(|pack| pack.offer.clone()).collect()
    }

    fn online_core(&self) -> Option<Version> {
        lock(&self.known).online_core.clone()
    }

    fn refresh(&self) -> Result<(), String> {
        if lock(&self.known).asked.is_some_and(|asked| asked.elapsed() < self.options.ask_every) {
            return Ok(());
        }
        let asked = wait(async {
            let (list, all) = self.list().await?;
            let found = releases::read(&list, &self.options.abi, &self.options.downloads)?;
            let said = match &found.newest_manifest {
                Some(url) => self.text(url).await.ok().and_then(|json| releases::manifest_core(&json)),
                None => None,
            };
            Ok((said.or_else(|| found.newest_core.clone()), found, all))
        });
        match asked {
            Ok((online_core, mut releases, all)) => {
                let mut known = lock(&self.known);
                if !all {
                    // (What was known besides can still be had.)
                    for other in std::mem::take(&mut known.releases.packs) {
                        if !releases.packs.iter().any(|pack| pack.file == other.file) {
                            releases.packs.push(other);
                        }
                    }
                    releases.packs.sort_by(|a, b| b.offer.version.cmp(&a.offer.version));
                }
                *known = Known { releases, online_core, asked: Some(Instant::now()) };
                Ok(())
            }
            Err(FetchError::Failed(why)) => Err(why),
            Err(FetchError::Stopped) => Ok(()),
        }
    }

    fn fetch(&self, backend: &str, version: &Version) -> Result<PackFolder, FetchError> {
        let pack = lock(&self.known).releases.packs.iter().find(|pack| pack.offer.backend == backend && pack.offer.version == *version).cloned();
        let pack = pack.ok_or("This version can't be downloaded any more.")?;
        if pack.offer.bytes > MOST_BYTES {
            return Err("The download is too large to be a game client.".into());
        }
        let mut now = lock(&self.now);
        if now.is_some() {
            return Err("Another download is under way.".into());
        }
        *now = Some(Download { backend: backend.to_owned(), version: version.to_string(), done: 0, total: pack.offer.bytes, phase: Phase::Downloading });
        drop(now);
        let under_way = UnderWay(self.now.clone());
        self.stop.store(false, Ordering::SeqCst);
        let zip = self.options.folder.join("pack.zip");
        let _scratch = Scratch(zip.clone());
        fs::create_dir_all(&self.options.folder).map_err(not_written)?;
        wait(self.download(&pack, &zip))?;
        if let Some(now) = lock(&self.now).as_mut() {
            now.phase = Phase::Installing;
        }
        let folder = PackFolder::new(self.options.folder.join("unpacked"));
        let manifest = pack::open(&zip, &folder, &self.options.abi)?;
        if manifest.backend != backend || manifest.version != *version {
            return Err(format!("The download is another version ({} {}).", manifest.backend, manifest.version).into());
        }
        Ok(folder.with(under_way))
    }

    fn progress(&self) -> Option<Download> {
        lock(&self.now).clone()
    }

    fn cancel(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
