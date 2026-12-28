use super::DataBackend;
use crate::{Arch, Build, Os, SystemCheck, Version};

/// EmissaryRecomp: the recompiled game, native code, so no JIT. x86-64 builds need x86-64-v3.
pub fn emissary() -> DataBackend {
    const BUILDS: &[Build] = &[
        // The launcher's iOS deployment target (gen/apple/project.yml).
        Build { os: Os::Ios, arch: Arch::Arm64, min_os: Some((15, 0)) },
        Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((8, 0)) },
        // Emulators; real ones hide AVX, so this reports a CPU reason there.
        Build { os: Os::Android, arch: Arch::X86_64, min_os: Some((8, 0)) },
        Build { os: Os::Linux, arch: Arch::X86_64, min_os: None },
        Build { os: Os::Windows, arch: Arch::X86_64, min_os: None },
        Build { os: Os::MacOs, arch: Arch::X86_64, min_os: None },
        Build { os: Os::MacOs, arch: Arch::Arm64, min_os: None },
    ];
    DataBackend {
        id: "emissary",
        name: "Emissary",
        min_version: Version::new(0, 0, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: true, jit: false, interprets_on: &[] },
    }
}
