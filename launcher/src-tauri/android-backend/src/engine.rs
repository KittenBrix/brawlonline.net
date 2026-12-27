//! A game's start on a phone. The desktop starts Dolphin and EmissaryRecomp as programs, with arguments and environment
//! variables. An app can't: its games are activities of its own. `ppo_dolphin::in_app` lets this stand in for the
//! program, as on iOS: a start becomes one message for the app ([`GameStart`]), and the game's end, which the app reports
//! ([`Engine::ended`]), is the program's exit to the desktop's code.
//!
//! What a start says is never thrown away: a setting or an argument this does not know goes along in `config` and `rest`,
//! so the app can refuse or pass on what a newer desktop asks for instead of playing without it.

use crate::host::Phone;
use crate::phone_play::{EmissaryPlay, PhonePlay};
use ppo_dolphin::in_app::{InAppEngine, OnExit};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// EmissaryRecomp's program in a version's folder: Linux's, the platform the desktop's code takes a phone for.
pub const EMISSARY_PROGRAM: &str = "WiiCompiled";

/// The file the desktop's code finds as Dolphin's program. It is empty and never run.
const DOLPHIN: &str = "no-dolphin-program";

/// A Dolphin for the desktop's code to install and find: the folder of its "bundled Dolphin" (`dolphin.json` and the empty
/// program), and the program.
pub fn stand_in(dir: &Path, version: &str) -> Result<(PathBuf, PathBuf), String> {
    let program = dir.join(DOLPHIN);
    let manifest = json!({ "version": version, "executable": DOLPHIN, "entries": [DOLPHIN], "files": 1, "size": 0 });
    for (file, text) in [(program.clone(), String::new()), (dir.join("dolphin.json"), manifest.to_string())] {
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok((dir.into(), program))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Game {
    Dolphin,
    Emissary,
}

/// What the app starts ([`Phone::ask`] `startGame`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStart {
    /// Told back with the game's end.
    pub run: u64,
    pub game: Game,
    /// `-u`: Dolphin's User folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// `-e`: what boots. None: Dolphin's own screens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boot: Option<String>,
    /// `-i`: what a playback plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comm: Option<String>,
    /// `--mods-room`'s JSON.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    /// `-C System.Section.Key=Value`, for this run alone. The last of two for one key counts, as in Dolphin.
    pub config: BTreeMap<String, String>,
    pub env: BTreeMap<String, String>,
    /// Arguments none of the above.
    pub rest: Vec<String>,
    /// EmissaryRecomp plays it (phone_play.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emissary: Option<EmissaryPlay>,
}

impl GameStart {
    pub fn new(run: u64, game: Game, env: &[(String, String)], args: &[String]) -> GameStart {
        let env = env.iter().cloned().collect();
        let mut start = GameStart { run, game, user: None, boot: None, comm: None, room: None, config: BTreeMap::new(), env, rest: vec![], emissary: None };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let to = match arg.as_str() {
                "-u" => &mut start.user,
                "-e" => &mut start.boot,
                "-i" => &mut start.comm,
                "--mods-room" => &mut start.room,
                "-C" => {
                    match args.next().and_then(|set| set.split_once('=')) {
                        Some((key, value)) => drop(start.config.insert(key.to_owned(), value.to_owned())),
                        None => start.rest.push(arg.clone()),
                    }
                    continue;
                }
                _ => {
                    start.rest.push(arg.clone());
                    continue;
                }
            };
            match args.next() {
                Some(value) => *to = Some(value.clone()),
                None => start.rest.push(arg.clone()),
            }
        }
        start
    }
}

#[derive(Default)]
struct Running {
    /// The last game's number.
    run: u64,
    on_exit: Option<OnExit>,
}

pub struct Engine {
    phone: Arc<dyn Phone>,
    dolphin: PathBuf,
    /// Set once the backend is up: no game starts before.
    play: OnceLock<PhonePlay>,
    running: Mutex<Running>,
    runtime: tokio::runtime::Handle,
}

impl Engine {
    /// `dolphin`: the file the desktop's code takes for Dolphin's program.
    pub fn new(phone: Arc<dyn Phone>, dolphin: PathBuf, runtime: tokio::runtime::Handle) -> Arc<Engine> {
        Arc::new(Engine { phone, dolphin, play: OnceLock::new(), running: Mutex::default(), runtime })
    }

    pub fn set_play(&self, play: PhonePlay) {
        let _ = self.play.set(play);
    }

    pub fn play(&self) -> Option<&PhonePlay> {
        self.play.get()
    }

    fn game(&self, program: &str) -> Option<Game> {
        let program = Path::new(program);
        if program == self.dolphin {
            Some(Game::Dolphin)
        } else {
            (program.file_name()? == EMISSARY_PROGRAM).then_some(Game::Emissary)
        }
    }

    /// The app's word that game `run` ended. An older game's, or a second one, says nothing.
    pub fn ended(&self, run: u64, code: i64) {
        let on_exit = {
            let mut now = self.running.lock().unwrap();
            if now.run != run {
                return;
            }
            now.on_exit.take()
        };
        if let Some(on_exit) = on_exit {
            // (What the launcher does then starts async work, and the app's thread is none of the runtime's.)
            self.runtime.spawn_blocking(move || on_exit(code));
        }
    }
}

/// `ask` waits for the app: not on a worker that the rest of the backend needs meanwhile.
pub fn wait_for<T>(ask: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current() {
        Ok(now) if now.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(ask),
        _ => ask(),
    }
}

impl InAppEngine for Engine {
    fn handles(&self, program: &str) -> bool {
        self.game(program).is_some()
    }

    fn start(&self, program: &str, env: &[(String, String)], args: &[String], on_exit: OnExit) -> Result<(), String> {
        let game = self.game(program).ok_or("not one of the app's games")?;
        let run = {
            let mut now = self.running.lock().unwrap();
            if now.on_exit.is_some() {
                return Err("A game is already open. Close it first.".into());
            }
            now.run += 1;
            now.on_exit = Some(on_exit);
            now.run
        };
        let mut start = GameStart::new(run, game, env, args);
        let ready = self.play.get().map_or(Ok(()), |play| play.prepare(&mut start));
        let start = ready.and_then(|()| serde_json::to_value(start).map_err(|e| e.to_string()));
        let started = start.and_then(|start| wait_for(|| self.phone.ask("startGame", start)));
        if let Err(why) = started {
            // It never ran: the start's error is the answer, not an exit.
            let mut now = self.running.lock().unwrap();
            if now.run == run {
                now.on_exit = None;
            }
            return Err(why);
        }
        Ok(())
    }

    fn stop(&self) -> bool {
        let run = {
            let now = self.running.lock().unwrap();
            if now.on_exit.is_none() {
                return false;
            }
            now.run
        };
        wait_for(|| self.phone.ask("stopGame", json!({ "run": run }))).is_ok()
    }
}
