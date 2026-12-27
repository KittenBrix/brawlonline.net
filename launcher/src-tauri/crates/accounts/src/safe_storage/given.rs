//! Fork-only: a key storage the app itself gives, on a system whose own is reached through the app: Android's
//! Keystore, which is Java (app/src/mobile/android/key_storage.rs), and iOS's Keychain, which is reached in Swift
//! (app/src/mobile/ios/key_storage.rs). The sign-ins an app stored before it had one (`plain:`) are encrypted at its
//! first start with one.

use super::{OsCrypt, SafeStorage};
use crate::session_store::Cipher;
use ppo_core::Scope;
use ppo_social::{js::json_stringify_pretty, shared_files};
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Once, OnceLock};

const LOG: Scope = Scope::new("accounts/sessions");

static GIVEN: OnceLock<Arc<dyn OsCrypt>> = OnceLock::new();

/// The stored sign-ins of the profile folder: the launcher's and Brawlback's.
const STORES: [&str; 2] = ["sessions.json", "brawlback-session.json"];

/// To be called once, before the accounts are set up.
pub fn give(os: Arc<dyn OsCrypt>) {
    let _ = GIVEN.set(os);
}

/// What was given, for the profile folder `user_data`. None: the system's own is used. The first call is the accounts'
/// set-up, before anything reads or writes the stores: they are encrypted then.
pub fn given_for(user_data: &Path) -> Option<Arc<dyn OsCrypt>> {
    static ONCE: Once = Once::new();
    let os = GIVEN.get().cloned()?;
    ONCE.call_once(|| {
        for name in STORES {
            match encrypt_plain(&user_data.join(name), &SafeStorage::new(os.clone())) {
                Ok(0) => {}
                Ok(count) => LOG.warn(format!("{name}: {count} stored sign-in(s) are encrypted now")),
                // (The file is as it was.)
                Err(why) => LOG.warn(format!("{name}: its sign-ins stay as they are: {why}")),
            }
        }
    });
    Some(os)
}

/// Encrypts the `plain:` tokens of a session store's file; how many. The file is replaced as a whole and only once
/// every new value was read back, so a failure leaves the old one. No message here has a token in it.
fn encrypt_plain(file: &Path, cipher: &dyn Cipher) -> Result<usize, String> {
    let Ok(text) = std::fs::read_to_string(file) else { return Ok(0) };
    let Ok(mut store) = serde_json::from_str::<Value>(&text) else { return Ok(0) };
    if store.get("version").and_then(Value::as_f64) != Some(1.0) {
        return Ok(0);
    }
    let Some(sessions) = store.get_mut("sessions").and_then(Value::as_object_mut) else { return Ok(0) };
    let mut count = 0;
    for stored in sessions.values_mut() {
        let Some(token) = stored.as_str().and_then(|stored| stored.strip_prefix("plain:")).filter(|token| !token.is_empty()) else { continue };
        if !cipher.is_encryption_available() {
            return Err("no encryption is available".to_owned());
        }
        let sealed = cipher.encrypt_string(token)?;
        if cipher.decrypt_string(&sealed)? != token {
            return Err("an encrypted one could not be read back".to_owned());
        }
        *stored = Value::String(format!("enc:{}", ppo_ipc::js::base64_encode(&sealed)));
        count += 1;
    }
    if count > 0 {
        // (As SessionStore's save.)
        let mut tmp = file.as_os_str().to_owned();
        tmp.push(".tmp");
        let written = shared_files::write_private_node(Path::new(&tmp), &json_stringify_pretty(&store, 2)).map_err(|err| err.message);
        written.and_then(|()| shared_files::rename(Path::new(&tmp), file).map_err(|err| err.to_string())).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })?;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safe_storage::Unavailable;
    use crate::session_store::SessionStore;

    /// Turns each byte over. `broken`: reads back something else.
    struct Turned {
        broken: bool,
    }

    impl OsCrypt for Turned {
        fn is_encryption_available(&self) -> bool {
            true
        }
        fn encrypt_string(&self, plain: &[u8]) -> Option<Vec<u8>> {
            Some(b"v10".iter().copied().chain(plain.iter().map(|b| !b)).collect())
        }
        fn decrypt_string(&self, sealed: &[u8]) -> Option<Vec<u8>> {
            Some(if self.broken { b"other".to_vec() } else { sealed[3..].iter().map(|b| !b).collect() })
        }
    }

    const STORE: &str = r#"{"version":1,"sessions":{"b":"plain:tok-b","a":"enc:AAAA","c":"plain:"}}"#;

    fn store(name: &str, text: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("ppo-given-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("sessions.json");
        std::fs::write(&file, text).unwrap();
        file
    }

    #[tokio::test]
    async fn a_plain_token_is_encrypted_once_and_read_as_before() {
        let file = store("once", STORE);
        let cipher = SafeStorage::new(Arc::new(Turned { broken: false }));
        assert_eq!(encrypt_plain(&file, &cipher), Ok(1));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("tok-b"));
        // The others are left alone, in their order.
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["sessions"].as_object().unwrap().keys().collect::<Vec<_>>(), ["b", "a", "c"]);
        assert_eq!(value["sessions"]["a"], "enc:AAAA");
        assert_eq!(SessionStore::new(&file, Some(Arc::new(cipher.clone()))).get("b").await.as_deref(), Some("tok-b"));
        assert_eq!(encrypt_plain(&file, &cipher), Ok(0));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        assert!(!file.with_file_name("sessions.json.tmp").exists());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn without_a_key_that_works_the_file_stays_as_it_was() {
        let file = store("fails", STORE);
        for os in [Arc::new(Unavailable) as Arc<dyn OsCrypt>, Arc::new(Turned { broken: true })] {
            let why = encrypt_plain(&file, &SafeStorage::new(os)).unwrap_err();
            assert!(!why.contains("tok-b"));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), STORE);
        }
        let cipher = SafeStorage::new(Arc::new(Turned { broken: false }));
        for other in ["not JSON", r#"{"version":2,"sessions":{"b":"plain:x"}}"#, r#"{"version":1,"sessions":["plain:x"]}"#] {
            std::fs::write(&file, other).unwrap();
            assert_eq!(encrypt_plain(&file, &cipher), Ok(0));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), other);
        }
        assert_eq!(encrypt_plain(&file.with_file_name("none.json"), &cipher), Ok(0));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
