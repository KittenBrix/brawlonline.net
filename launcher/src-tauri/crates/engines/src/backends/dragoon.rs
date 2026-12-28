use super::DataBackend;
use crate::{Arch, Build, EngineManifest, GameBackend, Os, SystemCheck, SystemInfo, Usable, Version};

/// Emissary-Dragoon: a JIT for x86-64 Linux and Windows. Its AArch64 backend isn't started; the builds for
/// Android phones and for iOS interpret instead, slower, and need no JIT. It has no build for other arm64 systems.
#[derive(Debug, Clone)]
pub struct Dragoon {
    data: DataBackend,
    in_ios_app: bool,
}

/// Why it can't be used on iOS until it is in the app.
const NOT_IN_IOS_APP: &str = "Dragoon isn't in this version of the app: it hasn't passed its test on an iPhone or iPad yet.";

/// `in_ios_app`: this is the iOS app and Dragoon is linked into it. A released app has it only when ios.lock's `dragoon`
/// names the pinned commit as `tested` on a device (tools/ios/dragoon_lock.py), so nothing here changes on that day.
pub fn dragoon(in_ios_app: bool) -> Dragoon {
    const BUILDS: &[Build] = &[
        Build { os: Os::Linux, arch: Arch::X86_64, min_os: None },
        Build { os: Os::Windows, arch: Arch::X86_64, min_os: None },
        // API 30, which its pack is built for (tools/android/build-dragoon-engine.sh).
        Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((11, 0)) },
        Build { os: Os::Ios, arch: Arch::Arm64, min_os: Some((15, 0)) },
    ];
    let data = DataBackend {
        id: "dragoon",
        name: "Dragoon",
        min_version: Version::new(0, 0, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: true, jit: true, interprets_on: &[Os::Android, Os::Ios] },
    };
    Dragoon { data, in_ios_app }
}

impl GameBackend for Dragoon {
    fn id(&self) -> &'static str {
        self.data.id()
    }
    fn name(&self) -> &'static str {
        self.data.name()
    }
    fn min_version(&self) -> Version {
        self.data.min_version()
    }
    fn check(&self, system: &SystemInfo) -> Usable {
        if system.os == Os::Ios && !self.in_ios_app {
            return Usable::No(NOT_IN_IOS_APP.into());
        }
        self.data.check(system)
    }
    fn check_version(&self, manifest: &EngineManifest, system: &SystemInfo) -> Usable {
        self.data.check_version(manifest, system)
    }
}
