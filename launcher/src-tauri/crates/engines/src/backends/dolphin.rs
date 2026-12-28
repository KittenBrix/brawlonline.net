use super::DataBackend;
use crate::{Arch, Build, Os, SystemCheck, Version};

const BUILDS: &[Build] = &[
    // Android only if the fork packages it (design question 3).
    Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((8, 0)) },
    Build { os: Os::Linux, arch: Arch::X86_64, min_os: None },
    Build { os: Os::Linux, arch: Arch::Arm64, min_os: None },
    Build { os: Os::Windows, arch: Arch::X86_64, min_os: None },
    Build { os: Os::Windows, arch: Arch::Arm64, min_os: None },
    Build { os: Os::MacOs, arch: Arch::X86_64, min_os: None },
    Build { os: Os::MacOs, arch: Arch::Arm64, min_os: None },
];

/// Upstream's Dolphin: wherever there is a build, as long as JIT is allowed, so never on iOS.
pub fn dolphin() -> DataBackend {
    dolphin_variant("dolphin", "Dolphin", BUILDS)
}

/// Another Dolphin build (a variant with its own id and the systems it was built for), checked the
/// same way: JIT is needed, x86-64-v3 is not.
pub fn dolphin_variant(id: &'static str, name: &'static str, builds: &'static [Build]) -> DataBackend {
    DataBackend { id, name, min_version: Version::new(0, 0, 0), check: SystemCheck { builds, x86_64_v3: false, jit: true, interprets_on: &[] } }
}
