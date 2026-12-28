//! A game started the way upstream starts one, a DolphinInstance with the marker's path, reaches the
//! dispatcher and its host. One test: what is registered stays for the process.

use ppo_dolphin::instance::{DolphinInstance, SpawnOptions};
use ppo_engines::backends::default_registry;
use ppo_engines::{Arch, Dispatcher, DispatcherOptions, EngineHost, Launch, OnExit, Os, SystemInfo, Version, MANIFEST_FILE, MARKER_PROGRAM};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Host(Mutex<Option<(Launch, OnExit)>>);

impl EngineHost for Host {
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String> {
        *self.0.lock().unwrap() = Some((launch, on_exit));
        Ok(())
    }
    fn stop(&self) -> bool {
        let game = self.0.lock().unwrap().take();
        // (On another thread: see EngineHost::stop.)
        game.map(|(_, on_exit)| std::thread::spawn(move || on_exit(15))).is_some()
    }
    fn running(&self) -> bool {
        self.0.lock().unwrap().is_some()
    }
}

type Closes = Arc<Mutex<Vec<(Option<i64>, Option<String>)>>>;

fn instance(program: &str) -> (DolphinInstance, Closes) {
    let options = SpawnOptions { env: Some(vec![("ROOM".into(), "1".into())]), ..Default::default() };
    let instance = DolphinInstance::new(program, vec!["--base".into()], options);
    let closes = Closes::default();
    let told = closes.clone();
    instance.on_close(move |code, signal| {
        told.lock().unwrap().push((code, signal));
        Box::pin(async {})
    });
    (instance, closes)
}

fn manifest(backend: &str) -> String {
    format!(r#"{{ "v": 1, "backend": "{backend}", "version": "1.4.2", "core": "0.2.77", "host": "linked", "hostAbi": 1 }}"#)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_instance_starts_and_stops_the_dispatchers_game() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("program");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(dir.path().join("portable.txt"), "").unwrap();
    std::fs::write(folder.join(MARKER_PROGRAM), "").unwrap();
    std::fs::write(folder.join(MANIFEST_FILE), manifest("emissary")).unwrap();
    let program = folder.join(MARKER_PROGRAM).to_str().unwrap().to_owned();

    let host = Arc::new(Host::default());
    let system = SystemInfo { os: Os::Ios, os_version: Version::new(18, 0, 0), arch: Arch::Arm64, cpu_missing: Vec::new(), jit: false };
    ppo_engine_seam::register(Arc::new(Dispatcher::new(DispatcherOptions {
        engines: dir.path().join("engines"),
        registry: default_registry(),
        system,
        hosts: vec![("linked".into(), 1)],
        host: host.clone(),
    })));

    let (game, closes) = instance(&program);
    game.start(Some(vec!["--more".into()])).await.unwrap();
    let (launch, on_exit) = host.0.lock().unwrap().take().unwrap();
    assert_eq!((launch.env, launch.args), (vec![("ROOM".into(), "1".into())], vec!["--base".to_owned(), "--more".to_owned()]));
    on_exit(3);
    assert!(game.exited());
    assert_eq!(*closes.lock().unwrap(), [(Some(3), None)]);

    let (game, closes) = instance(&program);
    game.start(None).await.unwrap();
    game.stop();
    assert!(game.stopped());
    for _ in 0..1000 {
        if !closes.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(game.exited());
    assert_eq!(*closes.lock().unwrap(), [(None, Some("SIGTERM".to_owned()))]);

    // Why a client can't be used is the start's error.
    std::fs::write(folder.join(MANIFEST_FILE), manifest("dragoon")).unwrap();
    let (game, closes) = instance(&program);
    let error = game.start(None).await.unwrap_err();
    assert!(format!("{error:?}").contains("Dragoon doesn't run on this device's processor (arm64)."), "{error:?}");
    assert!(closes.lock().unwrap().is_empty());
}
