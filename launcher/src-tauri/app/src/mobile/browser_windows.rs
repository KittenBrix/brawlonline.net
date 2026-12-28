//! iOS and Android: web pages are not opened in windows of their own (a phone has one window): the address
//! opens in the system's browser instead. The same API as ../browser_windows.rs.

use crate::host::Host;
use crate::shell::WindowRequest;
use ppo_ipc::IpcError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::AppHandle;

#[derive(Default)]
pub struct BrowserWindows {
    always_on_top: AtomicBool,
}

impl BrowserWindows {
    pub fn is_always_on_top(&self) -> bool {
        self.always_on_top.load(Ordering::SeqCst)
    }

    pub fn set_always_on_top(&self, _app: &AppHandle, enabled: bool) {
        self.always_on_top.store(enabled, Ordering::SeqCst);
    }

    #[allow(dead_code)]
    pub fn on_menu_event(&self, _app: &AppHandle, _id: &str) {}

    pub async fn open(&self, _app: &AppHandle, host: &Arc<Host>, request: WindowRequest) -> Result<(), IpcError> {
        host.open_external(request.address.as_str());
        Ok(())
    }
}
