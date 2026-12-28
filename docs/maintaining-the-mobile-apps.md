# Maintaining the mobile apps

For whoever keeps the iOS app and the Tauri Android app (`net.brawlonline.tauri`) going: how they are built, how they follow upstream, how a
release is made, how to test on devices, and what to look at when something breaks. The reasoning is in
[mobile-backends.md](mobile-backends.md) (the design), [mobile-backends-plan.md](mobile-backends-plan.md) (the tasks and the owner's decisions) and
[mobile-parity.md](mobile-parity.md) (iOS against Android, row by row). This page does not repeat them; it says where to start.

## 1. The architecture on one page

```
page (upstream's, phone layout)          Settings > Game client
        | IPC  (engines:* channels, app/src/mobile/engine_ipc.rs)
upstream launcher crates --- marker program path ---> in_app::engine_for       (the seam: upstream asks the fork first)
                                                           |
                                                Dispatcher (one InAppEngine)            crates/engine_seam
                                                           |
        ppo-engines: GameBackend | Registry | SystemCheck | VersionStore | EngineHost     crates/engines (pure Rust)
                                                           |
                 LinkedHost (iOS)       ProcessHost (Android)       SpawnHost (desktop, tests)
                 C ABI in the process   SdlEngineActivity in :game
```

- **Engine registry** (`crates/engines`): the list of game clients the launcher knows (Emissary, Dragoon, ...), each a `GameBackend` that says
  from a `SystemInfo` whether it is usable and why not. It uses no Tauri and no C toolchain, so its tests run anywhere.
- **Backends**: one file each in `crates/engines/src/backends/`. Most are data (`DataBackend`). Emissary is the default.
  Dragoon can be used on Android 11 and newer, where its build interprets (`interprets_on`), and on iOS only in an app it is linked into
  ("Dragoon on iOS" below). Its packs are releases of its own repository ("Dragoon's own track"). It has not been played on a phone, iPhone or
  iPad yet.
- **Hosts**: how a client runs. iOS links the engine into the app (`"host":"linked"`, the C ABI of `engine-abi/ppo_engine.h`). Android
  starts `SdlEngineActivity` in the `:game` process (`"host":"android-sdl"`, or `"abi"` for a library exporting `ppo_engine_get`). Desktop
  upstream spawns the program itself.
- **Packs**: a client's installable form, a zip with `ppo-engine.json`, the library and its files. Android downloads Emissary's from the
  `android-v*` releases (`crates/engine_seam/src/{pack,download}.rs`), checks it against the release's `SHA256SUMS`, and `VersionStore` keeps
  several versions outside upstream's install folder, so a preview or a revert does not get wiped by `switch_to()`.
- **Adapters**: `crates/engine_seam` connects the above to upstream's crates (`in_app`, `ppo-emissary`); `app/src/mobile/` only wires it.

### The seam rules (keep the fork-only layer small)

Every upstream file the fork edits can conflict with the next upstream release. So:

1. New code goes in **new files** (new crates, `app/src/mobile/`, `app/gen/*`, `launcher/src/android/phone/`). Upstream's workspace globs
   `crates/*`, so a new crate needs no workspace edit.
2. An upstream file gets **the fewest possible lines**, widened in place (an `ios` check becomes a `mobile` or "this build has no Dolphin"
   check) rather than a new branch beside it. Do not reformat or reorder upstream code.
3. Never edit `android*.yml` / `ios*.yml` for the Tauri app, and never edit the old app. The Tauri app has its own workflows.
4. The marker contract with upstream (a selection written to disk makes the real `ppo-emissary` return that program) has a test in
   `crates/engine_seam/tests`; it is what catches a silent break after a merge.
5. **Measure.** `bash .github/scripts/mobile-layer-report.sh upstream/main` counts upstream files edited and lines changed per area and
   lists the largest edits. The budget (design section 9) is a guideline: at most 3 more upstream files and 60 more lines than the baseline
   (33 files / 873 lines in `launcher/src-tauri`, 21 / 256 in `launcher/src`). A task that needs more says so instead of going over.
   `mobile-engines-ci.yml` prints the same report in its job summary on every relevant push; it never fails on it.
6. After a merge, run the report again and look at the largest edits: lines that moved upstream (`window.rs`, `emissary.rs`,
   `settings_manager.rs`) are the usual conflicts.

## 2. Following upstream

Upstream is `sarahkittyy/brawlonline.net`; this repository is the fork. The robots (all on schedules, all in `.github/workflows/`):

| Robot | Does |
|---|---|
| `android-desktop-watch.yml` | Starts the Android robot while the newest `android-v*` release is behind the desktop feed. |
| `android-auto-release.yml` | Merges the upstream commit a desktop release was built from (`.github/auto-update/update.sh`, with `git rerere` and `drop_in.py` for conflicts), takes EmissaryRecomp, sets `android.lock`, builds `auto/android-<version>` as a prerelease, tests it on an emulator. |
| `android-promote.yml` | Makes that prerelease a release (`android-v<version>`), moves `main`, starts the iOS robot. |
| `ios-auto-release.yml` | Builds the newest `android-v*` release's own commit for iOS as the prerelease `ios-v<version>` (branch `auto/ios-<version>`). |
| `ios-promote.yml` | Makes it a release, rewrites the SideStore source, moves `main`. Automatic only while the variable `IOS_AUTO_RELEASE` is `on`. |

`android.lock` holds `appVersion` (the launcher version, which is also the matchmaking core version) and the EmissaryRecomp commit the
Android build uses; `ios.lock` holds the commit the iOS engine is built from and `follows` (which Android release it followed). The Tauri
Android app takes its version from `android.lock`: it follows the Android release, it never merges upstream itself. **Matchmaking holds
games to the same core version, so the Tauri app must follow promptly.**

When a merge conflicts:
- The robot does not stop: the desktop's files are the base, our edits are dropped onto them, and what does not fit is left as a patch in
  `.github/android-left-out/<version>/`. The release is then pushed as `review/android-<version>` and stays a prerelease until a person has put
  the edits back (or run Android promote). The robot reports once (issue "Android <version> needs a person", webhook, ntfy).
- Fix by hand on a branch: merge `upstream/main`, resolve in favour of upstream plus the smallest re-applied edit, run the seam report, run
  `cargo test` for `ppo-engines`, `ppo-engine-abi`, `ppo-engine-seam` and `cargo check --locked -p brawl-online-launcher --lib --target aarch64-apple-ios`
  from `launcher/src-tauri`. Keep your resolution: `rerere` learns it for next time.
- A failed run is remembered by its inputs and not repeated; Run workflow with `force` to try again.
- Do not take `auto-update` workflow files from upstream: `keep_our_workflows` already keeps the fork's.

## 3. Making a Tauri Android release

Workflow `tauri-android.yml` (task D1). Everything is new files; no `android*.yml` or `ios*.yml` is involved.

1. **Version and tag.** The version is `android.lock`'s `appVersion`. The tag is `tauri-android-v<version>` or, for a rebuild of the same
   version, `tauri-android-v<version>-<n>` with n from 1 to 99. A pushed tag starts the build; so does Actions > Tauri Android > Run
   workflow (build number, Publish, Prerelease).
2. **versionCode rule.** `major*1000000 + minor*10000 + patch*100 + n` (iOS's formula), passed to Gradle as `-PappBuild=<n>`. The updater
   works the same number out of the tag and refuses an APK whose versionCode differs. Never reuse a tag; a rebuild gets the next `-<n>`.
3. **Signing.** The release is signed with the **same key as the current Android app** (decision 2 in the plan), from the secrets
   `EMISSARY_KEYSTORE_BASE64`, `EMISSARY_KEYSTORE_PASSWORD`, `EMISSARY_KEY_ALIAS`, `EMISSARY_KEY_PASSWORD`. The updater accepts only the
   installed app's certificate; the optional variable `TAURI_ANDROID_CERT_SHA256` makes the workflow check it. Without the keystore a build
   that is not published is signed with a throwaway key; publishing fails.
4. **Assets.** Exactly `BrawlOnline-<tag>-arm64.apk` and `SHA256SUMS`. **Never** a file ending `-Android-arm64.zip`: the old app's pack
   reader takes the newest release with one, whatever its tag.
5. **Prerelease first.** Publishing makes a prerelease by default; the updater passes prereleases over.
6. **Updater rules (design 5.5).** The app reads the newest `tauri-android-v*` release that is not a prerelease; needs the two files; checks
   `SHA256SUMS`; requires the same signing key; installs through `PackageInstaller` (the system asks the player each time); looks at start
   and every 15 minutes and asks once a run, while the launcher is on screen and no game runs. Debug builds only read a list given by hand.
   Keep few Tauri prereleases: the old readers only list the newest 20 to 100 releases of the repository.
7. **Promotion (D3).** `tauri-android-promote.yml` clears the prerelease flag, by itself when the repository variable
   `TAURI_ANDROID_AUTO_PROMOTE` is `on` (unset means off), after a soak time (`TAURI_ANDROID_PROMOTE_SOAK_HOURS`, default 3) and after
   re-checking the assets, `sha256sum -c`, `apksigner verify` and the package and versionCode. A person can run it by hand with a tag
   (no soak). It only ever touches `tauri-android-v*` tags, never edits or deletes an asset, and leaves `/releases/latest` to the desktop
   unless `TAURI_ANDROID_MARK_LATEST` is `on` and the version is the highest. To stop a bad release: run `gh release delete` yourself
   or mark it a prerelease again by hand; the robot does not undo anything.

The robot that builds a Tauri release for each Android release is `tauri-android-auto-release.yml` ("Tauri Android auto-release" below).

## 4. Making an iOS release

`ios.yml` builds an unsigned `.ipa` (SideStore signs it with the player's Apple ID); `ios-auto-release.yml` makes the prerelease
`ios-v<version>` from each Android release; `ios-promote.yml` releases it ([ios-releases.md](ios-releases.md) has the whole flow). By hand:
Actions > iOS > Run workflow with Publish (and Prerelease).

**Review `IOS_AUTO_RELEASE`.** While it is `on`, `ios.yml` promotes every robot build as soon as it builds, and CI cannot start the engine: it
runs only on a device. The move of iOS onto the engine registry (plan task A7) changes how the engine starts, so **the first build containing it
must be tried on an iPad (or iPhone) before it is promoted**. Set `IOS_AUTO_RELEASE` to `off` (or delete it) before such a build reaches
the robot, try the `.ipa`, then run iOS promote by hand, then turn it back on if you want.

## 5. The self-hosted iOS runner

The `ipa` job runs on the owner's Intel Mac through the variable `IOS_RUNNER`, because GitHub's macOS runners were out of capacity. Set-up,
day-to-day commands (`svc.sh status|stop|start`), caveats (the Mac must be awake and logged in; anyone with push access can run code on it;
first engine build for a new pin can take hours) and how to switch back or remove it are in `/Users/brix/IOS_SELF_HOSTED_RUNNER.md`
(on the owner's Mac, not in this repository). If a step cannot find a tool, add its folder to `~/actions-runner-ios/.path` and restart the
service.

## 6. Testing on devices

Do the pure checks first (anywhere): `cargo test -p ppo-engines -p ppo-engine-abi -p ppo-engine-seam` in `launcher/src-tauri`, which
`mobile-engines-ci.yml` also runs on Linux, Windows and macOS.

**Android (Galaxy S24 over Wi-Fi debugging).**
1. On the phone: Settings > About > Software information: tap Build number seven times for Developer options. In Developer options turn on
   Wireless debugging (the phone and the computer on the same Wi-Fi).
2. In Wireless debugging choose "Pair device with pairing code": it shows an IP:port and a six-digit code. On the computer run
   `adb pair <that ip:port>` and type the code.
3. Back on the Wireless debugging screen note the (different) IP:port under "IP address & Port" and run `adb connect <ip:port>`. `adb devices`
   must list the phone. The pairing survives; the port changes each time Wireless debugging is switched on.
4. Install a debug build (the debug APK has the test hooks; a release APK has none). The app id is `net.brawlonline.tauri`, beside the old app.
5. **Fake engine** (debug builds only; a small library that draws a colour, then exits, crashes or hangs on request) tests the whole
   start/stop/exit path without the real game:
   `adb shell am start -n net.brawlonline.tauri/.MainActivity --es fakeEngine <run|exit:7|crash|hang|stop>`.
   Read `main.log` and `adb logcat -s BrawlOnline BrawlOnlineGame`.
6. **Debug triggers**: `mobile/android/try_engine.rs` (install a pack by hand), `try_box.rs` (show a message box, give the updater a list).
   Their doc comments say the exact intent extras.
7. The real engine, online play and speed are checked by a person on the S24: touch, Back (opens the game's menu), the MENU button, a pad.

**iPad (devicectl).** Build the app with Xcode's tools for the device, install and launch it with `xcrun devicectl device install app` and
`xcrun devicectl device process launch` (the device must be unlocked and trusted). Use the **separate test app id** the iPad build uses,
so a test build does not replace the SideStore-installed app and its data. The Simulator cannot run the engine (SDL's Metal backend needs an
Apple GPU family the Intel Mac's Simulator does not have), so engine work is tested only on the iPad. Details and gotchas (codesigning,
build-folder staleness, container folder changes) are in the owner's iOS build notes.

## 7. Adding a game client

[adding-a-game-client.md](adding-a-game-client.md): a registry entry (a file beside `crates/engines/src/backends/dragoon.rs`) and a pack.
The store, downloads, settings page and game start take any id the registry knows. Add a test with a fixture system, run the three crate
test suites, and check the page still builds (a page that imports `engines/ipc.ts` itself stays black; use `window.launcher.engines`).

## 8. Troubleshooting

From the design, parity and status documents:

- **Release build has no engine to play (Android).** Packs come from the `android-v*` releases (`app/src/mobile/android/packs.rs`). Is the newest
  one a release, with its pack and `SHA256SUMS`?
- **A Dragoon release isn't offered.** Is it a prerelease? Is the tag `dragoon-android-v<version>[-<n>]`? Do its notes have the line
  `Core: <version>`? Is the pack in `SHA256SUMS`, and are its manifest's backend and version Dragoon's and the tag's?
- **Dragoon went out of the iOS app.** `ios.lock`'s `dragoon.commit` was moved and `dragoon.tested` was not: test it and set both the same.
- **The updater ignores a release.** Is it a prerelease? Are the assets exactly `BrawlOnline-<tag>-arm64.apk` + `SHA256SUMS`? Does the
  APK's versionCode equal its tag's? Is it signed with the installed app's key? (`tauri-android-promote.yml` checks all of these.)
- **The old app starts taking the wrong pack.** A release got a file ending `-Android-arm64.zip`. Remove that file by hand; the workflows never
  attach one.
- **Back in the launcher closes the app (Android).** Known bug, fix F1 in mobile-parity.md: `MainActivity` has no Back handling.
- **Crash `pthread_mutex_lock on destroyed mutex` after the launcher's window closes.** Tauri quits when the window is destroyed (parity 3a).
- **TLS says "Revoked" on a phone with no network.** The system verifier checks the CRL of a Let's Encrypt certificate (design section 10);
  seen offline. Pack downloads use the built-in certificates for this reason.
- **A reverted client crashes under new Java files.** `hostAbi` / the `"android-sdl"` number (`SDL_HOST` in `pack.rs`) must rise whenever
  EmissaryRecomp's SDL or Java side changes.
- **Game starts nothing after "exit".** The runtime starts once per process, so the `:game` process ends with the game; a game alive 15 s
  after stop is killed. Check `EngineHost.running()` and the exit code (0xa0 crashed, 0xa1 not responding).
- **Exit codes 0x4c / 0x4d are not shown** (graphics device lost / no graphics API): missing on both apps (parity row 7).
- **"Download logs" does nothing on iOS**, and on Android shows a cache path: parity rows 18 and F5, F6.
- **No MENU button in play on iOS**: hold Start 0.8 s (parity row 9, F3).
- **Pads do not move the launcher's menus on Android**: parity row 30 (F4).
- **Play page cut off at Interface size 200%**: the bundle builds without `phone.css` (parity row 40).
- **A disc image picked on Android needs room twice**: it is copied from the `content://` document (design section 10).
- **iOS Simulator build fails to link** (`DolphinBridge_*`): a hand-copied arm64-only library; the Simulator is for launcher-only work.
- **iOS job waits for hours**: the self-hosted Mac is off, asleep or logged out (section 5).
- **Auto-release says "needs a person"**: read the issue; a conflict left patches in `.github/android-left-out/<version>/`.
- **Seam report grew**: look at "Largest edits"; move the new code to a new file or widen an existing line instead of adding one.

## Release policy decisions (owner, 2026-12-27)

- **Soak time:** a Tauri Android prerelease is promoted after **3 hours** (`TAURI_ANDROID_PROMOTE_SOAK_HOURS`, default 3), so the app follows the Android core version quickly for matchmaking.
- **Mobile engine CI as a required check:** `mobile-engines-ci.yml` becomes a **required check on pull requests once it has passed once in practice** (a green run on the three systems). Repository admins must be able to override it (do not enable "include administrators" in the branch protection rule). Turning it on is a GitHub repository setting: do it as a separate, explicitly approved step after the first green run; until then it is advisory.
- **"latest" flag:** unchanged, a Tauri release does not take GitHub's latest flag (`TAURI_ANDROID_MARK_LATEST` stays off) unless the owner decides otherwise.

## Tauri Android auto-release

`.github/workflows/tauri-android-auto-release.yml` makes each Android release into a Tauri Android prerelease by itself, the way the Android robot follows the desktop and the iOS robot follows Android (owner decision 8: releases are promoted automatically). It only decides and starts: `tauri-android.yml` builds, signs and publishes the prerelease `tauri-android-v<version>[-<n>]`, and `tauri-android-promote.yml` releases it after the soak time.

**What it does** (twice an hour at :11 and :41, and on Run workflow with `version` and `force`): takes the newest `android-v*` release (not a prerelease), checks that `android.lock` on the default branch is on the same version (otherwise it waits for Android promote to move main), and, when no `tauri-android-v<version>*` release exists and no Tauri Android build is running, starts `tauri-android.yml` on the default branch with the build number, `publish` and `prerelease` on. It stops, and opens or comments on the issue "Tauri Android <version> needs a person", when the last build of the same commit failed, or when `android.lock`'s engine pin is behind or has diverged from the Android release's (the same repository, and the release's commit or a descendant). It never starts the same code twice: a person's fix on main, or `force`, is needed.

**Variables** (Settings > Secrets and variables > Actions > Variables):

| Name | Effect |
| --- | --- |
| `TAURI_ANDROID_AUTO_RELEASE` | `on` lets the schedule start builds. Unset or anything else: the schedule does nothing (default). A manual Run workflow works either way. |
| `TAURI_ANDROID_AUTO_PROMOTE` | `on` lets `tauri-android-promote.yml` release the prerelease after `TAURI_ANDROID_PROMOTE_SOAK_HOURS` (default 3). |
| `EMISSARY_GAME_REPO` | As for the other robots: set only on the release repository. |

It uses the built-in token with `contents: read`, `actions: write` and `issues: write` (the issue only). No secrets, no pushes. GitHub only starts a `workflow_dispatch` (and a schedule) from files on the default branch, so `tauri-android.yml`, `tauri-android-promote.yml` and this file must be merged there first.

**Turning it on safely:**

1. Merge the three workflows to the default branch.
2. Run **Tauri Android** by hand once (publish on, prerelease on) and check the run: the APK is signed with the current key, `SHA256SUMS` passes, and the APK installs over and starts on a phone. Fix what fails first.
3. Run **Tauri Android auto-release** by hand with `version` set to the version already built: it should say "nothing to do". Then try a version with no Tauri release, with `TAURI_ANDROID_AUTO_RELEASE` still off, and watch one build and one prerelease appear.
4. Set `TAURI_ANDROID_AUTO_RELEASE` to `on`. Leave `TAURI_ANDROID_AUTO_PROMOTE` off until a prerelease from the robot has been tried on a device; then turn it on.
5. To stop: set the variable to `off` (or delete it). A build already started finishes; delete its prerelease if it should not go out.

## Dragoon's own track

Dragoon's Android packs are releases of `KittenBrix/Emissary-Dragoon`, not of this repository: that repository builds and publishes them with
its own built-in token, the older Android app and matchmaking never read them, and Emissary's releases don't wait for them. Its
`docs/dragoon-releases.md` has the tags, files and workflows; [adding-a-game-client.md](adding-a-game-client.md) section 4 has what the launcher
accepts. **None of these workflows has run yet, and no release exists.**

By hand, in that repository: **Dragoon Android** with Publish on makes a prerelease, which launchers don't offer; try its pack on a phone
(Settings > Game client > From a file); **Dragoon Android promote** with its tag releases it.

The Tauri robots can start those two workflows. Each does so in a job `dragoon` of its own, which nothing of Emissary's or the app's waits for:

| Name | Kind | Effect |
| --- | --- | --- |
| `TAURI_DRAGOON_AUTO_RELEASE` | variable | `on`: `tauri-android-auto-release.yml` builds Dragoon again with the newest `android-v*` release's core, as a prerelease, when no release of its `VERSION` has that core. Unset or anything else: off (default). |
| `TAURI_DRAGOON_AUTO_PROMOTE` | variable | `on`: `tauri-android-promote.yml` releases its newest prerelease after `TAURI_ANDROID_PROMOTE_SOAK_HOURS` (default 3). Previews (`0.7.41-dev.1`) are never released by it. Unset or anything else: off (default). |
| `DRAGOON_RELEASE_TOKEN` | secret | A fine-grained token for `KittenBrix/Emissary-Dragoon` alone, with **Actions: read and write**. Without it both jobs do nothing and warn. |

Runs started by hand with an input (`version`, `force` or `tag`) are the app's only. A failed build of the same commit and core is not
repeated, nor is a failed promotion: the issue "Dragoon Android needs a person" says so once. A release that was taken back (marked a
prerelease again) stays back. The decisions are in `.github/scripts/dragoon_track.py`, and their tests run in `mobile-engines-ci.yml`.

Turn them on in this order: the workflows on both default branches; one build and one promotion by hand, played on a phone; the secret;
`TAURI_DRAGOON_AUTO_RELEASE`; and `TAURI_DRAGOON_AUTO_PROMOTE` once a pack the robot built has been played too.

## Dragoon on iOS

iOS loads no downloaded code, so Dragoon is linked into the app, from the commit `ios.lock` pins:

```json
"dragoon": { "repo": "KittenBrix/Emissary-Dragoon", "commit": "<full id>", "tested": "" }
```

**The rule: Dragoon can't be used on iOS until that exact commit has passed a test on an iPhone or iPad. `tested` is the switch.** `ios.yml`
builds and links Dragoon only while `tested` equals `commit` (`tools/ios/dragoon_lock.py`). Otherwise the app has nothing of it, and Settings >
Game client says "Dragoon isn't in this version of the app: it hasn't passed its test on an iPhone or iPad yet.". No code changes when it
flips. Moving `commit` turns Dragoon off again until that commit is tested too. It is empty now.

To test: run **iOS** with **dragoon_test** on and Publish off (publishing is refused), and install the run's `.ipa`. Check at least that:

- Emissary plays as before, before and after a Dragoon game in the same run of the app;
- Dragoon starts from Settings > Game client, plays with a controller, and comes back to the launcher when it ends;
- each can be chosen again after the other, and sound and controllers still work.

Then set `tested` to the commit, on `main`. It is released with the app: there is no Dragoon release for iOS. `ios-auto-release.yml` builds the
Android release's own commit, so it comes with the next Android release after that, or with a build by hand; `IOS_AUTO_RELEASE` applies as always.
No robot moves the pin.

Known gaps: it plays offline only; the launcher's touch controls don't reach it, so it needs a controller; the launcher doesn't hide its
window after a game as it does Emissary's; two copies of SDL in one app have never run. The app has not been linked with it yet.
