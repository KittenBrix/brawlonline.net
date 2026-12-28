use super::DataBackend;
use crate::{Arch, Build, Os, SystemCheck, Version};

/// Emissary-Dragoon: a JIT for x86-64 Linux and Windows. Its AArch64 backend isn't started; the build for
/// Android phones interprets instead, slower, and needs no JIT. It has no build for other arm64 systems.
pub fn dragoon() -> DataBackend {
    const BUILDS: &[Build] = &[
        Build { os: Os::Linux, arch: Arch::X86_64, min_os: None },
        Build { os: Os::Windows, arch: Arch::X86_64, min_os: None },
        // API 30, which its pack is built for (tools/android/build-dragoon-engine.sh).
        Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((11, 0)) },
    ];
    DataBackend {
        id: "dragoon",
        name: "Dragoon",
        min_version: Version::new(0, 0, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: true, jit: true, interprets_on: &[Os::Android] },
    }
}
