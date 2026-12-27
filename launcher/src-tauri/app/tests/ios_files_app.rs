//! Which of the app's files iOS's Files app is opened at (src/mobile/ios/files_app.rs), on a computer.
#![cfg(unix)]

#[path = "../src/mobile/ios/files_app.rs"]
mod files_app;

use std::path::Path;

fn address(path: &str, is_folder: bool) -> Option<String> {
    files_app::address(Path::new(path), Path::new("/var/mobile/App"), is_folder)
}

#[test]
fn a_file_is_shown_by_its_folder_and_a_folder_by_itself() {
    assert_eq!(address("/var/mobile/App/Documents/logs.zip", false).as_deref(), Some("shareddocuments:///var/mobile/App/Documents"));
    assert_eq!(address("/var/mobile/App/Documents/Brawl Online/Replays", true).as_deref(), Some("shareddocuments:///var/mobile/App/Documents/Brawl%20Online/Replays"));
    assert_eq!(address("/var/mobile/App/Documents", true).as_deref(), Some("shareddocuments:///var/mobile/App/Documents"));
}

#[test]
fn what_files_does_not_show_has_no_address() {
    for path in ["/var/mobile/App/Library/Application Support/sessions.json", "/var/mobile/App/Documents/../Library/a", "/var/mobile/App/DocumentsX/a", "/etc/hosts", ""] {
        assert_eq!(address(path, false), None, "{path}");
        assert_eq!(address(path, true), None, "{path}");
    }
    // The Documents folder itself, taken for a file: its folder is the app's container.
    assert_eq!(address("/var/mobile/App/Documents", false), None);
}
