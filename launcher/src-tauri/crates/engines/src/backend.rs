//! A game client, and the check of the system most of them need.

use crate::{Arch, EngineManifest, Os, SystemInfo, Version};

/// Whether something can be used here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Usable {
    Yes,
    /// Why not, as the user is shown it.
    No(String),
}

impl Usable {
    pub fn is_yes(&self) -> bool {
        matches!(self, Usable::Yes)
    }

    /// Why not; None when it can be used.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Usable::Yes => None,
            Usable::No(reason) => Some(reason),
        }
    }

    /// This answer if it is a no, else the next one's.
    pub fn and_then(self, next: impl FnOnce() -> Usable) -> Usable {
        match self {
            Usable::Yes => next(),
            no => no,
        }
    }
}

/// A game client the launcher can start.
pub trait GameBackend: Send + Sync {
    /// Its name in files and settings: "emissary", "dragoon", "dolphin". Never changes.
    fn id(&self) -> &'static str;
    /// Its name to the user.
    fn name(&self) -> &'static str;
    /// Older installed versions are refused.
    fn min_version(&self) -> Version;
    /// Whether it runs on this system, whatever its version.
    fn check(&self, system: &SystemInfo) -> Usable;
    /// What it asks of one version beyond [`check`](Self::check) and [`min_version`](Self::min_version):
    /// a version with needs of its own. [`Registry::check_version`](crate::Registry::check_version) asks all three.
    fn check_version(&self, manifest: &EngineManifest, system: &SystemInfo) -> Usable;
}

/// A system and processor a client has a build for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Build {
    pub os: Os,
    pub arch: Arch,
    /// The oldest version of the system it runs on, as (major, minor).
    pub min_os: Option<(u64, u64)>,
}

/// The simple system check: the processor, the system and its version, and whether JIT is allowed.
#[derive(Debug, Clone, Copy)]
pub struct SystemCheck {
    pub builds: &'static [Build],
    /// Its x86-64 builds need x86-64-v3 (AVX2...).
    pub x86_64_v3: bool,
    /// It makes code while it runs.
    pub jit: bool,
    /// Where it doesn't, for all that: its build there interprets the game's code.
    pub interprets_on: &'static [Os],
}

impl SystemCheck {
    /// Whether the client called `name` runs on `system`. The first reason that no update of the
    /// device would change is given: the processor's kind, then JIT, then the system.
    pub fn run(&self, name: &str, system: &SystemInfo) -> Usable {
        let SystemInfo { os, arch, .. } = system;
        if !self.builds.iter().any(|b| b.arch == *arch) {
            return Usable::No(format!("{name} doesn't run on this device's processor ({arch})."));
        }
        if self.jit && !system.jit && !self.interprets_on.contains(os) {
            return Usable::No(format!("{name} needs JIT, which {os} doesn't allow."));
        }
        if !self.builds.iter().any(|b| b.os == *os) {
            return Usable::No(format!("{name} isn't available for {os}."));
        }
        let Some(build) = self.builds.iter().find(|b| b.os == *os && b.arch == *arch) else {
            return Usable::No(format!("{name} isn't available for {os} on {arch} processors."));
        };
        if let Some((major, minor)) = build.min_os.filter(|&(major, minor)| system.os_version < Version::new(major, minor, 0)) {
            let needed = if minor == 0 { major.to_string() } else { format!("{major}.{minor}") };
            return Usable::No(format!("{name} needs {os} {needed} or newer."));
        }
        if self.x86_64_v3 && *arch == Arch::X86_64 && !system.cpu_missing.is_empty() {
            return Usable::No(format!("{name} needs a newer processor: this one lacks {}.", system.cpu_missing.join(", ")));
        }
        Usable::Yes
    }
}
