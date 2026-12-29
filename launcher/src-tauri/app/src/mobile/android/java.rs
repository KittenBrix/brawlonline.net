//! Android: the app's Java side. Native.kt calls [`Java_net_brawlonline_tauri_Native_start`] before the launcher
//! starts, with what Rust can't find by itself: a thread that Rust made sees the system's classes only.

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject, JString};
use jni::refs::Global;
use jni::{Env, EnvUnowned, JavaVM};
use ppo_core::Scope;
use std::sync::{Arc, OnceLock};

/// (main.log: the `log` crate's lines go to stderr, which Android throws away.)
const LOG: Scope = Scope::new("android/java");

struct Java {
    vm: JavaVM,
    /// KeyStorage.kt.
    key_storage: Global<JClass<'static>>,
    /// EngineHost.kt.
    engine_host: Global<JClass<'static>>,
    /// Alert.kt.
    alert: Global<JClass<'static>>,
    /// FilePicker.kt.
    file_picker: Global<JClass<'static>>,
    /// Links.kt.
    links: Global<JClass<'static>>,
    /// AppUpdate.kt.
    app_update: Global<JClass<'static>>,
    /// OldAppImport.kt.
    old_app_import: Global<JClass<'static>>,
    /// Phone.kt.
    phone: Global<JClass<'static>>,
}

static JAVA: OnceLock<Java> = OnceLock::new();

/// `Native.start(context, KeyStorage::class.java, ...)`, the classes in this order. `context`: the application's, which lives
/// as long as the process.
#[no_mangle]
pub extern "system" fn Java_net_brawlonline_tauri_Native_start<'l>(
    mut env: EnvUnowned<'l>,
    _: JClass<'l>,
    context: JObject<'l>,
    key_storage: JClass<'l>,
    engine_host: JClass<'l>,
    alert: JClass<'l>,
    file_picker: JClass<'l>,
    links: JClass<'l>,
    app_update: JClass<'l>,
    old_app_import: JClass<'l>,
    phone: JClass<'l>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        // The system's certificate check panics in the first HTTPS request without this.
        rustls_platform_verifier::android::init_with_env(env, context)?;
        let java = Java {
            vm: env.get_java_vm()?,
            key_storage: env.new_global_ref(key_storage)?,
            engine_host: env.new_global_ref(engine_host)?,
            alert: env.new_global_ref(alert)?,
            file_picker: env.new_global_ref(file_picker)?,
            links: env.new_global_ref(links)?,
            app_update: env.new_global_ref(app_update)?,
            old_app_import: env.new_global_ref(old_app_import)?,
            phone: env.new_global_ref(phone)?,
        };
        if JAVA.set(java).is_ok() {
            ppo_accounts::safe_storage::given::give(Arc::new(super::key_storage::Keystore));
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// A call into KeyStorage.kt from any thread. None: it failed (said in the log).
pub fn with_key_storage<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("KeyStorage", |java| &java.key_storage, call)
}

/// A call into EngineHost.kt from any thread. None: it failed (said in the log).
pub fn with_engine_host<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("EngineHost", |java| &java.engine_host, call)
}

/// A call into Alert.kt, which waits for the player: from a thread of the dialog's own.
pub fn with_alert<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("Alert", |java| &java.alert, call)
}

/// A call into FilePicker.kt, which waits too.
pub fn with_file_picker<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("FilePicker", |java| &java.file_picker, call)
}

/// A call into Links.kt from any thread.
pub fn with_links<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("Links", |java| &java.links, call)
}

/// A call into AppUpdate.kt, some of which wait for the player.
pub fn with_app_update<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("AppUpdate", |java| &java.app_update, call)
}

/// A call into OldAppImport.kt, not from the main thread: the old app answers some of them.
pub fn with_old_app_import<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("OldAppImport", |java| &java.old_app_import, call)
}

/// A call into Phone.kt from any thread.
pub fn with_phone<T>(call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>) -> Option<T> {
    with_class("Phone", |java| &java.phone, call)
}

/// A String of Java's, None for null.
pub fn text(env: &mut Env, value: JObject) -> jni::errors::Result<Option<String>> {
    if value.is_null() {
        return Ok(None);
    }
    env.cast_local::<JString>(value)?.try_to_string(env).map(Some)
}

fn with_class<T>(
    name: &str,
    class: impl FnOnce(&'static Java) -> &'static Global<JClass<'static>>,
    call: impl FnOnce(&mut Env, &JClass<'static>) -> jni::errors::Result<T>,
) -> Option<T> {
    let java = JAVA.get()?;
    let result = java.vm.attach_current_thread(|env| {
        let result = call(env, class(java));
        if result.is_err() {
            // A Java exception left behind would fail the thread's next call.
            env.exception_clear();
        }
        result
    });
    result.inspect_err(|err| LOG.error(format!("{name}: {err}"))).ok()
}
