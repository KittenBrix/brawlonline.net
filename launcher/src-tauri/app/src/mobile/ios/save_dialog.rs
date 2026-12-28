//! iOS: the save dialog (host/save_dialog.rs). There is no picker for a new file here: the file goes into the app's
//! Documents folder, which the Files app shows (On My iPad/iPhone, the app's folder; UIFileSharingEnabled), and its
//! path is the answer, so what a caller writes (the logs' zip) is there for the player.

use ppo_core::Scope;
use ppo_main::setup::SaveDialogOptions;
use std::path::Path;

const LOG: Scope = Scope::new("ios/save_dialog");

pub fn show(options: &SaveDialogOptions, _title: Option<&str>, _owner: isize) -> Option<String> {
    let name = Path::new(&options.default_path).file_name().filter(|name| !name.is_empty())?;
    let folder = Path::new(&std::env::var_os("HOME")?).join("Documents");
    if let Err(err) = std::fs::create_dir_all(&folder) {
        LOG.warn(format!("The Documents folder could not be made: {err}"));
        return None;
    }
    Some(folder.join(name).to_string_lossy().into_owned())
}
