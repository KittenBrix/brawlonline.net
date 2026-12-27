//! iOS: the stored sign-ins' encryption, with a key in the Keychain (gen/apple's Keychain.swift). A value is "v10"
//! (os_crypt's mark, which SafeStorage looks for) and what Keychain.swift made, as on Android. Without the Keychain
//! nothing is encrypted here, and the sign-ins are kept as they were before (`plain:`, in the app's own container).

use ppo_accounts::safe_storage::{os_crypt::V10, OsCrypt};
use std::ffi::c_void;

/// Hears the result, once and within the call; never called when it failed.
type Done = extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);

extern "C" {
    fn ppo_ios_sessions_key_available() -> bool;
    fn ppo_ios_sessions_seal(bytes: *const u8, length: usize, context: *mut c_void, done: Done);
    fn ppo_ios_sessions_open(bytes: *const u8, length: usize, context: *mut c_void, done: Done);
}

pub struct Keychain;

extern "C" fn take(context: *mut c_void, bytes: *const u8, length: usize) {
    // SAFETY: the Option `call` gave, alive and not used otherwise during the call; Swift's bytes live through this one.
    // (An empty text may come without an address.)
    let (result, bytes) = unsafe { (&mut *context.cast::<Option<Vec<u8>>>(), if length == 0 { &[] } else { std::slice::from_raw_parts(bytes, length) }) };
    *result = Some(bytes.to_vec());
}

fn call(work: unsafe extern "C" fn(*const u8, usize, *mut c_void, Done), bytes: &[u8]) -> Option<Vec<u8>> {
    let mut result: Option<Vec<u8>> = None;
    // SAFETY: Swift reads `bytes` and calls `take` with this context only before it returns.
    unsafe { work(bytes.as_ptr(), bytes.len(), (&raw mut result).cast(), take) };
    result
}

impl OsCrypt for Keychain {
    fn is_encryption_available(&self) -> bool {
        // SAFETY: no arguments.
        unsafe { ppo_ios_sessions_key_available() }
    }

    fn encrypt_string(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
        Some([V10, &call(ppo_ios_sessions_seal, plaintext)?].concat())
    }

    fn decrypt_string(&self, ciphertext: &[u8]) -> Option<Vec<u8>> {
        call(ppo_ios_sessions_open, ciphertext.strip_prefix(V10)?)
    }
}
