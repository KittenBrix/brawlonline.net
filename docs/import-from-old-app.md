# Importing data from the old Android app (net.brawlonline.emissary) into the Tauri app (net.brawlonline.tauri)

Research only (owner decision 9 in `mobile-backends-plan.md`; plan item F4 / question 10). Nothing was run: no adb, no device.
"Verified" means read in the code; "UNVERIFIED" means inferred or needing the S24.

The old app's Android shell (Java) is **not in this repository**. It is in the EmissaryRecomp fork,
`wiicompiled/android/app/src/main/java/net/brawlonline/emissary/` (read at `/Users/brix/Desktop/code/emissaryrecomp`, the checkout of
the commit this repo pins only approximately: `android.lock` pins `a7b0975b…`; I read the working tree). The launcher side of the old
app (the Electron shim, `launcher/src/android/**`) is here.

## 0. Findings that change the question

1. **The old app has no Keystore.** `launcher/src/android/electron_shim.ts` defines `safeStorage` as
   `isEncryptionAvailable: () => false, encryptString: s => s`. So `sessions.json` in the old app holds **`plain:<token>`**
   entries (`src/accounts/session_store.ts`), not Keystore-sealed ones. The new app's `SessionStore` reads `plain:` entries
   (`crates/accounts/src/session_store.rs` l.119) and seals new ones with its own Keystore (`key_storage.rs`, `"v10"`). So the
   sign-in **can** be carried over, in that direction only (old plain → new sealed). The owner's assumption ("cannot move") is
   true for new→old and for the new app's own tokens, not for old→new.
2. **The old app already publishes a SAF root.** `AppFilesProvider` is a `DocumentsProvider`
   (authority `net.brawlonline.emissary.files`, `exported=true`, `android:permission=MANAGE_DOCUMENTS`, intent filter
   `android.content.action.DOCUMENTS_PROVIDER`, `FLAG_LOCAL_ONLY`) whose root is `GameActivity.dataDir()`. It was added in
   commit `4b94068` (2026-12-09, release `android-v0.7.14`; it is **not** in `android-v0.7.13-1`). Whether the owner's "0.2.43"
   build has it is **UNVERIFIED** (0.2.43 is the launcher `appVersion`; the first Android release from the main repo was
   `android-v0.2.36`-ish, so 0.2.43 very likely does; check in the Files app: a "BrawlOnline" root should appear). The old
   app updates itself (`AppUpdate`), so it can be brought current first anyway.
3. **But that root does not cover everything.** `dataDir()` = `getExternalFilesDir(null)` (i.e.
   `/sdcard/Android/data/net.brawlonline.emissary/files`), or the internal `files/data` if that folder exists (a `device.ps1`-set-up
   phone; verified in `GameActivity.dataDir`). The launcher's own files (`launcher-settings.json`, `launcher/…`) are always in the
   **internal** `getFilesDir()`, outside the provider's root. So settings, sessions and the skins library are not visible
   through the provider today.
4. **The new app already has the receiving half.** `FilePicker.kt` `pick(folders=true)` uses `ACTION_OPEN_DOCUMENT_TREE`, and
   `bringIn(…, folder=true)` copies a whole tree (with free-space check, `.partial` then rename, progress, cancel) into
   `files/Imported/<name>`. Picking the old app's "BrawlOnline" root with it works in principle (a third-party provider's root
   is not one of the roots Android 11+ refuses for trees: that restriction is for `ExternalStorageProvider`; UNVERIFIED on the S24).
   But `bringIn` copies *everything* (the extracted disc is ~7–8 GB, the card 2 GB), so a selective copier is needed.
5. **The old app has almost no export.** The only things it writes for the user: `downloadLogs` (a zip in
   `getExternalFilesDir/logs`, which is inside the provider root), highlight videos (rendered into `Movies/Brawl Online`, shared
   storage), and the disc import. Its `showOpenDialog` is limited to "Brawl disc image" (`LauncherGame.java`, "Not available on
   Android yet"). No replay/skin/settings export, no share sheet. `android:allowBackup="false"` in its manifest.

## 1. What the user would want, and where it lives in the old app

`D` = `GameActivity.dataDir()` (external files folder, or internal `files/data`). `F` = `getFilesDir()` (internal, private).
`L` = `F/launcher` (the page's `app.getPath("userData")`, `electron_shim.ts`).

| Data | Old path | Format | Reachable through today's provider (root `D`)? | Worth importing? |
| --- | --- | --- | --- | --- |
| Launcher settings | `F/launcher-settings.json` (`LauncherSettings.java`) | `{rootKeys…, "settings":{…}}`, only changed keys, the same shape as the desktop's `Settings` file (the new app: `<userData>/Settings`, `settings_file.rs` `FILE_NAME`) | **No** (internal `F`) | Yes, **filtered**: drop `isoPath` (default is the old disc path), anything holding an old app path (`rootSlpPath`, `extraSlpPaths`, SD/Brawl paths, per the owner's decision 9), `lastRunVersion`, `previousVersion`, `pendingUpdateVersion`, `changelog*`, `rendererStorageMoved`, `mods*Hash`. Keep UI/behaviour keys (interface zoom, notifications, sounds, language…). |
| Sign-in / accounts | `L/sessions.json` (`{"version":1,"sessions":{uid:"plain:<token>"}}`) plus the `accounts` root key in settings | JSON, **plaintext tokens** (finding 1) | **No** | Yes: the main convenience. See §5. |
| Play key / account for the game | `D/User/Online/user.json` (uid, playKey, connectCode, displayName) | JSON | Yes | No: the new app writes it itself after sign-in (`storePlayKeyFile`). Do not copy a key file between apps. |
| Replays | `D/User/Replays/*.brep` (`LauncherBridge` paths: `replays`) | `.brep` files | **Yes** | Yes. Small (UNVERIFIED sizes: MBs each; a heavy user: 100s of MB). Copy into the new app's own replay folder (`<netplay User>/Replays`, `ppo-replays` `own_replay_folder.rs`). |
| Highlights | `L/highlights.json` (the page's TS detector, `src/android/highlights.ts`, replaces SQLite) | JSON, old-app specific | No | No: regenerated by the detector. Rendered videos are in `Movies/Brawl Online`, already shared. |
| Skins, stages, music, texture packs (the "SD card contents" a user adds) | `L/skins/…` (`crates/skins`, `src-tauri/android/src/lib.rs`: "library's folder is `<userData>/skins`"); stages/music likewise under `L` (exact names UNVERIFIED); texture packs in the game's `User/Load/Textures` (`D/User/Load/Textures`) | The same `ppo-skins`/`ppo-stages`/`ppo-music` library layout the new app's crates read (same crates) | Skins/stages/music: **No** (`L`). Texture packs: **Yes** | Yes, these are the user's own imported files and the user may not still have the originals. Library format compatibility between the two apps' crate versions is UNVERIFIED (the new app is on 0.2.77 crates; the old app's library is whatever it was when written; the crates migrate their own library normally). |
| The Project+ card | `D/sd.raw` (2,097,152,000 bytes, `ProjectPlusDownload.CARD_BYTES`), `D/sd.raw.online` marker | FAT32 image | Yes | **No**: re-download (1.83 GB, from P+'s release with ranges, same as a first Play). Copying 2 GB through SAF gains nothing over that, and the new engine layer builds its own card (`launch.rs`: `UserData/sd.raw` a link to the build's card). Only worth copying for a user with no network. |
| Netplay save / codes | `D/NetplaySave`, `D/Codes` | save template and codesets | Yes | No: rebuilt from the card/release. |
| Disc | `D/game/` (the **extracted** disc, `DiscImport`; `Config.toml` `dvd_root`), `D/Config.toml` | a directory tree, ~7–8 GB (UNVERIFIED; Brawl's dual-layer disc is ≤ 7.9 GB) | Yes | Optional: copy vs re-pick. See §5. The user probably still has the ISO; if not, copying is the only way (the old app keeps no ISO). |
| Controller / input config | `D/User/Config/GCPadNew.ini`, `Dolphin.ini [Online]`, recomp `D/Config.toml` | ini/toml | Yes | Do not import (low value; the new app's input layer is different: `menu_input.rs`, engine-specific; UNVERIFIED mapping). |
| Touch layout | none: `TouchControls.java` lays the controls out from the screen size each time (`layoutPortrait/Landscape`); no persistence, no custom layouts found (verified by grep: no prefs, file or toml for it) | n/a | n/a | Nothing to import. |
| Netplay data | `Online` prefs (`SharedPreferences "online"`: `enabled`), `L/games-table.json` (cache), `L/plugin`, `D/User/Logs` | prefs/json | No/Yes | No (a cache, a switch, logs). Social chat history/shared files (`L`, `social/` modules) are cached copies of server data (UNVERIFIED which parts are server-held): skip. |
| Mods builds / Other Games | `L` + settings `modBuilds`, `modsController`, `modRoomGames` | json | No | No (the Tauri Android app has no Dolphin backend in this release, owner decision 3). |

## 2. What the old app can export today

- **Through the picker/Files app: yes, for `D` only**, via the provider (any app that uses `ACTION_OPEN_DOCUMENT(_TREE)`,
  including the new app's `FilePicker`, sees the "BrawlOnline" root and can read, and delete, files). Replays, disc, card,
  `User/`.
- **To shared storage / share sheet: no.** No `ACTION_SEND`, `CREATE_DOCUMENT`, `MediaStore` (other than Dolphin's rendered
  highlight videos in `Movies/Brawl Online`) or Downloads writes in the shell (grep of `*.java`). The launcher's "save to"
  endpoints (`showSaveDialog`) are not implemented there; only `downloadLogs`, whose zip goes to `D/logs` (provider-visible).
- **Not reachable at all today:** `launcher-settings.json`, `L/sessions.json`, `L/skins|stages|music`.

## 3. Options

**(a) Export in the old app, import in the new through the file picker.** The old app gains "Back up" (a zip of settings,
sessions, replays, skins into `D`, which the provider shows, or via `CREATE_DOCUMENT`) and the new app a file picker import.
Pros: one file, easy to verify; works even if the old app is later uninstalled (a safe copy). Cons: a UI, endpoint and zipper
in the old app (Java ~200 lines + a Settings row in `launcher/src/android` or a fork file), a double-size temporary copy (a
skins library can be 100s of MB), and an old-app release the user must install first. The owner wants the old app kept alive but
not heavily changed.

**(b) Auto Backup / `adb backup`.** `allowBackup="false"` in the old manifest; Android 12+ also restricts `adb backup` to
debuggable apps. Cannot work without an old-app release, and is not user-friendly anyway. **Rejected.**

**(c) `sharedUserId` or a signature-protected ContentProvider.** `sharedUserId`: both APKs are signed with the same key, but adding
`android:sharedUserId` to an already installed app is refused on update (the old app would need uninstalling: user data lost):
**rejected**. A custom `ContentProvider` with a `signature` permission: feasible (same signing key by owner decision 2; the old
app adds `<permission …signature>` and a provider; the new app adds `<uses-permission>`, and `<queries><package
android:name="net.brawlonline.emissary"/></queries>` for Android 11 package visibility). No sandbox break, no user step. But it is
bespoke code in both apps (~150 lines), the install-order behaviour of a signature permission defined by the *other* app is
UNVERIFIED, nothing is visible to the user (no consent), and the old app needs a release anyway. It also reads the plaintext
tokens silently, which a user-visible pick avoids. Not better than (d), and costlier.

**(d) The user picks the old app's data through the Storage Access Framework (the old app's existing DocumentsProvider).** The
new app opens `ACTION_OPEN_DOCUMENT_TREE`, the user chooses the "BrawlOnline" root (it lists provider roots by title), the new app
walks the tree and copies **selected** paths only (replays, texture packs, optionally the disc), into its own folders. The user's
tap is the consent, the same mechanism the app already uses for the disc and zip imports, and it needs **no change to the old
app for `D`'s contents**. Gap: `F/launcher-settings.json` and `F/launcher/**` are not in the root.

**(d+) (d) plus one small additive change in the old app: a second provider root.** `AppFilesProvider` gains a second root
("Brawl Online launcher data", id `launcher`, `FLAG_LOCAL_ONLY`) that maps to `getFilesDir()` but lists only
`launcher-settings.json` and `launcher/`. ~40 lines in one file, no UI, no behaviour change for the old app (the provider is only
ever called by the system picker; it requires `MANAGE_DOCUMENTS`). `queryRoots` returns two rows and `file()`/`documentId()` take
the base from the id prefix. This makes settings, sessions and skins reachable the same way.

### Recommendation: **(d+)**; if the owner will not touch the old app, **(d)** with a reduced scope

Why: it needs the least in both apps (the receiver reuses the picker, the old app gains ~40 lines in one file that the update
path never exercises), keeps the user in control and the old app untouched in behaviour, and does not need a re-install or the old
app's cooperation at run time (only that it is installed). Without the old-app change, (d) still imports replays, texture packs,
the disc and the card; the user signs in again, re-sets their settings and re-adds skins. Both come out of one importer; the
`launcher` root is simply optional ("not offered by this version of the old app: update it").

## 4. Task plan

Sizes: S ≤ ½ day, M ≈ 1 day, L ≈ 2+ days. Models are suggestions. Seam: the new app's `launcher/src-tauri` is at its budget, so
everything below is **fork-only files**, mostly under `app/src/mobile/android/` and the Kotlin in `gen/android/…/tauri/`,
which upstream does not have.

- **T0. Old app: second provider root (opus/sonnet, S, optional; needs the owner's OK: the plan forbids touching the old app).**
  Repo: KittenBrix/EmissaryRecomp, `wiicompiled/android/app/src/main/java/net/brawlonline/emissary/AppFilesProvider.java` (+ one
  string). Then a bump of `android.lock` in this repo's fork and a release (the old app updates itself; the owner's phone gets it
  through `AppUpdate`). Upstream seam: none for the new app. Test on S24: the Files app shows two roots; open `launcher/`.
- **T1. Detect and ask (sonnet, S).** New `app/src/mobile/android/import_old.rs` (pure functions, tested with std only like
  `picked.rs`: which paths are wanted, name sanitising, the settings allow-list, the sessions file's parse) and a one-line
  `mod import_old;` in `mobile/android/mod.rs`. `<queries>` entry for the old package in `gen/android/…/AndroidManifest.xml`
  (the package visibility lets us say "the old app is installed"; the tree pick works without it).
- **T2. Selective tree copier (sonnet, M).** New `OldAppImport.kt` beside `FilePicker.kt` (do not edit it): `ACTION_OPEN_DOCUMENT_TREE`
  hint with `EXTRA_INITIAL_URI` of the old root if possible (UNVERIFIED), a walk with `DocumentsContract` queries (copy
  `entries()`'s idea), copy only wanted paths straight to their destination (never the whole tree into `Imported/`), `.partial` then
  rename, free-space check per item, cancel, `Progress` (reuse). Test: a fake tree in an instrumented test, the S24.
- **T3. Settings import (sonnet, S).** Allow-listed keys from `launcher-settings.json` merged into the new `Settings` file through
  the settings manager (never overwriting a key the new app already has), at first run or on request; `isoPath` and path settings
  dropped by name, plus any string value starting with the old app's `/storage/` or `/data/` prefixes. Files: `import_old.rs` and a
  fork-only endpoint (T7).
- **T4. Sign-in import (opus, M).** Read `sessions.json`; for each uid, `SessionStore::set(uid, token)` (which seals it with the new
  Keystore), then verify with the accounts "me"/refresh call; a 401 removes it and the page shows "sign in again". Never log tokens
  (check `applog.rs`). Delete nothing in the old app. Test: a fake `sessions.json`, then the S24 with the real account.
- **T5. Replays and texture packs (sonnet, S–M).** Copy `User/Replays/*.brep` (skip same name and size, `.partial` then rename) into
  the new replay folder; `User/Load/Textures` into the engine's user folder. Needs the new app's real folders: read them from the
  `ppo-replays`/`engines` code rather than hard-coding; UNVERIFIED which path the first run settles on.
- **T6. Skins/stages/music library (opus, M).** Copy `launcher/skins|stages|music` into the new `<userData>`, then let the crates'
  own library loader migrate/validate (UNVERIFIED version compatibility: test with a real old library on the S24; if the format
  moved, import through the crates' `bring_in` per skin instead).
- **T7. Page and IPC (sonnet, M).** A phone-only row in Settings ("Bring data from the old app…") and a first-run card when the
  old package is detected and the new profile is empty; the checklist of what will be taken, each ticked by default except the disc;
  a progress and a result. Fork-only: a new `app/src/mobile/android/import_ipc.rs` (the commands) and the page parts in the phone
  folder (`src/android/phone/shared/settings_parts.tsx`/a new file, per `phone/README.md` the wrapper way). No upstream file.
- **T8. Disc (sonnet, S).** An option "Copy the disc from the old app (needs N GB)": copy `D/game/` into `files/Imported/game`
  (or the place the engine's disc probe reads), with the free-space check and a plain explanation; default off; the alternative text
  "pick your ISO again" which uses the existing disc picker.
- **T9. Device test and docs (sonnet, M, needs the owner's phone).** S24 Ultra with old 0.2.43 (or the updated one) and the new
  app: run the whole import, then play a replay, sign in state, settings; check space; uninstall the old app only as the owner
  chooses. Docs: a section in `mobile-backends.md`, the app's release notes.

Dependencies: T1→T2→{T3,T4,T5,T6,T8}→T7; T0 independent (only T3/T4/T6 need it).

Human must do: approve T0 (editing the old app/EmissaryRecomp), build and publish the old-app release, install both apps on the S24,
tap through the picker (choose the root, grant), sign in again if T4's verify fails, and decide whether to remove the old app
afterwards. Free space on the S24 is the limit if the disc is copied (both copies exist until the old app is removed).

## 5. Risks and how the import handles them

- **Tokens.** Because the old app stores them in plain text (finding 1), the import is a copy plus re-seal. Risks: (1) the server may
  bind a session token to a device or platform string (UNVERIFIED: the old client sends platform `android`; check the accounts
  server's session model), so a token the server rejects must produce a clean "sign in again", not an error; (2) the token is
  now in two apps: the owner's phone only, but the old app's plaintext file stays; the import cannot delete it (and should not:
  the old app stays alive). Tell the user that signing out in the old app is advisable; (3) both apps signed in at once is fine
  for the same account (UNVERIFIED for matchmaking presence: one device in a room at a time). **Fallback when anything fails:
  sign in again; the rest of the import does not depend on it.**
- **The new app's own tokens never move back** (Keystore-bound): a downgrade path to the old app is not supported by this import.
- **Large files.** The card (2 GB) and the P+ files are better downloaded (1.83 GB, a known path, always matches the current P+).
  The disc (≈ 7–8 GB) is a real copy only if the user has no ISO: through SAF (an IPC pipe per file) the speed is UNVERIFIED
  (expect tens of MB/s, i.e. several minutes) and it needs the space twice; say so before starting, and make it resumable at file
  level (`.partial` per file). The new app already copies a picked disc into `Imported` (the existing behaviour), so re-picking costs
  the same as copying and does not need the old app, which is why it is the default.
- **Providers and permissions.** `MANAGE_DOCUMENTS` means only the system picker can bind the old provider; the new app gets a
  per-tree URI grant (persisting it is unnecessary: copy during the run). A copy longer than the activity's life must run in the
  foreground service the engine host already has, or keep the screen on (UNVERIFIED: copy time vs. process death on the S24).
- **Version skew.** Old app older than `android-v0.7.14` has no provider at all: say "update the old app first" (its `AppUpdate` does
  it). The skins library of an older/newer crate version may not load (T6).
- **Old app kept alive.** Nothing in the plan writes into the old app's folders; the user's "delete" in the picker must never be
  offered (the provider allows `deleteDocument`; the importer never calls it).
- **Seam.** All new Rust/Kotlin is in fork-only files; the only edits to shared files are one `mod` line, one `queries` entry and
  one `register` line (all in fork-owned directories). If any T-task needs a change to an upstream-owned file, stop and say so.
