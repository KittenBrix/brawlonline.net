//! The game clients the launcher knows, each as data over [`SystemCheck`]. Fork-only.
//!
//! A client here has no code of its own: its id, name, oldest usable version and the systems it has
//! builds for. The figures are what the design (docs/mobile-backends.md, section 3.1) says, and the
//! oldest system versions are the launcher's own deployment targets.

mod dolphin;
mod dragoon;
mod emissary;

pub use dolphin::{dolphin, dolphin_variant};
pub use dragoon::{dragoon, Dragoon};
pub use emissary::emissary;

use crate::{EngineManifest, GameBackend, Registry, SystemCheck, SystemInfo, Usable, Version};
use std::sync::Arc;

/// A client described by its data.
#[derive(Debug, Clone)]
pub struct DataBackend {
    pub id: &'static str,
    pub name: &'static str,
    pub min_version: Version,
    pub check: SystemCheck,
}

impl GameBackend for DataBackend {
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
    fn check_version(&self, _manifest: &EngineManifest, _system: &SystemInfo) -> Usable {
        // None of the three has a version with needs of its own yet.
        Usable::Yes
    }
}

/// A registry of the clients the launcher ships with: Emissary, Dragoon, Dolphin, in that order.
pub fn default_registry() -> Registry {
    registry(false)
}

/// The same for the iOS app, which may have Dragoon linked into it.
pub fn ios_registry(dragoon_linked: bool) -> Registry {
    registry(dragoon_linked)
}

fn registry(dragoon_in_ios_app: bool) -> Registry {
    let mut registry = Registry::new();
    let all: [Arc<dyn GameBackend>; 3] = [Arc::new(emissary()), Arc::new(dragoon(dragoon_in_ios_app)), Arc::new(dolphin())];
    for backend in all {
        registry.register(backend).expect("the built-in clients have different ids");
    }
    registry
}
