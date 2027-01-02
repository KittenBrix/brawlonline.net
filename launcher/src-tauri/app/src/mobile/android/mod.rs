//! Android: the same names as ios/. What is not made yet (docs/mobile-backends-plan.md, C6 and later) answers as a
//! system that can't do it, and says so in the log.

mod app_update;
mod emissary;
mod engine_host;
mod engine_process;
#[cfg(debug_assertions)]
mod fake_engine;
mod import_ipc;
mod import_old;
mod java;
mod key_storage;
pub mod menu_input;
pub mod message_box;
pub mod open_dialog;
mod packs;
mod phone;
mod picked;
mod releases;
pub mod save_dialog;
pub mod screen;
pub mod shell;
pub mod system;
#[cfg(debug_assertions)]
mod try_box;
#[cfg(debug_assertions)]
mod try_engine;

pub use app_update::register as register_app_update;
pub use emissary::{prepare, set_up_process};
pub use import_ipc::register as register_old_app_import;
pub use phone::register as register_phone;
use std::path::PathBuf;

/// The system's name in messages.
pub const OS_NAME: &str = "Android";

/// As the launcher's modules are made: the game clients, and the app's own updates.
pub fn register(user_data: &str) {
    emissary::register(user_data);
    app_update::start();
    phone::start(user_data);
}

/// The app's own files folder: LauncherStart.kt sets HOME to it before the start.
fn files() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// The packaged files, which Bundled.kt unpacks out of the APK before the start. (The program is the system's
/// /system/bin/app_process64: nothing is beside it.)
pub fn given_resources() -> Option<PathBuf> {
    Some(files().join("bundled"))
}

/// The folders of the page (`dist`) and of the icons.
pub fn page_folders(paths: &ppo_core::AppPaths) -> (PathBuf, PathBuf) {
    (paths.resources.join("dist"), paths.resources.join("launcher-assets"))
}
