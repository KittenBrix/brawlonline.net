//! The clients this launcher knows, usable or not.

// As in store.rs.
#![allow(clippy::disallowed_methods)]

use crate::{EngineManifest, GameBackend, SystemInfo, Usable, Version};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// A client with this id is registered already.
    Duplicate(&'static str),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::Duplicate(id) => write!(f, "two game clients are called \"{id}\""),
        }
    }
}

impl std::error::Error for RegistryError {}

/// A client and whether it can be used, for the settings' list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub usable: Usable,
}

#[derive(Default, Clone)]
pub struct Registry {
    backends: Vec<Arc<dyn GameBackend>>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    pub fn register(&mut self, backend: Arc<dyn GameBackend>) -> Result<(), RegistryError> {
        if self.get(backend.id()).is_some() {
            return Err(RegistryError::Duplicate(backend.id()));
        }
        self.backends.push(backend);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Arc<dyn GameBackend>> {
        self.backends.iter().find(|b| b.id() == id)
    }

    /// Every client, in the order they were registered.
    pub fn backends(&self) -> impl Iterator<Item = &Arc<dyn GameBackend>> {
        self.backends.iter()
    }

    /// Every client and whether it runs on `system`, in the order they were registered.
    pub fn statuses(&self, system: &SystemInfo) -> Vec<BackendStatus> {
        self.backends.iter().map(|b| BackendStatus { id: b.id(), name: b.name(), usable: b.check(system) }).collect()
    }

    /// What can be said of a version before it is here: its client is known and runs on `system`, and it isn't
    /// older than the client's minimum.
    pub fn check_offer(&self, backend: &str, version: &Version, system: &SystemInfo) -> Usable {
        let Some(backend) = self.get(backend) else {
            return Usable::No(format!("This version of the launcher doesn't know the game client \"{backend}\"."));
        };
        backend.check(system).and_then(|| {
            let min = backend.min_version();
            if *version < min {
                return Usable::No(format!("{} {version} is too old: this launcher needs {min} or newer.", backend.name()));
            }
            Usable::Yes
        })
    }

    /// Whether an installed version may be started on `system`: [`check_offer`](Self::check_offer), and the client
    /// has nothing against it.
    pub fn check_version(&self, manifest: &EngineManifest, system: &SystemInfo) -> Usable {
        self.check_offer(&manifest.backend, &manifest.version, system)
            .and_then(|| self.get(&manifest.backend).map_or(Usable::Yes, |backend| backend.check_version(manifest, system)))
    }

    /// [`check_version`](Self::check_version), and the launcher has the kind of host it asks for, one of
    /// `hosts` (a manifest's `host` and `hostAbi`).
    pub fn check_hosted(&self, manifest: &EngineManifest, system: &SystemInfo, hosts: &[(String, u32)]) -> Usable {
        self.check_version(manifest, system).and_then(|| {
            if hosts.iter().any(|(host, abi)| *host == manifest.host && *abi == manifest.host_abi) {
                return Usable::Yes;
            }
            let title = self.title(&manifest.backend, &manifest.version);
            Usable::No(format!("{title} doesn't go with this version of the launcher (host {} {}).", manifest.host, manifest.host_abi))
        })
    }

    /// Whether the files of a version are all in its folder; what is in them isn't looked at.
    pub(crate) fn check_files(&self, manifest: &EngineManifest, folder: &Path) -> Usable {
        match manifest.sha256.keys().find(|file| !folder.join(file).is_file()) {
            Some(file) => {
                let title = self.title(&manifest.backend, &manifest.version);
                Usable::No(format!("{title} is damaged: {file} is missing. Install it again."))
            }
            None => Usable::Yes,
        }
    }

    /// "Emissary 1.4.2".
    pub(crate) fn title(&self, backend: &str, version: &Version) -> String {
        format!("{} {version}", self.get(backend).map_or(backend, |b| b.name()))
    }
}
