//! What a client's check may ask about the device.

use crate::Version;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Os {
    Ios,
    Android,
    Linux,
    Windows,
    MacOs,
    /// One no client has a build for.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    Arm64,
    X86_64,
    /// One no client has a build for.
    Other,
}

impl Os {
    /// The system this program was built for. Not ppo-core's `Platform`, which calls iOS and Android Linux.
    pub fn current() -> Os {
        Os::from_rust(std::env::consts::OS)
    }

    fn from_rust(target_os: &str) -> Os {
        match target_os {
            "ios" => Os::Ios,
            "android" => Os::Android,
            "linux" => Os::Linux,
            "windows" => Os::Windows,
            "macos" => Os::MacOs,
            _ => Os::Other,
        }
    }
}

impl Arch {
    /// The processor this program was built for.
    pub fn current() -> Arch {
        Arch::from_rust(std::env::consts::ARCH)
    }

    fn from_rust(target_arch: &str) -> Arch {
        match target_arch {
            "aarch64" => Arch::Arm64,
            "x86_64" => Arch::X86_64,
            _ => Arch::Other,
        }
    }
}

impl fmt::Display for Os {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Os::Ios => "iOS",
            Os::Android => "Android",
            Os::Linux => "Linux",
            Os::Windows => "Windows",
            Os::MacOs => "macOS",
            Os::Other => "this system",
        })
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Arch::Arm64 => "arm64",
            Arch::X86_64 => "x86-64",
            Arch::Other => "unknown",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInfo {
    pub os: Os,
    pub os_version: Version,
    pub arch: Arch,
    /// The features of x86-64-v3 the processor lacks, by name; empty when it has them all, when it
    /// isn't known, and on other processors.
    pub cpu_missing: Vec<String>,
    /// A program may make code while it runs (not on iOS).
    pub jit: bool,
}

/// Where a [`SystemInfo`] comes from: the real device ([`HostProbe`]), or a test's fixture.
pub trait SystemProbe {
    fn read(&self) -> SystemInfo;
}

/// This device. The build says its system and processor; the app passes in the rest, which takes the
/// platform's own calls (the OS version) or another crate (ppo-emissary's `host_cpu`).
#[derive(Debug, Clone)]
pub struct HostProbe {
    pub os_version: Version,
    pub cpu_missing: Vec<String>,
}

impl SystemProbe for HostProbe {
    fn read(&self) -> SystemInfo {
        let os = Os::current();
        SystemInfo { os, os_version: self.os_version.clone(), arch: Arch::current(), cpu_missing: self.cpu_missing.clone(), jit: os != Os::Ios }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_rusts_names() {
        let systems = ["ios", "android", "linux", "windows", "macos", "freebsd"].map(Os::from_rust);
        assert_eq!(systems, [Os::Ios, Os::Android, Os::Linux, Os::Windows, Os::MacOs, Os::Other]);
        assert_eq!(["aarch64", "x86_64", "arm"].map(Arch::from_rust), [Arch::Arm64, Arch::X86_64, Arch::Other]);
    }

    #[test]
    fn the_host_probe_reads_this_build_and_what_it_was_given() {
        let info = HostProbe { os_version: Version::new(18, 1, 0), cpu_missing: vec!["AVX2".into()] }.read();
        assert_eq!((info.os, info.arch), (Os::current(), Arch::current()));
        assert_eq!((info.os_version, info.cpu_missing), (Version::new(18, 1, 0), vec!["AVX2".to_owned()]));
        assert_eq!(info.jit, !cfg!(target_os = "ios"));
    }
}
