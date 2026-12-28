//! The game clients the launcher can start, each behind one trait ([`GameBackend`]), and whether each
//! can be used here. Fork-only; the design is docs/mobile-backends.md, section 3.
//!
//! A client is asked two things: whether it runs on this system at all ([`GameBackend::check`], mostly a
//! [`SystemCheck`]), and whether one installed version of it does ([`Registry::check_version`]). The
//! system is a value ([`SystemInfo`]) read through a [`SystemProbe`], so tests can be any device.
//!
//! Installed versions are folders with a manifest ([`EngineManifest`], `ppo-engine.json`), kept by the
//! [`Store`]: which one plays, and moving between them (select, preview, revert, pin).
//!
//! The [`Dispatcher`] starts the one a program's path stands for, through the platform's [`EngineHost`].

mod backend;
pub mod backends;
mod dispatch;
mod host;
mod manifest;
mod registry;
mod store;
mod system;
mod version;

pub use backend::{Build, GameBackend, SystemCheck, Usable};
pub use dispatch::{Dispatcher, DispatcherOptions, LAUNCH_ENV};
pub use host::{EngineHost, Launch, OnExit};
pub use manifest::{EngineManifest, ManifestError, MANIFEST_FILE, NO_ONLINE_NOTE};
pub use registry::{BackendStatus, Registry, RegistryError};
pub use store::{EngineId, Installed, Origin, StartUp, Store, StoreError, StoreOptions, Update, MARKER_PROGRAM};
pub use system::{Arch, HostProbe, Os, SystemInfo, SystemProbe};
pub use version::{parse_tag, parse_version, Version, VersionError};
