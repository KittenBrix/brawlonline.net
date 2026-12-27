//! Android: the stored sign-ins' encryption, with a key in the Android Keystore (KeyStorage.kt), which never
//! leaves it. A value is "v10" (os_crypt's mark, which SafeStorage looks for) and what KeyStorage.kt made.

use super::java::with_key_storage;
use jni::objects::{JByteArray, JValue};
use jni::strings::JNIStr;
use jni::{jni_sig, jni_str};
use ppo_accounts::safe_storage::{os_crypt::V10, OsCrypt};

pub struct Keystore;

/// `seal` or `open`: bytes in, bytes or null out.
fn call(name: &'static JNIStr, bytes: &[u8]) -> Option<Vec<u8>> {
    with_key_storage(|env, class| {
        let bytes = env.byte_array_from_slice(bytes)?;
        let result = env.call_static_method(class, name, jni_sig!((byte[]) -> byte[]), &[JValue::from(&bytes)])?.l()?;
        if result.is_null() {
            return Ok(None);
        }
        let result = env.cast_local::<JByteArray>(result)?;
        env.convert_byte_array(&result).map(Some)
    })
    .flatten()
}

impl OsCrypt for Keystore {
    fn is_encryption_available(&self) -> bool {
        with_key_storage(|env, class| env.call_static_method(class, jni_str!("isAvailable"), jni_sig!(() -> boolean), &[])?.z()).unwrap_or(false)
    }

    fn encrypt_string(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
        Some([V10, &call(jni_str!("seal"), plaintext)?].concat())
    }

    fn decrypt_string(&self, ciphertext: &[u8]) -> Option<Vec<u8>> {
        call(jni_str!("open"), ciphertext.strip_prefix(V10)?)
    }
}
