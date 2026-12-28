//! Fixture systems, fake clients and installed versions. No real client is needed or started.

// Each test file uses its own part of these.
#![allow(dead_code)]

pub mod hosts;

use ppo_engines::{parse_version, Arch, Build, EngineManifest, GameBackend, Os, SystemCheck, SystemInfo, SystemProbe, Usable, Version};
use std::collections::BTreeMap;

/// A device a test runs on.
pub struct Fixture(pub SystemInfo);

impl SystemProbe for Fixture {
    fn read(&self) -> SystemInfo {
        self.0.clone()
    }
}

pub fn system(os: Os, os_version: &str, arch: Arch) -> SystemInfo {
    let info = SystemInfo { os, os_version: parse_version(os_version).unwrap(), arch, cpu_missing: Vec::new(), jit: os != Os::Ios };
    Fixture(info).read()
}

pub fn ios() -> SystemInfo {
    system(Os::Ios, "18.1", Arch::Arm64)
}

pub fn android() -> SystemInfo {
    system(Os::Android, "14", Arch::Arm64)
}

/// The emulator, whose processor hides AVX.
pub fn android_emulator() -> SystemInfo {
    SystemInfo { cpu_missing: vec!["AVX".into(), "AVX2".into()], ..system(Os::Android, "14", Arch::X86_64) }
}

pub fn linux() -> SystemInfo {
    system(Os::Linux, "6.8", Arch::X86_64)
}

pub fn linux_without_v3() -> SystemInfo {
    SystemInfo { cpu_missing: vec!["FMA".into(), "AVX2".into()], ..linux() }
}

pub fn windows() -> SystemInfo {
    system(Os::Windows, "10.0.22631", Arch::X86_64)
}

pub fn macos() -> SystemInfo {
    system(Os::MacOs, "15.2", Arch::Arm64)
}

/// A client whose needs are what the test says.
pub struct FakeBackend {
    pub id: &'static str,
    pub name: &'static str,
    pub min_version: Version,
    pub check: SystemCheck,
    /// Versions from this one on need Android 14: a version with a need of its own.
    pub android_14_since: Option<Version>,
}

impl GameBackend for FakeBackend {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn min_version(&self) -> Version {
        self.min_version.clone()
    }
    fn check(&self, system: &SystemInfo) -> Usable {
        self.check.run(self.name, system)
    }
    fn check_version(&self, manifest: &EngineManifest, system: &SystemInfo) -> Usable {
        let needs_14 = self.android_14_since.as_ref().is_some_and(|since| manifest.version >= *since);
        if needs_14 && system.os == Os::Android && system.os_version < Version::new(14, 0, 0) {
            return Usable::No(format!("{} {} needs Android 14 or newer.", self.name, manifest.version));
        }
        Usable::Yes
    }
}

const fn build(os: Os, arch: Arch) -> Build {
    Build { os, arch, min_os: None }
}

/// Built for everything, natively: no JIT, x86-64-v3 on x86-64.
pub fn native() -> FakeBackend {
    const BUILDS: &[Build] = &[
        Build { os: Os::Ios, arch: Arch::Arm64, min_os: Some((16, 4)) },
        Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((11, 0)) },
        build(Os::Android, Arch::X86_64),
        build(Os::Linux, Arch::X86_64),
        build(Os::Windows, Arch::X86_64),
        build(Os::MacOs, Arch::Arm64),
    ];
    FakeBackend {
        id: "native",
        name: "Native",
        min_version: Version::new(1, 2, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: true, jit: false, interprets_on: &[] },
        android_14_since: Some(Version::new(2, 0, 0)),
    }
}

/// x86-64 desktops only, with JIT.
pub fn desktop() -> FakeBackend {
    const BUILDS: &[Build] = &[build(Os::Linux, Arch::X86_64), build(Os::Windows, Arch::X86_64)];
    FakeBackend {
        id: "desktop",
        name: "Desktop",
        min_version: Version::new(0, 1, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: true, jit: true, interprets_on: &[] },
        android_14_since: None,
    }
}

/// An emulator with JIT, for old processors too; none for macOS or iOS.
pub fn emulator() -> FakeBackend {
    const BUILDS: &[Build] =
        &[build(Os::Android, Arch::Arm64), build(Os::Linux, Arch::X86_64), build(Os::Windows, Arch::X86_64)];
    FakeBackend {
        id: "emulator",
        name: "Emulator",
        min_version: Version::new(5, 0, 0),
        check: SystemCheck { builds: BUILDS, x86_64_v3: false, jit: true, interprets_on: &[] },
        android_14_since: None,
    }
}

/// An installed `version` of the client called `backend`.
pub fn installed(backend: &str, version: &str) -> EngineManifest {
    EngineManifest {
        backend: backend.into(),
        version: parse_version(version).unwrap(),
        core: Version::new(0, 2, 77),
        host: "abi".into(),
        host_abi: 1,
        library: "lib/libgame.so".into(),
        features: BTreeMap::new(),
        sha256: BTreeMap::new(),
    }
}
