# The Android app as a layer on each desktop release (design)

Goal: every Brawl Online desktop release becomes an Android release by itself, without a person merging upstream by
hand, because the Android parts hook into the desktop code instead of being edited through it. A person still says
when a build goes out to players (one tap), and still handles the rare update that can't be made by machine.

## Where it stands (2026-12-12)

- Matchmaking holds a phone to the desktop's newest release, so every desktop release takes the published APK
  offline until a matching one is out. Today: desktop 0.2.45 is live, the published app is `android-v0.2.44`, and the
  Android release check (`android-track.yml`) fails for it.
- The robot on lanehdh1-lab's fork (`android-auto-update.yml`, `.github/auto-update/update.sh`) merges upstream
  `main` and EmissaryRecomp and builds. It replayed 0.2.44 with no conflict, ending with the same files KittenBrix released by
  hand (only `android.lock`'s EmissaryRecomp commit id differed, for the same EmissaryRecomp files); 0.2.45 onto `main` stopped on conflicts in five Settings files (upstream's Settings rework met the phone
  layout's edits to the same lines).
- The cause is where the Android code lives. `.github/scripts/android-layer-report.sh` measures it: besides its own
  folders, the fork edits **69 of upstream's files, about 1,900 lines** (against upstream 3dbb0a4, 0.2.44):

  | Area | Files | Lines |
  |---|---|---|
  | Launcher UI code (`src/renderer`, phone layout, controller menu, Games page) | 15 | 695 |
  | Launcher CSS modules (phone layout) | 9 | 437 |
  | Server (`mm`, `mmclient`: devices, Android pack versions) | 10 | 337 |
  | Launcher main, settings, IPC | 13 | 195 |
  | Core | 13 | 140 |
  | Dolphin outside its Android folder | 7 | 85 |

  Every one of those lines can conflict with an upstream release. The Android-only folders (`launcher/src/android`,
  `dolphin/Source/Android`, the webpack Android config, EmissaryRecomp's app) never do.
- Two smaller causes, found on the way:
  - The robot merges upstream `main`, not the commit the desktop release was built from. `main` is often ahead of
    the release, so an APK stamped 0.2.45 could carry code from after 0.2.45 (a protocol change not yet live).
  - `dolphin/Source/Core/Core/Config/MainSettings.cpp` had been saved with LF line endings where upstream has CRLF,
    so the whole file differed from upstream and any upstream edit to it conflicted. Fixed on this branch (the
    file is back to CRLF; a simulated upstream edit now merges cleanly, before it conflicted).

## The idea: upstream is read-only input, Android is a layer

The Android app is "the desktop release's commit + the Android layer". The layer attaches in three ways, in order of
preference:

1. **Android-only files.** Never conflict. Most of the app already is this: the Java app (EmissaryRecomp), the
   launcher's `src/android` (the in-page main process), Dolphin's Android code, `android.lock`, the workflows.
2. **Build-time hooks.** The Android build (`npm run build:android`, `webpack.config.android.ts`, an Android-only file)
   adds or swaps modules; the desktop build never sees them. The config already swaps Electron and Node modules
   this way (`resolve.alias`, `NormalModuleReplacementPlugin`). Two uses:
   - **The phone layout's CSS** (9 files, 437 lines today): the Android config gives CSS modules stable class names
     (css-loader `modules.localIdentName: "[name]__[local]"`; the desktop keeps its hashed names), and the phone
     layout moves into one Android stylesheet, `src/android/phone.css`, under the same `(max-width: 759px)` query
     `usePhoneLayout` uses. Upstream's `.module.css` files go back to upstream's.
   - **Whole Android-only replacements** where a phone needs a different component (the Settings tabs across the
     top, say): an alias that points the Android bundle at `src/android/ui/<name>.tsx`, which imports and wraps
     upstream's component rather than copying it, so upstream's changes still arrive.
3. **Seams.** Where the phone adds something inside an upstream component (the controller menu on Play, the
   players rail's buttons in the chat bar), one line in upstream's file: a slot, `<PlatformSlot id="play.toolbar" />`,
   which renders nothing on the desktop; `src/android/slots.tsx` fills the slots in the Android bundle. A one-line
   seam almost never conflicts, and when it does, git's three-way merge moves it with its context.

   The slot component and its lines are harmless to the desktop, so they can be offered upstream as a pull request
   ("platform slots, empty on the desktop"). If sarahkittyy takes it, the launcher differs from upstream only in
   Android-only files.

The server, core and Dolphin-core changes (30 files, about 560 lines) are a different case: matchmaking runs upstream's server, so
those changes only take effect once upstream has them. They belong in pull requests to upstream; until then they are
the biggest merge risk and are best kept as their own small, reviewed series.

Target: from 69 edited upstream files to a handful of one-line seams. `android-layer-report.sh` in the robot's report
shows the number going down (and catches a file whose line endings drift again).

Does this need a separate repository? No: the separation is by path and by build, not by repository. Once the seams
are few, KittenBrix/brawlonline.net's `main` is upstream's release commit plus Android-only files; a separate
"android" repository would only add a checkout.

## The robot (live on KittenBrix/brawlonline.net)

The fork's `android-auto-update` (tested on lanehdh1-lab's fork) becomes the release path:

1. **Trigger.** `android-track.yml` already reads the desktop feed (`updates/launcher/latest.yml`) twice an hour.
   When the desktop is ahead of the published APK, instead of only failing it starts the update.
2. **The release's own commit.** Upstream's versions are `0.2.<client.yml run number − 142>` (`client.yml`,
   `VERSION_FIRST_RUN`), so the desktop's `0.2.N` is the `client.yml` run numbered `142 + N`, and that run's
   `head_sha` (Actions API, public) is the commit the release was built from. The robot merges that commit
   (`UPSTREAM_REF`), not `main`. If the lookup fails it says so in the report and stops (no guessing). To check
   before relying on it: 0.2.44 should resolve to 3dbb0a4, the commit KittenBrix merged for 0.2.44.
3. **Merge with memory.** `git rerere` with its resolutions committed (`.github/auto-update/rerere/`): a conflict a
   person resolved once is resolved the same way the next time it comes back.
   **A conflict nobody resolved before doesn't stop it (since 0.2.65).** The desktop's files are the base and our edits
   are dropped onto them, in EmissaryRecomp too (`.github/auto-update/drop_in.py`):
   - Both sides only added lines at one place: both are kept. Else the desktop's lines win. A file it deleted is gone.
   - `repair-launcher.sh` then type-checks the bundle, and each of upstream's files left broken steps down to fewer of
     our edits, at last to the desktop's own file, until it passes.
   - Nothing is lost: our edits of each file that lost some are a patch in `.github/android-left-out/<version>/`
     (`git apply --3way` puts back what fits), and the report lists them.
   - Such a build is pushed as `review/android-<version>` and stays a prerelease: a person tries it, then promotes it
     or puts the edits back first. So is one with type errors or failed tests, as long as its bundle builds.
   - The C++ (EmissaryRecomp, Dolphin, the core) has no quick check: a wrong merge there shows in the APK's build.
   - The desktop's changes to `.github/workflows` are left out: they run in its own repository, and GitHub refuses
     a push of a changed workflow from the robot's token (0.2.68's `check-mods.yml` stopped every run at the push).
   - Edits left out of what the APK is not made of (iOS's Rust app, the server, docs) don't hold the phones' release;
     an issue, "Left out of <version> (not in the Android app)", lists them.
4. **EmissaryRecomp** as today (`update.sh` step 2), pinned in `android.lock`; `appVersion` set to the desktop's.
5. **Build and check.** Launcher type-check, the APK (about 35 minutes with the cache), the emulator smoke test
   (installs over the newest release, starts twice, fails on any crash; exists), and new: a matchmaking handshake
   with `mmclient --platform android` at the stamped version, so a build matchmaking would turn away never ships.
6. **Publish as a prerelease, promote with one tap.** The robot publishes `android-v<version>` as a prerelease, which
   phones don't take (`AppUpdate` skips prereleases), and notifies. A tester's phone takes it (see "Test builds"
   below). A "Promote" workflow (Run workflow from the GitHub app on a phone) makes it the release, and every phone
   updates itself. This keeps "nothing goes out to players without a yes" while everything before the yes runs by
   itself. Auto-promote after the smoke test and the handshake pass is a switch for later.
7. **When it can't.** A bundle or APK that doesn't build, or a failed start test, opens an issue with the report (which
   step, which files) and stops.

## The phone side (Android-only: EmissaryRecomp's app)

`AppUpdate.java` already downloads an update in the background on Wi-Fi, checks it (`SHA256SUMS`, same signing key,
newer versionCode) and installs on one tap. Two additions:

- **Turned away for the version:** when matchmaking refuses the app's version, check for an update at once (not up to
  15 minutes later) and tell the player "Brawl Online 0.2.N is out; the Android update is on its way" instead of a
  connection error.
- **Test builds:** a switch (Settings > About) that lets `AppUpdate` take prereleases too, for the phones that test a
  build before it is promoted.

## Order of work

0. Done: MainSettings.cpp's line endings; `android-layer-report.sh`.
1. Done: the robot (`android-auto-release.yml`, `.github/auto-update/`): the desktop release's own commit, rerere
   learned from the history's merges, the type check, the prerelease, `android-promote.yml`; the app's
   desktop-ahead check (EmissaryRecomp `AppUpdate.java`). Tested on 0.2.45: merging upstream 0.2.45 into main stopped
   on five Settings files; with rerere learned from KittenBrix's own 0.2.45 merge the same merge makes itself, and
   the type check then names the two files KittenBrix had to fix by hand after that merge
   (`src/android/project_punch.ts`'s handler type, `mod_card_storage_setting.tsx`'s import): what a person still
   does is what upstream's API changes ask for. Not done: the matchmaking handshake (step 5), the "Test builds"
   switch (a tester installs the prerelease's APK from its page instead).
2. Started (2026-12-20): stable class names and `src/android/phone/phone.css` (`src/android/phone/README.md`).
   Play, Leaderboard, Other Games, the Play buttons and Public rooms are out of upstream's CSS modules. Play and
   Leaderboard also have Android page wrappers (`.erb/configs/phone_layout.ts`), and Settings > Game's rows
   moved to `fork_game_settings.tsx`. The three files 0.2.63 stopped on are now upstream's, or upstream's plus a
   few one-line calls. The launcher's edited upstream files went from 41 (2584 lines) to 33 (2004).
   `check_phone_layout.mjs` reports a class upstream renamed.
   2026-12-25: the sidebar, players rail, Settings and Other Games are upstream's files again too: their phone parts are
   wrappers in `src/android/phone/shared/`, which the iOS app's page gets as well.
3. Slots for the UI code: `PageSlot` (an Android part placed into upstream's page by its stable class, with no line
   in upstream's file) for parts added at the end of an element; one-line calls into fork files elsewhere. Left: the
   players rail, sidebar, Settings tabs, games rail, mods view and chat dock.
4. Pull requests upstream for the server and core changes.
5. Live on KittenBrix: merge this branch into main (the workflows run there only; `EMISSARY_GAME_REPO` set).

Each step is useful alone; 1 and 2 already remove most of what stopped 0.2.45.
