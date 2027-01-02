//! What Android's dialogs decide without Android (src/mobile/android/picked.rs), on a computer.

#[path = "../src/mobile/android/picked.rs"]
mod picked;

use picked::*;

fn endings(all: &[&str]) -> Vec<String> {
    all.iter().map(|ending| ending.to_string()).collect()
}

#[test]
fn the_pickers_answer_is_two_lines_a_document() {
    let of = |uri: &str, name: &str| Document { uri: uri.into(), name: name.into() };
    assert_eq!(documents(""), vec![]);
    assert_eq!(documents("content://a/1\nBrawl.iso"), vec![of("content://a/1", "Brawl.iso")]);
    // A document without a name is still one.
    assert_eq!(documents("content://a/1\n\ncontent://a/2\nb.zip"), vec![of("content://a/1", ""), of("content://a/2", "b.zip")]);
}

#[test]
fn a_file_has_one_of_the_filters_endings_in_any_case() {
    let discs = endings(&["iso", "nkit.iso", "rvz"]);
    assert!(has_ending("Brawl.ISO", &discs));
    assert!(has_ending("Brawl.nkit.iso", &discs));
    assert!(!has_ending("Brawl.zip", &discs));
    assert!(!has_ending("rvz", &discs));
    assert!(!has_ending("Brawliso", &discs));
    assert!(has_ending("anything", &[]));
    assert!(has_ending("anything", &endings(&["zip", "*"])));
}

#[test]
fn the_endings_are_told_in_words() {
    assert_eq!(list_of(&endings(&["bin"])), ".bin");
    assert_eq!(list_of(&endings(&["dol", "elf"])), ".dol or .elf");
    assert_eq!(list_of(&endings(&["gci", "raw", "gcp"])), ".gci, .raw or .gcp");
}

#[test]
fn a_packed_game_is_to_be_extracted_first() {
    let discs = endings(&["iso", "rvz"]);
    for name in ["Brawl.zip", "Brawl.7Z", "Brawl.rar"] {
        let (message, detail) = wrong_ending(name, &discs);
        assert_eq!(message, format!("{name} is a compressed file"));
        assert_eq!(detail, "Extract it first (your Files app can), then choose the file inside that ends in .iso or .rvz.");
    }
    assert_eq!(wrong_ending("a.txt", &discs), ("a.txt can't be used here".into(), "Choose a file that ends in .iso or .rvz.".into()));
}

#[test]
fn another_apps_name_is_no_path() {
    assert_eq!(file_name("Brawl (Europe).iso"), "Brawl (Europe).iso");
    assert_eq!(file_name("../../.config/settings.json"), "_.._.config_settings.json");
    assert_eq!(file_name("/data/x.zip"), "_data_x.zip");
    for name in ["", ".", "..", " . ", "\u{0}"] {
        let name = file_name(name);
        assert!(!name.is_empty() && !name.starts_with('.') && !name.contains('\0'), "{name:?}");
    }
    let long = file_name(&format!("{}.iso", "é".repeat(300)));
    assert!(long.len() <= 200 && long.ends_with("é.iso"));
}

#[test]
fn a_boxs_buttons_have_their_places_and_the_cancelling_one_is_the_negative() {
    // (positive, negative, neutral)
    assert_eq!(places(1, 0), Some([-1, 0, -1]));
    assert_eq!(places(2, 1), Some([0, 1, -1]));
    assert_eq!(places(2, 0), Some([1, 0, -1]));
    assert_eq!(places(3, 1), Some([0, 1, 2]));
    // None of them cancels.
    assert_eq!(places(2, 9), Some([0, 1, -1]));
    assert_eq!(places(3, 9), Some([0, 1, 2]));
    assert_eq!(places(4, 3), None);
}

#[test]
fn a_replay_a_video_and_logs_are_shared_and_nothing_else() {
    for path in ["/files/a.brep", "/files/render.MP4", "/files/logs.zip"] {
        assert!(is_shared(path), "{path}");
    }
    for path in ["/files/Brawl.iso", "/files/sd.raw", "/files/sessions.json", "/files/Imported", ""] {
        assert!(!is_shared(path), "{path}");
    }
}
