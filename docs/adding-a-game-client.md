# Adding a game client

The Tauri mobile apps play with a game client ("backend"): Emissary now, and any other the launcher's registry has an entry for. This
page is how to add one. The design behind it is [mobile-backends.md](mobile-backends.md).

A new client needs two things:

1. **An entry in the registry**: its id, name and the systems it runs on. That is a change to the launcher, in one new file.
2. **A pack**: a zip with the client's library, its files and a `ppo-engine.json`. Players install it in Settings > Game client.

Nothing else changes: the store, the downloads, the settings page and the start of a game take any id the registry knows.

## 1. The registry entry

Most clients are only data, a `DataBackend`. Add a file beside `launcher/src-tauri/crates/engines/src/backends/dragoon.rs`:

```rust
use super::DataBackend;
use crate::{Arch, Build, Os, SystemCheck, Version};

pub fn example() -> DataBackend {
    const BUILDS: &[Build] = &[Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((11, 0)) }];
    DataBackend {
        id: "example",
        name: "Example",
        min_version: Version::new(1, 0, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: false, jit: false, interprets_on: &[] },
    }
}
```

and name it in `backends/mod.rs`: `mod example;`, `pub use example::example;`, and in the list of `default_registry()`. Then
`cargo test -p ppo-engines -p ppo-engine-seam`: tests that count the clients need the new one too.

| Field | Meaning |
|---|---|
| `id` | Its name in files, settings and packs. Lower-case letters, digits, `-` and `_`. It never changes. |
| `name` | What players see. |
| `min_version` | Older versions are refused, both installed and offered ones. |
| `check.builds` | The systems and processors it has builds for, each with its oldest system version. |
| `check.x86_64_v3` | Its x86-64 builds need AVX2 and the rest of x86-64-v3. |
| `check.jit` | It makes code while it runs. iOS doesn't allow that. |
| `check.interprets_on` | The systems whose build interprets instead, so that `jit` isn't asked there. |

`SystemCheck` turns a "no" into the reason the settings page shows, such as "Dolphin needs JIT, which iOS doesn't allow.".

A client whose needs `SystemCheck` can't say implements the trait itself (`crates/engines/src/backend.rs`):

```rust
pub trait GameBackend: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn min_version(&self) -> Version;
    /// Whether it runs on this system, whatever its version.
    fn check(&self, system: &SystemInfo) -> Usable;
    /// What one version asks beyond that, from its manifest.
    fn check_version(&self, manifest: &EngineManifest, system: &SystemInfo) -> Usable;
}
```

`Usable::No(reason)` is shown to the player as it is, so write it as a sentence. `check_version` is only asked about versions whose manifest
is here. An offered version is checked with `min_version` and `check`.

## 2. How the game is hosted

The manifest's `host` says how the launcher starts the client, and `hostAbi` which version of that contract it was built for. A version whose
host the app doesn't have is refused.

| `host` | Where | What it is |
|---|---|---|
| `abi` 1 | Android, in a process of the game's own | A library with the C interface below. **Use this for a new client.** |
| `android-sdl` 1 | Android, in a process of the game's own | An SDL program (`SDL_main`), as Emissary's. It must be built with the SDL whose Java files the app has. |
| `linked` | iOS | Built into the app. iOS loads no other code, so there is nothing to install. Dragoon can be linked in beside Emissary: [maintaining-the-mobile-apps.md](maintaining-the-mobile-apps.md), "Dragoon on iOS". |

### The C interface

`launcher/src-tauri/engine-abi/ppo_engine.h` is the contract, and says what each function may do and on which thread. The library exports one
function, `ppo_engine_get`, which returns a table:

- `info`: the client's id, version and core.
- `start`: returns once the game is on its way. It gets the screen (`ANativeWindow*`), the data folder and the client's own folder. The
  launcher's settings for this game are in `<data_dir>/launch.env`, a `NAME=value` on each line.
- `stop`, `running`: from any thread.
- `on_exit` (the launcher's, given to `start`): call it exactly once after a start that worked, and never inside `start` or `stop`.
- `set_log`, `probe_disc`, `set_surface`: optional, NULL when the client hasn't got them. Android takes the screen away when the player
  leaves the app, so a client without `set_surface` can't be left and returned to.

`features` in the manifest is what the launcher may ask of the client. Without `core` and `readOnlyCard` it plays no one online, and without
`playback` it shows no replays.

## 3. The pack

A zip with `ppo-engine.json` at its top, or in its only folder:

```json
{
  "v": 1,
  "backend": "example",
  "version": "1.2.0",
  "core": "0.2.77",
  "host": "abi",
  "hostAbi": 1,
  "library": "lib/libexample.so",
  "features": { "core": true, "readOnlyCard": true, "playback": true },
  "sha256": {
    "lib/libexample.so": "…",
    "runtime/data.bin": "…"
  }
}
```

| Field | Meaning |
|---|---|
| `v` | The format of this file: 1. |
| `backend` | The id in the registry. An unknown one is refused: "This version of the launcher doesn't know the game client …". |
| `version` | Semantic versioning. One with a prerelease part (`1.2.0-beta.1`) is a preview, which nobody gets unasked. |
| `core` | The launcher version its game code goes with. An older one than matchmaking's is marked "Offline only". |
| `library` | The library's path in the pack. It must be for the device's processor. |
| `sha256` | **Every** file of the client with its SHA-256. A file that isn't named here is not installed. |

Limits: 2 GB packed and unpacked. `launcher/src-tauri/engine-abi/make_pack.py` writes the manifest and the zip:

```sh
python3 launcher/src-tauri/engine-abi/make_pack.py build/example out --backend example --version 1.2.0 --core 0.2.77 \
  --library lib/libexample.so --feature core --feature readOnlyCard --feature playback
```

(The one other kind of pack that is read is Emissary's `EmissaryRecomp-v<version>-Android-arm64.zip`, whose `manifest.json` the launcher turns
into a `ppo-engine.json`.)

## 4. Publishing it

The app offers what this repository's `android-v<core>` releases carry. Add to such a release:

- the zip as `ppo-engine-<id>-v<version>-android-arm64.zip`. (Keep the name lower case: the older Android app takes any file that ends in
  `-Android-arm64.zip` for Emissary.)
- its line in the release's `SHA256SUMS`. A release without that file offers nothing.

The core shown before the download is the release's, from its tag. Drafts and prereleases are left out, as are versions beyond a client's ten
newest. When several releases have the same version, the last one counts. No workflow here builds packs of other clients.

### Releases of its own

A client can have releases in its own repository instead, as Dragoon has: `app/src/mobile/android/packs.rs` names the repository
(`ClientReleases`), and packs of that client in this repository's releases are then ignored. This is the better way for a client with its own
repository, which can publish with its own token and at its own pace. Of those releases the app offers the ones that

- are neither a draft nor a prerelease, and have the tag `<id>-android-v<version>`, or `<id>-android-v<version>-<n>` (1 to 99) for the same
  version built again;
- have a line `Core: <launcher version>` in their notes. There is no other way to know the core before the download;
- carry `ppo-engine-<id>-v<version>-android-arm64.zip`, of that very client and version, and its line in `SHA256SUMS`.

After the download the pack's checksum and its manifest's `backend` are checked: another client's pack is refused, whatever its name. A list that can't be read
leaves what was known and doesn't stop the other clients' packs.

## 5. What players do

In **Settings > Game client**:

- **Install** downloads an offered version. The app asks first and says how large it is. It can be stopped, and what fails its checksum is
  deleted. If nothing was in use, or it is an update of the version in use, it plays from then on. Otherwise **Use** switches to it.
- **Go back to this**, **Try preview**, **Keep**: an older version, a preview, and staying on a version.
- **Add a client > From a file / From a folder** installs a pack that is on the device, such as one in Downloads. It is checked like a
  download, except that nobody vouches for where it came from: the app says so first. It is marked "Added by you", is never cleaned up, and
  is only replaced by a released one after the player agreed.

## 6. A worked example: the fake engine

`engine-abi/fake_engine.c` is a whole client in one file. It fills the screen with a slowly changing colour. Debug builds of the Android app
have an entry for it (`app/src/mobile/android/fake_engine.rs`, id `fake`), and version 1.0.0 comes with them. To add version 1.1.0:

```sh
cd launcher/src-tauri
clang=$(echo "$ANDROID_HOME"/ndk/*/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android30-clang)
mkdir -p /tmp/fake/lib
"$clang" -std=c11 -O2 -s -shared -fPIC -fvisibility=hidden -pthread -Wl,-z,max-page-size=16384 \
  -DFAKE_ENGINE_VERSION='"1.1.0"' -DFAKE_ENGINE_CORE='"0.2.77"' engine-abi/fake_engine.c -landroid -o /tmp/fake/lib/libfake_engine.so
python3 engine-abi/make_pack.py /tmp/fake /tmp/out --backend fake --version 1.1.0 --core 0.2.77 --library lib/libfake_engine.so \
  --feature core --feature readOnlyCard --feature playback
adb push /tmp/out/ppo-engine-fake-v1.1.0-android-arm64.zip /sdcard/Download/
```

In a debug build of the app:

1. Settings > Game client > Add a client > From a file, and choose the zip in Downloads. It appears as "Fake engine 1.1.0 · Added by you".
2. Tap **Use** on it.
3. Play it without a disc:

   ```sh
   adb shell am start -n net.brawlonline.tauri/.MainActivity --es fakeEngine run    # or exit:7, crash, hang
   adb shell am start -n net.brawlonline.tauri/.MainActivity --es fakeEngine stop
   ```

   `main.log` says "plays fake 1.1.0", and how the game ended.
4. Tap **Use** on the client you play with again.

A client of your own is tested the same way once its entry is in the registry. On a computer, `cargo test -p ppo-engine-abi` loads the fake
engine through the same C interface, and `crates/engine_seam/tests/packs.rs` installs packs of a client called "extra" that exists only as an
entry in the registry.
