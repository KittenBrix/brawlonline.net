# The phone layout, outside upstream's files

Upstream (the desktop launcher) redesigns its pages often, and every Android line inside one of its files can
conflict with the next desktop release: on 2026-12-19 the robot stopped on `play_page.tsx`, `leaderboard_page.tsx`
and `game_settings.tsx`. This folder holds the phone's part of those pages instead, and the Android bundle
(`npm run build:android`, `.erb/configs/webpack.config.android.ts`) puts it in. The desktop build never sees it.

## How it attaches

1. **Stable class names.** In the Android bundle only, a CSS module's class is named `<file>__<class>`
   (`play_page.module.css`'s `.head` is `.play_page__head`), not a hash. When two modules share a file name, the
   folder is added too (`<folder>_<file>__<class>`).
2. **`phone.css`**, the last entry of the bundle: rules on those names. A rule here beats the page's own rule with the
   same selector, just as it did when it was written at the end of the page's `.module.css`. Rules for "a phone
   held upright" use `usePhoneLayout`'s width, `(max-width: 759px)`. This file is only in the Android bundle, so that
   is the same condition.
3. **Page wrappers** (`play_page.tsx`, `leaderboard_page.tsx`). `PHONE_PAGES` in the webpack config makes every
   import of the upstream page resolve to the wrapper instead. The wrapper's own import of the page is the only one
   left alone. A wrapper renders upstream's page as it is and adds to it.
   `skins_page.tsx` and `skins_parts.tsx` do the same for the Skins page and for parts of it: a part the app can't have
   (previews, generated art, a costume's place, the other tabs) or has another of (Android's file picker). Its backend
   is `src-tauri/android`: the desktop's own crates as a library in the APK, for offline games alone.
4. **`PageSlot`** (`page_slot.tsx`): renders an Android-only part as the last child of the page's element with a
   given stable class (the controller menu in `play_page__head`).
5. **Fork files next to upstream's** where a part has to live inside an upstream component: upstream's file gets
   a one-line call and the code is in a new file, which can't conflict (`pages/leaderboard/leaderboard_compact.*`,
   `pages/settings/game_settings/fork_game_settings.*`).

## The check

A class that upstream renames causes no build or type error. The phone rule just stops applying, or a PageSlot
shows nothing. `node src/android/phone/check_phone_layout.mjs` (run in `launcher/`) lists each class named here
that no module has any more. The robot's launcher check (`.github/auto-update/check-launcher.sh`) runs it and puts
the result in its report. The 3-hourly preflight (`android-preflight.yml`) counts a missing class as a problem
before the desktop release is out.

## Adding a page

- CSS only: move the page module's phone rules to `phone.css` under a `/* ---- <Page> (<file>) ---- */` heading,
  prefixing each class with the module's stable name. Put the module back to upstream's version
  (`git checkout <upstream commit> -- <file>`), then run the check.
- A part added inside the page: a wrapper here plus a `PHONE_PAGES` entry, and a `PageSlot` for where it goes.
- Check that nothing moved: build the Android bundle before and after, screenshot the page at 412x915 and
  915x412, and compare the pixels. The moves so far (Play, Leaderboard, Settings > Game, Other Games, the Play
  buttons, Public rooms) all came out pixel-identical, except the public rooms list: it needs a login to show and
  was not compared.

## Still inside upstream's files

The phone parts that are behaviour, not layout, and their CSS: the players rail and sidebar (`app/shell/`), the
Settings tabs (`settings_page.*`), the games rail and mods view (`pages/home/mods/`), the chat dock (`social`), and
`replay_file`. Each needs a wrapper or slot like the ones above. `.github/scripts/android-layer-report.sh` counts
what is left.
