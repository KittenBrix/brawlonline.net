//! iOS and Android: what the mobile app has in place of the desktop's own. Both system folders export the
//! same names, so the rest of the launcher says `#[cfg(mobile)]` and `crate::mobile::...` and never names a
//! system. What is the same on both is beside this file (`browser_windows`, `multiview_window` and
//! `menu_input` take the desktop modules' places in main.rs).

#[cfg(target_os = "android")]
mod android;
pub mod engine_ipc;
pub mod engines;
#[cfg(target_os = "ios")]
mod ios;
pub mod viewport;

/// What the desktop's error box (applog.rs) is on a phone: the line in main.log, and a box for the player, made on a
/// thread of its own so the thread that failed (the main one, as often) is not what waits for the OK.
pub fn report_error(title: &str, content: &str) {
    const LOG: ppo_core::Scope = ppo_core::Scope::new("error");
    static SHOWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    LOG.error(format!("{title}: {content}"));
    // One box at a time: an error in the box's own thread would otherwise make boxes without end.
    if SHOWING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let (title, content) = (title.to_owned(), content.to_owned());
    let _ = std::thread::Builder::new().name("error-box".into()).spawn(move || {
        message_box::tell(&title, &content);
        SHOWING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

#[cfg(target_os = "android")]
pub use android::*;
#[cfg(target_os = "ios")]
pub use ios::*;
