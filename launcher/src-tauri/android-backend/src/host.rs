//! What the desktop app's `host` is to its modules, for the Android app: there is no window here, so the pages' events
//! go to the app ([`Phone::event`]), and what needs the phone is asked of it ([`Phone::ask`]).

#[path = "../../app/src/host/art.rs"]
pub mod art;
#[path = "../../app/src/host/dolphin_host.rs"]
pub mod dolphin_host;
#[path = "../../app/src/host/process.rs"]
pub mod process;
#[path = "../../app/src/host/ready.rs"]
pub mod ready;
pub mod services;

use serde_json::Value;
use std::sync::Arc;

/// The app around the library (net.brawlonline.emissary.BackendNative), called from threads of the library's.
pub trait Phone: Send + Sync {
    /// An event for the pages (the desktop's `webContents.send`).
    fn event(&self, channel: &str, payload: Value);
    /// Something only the app can do: `openExternal`, `messageBox`, `startGame`... (host/services.rs, engine.rs). Waits
    /// for its answer.
    fn ask(&self, what: &str, with: Value) -> Result<Value, String>;
}

/// [`Phone::ask`] off the backend's own threads.
pub async fn ask(phone: &Arc<dyn Phone>, what: &'static str, with: Value) -> Result<Value, String> {
    let phone = phone.clone();
    tokio::task::spawn_blocking(move || phone.ask(what, with)).await.map_err(|e| e.to_string())?
}

pub mod message_box {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MessageBox {
        pub kind: String,
        pub buttons: Vec<String>,
        pub default_id: u32,
        pub cancel_id: u32,
        pub title: Option<String>,
        pub message: String,
        pub detail: String,
    }
}

pub struct Host {
    pub shutdown: crate::shutdown::Shutdown,
    pub phone: Arc<dyn Phone>,
}

impl Host {
    pub fn deliver(&self, channel: &str, args: &[Value]) {
        self.phone.event(channel, crate::own_settings::told(channel, args.first().cloned().unwrap_or(Value::Null)));
    }
}
