use super::DataBackend;
use crate::{Arch, Build, Os, SystemCheck, Version};

/// Emissary-Dragoon: a JIT for x86-64 Linux and Windows only. Its AArch64 backend isn't started, so
/// it is unusable on every arm64 device, which is what every device the fork ships for is.
pub fn dragoon() -> DataBackend {
    const BUILDS: &[Build] = &[
        Build { os: Os::Linux, arch: Arch::X86_64, min_os: None },
        Build { os: Os::Windows, arch: Arch::X86_64, min_os: None },
    ];
    DataBackend {
        id: "dragoon",
        name: "Dragoon",
        min_version: Version::new(0, 0, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: true, jit: true },
    }
}
