//! The app's backend over a Project+ card made here: a skin brought in and turned on is on the next game's card in a
//! costume slot of its own, and nothing of it is there for an online match.

use brawlskins::{Backend, Paths};
use ppo_brawl_assets::fat32_writer::Fat32Volume;
use ppo_brawl_assets::testing::fat_image::{make_empty_fat32_image, EmptyFat32};
use ppo_ipc::RecordedEvents;
use ppo_skins::brres_edit::{new_brres, NewTexture};
use ppo_skins::extra_slots::Image;
use serde_json::{json, Value};
use skin_check::fixtures::{bones, costume, lz11_literals};
use std::path::{Path, PathBuf};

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
    fn new() -> Phone {
        let dir = std::env::temp_dir().join(format!("brawlskins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        make_card(&dir.join("sd.raw"));
        let paths = Paths {
            user_data: dir.join("launcher"),
            card: dir.join("sd.raw"),
            disc: String::new(),
            online_dir: dir.join("User/Online"),
            // (Nothing listens there: the list of checked mods built in is used.)
            website: "http://127.0.0.1:9".into(),
        };
        Phone { backend: Backend::new(paths, RecordedEvents::new()).unwrap(), dir }
    }
    fn ask(&self, name: &str, payload: Value) -> Value {
        self.backend.invoke(name, payload).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
    fn told(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.dir.join("User/Online/skins.json")).unwrap()).unwrap()
    }
}

#[test]
fn a_skin_plays_offline_in_its_own_slot_and_never_reaches_an_online_match() {
    let phone = Phone::new();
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
    let recomp = std::fs::read_to_string(&cards.recomp).unwrap();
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
    assert!(phone.backend.invoke("stages_library", json!({})).unwrap_err().starts_with("Not available on Android yet"));
    assert_eq!(phone.ask("skins_builds", json!({}))["builds"], json!([]));
    let _ = std::fs::remove_dir_all(&phone.dir);
}
