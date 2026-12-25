//! The app's backend over a Project+ card made here: a skin brought in and turned on is on the next game's card in a
//! costume slot of its own, and nothing of it is there for an online match. So are songs, stages and texture packs.

use brawlskins::{Backend, Paths};
use ppo_brawl_assets::fat32_writer::Fat32Volume;
use ppo_brawl_assets::testing::fat_image::{make_empty_fat32_image, EmptyFat32};
use ppo_common::fs_stat::{create_dir_all, is_dir, is_file};
use ppo_ipc::RecordedEvents;
use ppo_skins::brres_edit::{new_brres, NewTexture};
use ppo_skins::extra_slots::Image;
use serde_json::{json, Value};
use skin_check::fixtures::{bones, costume, lz11_literals};
use ppo_stages::pac;
use std::path::{Path, PathBuf};

/// The stages of that crate's own tests.
#[allow(dead_code)]
#[path = "../../crates/stages/src/made_up.rs"]
mod made_up;

fn pac(fill: u8) -> Vec<u8> {
    lz11_literals(&costume(&bones(3), fill))
}

/// A Project+ card with one Mario costume and the menu files a new slot is added to.
fn make_card(card: &Path) {
    make_empty_fat32_image(card, EmptyFat32::default()).unwrap();
    let mut masq = vec![0, 0, 0x0c, 0];
    masq.resize(102, 0);
    let textures = |name: &str| {
        let image = Image { width: 32, height: 32, rgba: [9, 0, 0, 255].repeat(32 * 32) };
        new_brres(&[NewTexture { name: name.into(), source: image.pixels(32, 32) }]).unwrap()
    };
    let mut vol = Fat32Volume::open_with(card, true).unwrap();
    for (path, data) in [
        ("info/costumeslots/00.masq", masq),
        ("fighter/mario/FitMario00.pac", pac(0)),
        ("menu/common/char_bust_tex/MenSelchrFaceB000.brres", textures("MenSelchrFaceB.001")),
        ("menu/common/StockFaceTex.brres", textures("InfStc.0001")),
        ("info/portrite/InfFace0002.brres", textures("InfFace.0002")),
    ] {
        vol.write_file(&format!("/Project+/pf/{path}"), &data).unwrap();
    }
    vol.close().unwrap();
}

struct Phone {
    dir: PathBuf,
    backend: Backend,
}

impl Phone {
    /// `card` makes `sd.raw` in the folder it is given.
    fn new(name: &str, card: impl Fn(&Path)) -> Phone {
        let dir = std::env::temp_dir().join(format!("brawlskins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_dir_all(&dir).unwrap();
        card(&dir);
        let paths = Paths {
            user_data: dir.join("launcher"),
            card: dir.join("sd.raw"),
            disc: String::new(),
            online_dir: dir.join("User/Online"),
            assets: dir.join("GameAssets"),
            // (Nothing listens there: the list of checked mods built in is used.)
            website: "http://127.0.0.1:9".into(),
        };
        Phone { backend: Backend::new(paths, RecordedEvents::new()).unwrap(), dir }
    }
    fn ask(&self, name: &str, payload: Value) -> Value {
        self.backend.invoke(name, payload).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
    fn has(&self, name: &str, payload: Value) -> bool {
        !self.backend.invoke(name, payload).is_err_and(|e| e.starts_with("Not available on Android yet"))
    }
    fn told(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.dir.join("User/Online/skins.json")).unwrap()).unwrap()
    }
}

#[test]
fn a_skin_plays_offline_in_its_own_slot_and_never_reaches_an_online_match() {
    let phone = Phone::new("skin", |dir| make_card(&dir.join("sd.raw")));
    let card = std::fs::read(phone.dir.join("sd.raw")).unwrap();
    // No skin: the game starts as it did before there was a Skins page.
    assert_eq!(phone.ask("skins_library", json!({}))["skins"], json!([]));
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);

    let picked = phone.dir.join("FitMario00.pac");
    std::fs::write(&picked, pac(7)).unwrap();
    let got = phone.ask("skins_libraryImport", json!({ "paths": [picked], "build": "pplus", "tab": "skins" }));
    let sha = got["result"]["added"][0]["sha256"].as_str().unwrap_or_else(|| panic!("{got}")).to_owned();
    let lib = phone.ask("skins_libraryEnable", json!({ "sha256": sha, "on": true }));
    assert_eq!(lib["skins"][0]["enabled"], json!(true));
    // (Its own check says it could show online: the app keeps it off there all the same.)
    assert_eq!(lib["skins"][0]["checks"]["verdict"], json!("safe"), "{lib}");

    let cards = phone.backend.play_cards(false).unwrap().expect("a list with the skin");
    let list: Value = serde_json::from_slice(&std::fs::read(&cards.dolphin).unwrap()).unwrap();
    let entry = &list["cards"][0];
    assert_eq!(entry["card"], json!(phone.dir.join("sd.raw")));
    let overlay = std::fs::read(entry["overlay"].as_str().unwrap()).unwrap();
    let has = |bytes: &[u8]| overlay.windows(bytes.len()).any(|w| w == bytes);
    // The new slot is in Mario's list.
    assert!(has(&[0, 0, 0, 50]));
    // EmissaryRecomp's list names the same card and overlay.
    let recomp = std::fs::read_to_string(cards.recomp.unwrap()).unwrap();
    assert_eq!(cards.textures, None);
    assert!(recomp.starts_with(&format!("{}\t", phone.dir.join("sd.raw").display())), "{recomp}");

    // What the game is told: the slot locks in as the stock costume and is not shown online; no costume is replaced.
    let told = phone.told();
    assert_eq!(told["own"].as_array().unwrap().len(), 1);
    assert_eq!((&told["own"][0]["online"], &told["own"][0]["baseSlot"]), (&json!(false), &json!(0)));
    assert_eq!(told.get("replaced"), None);
    // No file by the name an online match opens a skin by ("$E001E0.."; a long name on the card is UTF-16).
    let marker: Vec<u8> = "$E001".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert!(!has(&marker) && !has(b"$E001"));

    // It can't take a stock costume's place, which online games would load.
    let refused = phone.backend.invoke("skins_replace", json!({ "sha256": sha, "build": "pplus", "on": true, "no": 0 }));
    assert!(refused.unwrap_err().contains("slot of its own"));
    // Not by a library that says so, either (the desktop's, copied over).
    let file = phone.dir.join("launcher/skins/library.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    saved["skins"][0]["replaces"] = json!({ "pplus": 0 });
    std::fs::write(&file, saved.to_string()).unwrap();
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);
    assert_eq!((&phone.told()["own"], phone.told().get("replaced")), (&json!([]), None));

    // Off again: as at first, and the card itself was never written.
    saved["skins"][0]["replaces"] = json!({});
    std::fs::write(&file, saved.to_string()).unwrap();
    phone.ask("skins_libraryEnable", json!({ "sha256": sha, "on": false }));
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);
    assert_eq!(phone.told()["own"], json!([]));
    assert!(std::fs::read(phone.dir.join("sd.raw")).unwrap() == card);

    // What the page leaves out is left out: a skin's pictures are its own, not of a mod looked at, and an install is
    // refused for the network this test doesn't have, not for how it was asked.
    let of = |more: Value| phone.ask("skins_libraryPictures", more)["pictures"].clone();
    let pictures = of(json!({ "shas": [sha] }));
    assert_eq!(pictures.as_object().unwrap().len(), 1, "{pictures}");
    assert_eq!(of(json!({ "shas": [sha], "looked": "__undefined" })), pictures);
    let failed = phone.backend.invoke("skins_listingInstall", json!({ "id": "x", "name": "x", "author": "__undefined", "shas": "__undefined" }));
    assert!(!failed.clone().unwrap_err().contains("payload"), "{failed:?}");

    // What a phone doesn't have says so.
    assert_eq!(phone.ask("skins_thumbs", json!({ "shas": [sha] })), json!({ "thumbs": { sha.as_str(): null } }));
    assert!(phone.backend.invoke("stages_preview", json!({})).unwrap_err().contains("running game"));
    assert!(!phone.has("skins_nothing", json!({})));
    assert_eq!(phone.ask("skins_builds", json!({}))["builds"], json!([]));
    let _ = std::fs::remove_dir_all(&phone.dir);
}

/// A tone as a .wav file.
fn wav() -> Vec<u8> {
    let tone: Vec<i16> = (0..32000).map(|i| ((i as f32 * 0.05).sin() * 16000.0) as i16).collect();
    ppo_brawl_assets::wav::encode_wav(32000.0, &[tone]).unwrap()
}

#[test]
fn a_song_and_a_stage_are_on_the_card_and_the_card_itself_stays() {
    let phone = Phone::new("stage", |dir| {
        made_up::card(dir);
        let mut vol = Fat32Volume::open_with(dir.join("sd.raw"), true).unwrap();
        let menu = [ppo_music::tlst::Entry { id: 0x26fa, title: Some("Menu 1".into()), odds: 40, volume: 80, ..Default::default() }];
        for folder in ["tracklist", "netplaylist"] {
            vol.write_file(&format!("/Project+/pf/sound/{folder}/Menu.tlst"), &ppo_music::tlst::write(&menu)).unwrap();
        }
        // (Where a build that plays songs of its own has them.)
        vol.write_file("/Project+/pf/sound/strm/Menu.brstm", &[1; 5000]).unwrap();
        vol.close().unwrap();
    });
    let card = std::fs::read(phone.dir.join("sd.raw")).unwrap();
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);
    let overlay = || {
        let cards = phone.backend.play_cards(false).unwrap().expect("a list");
        let recomp = std::fs::read_to_string(cards.recomp.expect("an overlay")).unwrap();
        String::from_utf8_lossy(&std::fs::read(recomp.trim_end().split('\t').nth(3).unwrap()).unwrap()).into_owned()
    };

    // A song of the player's.
    let song = phone.dir.join("Tune.wav");
    std::fs::write(&song, wav()).unwrap();
    let got = phone.ask("music_import", json!({ "paths": [song] }));
    let id = got["added"][0]["id"].as_str().unwrap_or_else(|| panic!("{got}")).to_owned();
    let change = json!({ "op": "add", "lists": ["Menu"], "key": format!("c:{id}") });
    let state = phone.ask("music_change", json!({ "build": "pplus", "change": change }));
    assert_eq!(state["lists"]["Menu"]["changed"], json!(true), "{state}");
    assert!(overlay().contains("launcher/music/songs"));
    // The page plays it itself, from the folder its game-asset address shows.
    let heard = phone.ask("music_play", json!({ "build": "pplus", "key": format!("c:{id}") }));
    assert!(is_file(phone.dir.join("GameAssets").join(heard["file"].as_str().unwrap())), "{heard}");
    assert_eq!(phone.ask("music_start", json!({})), json!({ "played": false }));
    assert_eq!(phone.ask("music_stop", json!({})), json!({ "success": true }));
    phone.ask("music_undo", json!({ "build": "pplus" }));
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);

    // Two stages: one with the stock floor, and one with another, which a game online could not have.
    let library = phone.ask("stages_library", json!({}));
    assert_eq!(library["skins"], json!([]), "{library}");
    for (name, half) in [("Same", 60.0), ("Wider", 75.0)] {
        let file = phone.dir.join(format!("{name}/STGFIELD.pac"));
        create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, made_up::stage(made_up::simple(half, 20.0, 2, name))).unwrap();
        phone.ask("skins_libraryImport", json!({ "paths": [file], "build": "pplus", "tab": "stages" }));
    }
    let library = phone.ask("stages_library", json!({}));
    let stages = library["skins"].as_array().unwrap();
    assert_eq!(stages.len(), 2, "{library}");
    let sha = |online: bool| {
        let one = stages.iter().find(|s| s["checks"]["fits"].as_array().unwrap().is_empty() != online);
        one.unwrap_or_else(|| panic!("{online}: {library}"))["sha256"].clone()
    };
    phone.ask("stages_turn", json!({ "sha256": sha(true), "layout": "Field", "on": true }));
    assert!(overlay().contains("launcher/stages/made"));
    phone.ask("stages_turn", json!({ "sha256": sha(true), "layout": "Field", "on": false }));
    // (Turned on offline only, as the desktop has it: Play leaves it out, since any game may be an online one.)
    phone.ask("stages_turn", json!({ "sha256": sha(false), "layout": "Field", "on": true }));
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);
    assert!(std::fs::read(phone.dir.join("sd.raw")).unwrap() == card);

    for name in ["music_listing", "music_install", "stages_listing", "stages_item", "stages_look", "stages_install", "stages_cancel", "stages_remove"] {
        assert!(phone.has(name, json!({ "id": "x", "key": "x", "sha256": "x", "page": 1 })), "{name}");
    }
    let _ = std::fs::remove_dir_all(&phone.dir);
}

#[test]
fn a_texture_pack_that_is_on_is_named_to_the_game() {
    let phone = Phone::new("textures", |dir| {
        make_card(&dir.join("sd.raw"));
        // What 0.2.69-2 left: a folder where the link to the game's is now.
        for (file, text) in [("launcher/skins/card/Load/Textures/RSBE01-pplus/Old/a.png", "old"), ("User/Load/Textures/RSBE01/mine.png", "mine")] {
            create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
    });
    assert_eq!(std::fs::read_to_string(phone.dir.join("User/Load/Textures/RSBE01-pplus/Old/a.png")).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(phone.dir.join("launcher/skins/card/Load/Textures/RSBE01/mine.png")).unwrap(), "mine");
    for old in ["RSBE01-pplus/Old", "RSBE01"] {
        std::fs::remove_dir_all(phone.dir.join("User/Load/Textures").join(old)).unwrap();
    }
    let pack = phone.dir.join("My pack");
    create_dir_all(&pack).unwrap();
    std::fs::write(pack.join("tex1_32x32_0123456789abcdef_14.png"), b"png").unwrap();
    let got = phone.ask("skins_libraryImport", json!({ "paths": [pack], "build": "pplus", "tab": "skins" }));
    let folder = phone.dir.join("User/Load/Textures/RSBE01-pplus");
    let named = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{e}: {got}")).flatten().next().unwrap().file_name().into_string().unwrap();

    let cards = phone.backend.play_cards(false).unwrap().expect("a list");
    assert_eq!(cards.recomp, None);
    let list = std::fs::read_to_string(cards.textures.unwrap()).unwrap();
    let dirs: Vec<&str> = list.lines().map(|l| l.split_once('\t').unwrap().1).collect();
    assert!(dirs.iter().any(|d| Path::new(d).canonicalize().unwrap() == folder.canonicalize().unwrap()), "{list}");

    let set = |on: bool| phone.ask("skins_textureSet", json!({ "folder": "RSBE01-pplus", "name": named, "on": on }));
    set(false);
    assert!(is_dir(phone.dir.join("User/Load/TexturesOff")));
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);
    set(true);
    assert!(phone.backend.play_cards(false).unwrap().unwrap().textures.is_some());
    phone.ask("skins_textureRemove", json!({ "folder": "RSBE01-pplus", "name": named }));
    assert_eq!(phone.backend.play_cards(false).unwrap(), None);
    let _ = std::fs::remove_dir_all(&phone.dir);
}
