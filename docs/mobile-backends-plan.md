# Mobile backends: the plan

Tasks for the design in [mobile-backends.md](mobile-backends.md) (section numbers below are its). Each fits one agent session.

**Tier:** opus for hard Rust, Kotlin, JNI or CI design; sonnet for mechanical or well-specified work.
**Needs:** what must be there first. `sdk` is task B1. `emulator` is B1 and a running emulator. `owner` is a yes from the owner.
**BLOCKED-ON-HARDWARE** waits until the owner says the phone is on; carry on with other tasks meanwhile.

## Rules for every task

- Work on `tauri-android` in its own worktree. Never commit `.claude`. Never edit `android*.yml`, `ios*.yml` or the old app.
- Before and after, run `bash .github/scripts/android-layer-report.sh 41240e362` (or the current upstream base) and report the change against
  section 9's budget. Over budget: stop and say so.
- From `launcher/src-tauri`, unless the task says otherwise, these pass:
  - `cargo test -p <each crate changed>`
  - `cargo check --locked -p brawl-online-launcher --lib --target aarch64-apple-ios`
  - `cargo test` in `launcher/src-tauri/android`, when a crate it uses changed (common, core, ipc, http, platform, settings, skins, stages, music,
    mod_pack, dolphin_base, dolphin_install, brawl_assets).
- Desktop behaviour does not change.

## Order

```
A1 -> A2 -> A3 -> A4 -> A6 -> A7 -> A10         no Android SDK needed
       A5 ----------------^
A8, A9, A11 beside them
B1 (owner) -> C1 -> C2 -> C3 -> C4..C6
              C7 (needs A6, C2) -> C8 -> C9, C10
D1 (needs C2) -> D2 -> D3, D4
E1..E4 when the phone is on
```

## A. Without the Android SDK

### A1. `ppo-engines`: the trait, system check and registry (opus)
- **Goal:** the pure crate of section 3.1.
- **Files:** new `crates/engines/`; `Cargo.lock`.
- **Accept:** `cargo test -p ppo-engines` covers a registry of fake backends over fixture systems (iOS arm64, Android arm64 and x86_64, Linux x86-64
  with and without x86-64-v3, Windows, macOS). Each "no" has a reason. The crate depends on none of tauri, ppo-dolphin, ppo-emissary.
- **Depends:** nothing.

### A2. Manifest and version store (opus)
- **Goal:** section 3.2: `ppo-engine.json`, install from a folder, list, select, preview, revert, pin, clean up, refusals.
- **Files:** `crates/engines/src/{manifest,store}.rs`, fixtures in `crates/engines/tests/`.
- **Accept:** tests with several fixture versions cover: select, revert and pin; leaving a preview; every refusal in section 3.2; a selection that
  falls below a raised minimum; a write interrupted between files leaving a usable selection; a new `installedAt` on every select; clean-up keeping selected, previous and pinned.
- **Depends:** A1.

### A3. The three backends (sonnet)
- **Goal:** `emissary`, `dragoon` and `dolphin` as in section 3.1's table.
- **Files:** `crates/engines/src/backends/`.
- **Accept:** a test asserts the whole table. Dragoon reports unusable on every arm64 system and names the architecture as the reason.
- **Depends:** A1.

### A4. Dispatcher and fake host (opus)
- **Goal:** section 3.3: read the manifest beside the program, check, start through an `EngineHost`, one game at a time, one exit report.
- **Files:** `crates/engines/src/{dispatch,host}.rs`; a test-only `SpawnHost`.
- **Accept:** tests cover: a path without a manifest is not handled; an unusable backend's reason comes back; a second start is refused while one
  runs; the exit is reported exactly once for exit, crash and stop; `launch.env` holds this start's variables only; touch is off in a playback.
- **Depends:** A2, A3.

### A5. "Releases managed outside" instead of the iOS check (sonnet)
- **Goal:** section 4: `latest()` returns nothing when a runtime flag is set, so a pin is never undone.
- **Files:** `crates/emissary/src/emissary.rs`, its tests; the flag is set in `app/src/mobile/emissary.rs`.
- **Accept:** a desktop test shows that with the flag, `prepare_for_play()` returns the installed program though a newer release exists, and without
  it the behaviour is as before. No `cfg!(target_os = "ios")` left in that function. Lines changed in the file do not rise by more than 5.
- **Depends:** nothing.

### A6. C ABI header, iOS shim and fake engine (opus)
- **Goal:** section 3.5.
- **Files:** new `launcher/src-tauri/engine-abi/{ppo_engine.h,fake_engine.c}`; `gen/apple/Sources/EmissaryEngineAbi.*`; `gen/apple/project.yml` (one source).
- **Accept:** a Rust test on this Mac builds the fake engine, loads it, reads its info, starts it, gets its exit code, and refuses an `abi` it does not
  know. The iOS simulator build links with the shim over `EmissaryBridgeSimulator.c`.
- **Depends:** A4.

### A7. iOS onto the registry, with no behaviour change (opus)
- **Goal:** `mobile/emissary.rs` becomes the linked host and the store adapter; the dispatcher is what `in_app::register` gets.
- **Files:** `app/src/mobile/`, `app/src/main.rs`, `app/src/install_modules.rs`, `app/Cargo.toml`.
- **Accept:** the iOS check passes. A desktop test selects a version through the store and has the real `EmissaryRecomp` return a program that the
  dispatcher handles, including after its files are linked into `program/`. An existing iOS install (`current.json`, marker without a manifest,
  empty `installedAt`, the same version already linked into `program/`) is taken over without setting the game up again, and `program/` then has
  the manifest. The simulator build starts and shows the "not in the simulator" message on Play.
- **Still open after it:** Play on a real iPhone or iPad, by the owner, before an iOS release with this is promoted.
- **Depends:** A4, A5, A6.

### A8. Split `mobile` into shared, iOS and Android (opus)
- **Goal:** section 5.1. UIKit and `ppo_ios_*` code moves to `mobile/ios/`; `mobile/android/` has the same functions, returning "not available yet".
- **Files:** `app/src/mobile/**`, `window.rs`, `main.rs`, `menu.rs`, `dialog.rs`, `host/*.rs`, `applog.rs`, `env.rs`, `app/Cargo.toml` (`rfd` not on Android).
- **Accept:** the iOS check passes with no new warnings. No objc2 or `ppo_ios_` use outside `mobile/ios/` and code already limited to iOS.
  Compiling for Android is C1's job.
- **Depends:** nothing, but do not run it at the same time as A7 (same files).

### A9. Page: one mobile bundle, one flag (sonnet)
- **Goal:** section 5.2: `isTauriMobile` in the bootstrap; the listed "`isAndroid` and not `isIos`" places audited.
- **Files:** `crates/platform/src/bootstrap.rs`, `launcher/src/main/types.ts`, the files listed in section 5.2.
- **Accept:** `npm test` passes. A table in the task report gives each place, what it meant and what it checks now. With old-app values and with iOS
  values, each place decides as before (tested where a test exists for the file, else shown in the table). `check_phone_layout.mjs` passes.
- **Depends:** nothing.

### A10. Settings: game client and version (sonnet)
- **Goal:** section 7.
- **Files:** new `app/src/mobile/engine_ipc.rs`; `launcher/src/android/phone/shared/settings_parts.tsx` and a new component beside it.
- **Accept:** component tests for: a greyed client with its reason, "preview" and "offline only" marks, a single version (iOS), and a refused choice.
  The old app does not show the section.
- **Depends:** A7, A9.

### A11. Seam report by area (sonnet)
- **Goal:** the new files are counted as fork-only, and totals are given for `launcher/src-tauri` and `launcher/src`.
- **Files:** a new `.github/scripts/mobile-layer-report.sh`. The existing script is used by the old app's robot and stays as it is.
- **Accept:** prints section 2.5's numbers for `7a93f390a`.
- **Depends:** nothing.

## B. Owner's approval

### B1. Install the Android tools on this Mac (sonnet) - **needs owner**
- **Goal:** command-line tools, platform-tools, SDK platform 37 and build-tools, NDK 29.0.14206865, JDK 17, the emulator and one x86_64 system image
  (Android 14); Rust targets `aarch64-linux-android` and `x86_64-linux-android`.
- **Ask first with:** each download's source and size, and the free disk space (about 28 GB when this was written). Android Studio is not needed.
- **Accept:** `sdkmanager --list_installed` and `rustup target list --installed` show them; the emulator boots; at least 10 GB stays free; the iOS
  runner's `PATH` and Xcode choice are unchanged.
- **Depends:** nothing. Ask early: all of C waits for it.

## C. The Android app

### C1. The workspace compiles for Android (opus) - needs sdk
- **Goal:** `cargo check` then `cargo build --lib` of the app for both Android targets.
- **Files:** `app/Cargo.toml` (`cdylib`), `cfg` lines in `app` and `crates`, a build script beside `launcher/src-tauri/android/build.sh`.
- **Accept:** both targets build. The report lists each dependency that needed a change and why. The iOS check and the old skins library still pass.
- **Depends:** A8, B1.

### C2. `gen/android` and a first screen (opus) - needs emulator
- **Goal:** section 5.3's project with section 5.4's identity; the launcher's page shows.
- **Files:** `app/gen/android/`, `app/tauri.android.conf.json`, `app/.gitignore`, `window.rs`, `protocols.rs`, `capabilities/`.
- **Accept:** a debug APK installs on the emulator beside a package named `net.brawlonline.emissary` (a stub is enough) and shows the main page. Settings
  open, which proves IPC, `ppo-sync` and `game-asset` work from the Android origin. The page is a secure context. Record how the origin was solved in
  section 5.2 and remove its "unverified" marks.
- **Depends:** C1, A9. The owner's answers to questions 1 and 2, or placeholders that are changed before anything is published.

### C3. Folders, logs, TLS and key storage (opus) - needs emulator
- **Files:** `mobile/android/`, `crates/platform/src/paths`, `app/src/env.rs`, `crates/http/src/conn.rs`, `crates/accounts/src/safe_storage/`.
- **Accept:** settings and a sign-in survive a restart; the stored account token is encrypted with a Keystore key; HTTPS works with the system's trust
  store; logs are written where the log export finds them.
- **Depends:** C2.

### C4. Pickers, message boxes, links and sharing (opus) - needs emulator
- **Goal:** Kotlin beside iOS's `FilePicker.swift` and `Alert.swift`, with the same Rust calls.
- **Accept:** picking a disc image, picking a folder or file for a mod, a question box, opening a link and saving a file each work. A `content://` disc
  image reaches the Rust side in a form it can read, and the report says how much space that takes.
- **Depends:** C2.

### C5. Insets, zoom and rotation (sonnet) - needs emulator
- **Goal:** `viewport.js` gets width, scale and insets from Android as it does from iOS.
- **Accept:** screenshots of the main pages, upright and sideways, on a phone and a tablet profile, beside iOS simulator ones. Nothing under the camera cut-out
  or the gesture bar. No Android-only CSS.
- **Depends:** C2.

### C6. Parity list (sonnet) - needs emulator
- **Goal:** go through the iOS app's features (notifications, back gesture, controller menus, highlights, spectating links, mod installs) on the Tauri app.
- **Accept:** a table in the report: works, missing, or needs the phone. Each missing one becomes a task here.
- **Depends:** C3, C4, C5.

### C7. The process host, with the fake engine (opus) - needs emulator
- **Goal:** section 5.3's `EngineActivity`, `EngineService` and the Rust `ProcessHost`.
- **Files:** `gen/android/.../Engine*.kt`, `mobile/android/engine_host.rs`, the fake engine built for x86_64 and arm64.
- **Accept:** on the emulator: start, normal exit, crash, kill, stop from the launcher, a second start while one runs, and the launcher killed during a
  game. Each gives one exit report, and the launcher is usable after it.
- **Depends:** A6, C2. (A7 first if both are open.)

### C8. Emissary's SDL host (opus) - needs emulator
- **Goal:** `"host": "android-sdl"`: SDL's and TouchControls' Java staged from the pinned EmissaryRecomp commit; `libmain.so` run from the store.
- **Files:** `gen/android`, a staging script in `launcher/src-tauri/app/gen/android/scripts/`.
- **Accept:** the APK builds from a clean checkout with the script; the arm64-only APK on the emulator (ARM translation) loads the released pack and reaches the
  runtime's own log. Drawing a game is E1's test.
- **Depends:** C7.

### C9. Engine packs: download, preview, revert (opus) - needs emulator
- **Goal:** the store filled from the `android-v*` releases' packs, with their manifests made on install.
- **Accept:** two fake packs from a local server: install, preview, revert, pin, a bad hash and a dropped connection. The real newest pack downloads and
  verifies. A pack with an older core is marked "offline only".
- **Depends:** A10, C7. Question 5's answer.
- **Status:** made, with an Install button, sideloading (a zip or a folder) and [adding-a-game-client.md](adding-a-game-client.md). Emissary's packs
  that are GitHub prereleases are not offered: their versions are plain ones, so the store could not tell them from releases.

### C10. The app's updater (opus) - needs emulator
- **Goal:** section 5.5's updater.
- **Accept:** from a local release list: a newer version is offered and installs; a prerelease, an `android-v*` tag, a wrong SHA-256 and another signing key are
  refused.
- **Depends:** C2.

## D. Building and releasing

### D1. `tauri-android.yml`: check, page, apk, smoke (opus)
- **Goal:** the workflow of section 5.5, started by hand, uploading artifacts only.
- **Accept:** `actionlint` passes if it is available. A run on the branch passes, with the fake engine's start and exit in the smoke test. Pushing and running it
  **needs owner**.
- **Depends:** C2; the smoke test's engine part, C7.

### D2. Signing and publishing (opus) - **needs owner** (secrets, publishing)
- **Goal:** a signed prerelease `tauri-android-v<version>`.
- **Accept:** before it publishes, the workflow fails if any file's name ends `-Android-arm64.zip`, if the tag does not start `tauri-android-v`, or if the version
  is not android.lock's. After the first prerelease, the current app offers no update or pack from it.
- **Depends:** D1, C8, C9, C10. Questions 1, 2 and 9.

### D3. The follow robot and promotion (sonnet) - **needs owner** (publishing)
- **Goal:** `tauri-android-auto-release.yml` and `tauri-android-promote.yml`, modelled on the iOS pair (section 5.6).
- **Accept:** a dry run names the right Android release when: there is no Tauri release yet, the newest one is already followed, a rebuild `-<n>` exists, and
  a build failed before. It never starts an `android*.yml` or `ios*.yml` run.
- **Depends:** D2.

### D4. Documents (sonnet)
- **Goal:** `docs/tauri-android-releases.md` (as `ios-releases.md`), a section in `launcher/ANDROID.md` naming both apps, and corrections to the design.
- **Depends:** D3.

## E. On the phone: BLOCKED-ON-HARDWARE (Galaxy S24 Ultra)

### E1. Emissary plays (opus) - BLOCKED-ON-HARDWARE
- **Accept:** the released pack starts from the Tauri app; a match is played with touch and with a controller; the exit returns to the launcher; the current
  app still works beside it.
- **Depends:** C8, C9.

### E2. Online (sonnet) - BLOCKED-ON-HARDWARE
- **Accept:** a full online match on Wi-Fi and one on mobile data; matchmaking accepts the version; an "offline only" version is refused with a clear message.
- **Depends:** E1.

### E3. Speed beside the current app (sonnet) - BLOCKED-ON-HARDWARE
- **Accept:** the same replay in both apps: frame times and re-run times within noise of each other, or the difference explained.
- **Depends:** E1.

### E4. Update, preview and revert on the phone (sonnet) - BLOCKED-ON-HARDWARE
- **Accept:** an app update over an installed one keeps data; a previewed client and a reverted one each play; both are left again.
- **Depends:** E1, D2.

## F. Later, not planned in detail

- **F1.** Dolphin as an Android backend (opus): the second branch in section 4. Question 3.
- **F2.** `ppo_engine_get` in the EmissaryRecomp fork (opus). Question 6.
- **F3.** Dragoon on desktop through `SpawnHost` (opus), after question 4; on phones it interprets, and is a release track of its own (mobile-backends.md 2.6).
- **F4.** Data hand-over from the current app, then its retirement (opus). Question 10.
- **F5.** The general seams offered to upstream (sonnet). Question 11.

## Owner decisions (2026-12-27)

1. App id `net.brawlonline.tauri`; app name "BrawlOnline" (no prefix in the name; the id and the `tauri-android-v*` tags tell it from the old app).
2. Sign with the current Android key.
3. First Tauri Android release: Emissary only; Dolphin later (F1).
4. Desktop builds are in scope too, plural: macOS, Linux and Windows (this is where Dragoon can run first). Add a desktop-build task group after the Android/iOS work; keep the backend crate free of mobile-only code.
5. The engine pack is downloaded from `android-v*` releases (not put in the APK).
6. The C ABI shim stays in the launcher (it adapts the existing EmissaryBridge); EmissaryRecomp is not changed for it.
7. Reverted versions that matchmaking refuses play offline only, plus direct matches with people on the same version.
8. Releases are promoted automatically (D3). Note: iOS auto-release (IOS_AUTO_RELEASE) is already on, so A7 (iOS onto the registry) must be checked on a real iPhone or iPad before any iOS release containing it goes out.
9. The new app imports data from the old app; it does not copy the Brawl path or SD path settings.
10. Do not offer the general seams to upstream yet. The eventual goal is an upstream PR so upstream manages Android/iOS releases on top of desktop releases, without forcing them to take part.

## D1 status (2026-12-27)

`.github/workflows/tauri-android.yml` is written, not pushed or run. Jobs: check (tag, version = android.lock's, versionCode), page (plugin and page), apk (Rust arm64, Gradle R8 release with `-PappBuild`, zipalign, apksigner with the current key from the `EMISSARY_KEYSTORE_*` and `EMISSARY_KEY_*` secrets, checks, SHA256SUMS), publish (prerelease by default). Left out: the emulator smoke test (needs C7's fake engine, which only a debug build has) and promotion (D3: a workflow that clears the prerelease flag, or edits the release, with `contents: write`). Checked with a YAML parse, `bash -n` of every step and a local align, sign and verify of an existing release APK with a throwaway key; `actionlint` could not be installed here.

A5 note: `set_releases_managed_outside(on)` (emissary.rs) now takes effect at any time: it also drops the cached release (and its error), so a later `state()`/`latest()` neither shows stale release data after switching to managed, nor stays blind after switching back (the next call fetches again). Test: `releases_managed_outside_set_after_a_fetch_drops_the_cached_release_and_back`.

## Tabled: tasks that need a game controller (owner, 2026-12-27)

The owner has no controller on hand, so these wait until one is available. Code that is already written stays; only the device tests and follow-up work are tabled.

- **F4 (Android controllers in launcher menus):** coded, committed, never tested with a pad. Test steps are in docs/mobile-parity.md (section 3h and the F4 row).
- **iOS launcher menus with a controller:** the parity doc found that nothing starts the PADRead menu reader on iOS; the work (parity doc 3h) is tabled.
- **iOS MENU button with a pad connected (F3):** test the touch layout only; the "pad connected: only MENU remains" check is tabled.
- **Dragoon-only iPad test app:** it has no touch controls and needs a controller (tools/ios/test-app/README.md in the Dragoon fork), so the iPad run is tabled.
- **Controller slot swaps / leaderboard-skins rows marked unknown in the parity doc** that need a pad.
