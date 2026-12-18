# Working on the Android app (agents' notes)

Short and current: when a change makes a line here wrong, fix the line in the same commit. Versions, branches and run
states are not written here: `bash tools/android/status.sh` reads them live.

## Start here

1. `bash tools/android/status.sh`: the desktop's version, what phones have, the queue, the robot's last runs,
   EmissaryRecomp.
2. How it is built: `launcher/ANDROID.md` (the launcher on a phone) and `docs/android-releases.md` (the release
   pipeline).

## Map

| What | Where |
|---|---|
| Launcher, core, game plugin, release workflows | KittenBrix/brawlonline.net (fork of sarahkittyy/brawlonline.net, the desktop) |
| Android app (Java) and the recompiled game | KittenBrix/EmissaryRecomp (fork of kalomaze/EmissaryRecomp), `wiicompiled/android/app/src/main/java/net/brawlonline/emissary/` |
| Phone-only launcher code | `launcher/src/android/`, `launcher/.erb/configs/webpack.config.android.ts`, `launcher/tsconfig.android.json` |
| Which EmissaryRecomp commit and desktop version a build is | `android.lock` |
| Test APKs (own package `.test`, own key) | lanehdh1-lab/brawlonline.netmobile, release `mobile-test-suggestions` |

Branches, in both KittenBrix repos:
- `main` (EmissaryRecomp: `master`) is what phones have.
- `<version>x` (e.g. `0.2.58x`) is the queue: Android changes for the next desktop update. The robot merges it.
- `auto/android-<version>` is the robot's build of a desktop version.
- Any other branch is an idea or unfinished.

## The pipeline (no one needs to act)

`android-desktop-watch.yml` checks the desktop feed every 5 minutes. On a new version (and each hour while that
version has no build) it starts `android-auto-release.yml`. That merges the desktop release, the queue and kalomaze's
EmissaryRecomp. It stops for a person on a conflict or a desktop change to Android-owned files, then type-checks and
tests, then pushes `auto/android-<version>`. `android.yml` builds that: check, launcher, APK, a start test on an
Android 14 emulator, then publish. Then `android-promote.yml` releases it to phones, moves `main` and EmissaryRecomp
`master` to it (a merge when `main` moved on), and starts the next queue.
- Emergency brake: the repository variable `ANDROID_AUTO_RELEASE=off` (builds stop at a prerelease).
- By hand: run `android.yml` with build=1, publish=true from `main`.

## Making a change

- Launcher: commit on the queue branch. Check it as the robot does, from a clean `npm ci` (a leftover `node_modules`
  hides missing packages): `npx tsc -p tsconfig.android.json --noEmit`, then the test step in
  `android-auto-release.yml`.
- Java: commit on an EmissaryRecomp branch, merge it to `master`, and set `android.lock`'s `emissary.commit` on the
  queue.
- Test APK: the fork's `mobile-test-suggestions` branch is the queue plus one commit that builds the `.test` app.
- Before a link is sent: `bash tools/android/check-apk.sh <tag>` (checksum, zip, package, key, installs over).
- Bug reports (zip): `system.txt` (app version, phone), `logcat.txt`, `emissary-recomp/Logs/` (`dolphin.log`,
  `launcher.log`), `launcher-unhandled.txt` (desktop endpoints the phone doesn't answer), `RuntimeLogs/`.

## Traps already hit

- The desktop's backend is Rust since 0.2.50. The phone keeps the old TypeScript backend under `launcher/src`. A file
  the desktop deletes stays here if the Android bundle imports it; the merge shows it as a modify/delete conflict: keep it.
- webpack's TsconfigPathsPlugin resolves before `resolve.alias`: swap modules with `NormalModuleReplacementPlugin`.
- Packages the phone's old backend needs (kysely, threads) aren't in the desktop's list: they're devDependencies here.
- The rank badges aren't in git (their license). The desktop page can't build without `RANK_BADGES_TOKEN`, so the
  robot's tests use `fetch_badges.sh` placeholders.
- In a workflow `if:`, a skipped step's output is null, and `null == '0'` is true: gate on the step having run.
- A push to `main` that touches `launcher/**`, `core/**` or `android.lock` starts an artifact-only `android.yml`, and the
  robot waits while any `android.yml` runs: cancel it before starting a publish. Workflow-only pushes start nothing.
- Matchmaking holds phones to the desktop's newest version, so phones can't play online until the Android build is out.
- In Claude Code sessions, GitHub's GraphQL API is blocked: `gh pr list` and `gh release download` fail, so use
  `gh api` REST calls and plain downloads. Tag pushes and branch deletions are refused too.
- The fork is `origin` in the netmobile clone. A stop hook counts a branch "unpushed" when the fork lacks it, even if it
  is on KittenBrix. Check the KittenBrix branch, then delete the local copy.
