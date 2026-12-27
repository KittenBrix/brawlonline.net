//! C built and loaded by the tests, with this machine's compiler (`CC`, else `cc`).

#![allow(dead_code)]

use ppo_engine_abi::{raw, AbiError, Engine};
use std::ffi::{c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub const LONG: Duration = Duration::from_secs(20);

/// launcher/src-tauri
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn cc(args: &[&str], files: &[PathBuf]) {
    let compiler = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let output = Command::new(&compiler)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(workspace().join("engine-abi"))
        .args(args)
        .args(files)
        .output()
        .unwrap_or_else(|e| panic!("{compiler:?}: {e}"));
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

/// A loaded library, never unloaded.
#[derive(Clone, Copy)]
pub struct Library(*mut c_void);

impl Library {
    pub fn symbol(self, name: &str) -> *mut c_void {
        let c_name = CString::new(name).unwrap();
        // SAFETY: a library that stays loaded, and a NUL-terminated name.
        let symbol = unsafe { libc::dlsym(self.0, c_name.as_ptr()) };
        assert!(!symbol.is_null(), "{name}");
        symbol
    }
}

/// `files` as a library. Each test needs a `name` of its own: a library's game state is shared by all
/// who load it.
pub fn load(name: &str, defines: &[&str], files: &[PathBuf]) -> Library {
    let library = format!("{}/{name}{}", env!("CARGO_TARGET_TMPDIR"), std::env::consts::DLL_SUFFIX);
    let mut args = vec!["-shared", "-fPIC", "-fvisibility=hidden", "-pthread", "-o", &library];
    args.extend(defines);
    cc(&args, files);
    let path = CString::new(library).unwrap();
    // SAFETY: the tests' own C, which does nothing when it is loaded.
    let loaded = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    // SAFETY: after a failure, a message.
    assert!(!loaded.is_null(), "{:?}", unsafe { CStr::from_ptr(libc::dlerror()) });
    Library(loaded)
}

/// The table a library's getter gives.
pub fn table(library: Library, getter: &str) -> *const raw::Api {
    // SAFETY: the getter has that type.
    unsafe { std::mem::transmute::<*mut c_void, raw::GetFn>(library.symbol(getter))() }
}

pub fn engine(library: Library, getter: &str) -> Result<Engine, AbiError> {
    // SAFETY: an engine's table, whose library is never unloaded.
    unsafe { Engine::from_table(table(library, getter)) }
}

/// The fake engine, built with `defines`.
pub fn fake(name: &str, defines: &[&str]) -> Result<Engine, AbiError> {
    engine(load(name, defines, &[workspace().join("engine-abi/fake_engine.c")]), raw::GET)
}

/// Codes as they are reported, with the way to report them.
pub fn exit() -> (ppo_engine_abi::OnExit, Receiver<i64>) {
    let (send, receive) = channel();
    (Box::new(move |code| send.send(code).unwrap_or(())), receive)
}
