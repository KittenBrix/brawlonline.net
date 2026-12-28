//! Dolphin as the app's own client: upstream's start of a program, as the app's Dolphin is told it.

use ppo_dolphin_base::netplay_args::{
    build_netplay_dolphin_args, build_render_dolphin_args, card_list_args, NetplayArgsInput, RenderDolphinSettings,
};
use ppo_engine_seam::dolphin::{link_tool, stand_in, DolphinStart, Screen, DOLPHIN_HOST};
use ppo_engines::backends::default_registry;
use ppo_engines::{Arch, Dispatcher, DispatcherOptions, EngineHost, Launch, OnExit, Os, SystemInfo, Version};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Host(Mutex<Vec<Launch>>);

impl EngineHost for Host {
    fn start(&self, launch: Launch, _: OnExit) -> Result<(), String> {
        self.0.lock().unwrap().push(launch);
        Ok(())
    }
    fn stop(&self) -> bool {
        false
    }
    fn running(&self) -> bool {
        false
    }
}

/// The start that the app's host gets for `args`, through the dispatcher as upstream's launcher reaches it.
fn started(dir: &Path, args: &[String]) -> Result<DolphinStart, String> {
    let program = stand_in(&dir.join("dolphin"), &Version::new(0, 2, 77)).unwrap();
    let host = Arc::new(Host::default());
    let dispatcher = Dispatcher::new(DispatcherOptions {
        engines: dir.join("engines"),
        registry: default_registry(),
        system: SystemInfo {
            os: Os::Android,
            os_version: Version::new(14, 0, 0),
            arch: Arch::Arm64,
            cpu_missing: Vec::new(),
            jit: true,
        },
        hosts: vec![(DOLPHIN_HOST.0.into(), DOLPHIN_HOST.1)],
        host: host.clone(),
    });
    let program = program.to_str().unwrap();
    assert!(dispatcher.handles(program));
    dispatcher.start(program, &[("NAME".into(), "value".into())], args, Box::new(|_| ()))?;
    let launch = host.0.lock().unwrap().remove(0);
    assert_eq!(launch.manifest.backend, "dolphin");
    assert!(!launch.manifest.no_online(), "Brawl Online's Dolphin plays online");
    DolphinStart::new(&launch)
}

fn user(dir: &Path, ini: &str) -> Vec<String> {
    let user = dir.join("netplay").join("User");
    std::fs::create_dir_all(user.join("Config")).unwrap();
    std::fs::write(user.join("Config/Dolphin.ini"), ini).unwrap();
    vec!["-u".into(), user.to_str().unwrap().into()]
}

const INI: &str = "[Online]\nDefaultISO = /wrong.iso\n[Core]\nDefaultISO = /files/Imported/Brawl Disc.iso\n";

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_owned()).collect()
}

#[test]
fn play_is_the_card_the_boot_file_and_the_disc_of_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let input = NetplayArgsInput {
        user_args: user(dir.path(), INI),
        sd_card_image: Some("/files/sd.raw".into()),
        boot_file: Some("/files/launcher.dol".into()),
        ..Default::default()
    };
    let mut args = build_netplay_dolphin_args(&input).unwrap();
    args.extend(card_list_args("/files/cards.json"));
    let start = started(dir.path(), &args).unwrap();
    assert_eq!(start.screen, Screen::Card);
    assert_eq!(start.user, input.user_args[1]);
    assert_eq!(start.boot.as_deref(), Some("/files/launcher.dol"));
    assert_eq!(start.disc.as_deref(), Some("/files/Imported/Brawl Disc.iso"));
    // (Upstream makes the card's path a full one: on Windows, where this test runs too, with its drive.)
    let card = std::path::absolute("/files/sd.raw").unwrap();
    assert_eq!((start.card.as_deref(), start.card_list.as_deref()), (card.to_str(), Some("/files/cards.json")));
    assert_eq!(start.env["NAME"], "value");
    // What every player's game must share goes along.
    assert_eq!(start.config["SYSCONF.IPL.AR"], "True");
    assert_eq!(start.config["Logger.Logs.Brawlback"], "True");
    let json = serde_json::to_value(&start).unwrap();
    assert_eq!(
        (&json["screen"], &json["cardList"], json.get("room")),
        (&"card".into(), &"/files/cards.json".into(), None)
    );
}

#[test]
fn normal_input_delay_is_played_as_smooth_and_any_other_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let delay = |online: &str, more: &[&str]| {
        let mut args = user(dir.path(), &format!("[Core]\nDefaultISO = /b.iso\n[Online]\n{online}"));
        args.extend(strings(&["-C", "Dolphin.General.WiiSDCardPath=/sd.raw", "-e", "/l.dol"]));
        args.extend(strings(more));
        started(dir.path(), &args).unwrap().config.get("Dolphin.Online.InputDelay").cloned()
    };
    assert_eq!(delay("InputDelay = 0\n", &[]).as_deref(), Some("-2"));
    assert_eq!(delay("", &[]).as_deref(), Some("-2"));
    for own in ["-1", "-2", "-3", "2"] {
        assert_eq!(delay(&format!("InputDelay = {own}\n"), &[]), None);
    }
    // Nobody plays in a replay.
    assert_eq!(delay("InputDelay = 0\n", &["-i", "/comm.json"]), None);
}

#[test]
fn a_mods_room_plays_on_its_own_disc() {
    let dir = tempfile::tempdir().unwrap();
    let mut args = user(dir.path(), INI);
    args.extend(strings(&[
        "-C",
        "Dolphin.General.WiiSDCardPath=/m.raw",
        "-C",
        "Dolphin.Core.DefaultISO=/m.iso",
        "-e",
        "/m.dol",
        "--mods-room",
        "{\"a\":\"b=c\"}",
    ]));
    let start = started(dir.path(), &args).unwrap();
    assert_eq!((start.disc.as_deref(), start.room.as_deref()), (Some("/m.iso"), Some("{\"a\":\"b=c\"}")));
    assert!(!start.config.contains_key("Dolphin.Core.DefaultISO"));
}

#[test]
fn a_disc_alone_and_dolphins_own_screens() {
    let dir = tempfile::tempdir().unwrap();
    let base = user(dir.path(), "");
    let screen = |more: &[&str]| started(dir.path(), &[base.clone(), strings(more)].concat()).map(|start| start.screen);
    assert_eq!(screen(&["-C", "Dolphin.Core.WiiSDCard=False", "-e", "/game.iso"]), Ok(Screen::Disc));
    assert_eq!(screen(&["--controllers"]), Ok(Screen::Controllers));
    assert_eq!(screen(&[]), Ok(Screen::Main));
}

#[test]
fn what_the_apps_dolphin_cannot_do_is_an_error_not_another_game() {
    let dir = tempfile::tempdir().unwrap();
    let base = user(dir.path(), "[Core]\n");
    let refused = |more: &[String]| started(dir.path(), &[base.clone(), more.to_vec()].concat()).unwrap_err();
    assert!(refused(&build_render_dolphin_args(RenderDolphinSettings { music: false, resolution: 480 }))
        .contains("Previews and videos"));
    assert!(refused(&strings(&["--harness-port", "1"])).contains("--harness-port"));
    assert!(refused(&strings(&["-C", "Wii.Other.Key=1"])).contains("Wii.Other.Key"));
    assert!(refused(&strings(&["-C"])).contains("-C"));
    assert!(refused(&strings(&["-e", "/game.iso", "--mods-room", "{}"])).contains("without a card"));
    assert!(refused(&strings(&["-e", "/l.dol", "-C", "Dolphin.General.WiiSDCardPath=/sd.raw"]))
        .contains("No Brawl disc image set"));
}

/// DolphinTool is where upstream's launcher looks for it, through a link that follows the app's folder from install to
/// install.
#[test]
fn dolphin_tool_is_linked_beside_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let dolphin = dir.path().join("dolphin");
    let program = stand_in(&dolphin, &Version::new(0, 2, 77)).unwrap();
    let found = ppo_dolphin_base::dolphin_tool::dolphin_tool_next_to(program.to_str().unwrap());
    let unpacked = |install: &str| {
        let folder = dir.path().join(install);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("libdolphintool.so"), install).unwrap();
        folder.join("libdolphintool.so")
    };
    for install in ["first", "second"] {
        assert!(link_tool(&dolphin, &unpacked(install)).unwrap());
        assert_eq!(std::fs::read_to_string(&found).unwrap(), install);
    }
    // An app without it: the last one's link is gone, so nothing tries to run it.
    assert!(!link_tool(&dolphin, Path::new("")).unwrap());
    assert!(std::fs::symlink_metadata(&found).is_err());
}
