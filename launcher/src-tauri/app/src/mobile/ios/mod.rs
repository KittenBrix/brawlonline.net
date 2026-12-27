//! iOS: UIKit through the Objective-C runtime, and the app's Swift (gen/apple/Sources, `ppo_ios_*`).

mod emissary;
mod engine_host;
mod files_app;
mod key_storage;
pub mod menu_input;
pub mod message_box;
pub mod open_dialog;
pub mod save_dialog;
pub mod screen;
pub mod shell;
pub mod system;

pub use emissary::{prepare, register};
use std::path::PathBuf;

/// The system's name in messages.
pub const OS_NAME: &str = "iOS";

/// Before the launcher starts.
pub fn set_up_process() {
    ppo_accounts::safe_storage::given::give(std::sync::Arc::new(key_storage::Keychain));
    emissary::set_up_process();
}

/// The packaged files are beside the program (ppo_platform's `resources_path`).
pub fn given_resources() -> Option<PathBuf> {
    None
}

/// The folders of the page (`dist`) and of the icons: copied into the app's bundle, beside the
/// program (gen/apple/project.yml).
pub fn page_folders(paths: &ppo_core::AppPaths) -> (PathBuf, PathBuf) {
    let bundle = paths.exe.parent().map(PathBuf::from).unwrap_or_default();
    (bundle.join("dist"), bundle.join("launcher-assets"))
}
