//! The start's translation and a phone's first start, without the backend around them.

use brawlbackend::engine::{Game, GameStart};
use brawlbackend::profile::{first_start, Folders};
use serde_json::{json, Value};

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

#[test]
fn a_command_line_becomes_the_apps_message_and_nothing_is_lost() {
    let args = words("-u /d/User -C Dolphin.Core.WiiSDCard=True -C Dolphin.General.WiiSDCardPath=/d/sd.raw -C A.B=1 -C A.B=2 -e /d/P+.dol --new-thing 7");
    let start = GameStart::new(3, Game::Dolphin, &[("K".into(), "v".into())], &args);
    assert_eq!((start.user.as_deref(), start.boot.as_deref(), start.comm.as_deref()), (Some("/d/User"), Some("/d/P+.dol"), None));
    assert_eq!(start.config["Dolphin.General.WiiSDCardPath"], "/d/sd.raw");
    assert_eq!(start.config["A.B"], "2");
    assert_eq!(start.rest, ["--new-thing", "7"]);
    assert_eq!(start.env["K"], "v");
    // An argument whose value is missing is not dropped either.
    assert_eq!(GameStart::new(1, Game::Dolphin, &[], &words("-e")).rest, ["-e"]);
}

#[test]
fn the_settings_are_copied_once_and_a_file_that_cant_be_read_is_never_replaced() {
    let dir = std::env::temp_dir().join(format!("brawlbackend-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folders = Folders {
        launcher: dir.join("launcher"),
        data: dir.join("data"),
        cache: dir.join("cache"),
        old_settings: dir.join("old.json"),
        replays: dir.join("replays"),
        disc: String::new(),
    };
    let file = folders.launcher.join("Settings");
    std::fs::create_dir_all(&dir).unwrap();

    std::fs::write(&folders.old_settings, "{ \"settings\": {").unwrap();
    assert!(first_start(&folders).unwrap_err().contains("old.json"));
    assert!(!file.exists());

    std::fs::write(&folders.old_settings, json!({ "settings": { "matchMobile": false, "gameFilesFolder": "/elsewhere" } }).to_string()).unwrap();
    first_start(&folders).unwrap();
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&file).unwrap()).unwrap()["settings"].clone();
    assert_eq!((&read()["matchMobile"], &read()["interfaceZoom"], &read()["isoPath"]), (&json!(false), &json!(200), &Value::Null));
    assert_eq!(read()["gameFilesFolder"], json!(folders.data));

    std::fs::write(&file, "the player's").unwrap();
    first_start(&folders).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "the player's");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// EmissaryRecomp gets a mod's codes by its folder on the card, which the desktop's start does not say.
#[tokio::test]
async fn a_mods_folder_is_read_from_its_card() {
    use brawlbackend::phone_play::{mod_on, ModPlay};
    use ppo_brawl_assets::fat32_writer::Fat32Volume;
    use ppo_brawl_assets::testing::fat_image::{make_empty_fat32_image, EmptyFat32};
    use ppo_dolphin_mods::plus_family::{card_key_sync, plus_family_builds};

    let dir = std::env::temp_dir().join(format!("brawlbackend-mod-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (card, boot) = (dir.join("sd.raw"), dir.join("boot.dol"));
    std::fs::write(&boot, "boot").unwrap();
    make_empty_fat32_image(&card, EmptyFat32::default()).unwrap();
    let mut volume = Fat32Volume::open_with(&card, true).unwrap();
    volume.write_file("/Mod+/NETPLAY.GCT", b"codes").unwrap();
    volume.close().unwrap();
    let (card, boot) = (card.to_str().unwrap(), boot.to_str().unwrap());

    assert_eq!(mod_on(plus_family_builds(), card, boot).await, None, "a mod nobody knows");
    let mut build = plus_family_builds()[0].clone();
    let code = card_key_sync(card, "Mod+", boot).unwrap().split_once(':').unwrap().1.to_owned();
    (build.name, build.folder, build.codes) = ("Mod".into(), "Mod+".into(), vec![code]);
    for own_launcher in [None, Some(true)] {
        build.own_launcher = own_launcher;
        assert_eq!(mod_on(&[build.clone()], card, boot).await, Some(ModPlay { folder: "Mod+".into(), name: "Mod".into() }));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
