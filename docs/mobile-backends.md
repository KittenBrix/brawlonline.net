# Mobile on Tauri, with pluggable game backends

Design. The task list is in [mobile-backends-plan.md](mobile-backends-plan.md).

Written against branch `tauri-android` (fork main `7a93f390a`, upstream base `41240e362`, launcher 0.2.77) and EmissaryRecomp
`a7b0975b1` (android.lock). Paths under "crates/" and "app/" are in `launcher/src-tauri/`. Statements marked **(unverified)** have not been
built or run: this Mac has no Android SDK.

## 1. Goals

- iOS and Android are one mobile app on upstream's Tauri launcher: the same Rust, the same page bundle, different platform glue.
- A second Android app, "Tauri", installs beside the current one. The current (Electron-shim) app, its workflows and its robots stay as
  they are until the owner retires it. The new app does not use the shim.
- Game clients (Emissary, a Dolphin variant, Dragoon, later ones) are backends behind one Rust trait. A simple system check says whether
  each can be used. Users can preview or revert a client's version.
- How a game is hosted (in the app, in a second process, as a spawned program) is separate from both the launcher and the backend.
- Upstream merges stay cheap: new code goes in new files, and upstream files get the fewest possible edits.

Not goals: a capability model finer than usable/unusable, iOS performance fixes, retiring the old app.

## 2. What exists today

### 2.1 How a game's program is chosen

1. `crates/dolphin/src/manager/netplay.rs`, `launch_netplay_dolphin_inner`: finds a Dolphin first, then takes the Emissary path when the
   setting `play_project_plus_with` is `Emissary`. That setting is upstream's two-value enum (`crates/settings/src/types.rs`).
2. `crates/dolphin/src/manager/emissary_launch.rs`, `launch_emissary`: `prepare_for_play()` returns `PlayPrepared::Exe { exe, version }`; the
   launch environment is built and a `DolphinInstance` is made with that path.
3. `exe` comes from `crates/emissary/src/emissary.rs`: `<emissary-recomp>/current.json` names a version folder and a program, the program
   **must exist on disk**, and its folder is hard-linked into `<emissary-recomp>/program/`.
4. `crates/dolphin/src/instance.rs`, `start_process`: `in_app::engine_for(&executable_path)` is asked first. If an engine answers, it is
   started instead of a process, and its exit is the instance's close.

Consequences:

- **`ppo-engine://<id>` does not work as the program without editing upstream**, because of the existence check and the hard links in step 3.
  Real marker files do work with no edit; iOS already uses an empty `WiiCompiled`. This design uses marker files.
- The fork-only seam `crates/dolphin/src/in_app.rs` holds **one** engine (`OnceLock`). Several backends need one registered dispatcher.
- Replays (`playback.rs`) and snapshots go through the same instance code, so they follow the same choice.
- `switch_to()` deletes every other folder in `versions/`. Kept versions must live somewhere else.
- `prepare_for_play()` installs an available update by itself, which would undo a pin or a revert. Today `latest()` has a fork edit that
  turns releases off with `cfg!(target_os = "ios")`.
- `latest()` always asks for kalomaze/EmissaryRecomp's releases, so another client's versions need the fork's own source.

### 2.2 iOS

`app/src/mobile/emissary.rs` writes the marker install, implements `InAppEngine`, writes the environment to `UserData/launch.env`, and calls
Swift glue in `app/gen/apple/Sources`, which calls EmissaryRecomp's `EmissaryBridge_*` C functions. The engine is a static library
force-loaded by `app/gen/apple/project.yml`. The page is upstream's renderer with the phone layout swapped in at build time
(`launcher/.erb/configs/phone_layout.ts`), scaled by `app/src/mobile/viewport.js`.

### 2.3 The current Android app

It is EmissaryRecomp's `wiicompiled/android` Gradle project plus `launcher/src/android` and `launcher/src-tauri/android` (the skins library).
The game is `GameActivity` (an `SDLActivity`) in process `:game`, loading `libmain.so` from a downloaded pack. Dolphin runs in `:dolphin`.
Facts the new app depends on:

- The runtime takes `WIICOMPILED_RUNTIME_DIR` and `WIICOMPILED_DATA_DIR`, else it derives folders from the process's package name
  (`runtime/src/platform/host_platform.cpp`). It does not assume the old applicationId. It reads `launch.env` from its data folder, as on iOS.
- `libmain.so` exports JNI names fixed to the class `net.brawlonline.emissary.TouchControls`. That Java class must keep its package in the
  new app, whatever the applicationId is.
- SDL's Java files must match the SDL inside `libmain.so`.
- The runtime starts once per process, so the process ends with the game.

### 2.4 `mobile` means iOS today

`cfg(mobile)` code uses UIKit through objc2 (`window.rs` `mobile_zoom`) and `ppo_ios_*` functions (`mobile/menu_input.rs`), so it cannot
compile for Android. `cfg(mobile)` exists only in the `app` crate; other crates have about 15 `target_os = "ios"` checks. Code such as
`dialog.rs` and `message_box.rs` sends "neither Windows nor iOS" to `rfd`, which has no Android support.

### 2.5 The cost of the fork's seams

`bash .github/scripts/android-layer-report.sh 41240e362`, counted by area:

| Area | Upstream files edited | Lines |
|---|---|---|
| `launcher/src-tauri` | 33 | 873 |
| `launcher/src` and `package.json` | 21 | 256 |

The largest are `settings_manager.rs` 134, `window.rs` 131, `host/system.rs` 112, `instance.rs` 58, `message_box.rs` 56, `shell_ops.rs` 52 and
`dialog.rs` 44. These two rows are the baseline for the seam budget in section 9.

### 2.6 Dragoon

Its README says it runs on x86-64 Linux and Windows, and that an AArch64 host backend is planned but not started. The fork's branch
`mobile-interp` interprets instead of making code, and Emissary-Dragoon's branch `dragoon-mobile-sync` builds that for arm64 Android and iOS. **It has not been
played on either yet.**

- **Android:** a pack, from releases of its own repository (`dragoon-android-v<version>[-<n>]`). There the build and its publishing need no
  secret across repositories, the older Android app and matchmaking can't mistake it for Emissary's, and either side is released without the
  other. The robots can follow the core for it, off by default.
- **iOS:** linked into the app, from `ios.lock`'s `dragoon` pin, and only while `dragoon.tested` names the same commit. Until then the
  registry refuses it with the reason.

**Without the online core** (no `core` in its manifest's `features`; the pack needs no other flag) a client other than Emissary plays offline:
the store writes `playsOffline` into the marker's current.json, `prepare_for_play()` then starts it where it would answer `noOnline`, Android
says so over the game, and Settings > Game client marks the version. Emissary's versions without the core are refused as before.

[maintaining-the-mobile-apps.md](maintaining-the-mobile-apps.md) has both ("Dragoon's own track", "Dragoon on iOS").

## 3. Architecture

```
page (upstream's, phone layout)          Settings > Game: client and version
        | IPC
upstream launcher crates  --- marker program path --->  in_app::engine_for
        |                                                    |
        |                                        Dispatcher (one InAppEngine)
        |                                                    |
   ppo-engines (new crate): GameBackend | Registry | SystemCheck | VersionStore | EngineHost trait
                                                             |
              +----------------------+-----------------------+
        LinkedHost (iOS)      ProcessHost (Android)     SpawnHost (desktop)
        C ABI, in-process     activity in :game         a program
```

### 3.1 The `ppo-engines` crate

New, fork-only: `crates/engines`. The workspace globs `crates/*`, so upstream's workspace `Cargo.toml` needs no edit; `Cargo.lock` and one
dependency line in `app/Cargo.toml` do. It does not depend on Tauri, `ppo-dolphin` or `ppo-emissary`, so its tests run on any machine. The
adapters to those crates live in the small crate `crates/engine_seam` (the one for `in_app`, and `Engines`, which keeps the store behind
upstream's install folder), so that they are tested on any machine against the real `ppo-emissary`; `app/src/mobile/` only wires them up.

```rust
pub struct SystemInfo { pub os: Os, pub os_version: Version, pub arch: Arch, pub cpu_missing: Vec<String>, pub jit: bool }
pub trait SystemProbe { fn read(&self) -> SystemInfo; }           // the real device, or a fixture

pub enum Usable { Yes, No(String) }                              // the reason is shown to the user

pub trait GameBackend: Send + Sync {
    fn id(&self) -> &'static str;                                // "emissary", "dragoon", "dolphin"
    fn name(&self) -> &'static str;
    fn min_version(&self) -> Version;                            // older installed versions are refused
    fn check(&self, system: &SystemInfo) -> Usable;
    fn check_version(&self, m: &EngineManifest, system: &SystemInfo) -> Usable;
}
```

`check` is only the OS, architecture, OS version, CPU baseline and whether JIT is allowed:

| Backend | Usable when | iOS arm64 | Android arm64 | Desktop x86-64 |
|---|---|---|---|---|
| emissary | the OS and arch have a build; on x86-64, x86-64-v3 | yes | yes | yes |
| dragoon | x86-64-v3 and JIT allowed on Linux or Windows; interprets on Android 11 and iOS 15 | only when linked into the app (2.6) | yes | yes, once a build exists |
| dolphin | the OS has a build; JIT allowed | no: JIT | yes, if packaged (question 3) | upstream's own path |

The x86-64-v3 check reuses the pure function `missing_cpu_features` in the emissary crate's `host_cpu.rs`; the adapter passes in the
result. Upstream reports `Platform::Linux` on iOS and Android, so the probe uses `target_os`, never upstream's `Platform`.

The Android emulator hides AVX (noted in EmissaryRecomp's `build.ps1`), so on an x86_64 emulator Emissary is expected to report "needs a
newer CPU". Emulator tests use a fake backend (section 8).

### 3.2 Manifest and version store

Each installed version is a folder with a manifest, `ppo-engine.json`:

```json
{ "v": 1, "backend": "emissary", "version": "1.4.2", "core": "0.2.77", "host": "android-sdl", "hostAbi": 1,
  "library": "lib/libmain.so", "features": { "playback": true }, "sha256": { "lib/libmain.so": "..." } }
```

Kept versions live in the fork's own store, away from the folder upstream cleans:

```
<userData>/engines/<backend>/<version>/ppo-engine.json, lib/, runtime/
<userData>/engines/selected.json      { "backend": "emissary", "version": "1.4.2", "pinned": true }
<emissary-recomp>/versions/v<version>/WiiCompiled, ppo-engine.json    the marker upstream sees (named by the release's tag)
<emissary-recomp>/current.json
```

- **Select** checks the version, then writes the marker folder and `current.json` (by rename, so a crash leaves the old or the new one).
  Every select writes a new `installedAt`: upstream links the folder into `program/` again only when the version or that field changes
  (`emissary.rs` `link_stamp`). iOS writes an empty one today, so without this an updated app would keep an old `program/` with no manifest,
  and Play would find no engine. Where links can't be made (Android may refuse them), upstream starts the version folder's own marker.
- **Preview** installs a prerelease version and selects it. Leaving the preview returns to the newest release.
- **Revert** selects an older kept version and pins it, so updates are offered but not installed. Of the client in use the store
  keeps the selected version, the previous one and any pinned one, and deletes the others after a download. It leaves other clients' versions alone.
- **Install** (Settings) adds an offered version. It is selected when nothing was, or when it is an update of the selected one that isn't pinned.
- **Sideload** adds a pack of the player's own, with the same checks. The mark `.sideloaded` in its folder keeps it from being cleaned up, and
  from being replaced by an offered build of the same version unless the player agrees.
- **Refusals**, each with a reason: below `min_version`, an unknown `hostAbi`, a failed `check`, a hash that does not match, or a running game.
- **At start-up**, a selection that no longer passes (after a launcher update raises a minimum) moves to the newest version that does.

Limits to state in the UI:

- Matchmaking holds "android" games to the newest `android-v*` release's core version (`server/crates/mm/src/versions.rs`). A client with an
  older core **cannot play online**. The version list marks such versions "offline only" by comparing `core`.
- On iOS a client has one version, the one linked into the app. Reverting there means installing an older .ipa. The same UI shows one entry,
  or two when Dragoon is linked in.

### 3.3 Dispatcher

One `InAppEngine` is registered at start. `handles(path)` is true when a readable `ppo-engine.json` lies beside the program. `start` reads it,
finds the backend, runs both checks, and calls the platform's `EngineHost`. An unusable backend returns its reason, which upstream already
shows as a launch error.

```rust
pub trait EngineHost: Send + Sync {
    fn start(&self, launch: Launch, on_exit: OnExit) -> Result<(), String>;   // manifest, folder, env, args
    fn stop(&self) -> bool;
    fn running(&self) -> bool;
}
```

The dispatcher owns what iOS's `Engine` does now and Android needs too: one game at a time, the exit report taken once, writing `launch.env`,
pruning run logs, and touch controls off in a playback.

### 3.4 Hosts

- **LinkedHost (iOS).** Calls the C ABI below in the launcher's process. Today's scene lookup, main-thread start and data-folder link move
  into it unchanged. No code is downloaded.
- **ProcessHost (Android).** Starts `EngineActivity` in `:game` (section 5.3).
- **The app's own Dolphin (Android, optional).** Only in an APK built with it (`scripts/gradle-dolphin.sh`; "dolphin" in
  `tauri-android.yml`), as a second client beside EmissaryRecomp, which stays the one new players get. It has no library
  to load: its manifest's host is `android-dolphin`, `crates/engine_seam/src/dolphin.rs` turns the desktop's command line
  into a start, and `DolphinEngineActivity` opens Dolphin's own screens in a process `:dolphin`. Its DolphinTool is
  there too, as `libdolphintool.so`: a program, linked to where upstream looks for it (`link_tool`), which reads the
  character icons and the rest of the launcher's look off the disc image. Not there: anything that needs a Dolphin
  without a window (live previews, videos, pictures of skins; `dolphin_programs_absent`), nor the games that Other Games
  lists by itself (`refresh_built_in`). Without the option the app is as before, `PPO_ANDROID_DOLPHIN` unset.
- **SpawnHost (desktop).** On desktop upstream spawns programs itself and that stays. SpawnHost exists for tests with a fake program, and
  for a desktop Dragoon if the owner wants one (question 4).

### 3.5 C ABI

One header, `launcher/src-tauri/engine-abi/ppo_engine.h`. The caller asks for a table, so symbols stay few and versions can be checked:

```c
#define PPO_ENGINE_ABI 1
typedef struct { uint32_t size; const char *id, *version, *core; } ppo_engine_info;
typedef struct {
  uint32_t size;
  void *surface;                       /* iOS: UIWindowScene*. Android: ANativeWindow* */
  const char *data_dir, *runtime_dir;  /* launch.env is in data_dir */
  uint32_t flags;                      /* 1: touch controls */
  void (*on_exit)(int32_t code, void *user);
  void *user;
} ppo_engine_start_args;
typedef struct {
  uint32_t abi, size;
  const ppo_engine_info *(*info)(void);
  int32_t (*start)(const ppo_engine_start_args *);   /* 0: started */
  int32_t (*stop)(void);
  int32_t (*running)(void);
  void (*set_log)(void (*log)(int32_t level, const char *line, void *user), void *user);
  int32_t (*probe_disc)(const char *image);          /* may be NULL */
  void (*set_surface)(void *surface);                /* Android: another screen, or none; may be NULL */
} ppo_engine_api;
```

- **iOS**: each engine exports its own getter, `ppo_engine_emissary()`, because two static libraries cannot both export one name. The first
  implementation is a shim in the app over the existing `EmissaryBridge_*` functions, so EmissaryRecomp needs no change. A second static
  engine would also need its internal symbols kept apart.
- **Android**: a library exports `ppo_engine_get()`, found with `dlsym`. Today's `libmain.so` has no such function: SDL's activity runs its
  `SDL_main`. The manifest's `"host": "android-sdl"` names that case, and the host runs it as the current app does. `"host": "abi"` is for
  engines that export the table. Moving Emissary to it is an EmissaryRecomp change and is optional.
- Touch-control layout and menu input stay outside the ABI. They are Emissary's own extras.

## 4. The upstream seam

| Upstream file | Edit | Lines |
|---|---|---|
| `crates/dolphin/src/instance.rs`, `lib.rs` | exists: asks `in_app` first | no change |
| `crates/emissary/src/emissary.rs` `latest()` | the iOS `cfg!` becomes a runtime "releases managed outside" flag, with a setter beside the fork's `set_probe` | about the same as now |
| `crates/dolphin/src/manager/netplay.rs`, `snapshots.rs`, `crates/dolphin_mods`, `dolphin_install`, `game_assets` | the iOS "no Dolphin" checks become "this build has no Dolphin" (`ppo_common::constants::dolphin_absent`, set as the app starts) | widened in place |
| `crates/settings` defaults | Emissary is the default where there is no Dolphin (not in the old app's library, which uses this crate too) | 2, widened in place |
| `crates/accounts/src/safe_storage/mod.rs` | the app can give its own key storage (`given.rs`) before the Linux keyring is asked for | 3 |
| `app/src/install_modules.rs` | the iOS-only calls become `mobile` | about 6, widened in place |

`emissary_launch.rs` needs nothing new. Upstream's settings enum is not extended: any client with Emissary's launch contract (the same
environment and `launch.env`), Dragoon included, takes the Emissary slot, and which one it is lives in `selected.json`.

Dolphin on Android would use the other branch: `PPO_DOLPHIN_PATH` names a marker with a manifest, and `DolphinInstance` hands its arguments
to the same dispatcher. The current app's `DolphinPlayActivity` takes intent extras (boot file, disc, card, room), not a command line, so
that needs its own translation. It is a later task.

## 5. The Tauri Android app

### 5.1 Shared mobile layer

`app/src/mobile/` becomes:

```
mobile/mod.rs            picks the system's folder
mobile/engines.rs        what both do: the registry, dispatcher and store (engine_seam's Engines), prepare(), the releases flag
mobile/browser_windows.rs, multiview_window.rs, viewport.js     shared, as now
mobile/ios/              linked host, menu input, zoom and insets (objc2, ppo_ios_*)
mobile/android/          process host, menu input, zoom and insets, dialogs, key storage (JNI)
```

Both platform folders export the same function names, so upstream files keep one `#[cfg(mobile)]` line and never name a platform. Where a
file must exclude `rfd` or GTK code, `target_os = "ios"` widens to `any(target_os = "ios", target_os = "android")` on the same line.

**Shared with the old app:** `launcher/src-tauri/android` (the old app's skins library) builds common, core, ipc, http, platform, settings,
skins, stages, music and others from these same crates for `aarch64-linux-android`. A widened `cfg` in one of them changes the old app too.
In those crates prefer a value the app sets at start-up, and run that workspace's `cargo test` after each change.

### 5.2 Page, layout and web view

- **Layout stays upstream's.** Android uses the iOS page bundle: `webpack.config.renderer.ios.ts`, which is upstream's renderer plus
  `phone_layout.ts`'s shared swaps, and the same `viewport.js`. There is no Android stylesheet and no second set of components. The Android
  side only supplies width, scale and safe-area insets to `window.__ppoViewport`.
- **Flags.** iOS sets both `is_android` (which the page reads as "phone layout") and `is_ios`. Some page code reads "`isAndroid` and not
  `isIos`" as the old app: `use_shown_version.ts`, `fork_game_settings.tsx`, `skins_parts.tsx`, `settings_parts.tsx`, `mods_view.tsx`,
  `sidebar.tsx`, `highlight_list.tsx`, `handle_dolphin_exit_code.ts`. The bootstrap gets one more fact, `isTauriMobile`, and those places are
  audited once. Most of them want "Tauri mobile", not "iOS".
- **Origin** (seen on a Galaxy S24 Ultra, Android 16, WebView 158). On Android wry serves a custom scheme at `https://<scheme>.<host>` when
  `use_https_scheme(true)` is set, so the page is `https://app.launcher/`, a secure context, and the asset cache is `https://game-asset.cache/`.
  wry turns the address back into `app://launcher/...` before a handler sees it, so `protocols.rs` is unchanged. Three places know the address:
  `scheme_url` and `app_scheme_url` in `window.rs`, `GAME_ASSET_BASE_URL` in `game_assets/types.ts`, and `capabilities/android.json`: Tauri
  counts only `*.localhost` as its own page on Android, so this one needs `remote.urls`. A side effect: the web view hands every address whose
  host starts with a registered scheme and a dot (`app.`, `game-asset.`, `ppo-sync.`, `ipc.`, `tauri.`) to the app, so the page cannot load a
  real site such as `https://app.example.com`.
- **Synchronous calls.** `sendSync` posts its arguments in a request body, and wry's Android handler always passes an empty body. The
  callers outside the old app's code are `getAppSettingsSync` and `ppo:windowRect`, which send no arguments, and `ppo:filePath`, which is for
  files dropped on a desktop window. The handler reads an empty body as no arguments, and both calls answer on the phone. A new
  synchronous call with arguments would need them in the URL.
- **Scale and insets.** The page is laid out about 870 wide and scaled down to the screen (`useWideViewPort` in `MainActivity`). The web view's
  own `env(safe-area-inset-*)` is not adjusted for that scale, so until the insets are measured (C5) the status bar covers the page's top row.

### 5.3 Project and process host

`app/gen/android` was made once by `tauri android init`, cut down, and is committed, as `gen/apple` is (`!gen/android/` in `app/.gitignore`).
`gen/android/scripts/build-apk.sh [debug|release] [abi,...]` builds the page, the Rust app and the APK. Gradle runs `scripts/build-rust.sh`
itself, but the Rust build writes files that Gradle needs to load the project, so the script comes first in a new checkout.
`cargo tauri android dev` and `build` are not used: their Gradle parts were removed. The page, its icons and the online game
plugin (`npm run stage:plugin` first, as for iOS; Play puts it on the SD card) are one zip in the APK, which `Bundled.kt` unpacks to
`files/bundled` after an install or update, because the Rust app reads them as files. Emissary's other files (`Sys`, `dsp_coef.bin`, `wii_bootstrap`) are in its pack.
The Android Gradle plugin stays at 8.13 with Gradle 9.5: plugin 9 needs build tools 36, and plugin 8 does not load in Gradle 9.6 or later.

- **Kotlin** in `gen/android`: `MainActivity` (Tauri's), `EngineHost`, `EngineActivity`, `SdlEngineActivity`, `GameLink`, `EngineProbe`, `EngineService`, `Insets`, `FilePicker`, `Alert`, matching the Swift
  files in `gen/apple/Sources` one for one where both exist.
- **Taken from EmissaryRecomp at the pinned commit** (`android.lock`), staged by `scripts/stage-sdl.sh` and not committed: `org.libsdl.app.*`
  and `net.brawlonline.emissary.TouchControls`. Gradle runs the script. It fetches the commit from GitHub once, or reads it from the clone that
  `EMISSARY_RECOMP_DIR` names.
- **Processes:** `EngineHost.kt` is the launcher's side (the Rust side is `mobile/android/engine_host.rs`), `EngineActivity.kt` the game's
  (`engine_process.rs`, which only calls the client's table: the game's process loads the launcher's library, and starts nothing of it). They
  talk through two AIDL interfaces, `ILauncher` and `IGame`. The host kinds are `"abi"`, 1, and `"android-sdl"`, 1.
- **Start:** the dispatcher writes `launch.env`, then `EngineHost.start` opens `EngineActivity` in `:game` with the library's path, the data and
  runtime folders and a session id, and waits (30 s at most) until the game is on its way, so a library that can't be loaded or refuses is the
  launch's error. The activity loads the library with `System.load` from the store (files read-only, as the current app does).
- **Exit:** the game process binds `EngineService` in the main process and tells its exit code, then ends itself. `on_exit` is called once, when
  `linkToDeath` says that the process is gone: with that code, else by the system's record of the process with the page's codes 0xa0 (crashed) or
  0xa1 (not responding), or 137 (killed). So the next start always gets a new process. A game that is still there 15 s after `stop` is killed.
- **Screen:** the game is a task of its own, so the launcher's icon doesn't end it and the player can go back and forth. Back shows the launcher
  and ends nothing. Removing the game from the list of apps ends it.
- **Launcher killed while a game runs:** the game goes on, and its bond makes the system start the launcher's process again, where the game
  reports itself. Until it ended, another start is refused. Its exit is told to nobody: the launcher that waited for it is gone.
- **Emissary's library (`"android-sdl"`):** `SdlEngineActivity.kt` is SDL's activity in `:game`, with the same bond to the launcher
  (`GameLink.kt`). It names the data and runtime folders in `WIICOMPILED_DATA_DIR` and `WIICOMPILED_RUNTIME_DIR`, loads the library from the
  store, and calls its `SDL_main` on SDL's thread once the launcher wants the game. The library reads `launch.env` itself. `stop` is SDL's quit
  event. Emissary then saves and ends the process with its exit code, which the launcher takes from the system's record. Back is the Escape key,
  which opens the game's own menu. A Menu button on the screen (`MenuButton.kt`) does the same, in replays too. The touch controls are left out of replays. `ProcessHost::default_env` adds the Sys folder and two input
  settings of the current app.
- **SDL versions:** SDL's Java must be of the library's SDL, and the touch controls of its JNI. SDL checks its version, and a mismatch is the
  launch's error. When either changes in EmissaryRecomp, the number of `"android-sdl"` rises (`SDL_HOST` in `ppo-engine-seam`'s `pack.rs`).
- **Disc images:** upstream asks a client whether it reads an image before it plays it in place. `EngineProbe.kt` asks the library with
  `--probe-disc` in a process of its own (`:probe`), which ends with the answer.
- **Packs:** `ppo_engine_seam::pack::open` turns a pack into a folder for `Store::install`: any client's zip with a `ppo-engine.json`, or
  Emissary's zip of an `android-v*` release, whose `ppo-engine.json` it writes with every file's hash and the features found in the library.
  `releases.rs` reads which packs GitHub's release list has, and `download.rs` (`ReleasePacks`) downloads one into `engines/.download`, checks it
  against the release's `SHA256SUMS`, and reports progress. It asks GitHub at most every 5 minutes, and uses the built-in certificates, not
  `Trust::System`, for the reason in section 10. Debug builds can also install one by hand: `mobile/android/try_engine.rs` says how.
- **Fake engine:** in debug builds only, `scripts/build-rust.sh` puts `libfake_engine.so` in the APK, and `FakeEngine.kt` and `fake_engine.rs`
  install it as the client "fake". `adb shell am start -n net.brawlonline.tauri/.MainActivity --es fakeEngine <run|exit:7|crash|hang|stop>`
  plays it through the Dolphin manager's instance and the dispatcher; `main.log` and the log tags `BrawlOnline` and `BrawlOnlineGame` tell how it went.

Rust services needing an Android form: file pickers and message boxes, opening links, sharing or saving a file, and notifications. Built in C3:

- **Start-up:** `LauncherStart.kt` runs before the activity's `super.onCreate`. It sets the environment that the Linux paths and locale code
  read: `HOME` (the app's `files`), `TMPDIR` and `XDG_CACHE_HOME` (its cache), `LANG` and `LANGUAGE`. The profile is therefore
  `files/.config/Brawl Online`, its log `logs/main.log` in there. `crates/platform/src/paths` needs no edit.
- **TLS:** `Native.start` (`mobile/android/java.rs`) initialises `rustls-platform-verifier` in the same place, before any request. Its Kotlin
  part is `org.rustls:rustls-platform-verifier`, at the version in `Cargo.lock`. Requests made as Node's (`Trust::Mozilla`) use the
  bundled roots and never ask it; the update engine and the search art (`Trust::System`) do.
- **Account keys:** `KeyStorage.kt` holds an AES-256-GCM key in the Android Keystore, and `sessions.json` has `enc:` tokens. The key
  can't leave the phone, so a copy of the file is of no use elsewhere.

Built in C4 (`mobile/android/{open_dialog,save_dialog,message_box,shell}.rs`; what they decide by themselves is `picked.rs`, tested by
`app/tests/android_dialogs.rs` on a computer):

- **Pickers:** `FilePicker.kt`, the system's document picker. A picked file or folder is copied to `files/Imported`, whose path the page gets.
  iOS uses a folder in place; Android gives no path to one, so a picked folder is a copy that does not follow later changes. The copy needs the
  full size plus 200 MB free, shows its progress, and can be stopped. The picker shows every file: a wrong ending is refused after the choice.
- **Saving:** the picker makes an empty document, the launcher writes a file in `cache/saving`, and the writer's `showItemInFolder` moves it into the document.
- **Message boxes:** `Alert.kt`. Debug builds show one by hand (`try_box.rs`).
- **Links and sharing:** `Links.kt`. A link opens in the browser. "Show in folder" of a replay, a video or a zip opens the share sheet; other files do nothing, as on iOS.

### 5.4 Identity and signing

| | Current app | Tauri app (proposed) |
|---|---|---|
| applicationId | `net.brawlonline.emissary` | `net.brawlonline.tauri` |
| Name | Brawl Online | BrawlOnline |
| Release tag | `android-v<version>[-n]` | `tauri-android-v<version>[-n]` |
| Android | API 30 and up, arm64 | the same |

The identifier goes in a new `app/tauri.android.conf.json`, so `tauri.conf.json` is not edited. The Kotlin namespace follows the identifier and
stays fixed. The applicationId is a Gradle property, so at retirement a build could take over the old id, if both use one signing key. Using
the existing key is recommended: it keeps that option, allows a permission-protected data hand-over from the old app, and adds no secret.

### 5.5 Releases and updates

New files only: `.github/workflows/tauri-android.yml` and later `tauri-android-auto-release.yml` and `tauri-android-promote.yml`. No
`android*.yml` or `ios*.yml` file changes.

`tauri-android.yml`: **check** (configuration, crate tests, version equals android.lock's `appVersion`), **page** (the iOS page build),
**apk** (Rust for arm64 and x86_64, Gradle), **smoke** (emulator on ubuntu with KVM, x86_64, fake engine), **publish** (by hand, prerelease by
default). `versionCode` uses iOS's formula: major x 1000000 + minor x 10000 + patch x 100 + n.

Rules that protect the current app:

- **Never attach a file ending `-Android-arm64.zip`.** The current app's `EmissaryPack.java` takes the newest release with such a file, whatever
  its tag. The new app reads its engine pack from the `android-v*` releases, so one pack serves both apps.
- Tags start `tauri-android-v`, which the current app, its robots, the SideStore source and matchmaking all ignore (they match `android-v` or
  `ios-v` at the start).
- Those readers list only the newest 20 to 100 releases of the repository. Keep few Tauri prereleases, so they do not push `android-v*`
  releases off the page.

The in-app updater (`mobile/android/app_update.rs`, `AppUpdate.kt`; what it decides is `releases.rs`, tested by `app/tests/android_updates.rs`)
follows the current one's rules: the newest `tauri-android-v*` release, no prereleases, SHA256SUMS checked, the same signing key required, installed
through `PackageInstaller`, which asks the player each time. What a release must have, or it is passed over or refused:

- the files `BrawlOnline-<tag>-arm64.apk` and `SHA256SUMS`;
- an APK whose versionCode is its tag's: `-PappBuild=<n>` for `tauri-android-v<version>-<n>`, with n from 1 to 99.

It looks at the start and every 15 minutes, and asks once a run, while the launcher is on the screen and no game runs. A debug build only reads
a list given by hand (`try_box.rs`), as its key is not the releases'. Previewing a prerelease of the app is not made yet.

### 5.6 What the robots do

The Tauri app copies the iOS pattern: it follows the Android release and never merges upstream itself.

```
android-desktop-watch -> android-auto-release (merges upstream) -> android.yml -> android-promote   unchanged
                                                                                    |
                         ios-auto-release  (unchanged)   <--- android-v release ---+--->  tauri-android-auto-release
```

`tauri-android-auto-release` runs on its own schedule, finds an `android-v<version>` release with no Tauri one, builds that commit, and
publishes a prerelease. Promotion is by hand until the owner turns it on with a repository variable, as `IOS_AUTO_RELEASE` does for iOS. The Tauri
app must follow promptly, because matchmaking holds its games to the same core version.

Merges to main that touch `launcher/**` already start `android.yml` and `ios.yml`. The new workflow starts by hand or by its robot, not on
every push, so it adds no load. `keep_our_workflows` in `.github/auto-update/update.sh` already keeps the fork's workflow files in an upstream
merge. `guard.sh` protects files by name and does not list the new ones; adding them edits the current app's pipeline, so it is left to the owner.

## 6. iOS after the change

No behaviour change: the same marker, the same engine start, one backend usable. `ios.yml`, `project.yml`, the runner and SideStore are
untouched, except that `project.yml` compiles one more source file for the ABI shim. The first build after the move must be tried on a device
before it is promoted; the simulator has no engine.

## 7. Settings UI

One section, "Game client", in the phone layout's existing settings add-on (`settings_parts.tsx`): the clients with the unusable ones greyed
and their reason shown, then each client's versions with "newest", "preview", "offline only" and "added by you" marks, with a button to
install, and "Add a client" from a file or folder. A download is asked about first, with its size, and shows its progress with a Cancel. The same
component runs on both systems; iOS's client is built in, so there it only shows the version. How to add a client:
[adding-a-game-client.md](adding-a-game-client.md).

It uses fork-only IPC channels registered from the mobile layer (`app/src/mobile/engine_ipc.rs`): `engines:list`, `select`, `preview`,
`leavePreview`, `revert`, `pin`, `unpin`, `install`, `refresh` (looks up the releases), `sideload` (opens the picker), `progress` and `cancel`.
The page calls them as `window.launcher.engines` (`engines/api.ts`, two lines in `main/preload.ts`): a page that imports `engines/ipc.ts` itself
stays black, and `gen/android/scripts/build-page.sh` refuses to build one.

## 8. Testing

| Layer | How | Where |
|---|---|---|
| Checks, registry, store, dispatcher | unit tests with fixture systems, fixture version folders and a fake host | any machine |
| Marker contract with upstream | a test that writes a selection and has the real `ppo-emissary` return its program | any machine |
| iOS builds | `cargo check --target aarch64-apple-ios` | this Mac |
| Page and layout | `vitest`, `check_phone_layout.mjs` | any machine |
| Android app, process host, updater | x86_64 emulator with a **fake engine**: a small library that draws a colour, then exits, crashes or hangs on request | after the SDK is installed |
| The real engine, online play, speed | Galaxy S24 Ultra | **BLOCKED-ON-HARDWARE** |

The fake engine is also how "different installed versions" are tested on a device: two packs with different manifests.

## 9. Seam budget

`android-layer-report.sh` stays the measure. Every task that edits an upstream file reports the numbers before and after. Moving iOS onto the
registry must not raise the `launcher/src-tauri` row (33 files, 873 lines). Android support may widen existing lines; its target is at most 3 more
upstream files and 60 more lines. If a task needs more, it stops and says so.

## 10. Risks

- **TLS on Android:** the system's verifier also checks revocation. A certificate with a CRL and no OCSP address (Let's Encrypt's, so
  brawlonline.net's) is answered "Revoked" when its CRL can't be downloaded: seen on a phone with no network. With a network the CRL host
  is on the list of plain-HTTP hosts that the verifier's own network security config allows, but that has not been seen to work yet. It concerns
  `Trust::System` requests only. If the app ever has its own network security config, that list must be merged into it.
- **SDL and host changes** limit how far a user can revert: `hostAbi` must rise when EmissaryRecomp's SDL or Java side changes, or an old
  library crashes under new Java files.
- **Scoped storage:** a disc image picked on Android is a `content://` document, not a path. The Rust side needs a path, so it is copied in
  (section 5.3). That needs the space of a full image a second time.
- **Two apps** mean two copies of the game's data on a phone until one is removed.
- **This Mac:** about 28 GB free and 16 GB of memory. The SDK, the NDK, an emulator image and Rust's Android builds must fit beside the iOS runner's
  work folder.
- **Heavier merges:** upstream changes `window.rs` and `emissary.rs` often. The tests of the marker contract are there to catch a silent break.

## 11. Open questions for the owner

1. **Identity:** are `net.brawlonline.tauri` and "Tauri Brawl Online" right? The id cannot change after the first install.
2. **Signing key:** use the current app's key (recommended) or a new one?
3. **Dolphin on Android:** may the first Tauri release be Emissary only, like iOS (recommended), with Dolphin later?
4. **Dragoon:** should the fork ship a desktop build?
5. **Engine pack:** download it from the `android-v*` releases as the current app does (recommended; needed for preview and revert), or put it in
   the APK?
6. **C ABI in EmissaryRecomp:** keep the shim on the launcher's side (recommended for now), or add `ppo_engine_get` to the EmissaryRecomp fork?
7. **Older cores:** is "offline only" acceptable for reverted versions that matchmaking refuses?
8. **SDK install:** may the command-line tools, NDK, a JDK 17 and one emulator image be installed here? They are smaller than Android Studio,
   and disk space is short.
9. **Promotion:** by hand at first (recommended), or automatic after the smoke test as on iOS?
10. **Data from the old app:** should the new app import settings, account and disc from it, or start clean at first (recommended)?
11. **Upstream:** should the general seams (`in_app`, the "releases managed outside" flag) be offered to upstream? Each one accepted lowers the
    cost of merging.
