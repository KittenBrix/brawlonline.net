//! Fork-only: a key storage the app itself gives, on a system whose own is reached through the app: Android's
//! Keystore, which is Java (app/src/mobile/android/key_storage.rs).

use super::OsCrypt;
use std::sync::{Arc, OnceLock};

static GIVEN: OnceLock<Arc<dyn OsCrypt>> = OnceLock::new();

/// To be called once, before the accounts are set up.
pub fn give(os: Arc<dyn OsCrypt>) {
    let _ = GIVEN.set(os);
}

/// What was given. None: the system's own is used.
pub fn given() -> Option<Arc<dyn OsCrypt>> {
    GIVEN.get().cloned()
}
