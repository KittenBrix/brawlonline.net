# iOS / iPadOS: what needs to be done (launcher, core, servers)

Branch `ios` of KittenBrix/brawlonline.net (off `main`, which is upstream sarahkittyy/brawlonline.net `0d5da3bd` with
the Android platform merged in). Its partner is branch `ios` of KittenBrix/EmissaryRecomp, whose `docs/ios.md` covers
the game, the native app and CI; read that one first. Written 2026-12-09 on the Windows PC; the work resumes on a
MacBook. `launcher/ANDROID.md` is how the Android launcher was done: iOS follows the same shape.

## Already there (from the Android work)

- `core/include/BrawlOnline/Online/User.h`: `APP_PLATFORM` is `"ios"` and `APP_DEVICE` is `"mobile"` when built with
  `TARGET_OS_IPHONE`, so mm's `hello` and tickets already say so.
- `server/crates/common/src/client_device.rs`: `ios` counts as **mobile** (the "Match with mobile players" setting,
  chat's mobile badge) even for a build that doesn't send `device`.
- The launcher's Android build (`src/android/`, `.erb/configs/webpack.config.android.ts`): a web bundle of the React
  UI with an Electron shim that forwards to a native bridge. iOS reuses nearly all of it.

## 1. Core (built into the EmissaryRecomp iOS app)

- [ ] `core/standalone/CMakeLists.txt`: an iOS branch next to the `elseif(ANDROID)` ones (lines ~134, ~209): no JNI,
      static libraries, Apple frameworks (Security, Network/CFNetwork as the core needs).
- [ ] `core/compat`: Android has `compat/include/jni/AndroidCommon`; check every `__ANDROID__` block in `core/` and
      give iOS the right path (paths come from the app, no JNI, no `fork`).
- [ ] The chat identity key and `user.json` in the app's sandbox (Application Support, not Documents, so the Files app
      doesn't show the play key).
- [ ] The Android core patch in EmissaryRecomp (`tools/android/brawl-online-core-android.patch`) is the core diff of
      this fork's `main` vs the pin; iOS changes made here land in the same diff, so one patch serves both (rename it
      to `brawl-online-core-mobile.patch` then).

## 2. Servers (mm): an iOS version feed

- [ ] `server/crates/mm/src/versions.rs`: add `("ios", "latest-emissary-ios.yml")` to the feeds and
      `("ios", "-iOS.ipa")` to the asset suffixes (next to `android`), with tests like
      `android_is_held_to_the_recomp_release_with_an_apk`. Without it, live mm treats `ios` like an unknown desktop
      build.
- [ ] This is a production server change: it only matters once it is deployed upstream. Until then test on the
      user's local desktop setup; ask before anything that touches production.

## 3. Launcher on iOS (WKWebView)

- [ ] Bundle: the Android webpack config works for iOS as is, or a copy `webpack.config.ios.ts` if the outputs must
      differ. Rename the shared pieces later (`src/android/` → `src/mobile/`) only if it keeps the diff small.
- [ ] Shim: `electron_shim.ts` calls `AndroidLauncherBridge`. On iOS the bridge is
      `window.webkit.messageHandlers.launcher.postMessage(...)` (a `WKScriptMessageHandlerWithReply` returns a
      promise). Detect which one exists; keep `window.__androidBridge.resolve/reject/emit` working, or rename it to a
      neutral `window.__appBridge` with the old name as an alias.
- [ ] `bootstrap.isAndroid` gates the Android-only settings (Game SD Cards): add `isIOS` / `isMobile` and use
      `isMobile` where both apply. "Open Card Folder" on iOS opens the Files app at the app's folder
      (`shareddocuments://` URL) via the native side.
- [ ] `src/android/default_settings.ts` for iOS (same values; `modCardStorage: "inPlace"`).
- [ ] Not on iOS: everything ANDROID.md lists as not on a phone, plus **all Dolphin features** (no JIT on iOS): Other
      Games / mods rooms that need Dolphin, Project Punch, Brawlback, the highlights video renderer. Hide them when
      `isIOS`.
- [ ] Safe areas (notch, home indicator) and the iPhone's small height: `src/android/viewport.ts` scales to 720 CSS
      px tall; check it on an iPhone SE-sized Simulator and an iPad.

## 4. Multi-game (shared with Android, not started yet)

The Android work in progress applies to iOS too, minus Dolphin:
- [ ] Port the Games manager (`dolphin/games/games.ts`) to the page (today its `brawlback/inflate64.ts` import needs a
      `stream` shim), so Settings > Mod Versions lists, downloads and removes games on mobile.
- [ ] Card preparation that honours `modCardStorage` ("inPlace": plugin on the downloaded card, removed before an
      update/repair; "copy": a `pponline-sd-<id>` copy, counted and deleted with the game).
- [ ] Per-game launch of EmissaryRecomp (sd.raw, codes, boot file through the launch environment).

## 5. Testing

- [ ] iOS Simulator with the EmissaryRecomp `ios` app: launcher loads, unhandled endpoints are logged, sign in.
- [ ] Safari's Web Inspector drives the page (Develop menu > Simulator), the iOS twin of Android's DevTools-protocol
      `launcher_eval.mjs`.
- [ ] Online vs the desktop launcher on the same Mac, in production (no staging), with accounts the user signs in
      with themselves.

## Order

1. Core builds for iOS (standalone CMake) and links into the EmissaryRecomp iOS app.
2. mm feed entry for `ios` (local server first).
3. Launcher bundle in the iOS app's WKWebView with the bridge; settings, sign-in, Play.
4. Hide Dolphin-only features; safe areas; iPad and iPhone layouts.
5. Multi-game support, shared with Android.
