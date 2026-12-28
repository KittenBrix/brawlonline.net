# iOS releases

The iOS app follows Android's releases. The iOS app is the same launcher at the same `android.lock` appVersion, and
Android's robot has already merged the desktop release, taken EmissaryRecomp, built it, tested it on the emulator and
released it. So an iOS release has the app code Android shipped, and nothing newer.

## The flow

1. **Android promote** (`android-promote.yml`) releases `android-v<version>`, moves `main` to its commit, then
   starts **iOS auto-release**.
2. **iOS auto-release** (`ios-auto-release.yml`; also runs hourly in case that start was missed):
   - builds the Android release's own commit, as Android shipped it (its `ios.lock`, `tools/ios` and `ios.yml`
     too), so nothing pushed to `main` since ships. A release from before the iOS app was merged is built from
     `main` while `main` is still on its version;
   - builds an Android rebuild (`android-v<version>-<n>`) again: each robot build's `ios.lock` names the Android
     release it follows (`follows`), and its release notes say so;
   - doesn't start the same code again after a failed build: it opens an issue. A passing fault: run it with
     *force*. A fix on `main` comes with the next Android release, or build by hand;
   - takes EmissaryRecomp from `android.lock` when its commit contains `ios.lock`'s. It keeps `ios.lock` when that
     is newer (iOS-only engine fixes that were on `main` when Android released), and stops for a person when the
     two have diverged;
   - pushes `auto/ios-<version>` and runs `ios.yml` on it with Publish + Prerelease. This makes the prerelease
     `ios-v<version>`. SideStore's source leaves prereleases out.
3. **iOS promote** (`ios-promote.yml`) makes it a release, updates the SideStore source (SideStore then offers the
   update), and moves `main` to the build's commit. It merges or opens a PR when `main` moved on.
   - With the repository variable `IOS_AUTO_RELEASE` = `on`, `ios.yml` starts it after a successful robot build.
   - Otherwise (the default) a person downloads the prerelease's `.ipa`, tries it on an iPhone or iPad, then runs
     **Actions > iOS promote > Run workflow**. CI can't test the game: the engine runs only on a device.
4. **iOS release check** (`ios-track.yml`) fails twice an hour while the released iOS app is behind the desktop feed
   (GitHub emails the maintainer). Its summary says whether Android is behind, a prerelease waits for promote, or no
   iOS build exists.

## By hand

- **Rebuild the same version:** Actions > iOS auto-release > Run workflow, with *force* (the next build number,
  `ios-v<version>-<n>`).
- **Any commit:** Actions > iOS > Run workflow on `main` with a build number and Publish (and Prerelease to try it
  first), or push a tag `ios-v<appVersion>[-<n>]`.
- **EmissaryRecomp diverged:** merge the iOS build into KittenBrix/EmissaryRecomp `master`. The next Android release
  takes it (Android's robot merges into that `master`); until then, build by hand from `main` with `ios.lock` set to
  the merge.

## Variables

- `IOS_AUTO_RELEASE`: `on` releases robot builds without a device test.
- `IOS_RUNNER`: a JSON `runs-on` for the build (default `macos-15`).
- Dragoon has no variable: `ios.lock`'s `dragoon.tested` decides whether it is in the app
  ([maintaining-the-mobile-apps.md](maintaining-the-mobile-apps.md), "Dragoon on iOS").
- `ios.yml` needs `android.yml`'s `EMISSARY_GAME_REPO`, `EMISSARY_GAME_KEY` and `EMISSARY_GAME_DEPLOY_KEY`.

Releases never become `/releases/latest`, which stays the desktop's. Players add the source
`https://github.com/KittenBrix/brawlonline.net/releases/download/ios-source/sidestore.json` in SideStore.
