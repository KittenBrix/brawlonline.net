# Android releases (the BrawlOnline app)

The Android app is built and released from this repository (KittenBrix/brawlonline.net) by
`.github/workflows/android.yml`, since 2026-12-09 (before that, from KittenBrix/EmissaryRecomp: releases
`android-v0.7.13` to `android-v0.7.15`). One APK holds this repository's launcher (its Android bundle), game plugin,
Dolphin and online core, and EmissaryRecomp, the recompiled game, built against that same core. The launcher's Android
side is described in `launcher/ANDROID.md`; EmissaryRecomp's in its `docs/android.md`.

## What a release is

`android.lock` pins the two versions:

```json
{
  "appVersion": "0.2.36",
  "emissary": { "repo": "KittenBrix/EmissaryRecomp", "commit": "<full commit id>" }
}
```

- **`appVersion`** is the Brawl Online launcher release the APK matches: what matchmaking sees, stamped into the
  launcher, Dolphin and the core (`.github/scripts/stamp-version.sh`, as `client.yml` stamps a desktop release) and
  passed to EmissaryRecomp's `build.ps1 -AppVersion`. Keep it at the live launcher's version
  (`https://brawlonline.net/updates/launcher/latest.yml`, `version:`) for the code `main` has from upstream.
- **`emissary`** is the EmissaryRecomp commit whose runtime (`tools/android/build.ps1 -PackOnly`) and Android app
  (`tools/android/app.sh`) are built.
  Its core is not used: the build takes this repository's (`-BrawlOnline`), so EmissaryRecomp's
  `brawl-online-core-android.patch` doesn't matter here.

The release is `android-v<appVersion>` (a rebuild of the same appVersion: `android-v<appVersion>-<n>`) with
`BrawlOnline-<tag>-Android-arm64.apk`, EmissaryRecomp's Android pack (`EmissaryRecomp-v<recomp VERSION>-Android-arm64.zip`
and `manifest-android.json`, which the app downloads from these releases) and `SHA256SUMS`. The app's versionCode is
`major*1000000 + minor*10000 + patch*100 + n` of the tag, and the app updates itself from this repository's
releases.

## What a build does, and what it doesn't do again

The app (launcher, Dolphin, the phone's own code) and EmissaryRecomp's pack are two jobs of `android.yml` beside each
other: the APK doesn't hold EmissaryRecomp's program, so building and testing it doesn't wait for the pack.

- **The pack is built only when something in it changed.** `.github/scripts/emissary_pack.py` gives what it is made of one
  id (EmissaryRecomp's runtime, this repository's `core/` and the parts of `dolphin/` its CMake files name, the game's code,
  the NDK, `appVersion`). A release's `manifest-android.json` holds its pack's id as `inputs`; a build with the same id
  publishes that pack again, and phones that have it don't download it a second time. After a build the script holds the
  id against every file the compiler read: one the id misses leaves the pack without an id, so it is never taken again.
  `appVersion` is compiled into the pack (matchmaking reads it), so every desktop release still builds one.
- **A pack that is built compiles only what changed.** The build folder is kept between runs (encrypted: it is the game's
  code). A checkout's files are newer than everything in it, so EmissaryRecomp's `tools/ci/same_files.py` gives the ones
  with the same content their old date back. The run's summary says how many objects were compiled.
- **Dolphin** has a compiler cache (ccache). Only `main` saves these caches; every other branch starts from them.

Run workflow has two switches for working on this: "Build EmissaryRecomp even when..." and "Save the build caches from
this branch too".

## Keeping up with upstream

Matchmaking holds a phone to the desktop's newest release (Android has no feed of its own), so a desktop release takes
the published Android app offline until a matching APK is out. **Android release check** (`android-track.yml`) compares
https://brawlonline.net/updates/launcher/latest.yml with the newest published `android-v*` release twice an hour and
fails (GitHub emails the maintainer) when they differ, saying whether upstream merges cleanly. Then:

1. Merge upstream (sarahkittyy/brawlonline.net) `main` into `main`.
2. Set `android.lock`'s `appVersion` to the launcher release that code is (the live feed's version once upstream has
   released it).
3. When EmissaryRecomp (KittenBrix fork, synced with kalomaze/EmissaryRecomp) has a release or an Android change to
   ship, set `emissary.commit` to its `master` commit.
4. Push `main`: the workflow builds the APK as an artifact (a compile check), then publish.

### By itself: Android auto-release

`android-auto-release.yml` does the steps above twice an hour when the desktop is ahead
(docs/android-hooks-updater.md): it merges the upstream commit the desktop release was built from
(`.github/auto-update/release-commit.sh`), resolving conflicts people already resolved in main's earlier merges the
same way (git rerere, `.github/auto-update/rerere-train.sh`), takes EmissaryRecomp, sets `android.lock`, type-checks the
launcher, pushes `auto/android-<version>` and starts **Android** on it with "Publish" and "Prerelease". The APK goes
through the smoke job and is published as a **prerelease**, which phones don't take. Install it on a phone, play, then
run **Android promote** (`android-promote.yml`): the prerelease becomes the release every phone updates to, and main
moves to its commit (or a pull request, if main moved on). A new conflict doesn't stop it: the desktop's lines
win, our edits that don't fit are kept as patches in `.github/android-left-out/<version>/`, and the build comes from
`review/android-<version>` and stays a prerelease until a person promotes it. That, and whatever can't be built, is an
issue "Android <version> needs a person" with the report.

**EmissaryRecomp's own releases** go out the same way. The watcher (`android-desktop-watch.yml`) also compares
kalomaze's newest `v*` tag with the pack in the release phones have (`.github/auto-update/emissary-new.sh`). While phones
are on the desktop's version, a newer one starts the robot, which merges that tag alone and releases
`android-v<desktop>-<n>`. A desktop release goes first: it takes EmissaryRecomp's newest with it, and cancels a build that
runs for EmissaryRecomp alone. It needs `EMISSARY_PUSH_TOKEN`. A test prerelease of the same version doesn't stop it (it
takes the next number), unless that one has the new EmissaryRecomp already.

Meanwhile the app itself (EmissaryRecomp's `AppUpdate.java`) sees the desktop ahead of it, tells the player once why
matchmaking waits, and looks for the release every 2 minutes, so phones update minutes after the promote.

## Publishing

Actions > Android > Run workflow on `main`, build number 0 (then 1, 2, ... for rebuilds of the same appVersion),
"Publish" ticked. Or push a tag `android-v<appVersion>[-<n>]` (it builds without `main`'s build cache: slower). Every
push to `main` that touches the launcher, core, Dolphin, the plugin or `android.lock` builds the next free tag's APK as
the run's artifact (7 days), never published.

Before a publish, the **smoke** job installs the APK on an Android 14 emulator over the newest published release (the
update a phone takes), starts it twice and fails on a crash of any of the app's processes; its logcat is the run's
`smoke-logcat` artifact. A failed smoke job stops the publish.

What the robot does without anyone when a build goes wrong:

- **The Skins page's library** (`launcher/src-tauri/android`) doesn't compile or fails its tests: the APK is built
  without it. Its Skins page is off, games start with none of the player's files, and an issue says so. Online play
  doesn't need it.
- **A build fails:** the watcher (`android-desktop-watch.yml`) runs its failed jobs once more. A second failure opens
  an issue.
- **The same inputs again** (desktop, main, the queue, EmissaryRecomp): not built twice. A push to `main` starts the
  version again within about 10 minutes.
- **A launcher test fails:** it is run once more by itself before it counts.

Phones with an `android-v0.7.x` release from KittenBrix/EmissaryRecomp: uninstall it, then install a release from
here (its versionCode is lower, so Android refuses it as an update, and that app looks for updates on EmissaryRecomp).

## Setting up the repository

Settings > Secrets and variables > Actions (and on a fork, open the Actions tab once and enable workflows):

| Name | Kind | What |
|---|---|---|
| `EMISSARY_GAME_REPO` | variable | the private repository with the encrypted game code (`KittenBrix/emissary-game-code`); without it every job is skipped |
| `EMISSARY_GAME_KEY` | secret | its passphrase |
| `EMISSARY_GAME_DEPLOY_KEY` | secret | a read-only SSH deploy key of that repository (private part) |
| `EMISSARY_KEYSTORE_BASE64` | secret | the release keystore (`emissary-release.jks`), base64 |
| `EMISSARY_KEYSTORE_PASSWORD`, `EMISSARY_KEY_ALIAS`, `EMISSARY_KEY_PASSWORD` | secrets | its password, the key's alias and password |
| `RANK_BADGES_TOKEN` | secret | optional: without it the rank badges are blank |

The keystore is the one the EmissaryRecomp releases were signed with: keep using it, or later updates won't install.
On this fork, upstream's own workflows (`client`, `server`, `website`, `client-mac-publish`, `mac-ping`) are disabled
(`gh workflow disable`): they need upstream's runners and secrets.
