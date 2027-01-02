//! Android: what the dialogs decide without the system: names, endings, a box's buttons. Nothing but std, as
//! tests/android_dialogs.rs runs it on a computer.

use std::path::Path;

/// A document of the picker's (FilePicker.kt): its address, and its name as its app gives it.
#[derive(Debug, PartialEq)]
pub struct Document {
    pub uri: String,
    pub name: String,
}

/// FilePicker.kt's answer: two lines each.
pub fn documents(answer: &str) -> Vec<Document> {
    let lines: Vec<&str> = answer.split('\n').collect();
    lines.chunks_exact(2).map(|two| Document { uri: two[0].to_owned(), name: two[1].to_owned() }).collect()
}

/// The filters' endings are only a wish to Android's picker, which shows every file. "*" and no ending: any.
pub fn has_ending(name: &str, endings: &[String]) -> bool {
    let name = name.to_lowercase();
    endings.is_empty() || endings.iter().any(|ending| ending == "*" || name.ends_with(&format!(".{}", ending.to_lowercase())))
}

/// ".iso, .rvz or .wbfs".
pub fn list_of(endings: &[String]) -> String {
    let endings: Vec<String> = endings.iter().map(|ending| format!(".{ending}")).collect();
    match endings.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => endings.concat(),
    }
}

/// What is told of a file whose ending is none of the filters': games are often downloaded packed.
pub fn wrong_ending(name: &str, endings: &[String]) -> (String, String) {
    let packed = ["zip", "7z", "rar"].iter().any(|ending| name.to_lowercase().ends_with(&format!(".{ending}")));
    if packed {
        let wanted = format!("Extract it first (your Files app can), then choose the file inside that ends in {}.", list_of(endings));
        (format!("{name} is a compressed file"), wanted)
    } else {
        (format!("{name} can't be used here"), format!("Choose a file that ends in {}.", list_of(endings)))
    }
}

/// The name for a file of the app's own: another app's word, so never a path, a hidden file or longer than a file
/// system takes (its ending stays).
pub fn file_name(name: &str) -> String {
    const MOST_BYTES: usize = 200;
    let name: String = name.chars().map(|c| if c == '/' || c == '\\' || c.is_control() { '_' } else { c }).collect();
    let name = name.trim().trim_start_matches('.');
    if name.is_empty() {
        return "Imported".to_owned();
    }
    let mut from = name.len().saturating_sub(MOST_BYTES);
    while !name.is_char_boundary(from) {
        from += 1;
    }
    name[from..].to_owned()
}

/// The buttons that Android's dialog has a place for: (positive, negative, neutral), -1 for none. The cancelling
/// one is the negative, the others keep their order. None: more than its three.
pub fn places(buttons: usize, cancel: u32) -> Option<[i32; 3]> {
    if buttons > 3 {
        return None;
    }
    let cancel = usize::try_from(cancel).ok().filter(|cancel| *cancel < buttons);
    let mut rest = (0..buttons).filter(|index| Some(*index) != cancel).map(|index| index as i32);
    let (positive, second) = (rest.next(), rest.next());
    let (negative, neutral) = match cancel {
        Some(cancel) => (Some(cancel as i32), second),
        None => (second, rest.next()),
    };
    Some([positive, negative, neutral].map(|place| place.unwrap_or(-1)))
}

/// What "show in folder" gives to another app: a replay, a video, saved logs. Not a disc image, a memory card or
/// anything of the profile.
pub fn is_shared(path: &str) -> bool {
    let ending = Path::new(path).extension().map(|ending| ending.to_string_lossy().to_lowercase());
    ending.is_some_and(|ending| ["brep", "mp4", "zip"].contains(&ending.as_str()))
}
