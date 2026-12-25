//! The live preview's Dolphin on a phone: one without a screen, in a process of its own, which the app starts and ends
//! ([`PreviewHost`], EmissaryRecomp's PreviewEngine.java). The desktop's preview (ppo-skins `preview_service.rs`) plays
//! its match in it through the comm file, as in its own render Dolphin.

use futures::future::BoxFuture;
use futures::FutureExt;
use ppo_dolphin_base::error::{DolphinError, DolphinResult};
use ppo_dolphin_base::netplay_args::CardOverlay;
use ppo_dolphin_base::render_queue::RenderDolphin;
use ppo_dolphin_base::types::ReplayPlaybackStatus;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const LOG: ppo_core::Scope = ppo_core::Scope::new("skins/preview");
/// A phone boots the game slower than a PC: longer than the desktop's 90 s, which only starts once this is through.
const START_TIMEOUT: Duration = Duration::from_secs(240);
const POLL: Duration = Duration::from_millis(100);
/// The picture's frames a second: each is read back and packed as a JPEG, next to the game itself.
const VIEW_FPS: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostState {
    /// Never started, or closed (by the page, or for a game that starts).
    Closed,
    Open,
    /// Gone by itself.
    Died,
}

/// The app's side. Its calls can block for a moment.
pub trait PreviewHost: Send + Sync {
    /// Starts it with the match of `comm` and the card seen through `overlay`. Err: why not, as the page shows it.
    /// `other_driver`: with the graphics driver the player's own games don't use.
    fn open(&self, comm: &Path, overlay: &Path, other_driver: bool) -> Result<(), String>;
    fn state(&self) -> HostState;
    fn close(&self);
}

/// What the previews of a run share.
pub struct Previews {
    pub host: Arc<dyn PreviewHost>,
    dir: PathBuf,
    card: PathBuf,
    /// The player's own graphics driver failed here, and the other one didn't.
    other_driver: AtomicBool,
}

impl Previews {
    pub fn new(host: Arc<dyn PreviewHost>, user_data: &Path, card: &Path) -> Arc<Previews> {
        Arc::new(Previews { host, dir: user_data.join("preview"), card: card.to_owned(), other_driver: AtomicBool::new(false) })
    }

    fn comm(&self) -> PathBuf {
        self.dir.join("comm.json")
    }

    fn status(&self) -> PathBuf {
        self.dir.join("comm.json.status.json")
    }

    /// Whole at once: Dolphin reads it every 40 ms.
    fn write_comm(&self, comm: &Map<String, Value>) -> std::io::Result<()> {
        let part = self.dir.join("comm.json.part");
        std::fs::write(&part, serde_json::to_vec(comm)?)?;
        std::fs::rename(part, self.comm())
    }

    fn read_status(&self) -> Option<Value> {
        serde_json::from_slice(&std::fs::read(self.status()).ok()?).ok()
    }

    /// Whether the match of `id` shows, or can't (the caller reads which). Err: how the wait ended.
    fn wait(&self, id: &Value) -> Result<(), HostState> {
        let deadline = Instant::now() + START_TIMEOUT;
        while Instant::now() < deadline {
            let state = self.host.state();
            if state != HostState::Open {
                return Err(state);
            }
            if let Some(status) = self.read_status().filter(|s| s["commandId"] == *id) {
                if status["state"] == json!("error") || status["state"] == json!("playing") && status["viewPort"].is_u64() {
                    return Ok(());
                }
            }
            std::thread::sleep(POLL);
        }
        Err(HostState::Open)
    }

    /// Starts the Dolphin with its first match; returns once it shows.
    fn start(&self, comm: &Map<String, Value>, overlay: &Path) -> Result<(), String> {
        let first = self.other_driver.load(Ordering::SeqCst);
        for other in [first, !first] {
            let _ = std::fs::remove_file(self.status());
            self.write_comm(comm).map_err(|e| e.to_string())?;
            self.host.open(&self.comm(), overlay, other)?;
            match self.wait(&comm["commandId"]) {
                Ok(()) => {
                    self.other_driver.store(other, Ordering::SeqCst);
                    return Ok(());
                }
                Err(HostState::Died) => LOG.warn(format!("The preview's Dolphin ended while starting (the other driver: {other})")),
                Err(HostState::Closed) => return Err("The preview was closed.".into()),
                Err(HostState::Open) => return Err("The preview did not start.".into()),
            }
        }
        Err("The game could not show a preview on this phone.".into())
    }
}

/// One start of it: its first `play` opens it, the next ones are for the match running.
pub struct PhonePreview {
    previews: Arc<Previews>,
    overlay: Option<CardOverlay>,
    started: AtomicBool,
}

impl PhonePreview {
    pub fn new(previews: Arc<Previews>, overlay: Option<CardOverlay>) -> Arc<PhonePreview> {
        Arc::new(PhonePreview { previews, overlay, started: AtomicBool::new(false) })
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

impl RenderDolphin for PhonePreview {
    fn play(&self, mut comm: Map<String, Value>) -> BoxFuture<'_, DolphinResult<()>> {
        async move {
            if let Some(view) = comm.get_mut("previewView") {
                view["fps"] = json!(VIEW_FPS);
            }
            let previews = self.previews.clone();
            if self.started.swap(true, Ordering::SeqCst) {
                return blocking(move || previews.write_comm(&comm).map_err(|e| e.to_string())).await;
            }
            ppo_common::fs_stat::create_dir_all(&previews.dir).map_err(|e| e.to_string())?;
            // (Without a file to try too: a game under an overlay can't write on the player's card.)
            let overlay = match &self.overlay {
                Some(o) => PathBuf::from((o.write)(previews.card.to_string_lossy().into_owned()).await?),
                None => {
                    let (card, out) = (previews.card.clone(), previews.dir.join("none.overlay"));
                    blocking(move || ppo_skins::card_overlay::write_card_overlay(&card, &[], &out).map(|()| out)).await?
                }
            };
            blocking(move || previews.start(&comm, &overlay)).await
        }
        .map(|r: Result<(), String>| r.map_err(DolphinError::new))
        .boxed()
    }
    fn read_status(&self) -> BoxFuture<'_, DolphinResult<Option<ReplayPlaybackStatus>>> {
        async { Ok(self.previews.read_status().map(ReplayPlaybackStatus::from_raw)) }.boxed()
    }
    fn is_open(&self) -> bool {
        self.previews.host.state() == HostState::Open
    }
    fn close(&self) -> BoxFuture<'_, DolphinResult<()>> {
        let host = self.previews.host.clone();
        async move {
            let _ = tokio::task::spawn_blocking(move || host.close()).await;
            Ok(())
        }
        .boxed()
    }
}

/// The picture's address at the page's own origin (the app's LiveStream.java): the page can't load the Dolphin's.
/// (`{ result: { url } }` for a skin, `{ url }` for a stage.)
pub fn address_for_the_page(answer: &mut Value) {
    for at in ["/result/url", "/url"] {
        let Some(url) = answer.pointer_mut(at) else { continue };
        let here = url.as_str().and_then(|url| url.strip_prefix("http://127.0.0.1:")).map(|rest| format!("/live/{rest}"));
        if let Some(here) = here {
            *url = json!(here);
        }
    }
}
