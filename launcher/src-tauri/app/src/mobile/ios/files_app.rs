//! iOS: the Files app's address of what the player may see of this app: its Documents folder, which Files shows (On My
//! iPad/iPhone, the app's folder; UIFileSharingEnabled). Nothing of the system: tests/ios_files_app.rs runs it on a computer.

use std::path::{Component, Path};

/// The address that opens Files at the folder `path` is in, or at `path` when it is a folder. None: it is not in
/// `home`'s Documents, so Files can't show it.
pub fn address(path: &Path, home: &Path, is_folder: bool) -> Option<String> {
    let documents = home.join("Documents");
    // (By its parts, not its text: "Documents/../Library" is not in Documents.)
    if !path.starts_with(&documents) || path.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    let folder = if is_folder { path } else { path.parent().filter(|parent| parent.starts_with(&documents))? };
    let url = tauri::Url::from_file_path(folder).ok()?;
    Some(format!("shareddocuments://{}", url.path()))
}
