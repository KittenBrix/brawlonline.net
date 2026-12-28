# The phone layout, outside upstream's files

Upstream (the desktop launcher) redesigns its pages often, and every Android line inside one of its files can
conflict with the next desktop release: on 2026-12-19 the robot stopped on `play_page.tsx`, `leaderboard_page.tsx`
and `game_settings.tsx`. This folder holds the phone's part of those pages instead, and the phone apps' bundles put
it in (`.erb/configs/phone_layout.ts`). The desktop build never sees it.

`shared/` is for both phone apps. The files beside this one are the Android app's alone, and `tauri/` is what the Tauri
Android app has beyond `shared/` (iOS has the same bundle, and keeps upstream's pages there).

| App | Its page's config | Built by |
| --- | --- | --- |
| Android | `.erb/configs/webpack.config.android.ts` | `npm run build:android` |
| iOS and Tauri Android | `.erb/configs/webpack.config.renderer.ios.ts` (one page for both) | `src-tauri/app/gen/apple/scripts/build-page.sh` |

The Tauri apps say they are `isAndroid` too, plus `isTauriMobile` (iOS also `isIos`), so `usePhoneLayout` and the checks
below hold in all three. Where the old Android app differs from the Tauri apps, test `isTauriMobile`; `isIos` is only for
what iOS itself does differently.

## How it attaches

1. **Stable class names.** In the phone bundles only, a CSS module's class is named `<file>__<class>`
   (`play_page.module.css`'s `.head` is `.play_page__head`), not a hash. When two modules share a file name, the
   folder is added too (`<folder>_<file>__<class>`).
2. **`shared/shared.css` and `phone.css`** (Android), the last entries of the bundle: rules on those names. A rule
   here beats the page's own rule with the same selector, just as it did when it was written at the end of the page's
   `.module.css`. Rules for "a phone held upright" use `usePhoneLayout`'s width, `(max-width: 759px)`. These files are
   only in the phone bundles, so that is the same condition. The phone layout's own classes are `phone-*`.
3. **Wrappers.** `SHARED_SWAPS`, `ANDROID_SWAPS` and `TAURI_SWAPS` in `phone_layout.ts` make every import of an upstream module
   resolve to our file instead. The wrapper's own import of the module is the only one left alone, so it can render
   upstream's as it is and add to it, or export another part in its place (`export *`, then its own on top):
   - `shared/sidebar.tsx`, `shared/players_rail.tsx`: the phone's columns, from upstream's parts;
   - `shared/settings_page.tsx`: the tabs, upright; `shared/settings_parts.tsx`: rows a phone hasn't, or has more of;
   - `shared/dolphin_words.ts`: the words for a failed set-up in the Tauri apps without a Dolphin (`shared/no_dolphin.ts`);
   - `shared/mods_view.tsx`, `shared/games_rail.tsx`: Add game, and the games list over the page. `shared/mods_popup.tsx`
     shows that list on the other pages: the Games page itself, unseen, whose `GamesRail` goes in the popup;
   - `shared/controller_layout.ts`: only for `app.tsx` (a swap's `within`);
   - `play_page.tsx`, `leaderboard_page.tsx`, `skins_page.tsx`, `skins_parts.tsx` (Android). The Skins page's backend
     is `src-tauri/android`: the desktop's own crates as a library in the APK;
   - `tauri/play_page.tsx` (Tauri Android with a Dolphin): the controller menu;
   - `tauri/leaderboard_page.tsx`, `tauri/skins_page.tsx`, `tauri/skins_parts.tsx` (Tauri Android): the compact rows, and
     the Skins page. `tauri/pick_for_input.ts` answers the page's file inputs with the app's own file dialog: a file
     that the web view picks has no path;
   - `tauri/use_emissary.ts` (Tauri Android): Emissary's popup and its Add-ons card download from the app's own client
     store. Upstream's downloader is off there, so its Download button ended in "Could not reach GitHub".
4. **`PageSlot`** (`page_slot.tsx`): renders an Android-only part as the last child of the page's element with a
   given stable class (the controller menu in `play_page__head`).
5. **Fork files next to upstream's** where a part has to live inside an upstream component: upstream's file gets
   a one-line call and the code is in a new file, which can't conflict (`pages/leaderboard/leaderboard_compact.*`,
   `pages/settings/game_settings/fork_game_settings.*`).

## The check

A class that upstream renames causes no build or type error. The phone rule just stops applying, or a PageSlot
shows nothing. `node src/android/phone/check_phone_layout.mjs` (run in `launcher/`) lists each class named here
that no module has any more.

It also lists **copied parts that upstream has changed**. The phone's sidebar, players rail and Settings tabs are
versions of upstream's own components, so a change upstream makes there merges without a conflict and doesn't reach the
phone. Each such file says what it was made from (`// copy-of: <file> <name> <hash>`). Bring over what the phone needs,
then `--stamp` writes the new hashes.

The robot's launcher check (`.github/auto-update/check-launcher.sh`) runs it and puts the result in its report; the
release goes on. The 3-hourly preflight (`android-preflight.yml`) counts both as a problem before the desktop release
is out.

A desktop release that breaks a wrapper's types doesn't stop the robot either: `repair-launcher.sh` takes the wrapper
out, so the desktop's own part shows there, and leaves it as `.github/android-left-out/<version>/phone-layout.patch`.
That release waits for a person as a prerelease.

## Adding a page

- CSS only: move the page module's phone rules to `shared/shared.css` (or `phone.css`, Android alone) under a
  `/* ---- <Page> (<file>) ---- */` heading, prefixing each class with the module's stable name. Put the module back to
  upstream's version (`git checkout <upstream commit> -- <file>`), then run the check.
- A part added inside the page: a wrapper here plus an entry in `phone_layout.ts`, and a `PageSlot` for where it goes.
- Check that nothing moved: build both bundles before and after, screenshot the page at 412x915 and 915x412, and
  compare the pixels. The moves so far all came out pixel-identical. The public rooms list with rooms in it was not
  compared (it needs the server).

## Still inside upstream's files

Small hooks: the chat dock (`components/social/chat_dock.tsx`: its class, and the place for the rail's buttons),
`replay_file`, `highlight_list.tsx`, `leaderboard_page.tsx` and `styles.scss`. The rest is behaviour, not layout.
`.github/scripts/android-layer-report.sh` counts what is left.
