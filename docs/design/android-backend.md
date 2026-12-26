# The desktop's backend on Android

Status: approved in outline (2026-12-26). Part 1 is on the working branch; no app uses it yet.

## Why

The app runs the launcher's pages from this repository, but answers their calls with a copy of the desktop's old
TypeScript backend (about 33,000 lines, from before the desktop moved to Rust in 0.2.50) and with Java. Every feature
the desktop adds to its Rust backend is missing on the phone until someone ports it by hand, and each desktop release
can break the copy. The aim: **a new desktop release works on the phone without anyone porting its backend.**

Only new desktop releases matter. Older ones need not build with this.

## Approaches

1. **Keep the copy, port what changes.** Today. Every release costs work, and the phone falls behind.
2. **The whole desktop app through Tauri's Android support.** One app for all, but it replaces the app's own screens
   (setup, touch controls, the two games' processes, updates), and the desktop's window code is not made for it.
3. **The desktop's backend as a library in today's app** (chosen). `install_modules.rs` sets up every module of the
   desktop's launcher and asks little of the app around it. A small host answers that instead of Tauri. Skins, music
   and stages already run this way (`launcher/src-tauri/android`).

Measured on 0.2.76 (on Linux, not on a phone): it starts in 44 ms, answers 272 of the pages' 280 calls, and type-checks
for `aarch64-linux-android`. The other 8 calls are the window's on the desktop too.

## What must hold

- Online play stays as it is: the game, its core, the netcode and the input delay code are not touched.
- A player keeps their login, settings, replays, games, skins and cards, and can go back to the old backend with all of
  them as they were.
- No edits in the desktop's own files. What a phone does differently is in our folder.
- One backend at a time. Two on the same login and settings would overwrite each other.

## Parts

**`launcher/src-tauri/android-backend`** (Rust, ours):

- `sync.py` lists what the desktop's app is made of, from the desktop's own source: the app files `install_modules.rs`
  needs (`src/desktop.rs`) and its crates (`Cargo.toml`). A tab or a crate that the desktop adds comes along by itself.
  What does not: something new that `install_modules.rs` asks of the app around it. The build then names it.
- `host.rs`, `host/services.rs`: what `install_modules.rs` asks of an app. Anything that needs the phone (open a link, a
  message box, a notification, start a game) goes to the app through one call, `Phone::ask(name, json)`.
- `engine.rs`: the desktop starts a game as a program with arguments and variables. `ppo_dolphin::in_app` lets an app
  stand in for that program (iOS uses it). Ours turns the start into one JSON message for the app, and the game's end
  into the program's exit.
- `profile.rs`: the first start. The login file is the same file in the same format, so it is used as it is. The
  settings are the same JSON under another name: they are copied, with the phone's own defaults written out.
- `jni_api.rs`: `start`, `invoke`, `gameEnded`, `save`.
- `tests/phone.rs`: the whole backend on a made-up phone. It fails by name when the desktop adds a call that only an app
  can answer.

**The app** (EmissaryRecomp's `wiicompiled/android`, part 2): `BackendNative.java` sends every call the app does not
answer itself to the library, and turns a game start into today's intents (`DolphinEngine`, `GameActivity`).

**The page** (part 2): with the new backend on, `src/android/main.ts` registers no handlers of its own.

## Folders

`gameFilesFolder` is set to the app's data folder, so the desktop's paths fall on the phone's:

| Desktop | Phone | |
|---|---|---|
| `<netplay>/User` (`Config`, `Online`, `Launcher`) | `<data>/User` | the same |
| `<userData>/sessions.json`, `skins/`, `stages/`, `music/` | `files/launcher/...` | the same |
| `<userData>/Settings` | `files/launcher-settings.json` | copied once |
| `<netplay>/User/Wii/sd.raw` | `<data>/sd.raw` | part 3: renamed (same storage, no copy) |
| `<netplay>/pplus/NetplaySave`, `pplus.json` | `<data>/NetplaySave`, none | part 3: moved, and the release written down, or Project+ (1.8 GB) is downloaded again |
| the replay list (a database) | none | made from the replay files at the first start |

## Order of work

1. **The library** (this branch): builds from the desktop's source, starts, answers the pages' calls, turns a game start
   into the app's message. Tested on Linux; built for phones by its own workflow (`android-backend.yml`), which
   publishes nothing.
2. **Behind a switch:** the library in a test APK, off by default, for the screens that start no game.
3. **Games:** Play, replays, spectating, rooms and mods through it, with the card's place, the plugin and Project+'s
   files. Phone tests, including online matches.
4. **On for everyone**, then the old copy goes.

Each part is tried on a phone before the next. Nothing is released without the owner's yes.

## Known gaps

- There is no DolphinTool on a phone. What needs it (reading a disc image, a game's pictures) stays with the app.
- A start of the backend writes the desktop's settings into `User/Config/Dolphin.ini` (`[Online]`), as the old one does.
- The backend takes a phone for Linux, so what it says about the system (`getAppBootstrapSync`) stays the page's own.
- EmissaryRecomp is the app's own download, so its calls stay with the app until part 3.
- A feature that needs the phone itself (a new kind of game start, touch, video) still needs a small addition here.
- C++ changes in Dolphin or EmissaryRecomp can still break a build. This does not help there.
- Lucas is refactoring the same code: agree with them before part 2 touches the pages.
