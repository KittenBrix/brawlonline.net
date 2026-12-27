//! A game client in this process, behind the C interface of `engine-abi/ppo_engine.h` (where the rules
//! for both sides are). Fork-only; the design is docs/mobile-backends.md, section 3.5.
//!
//! [`Engine`] is a table checked once, then safe to call. It says nothing of where the table comes
//! from: a static library's getter (iOS), or a loaded library's.

pub mod raw;

use std::ffi::{c_char, c_void, CStr, CString};
use std::fmt;
use std::path::Path;
use std::ptr;
use std::sync::{Mutex, MutexGuard};

/// Told the game's exit code, once. (The same type as `ppo_engines::OnExit`.)
pub type OnExit = Box<dyn FnOnce(i64) + Send>;

/// Hears an engine's log lines, from any thread.
pub type Log = fn(level: i32, line: &str);

/// Why a table can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiError {
    /// The getter returned nothing.
    NoTable,
    /// The engine is built for another version of the interface.
    UnknownAbi(u32),
    /// The table is shorter than this version's, or a function it must have is missing.
    Incomplete,
}

impl fmt::Display for AbiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AbiError::NoTable => write!(f, "the game client has no interface for the launcher"),
            AbiError::UnknownAbi(abi) => {
                write!(f, "the game client uses version {abi} of the launcher's interface; this launcher knows version {}", raw::ABI)
            }
            AbiError::Incomplete => write!(f, "the game client's interface is incomplete"),
        }
    }
}

impl std::error::Error for AbiError {}

/// Why a game did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartError {
    /// One runs, or its exit is still to be reported.
    Busy,
    /// The engine never runs on this device (the iOS simulator).
    Unavailable,
    /// The engine's own code for anything else.
    Failed(i32),
}

/// What an engine says of itself. None: only the launcher's manifest has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub id: String,
    pub version: Option<String>,
    pub core: Option<String>,
}

/// One start of a game.
#[derive(Debug, Clone, Copy)]
pub struct Start<'a> {
    /// iOS: the UIWindowScene. Android: the ANativeWindow, or null while there is none. Elsewhere null.
    pub surface: *mut c_void,
    /// Where `launch.env` is.
    pub data_dir: &'a Path,
    pub runtime_dir: Option<&'a Path>,
    pub touch: bool,
}

/// An engine whose table this launcher knows.
#[derive(Clone, Copy)]
pub struct Engine {
    info: raw::InfoFn,
    start: raw::StartFn,
    stop: raw::StopFn,
    running: raw::RunningFn,
    set_log: raw::SetLogFn,
    probe_disc: Option<raw::ProbeDiscFn>,
    set_surface: Option<raw::SetSurfaceFn>,
}

impl Engine {
    /// Checks the table an engine's getter returned.
    ///
    /// # Safety
    /// `table` is null or a table as `ppo_engine.h` describes it, whose engine follows that header's
    /// rules and stays loaded for as long as the process runs.
    pub unsafe fn from_table(table: *const raw::Api) -> Result<Engine, AbiError> {
        if table.is_null() {
            return Err(AbiError::NoTable);
        }
        // Nothing past these two is read before they are known: another version's table may be shorter.
        // SAFETY: every version's table starts with them.
        let (abi, size) = unsafe { (ptr::addr_of!((*table).abi).read(), ptr::addr_of!((*table).size).read()) };
        if abi != raw::ABI {
            return Err(AbiError::UnknownAbi(abi));
        }
        if (size as usize) < size_of::<raw::Api>() {
            return Err(AbiError::Incomplete);
        }
        // SAFETY: it is as long as this version's.
        let api = unsafe { table.read() };
        match api {
            raw::Api {
                info: Some(info),
                start: Some(start),
                stop: Some(stop),
                running: Some(running),
                set_log: Some(set_log),
                probe_disc,
                set_surface,
                ..
            } => Ok(Engine { info, start, stop, running, set_log, probe_disc, set_surface }),
            _ => Err(AbiError::Incomplete),
        }
    }

    /// None: the engine gives none this launcher can read.
    pub fn info(&self) -> Option<Info> {
        // SAFETY: from_table's promise, here and in the calls below. `size` comes first, as in the table.
        unsafe {
            let info = (self.info)();
            if info.is_null() || (ptr::addr_of!((*info).size).read() as usize) < size_of::<raw::Info>() {
                return None;
            }
            let info = info.read();
            Some(Info { id: text(info.id)?, version: text(info.version), core: text(info.core) })
        }
    }

    /// Starts a game and returns once it is on its way. `on_exit` is called once when it ends, on a
    /// thread of the engine's (iOS: the main thread), so it must not panic and should hand longer work
    /// to another thread. It is dropped when the start fails.
    ///
    /// # Safety
    /// `surface` is what the header asks for on this platform. On iOS this is the main thread.
    pub unsafe fn start(&self, start: Start, on_exit: OnExit) -> Result<(), StartError> {
        let path = |path: &Path| CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| StartError::Failed(raw::FAILED));
        let data_dir = path(start.data_dir)?;
        let runtime_dir = start.runtime_dir.map(path).transpose()?;
        let ticket = exits().add(on_exit);
        let args = raw::StartArgs {
            size: size_of::<raw::StartArgs>() as u32,
            surface: start.surface,
            data_dir: data_dir.as_ptr(),
            runtime_dir: runtime_dir.as_ref().map_or(ptr::null(), |dir| dir.as_ptr()),
            flags: if start.touch { raw::TOUCH } else { 0 },
            on_exit: Some(exited),
            user: ptr::without_provenance_mut(ticket),
        };
        // SAFETY: the arguments live until the call returns; the caller answers for the surface and the thread.
        let error = match unsafe { (self.start)(&args) } {
            raw::STARTED => return Ok(()),
            raw::BUSY => StartError::Busy,
            raw::UNAVAILABLE => StartError::Unavailable,
            code => StartError::Failed(code),
        };
        let _unused = exits().take(ticket);
        Err(error)
    }

    /// Asks the game to end; its exit follows, not from inside this call. false: nothing ran.
    pub fn stop(&self) -> bool {
        // SAFETY: as in info.
        unsafe { (self.stop)() != 0 }
    }

    /// Android: the game's screen is another one, or none (null). The one before is no longer used after
    /// this. false: the engine can't change it.
    ///
    /// # Safety
    /// `surface` is null or an ANativeWindow that is valid until the next call.
    pub unsafe fn set_surface(&self, surface: *mut c_void) -> bool {
        // SAFETY: as in info; the caller answers for the surface.
        self.set_surface.map(|set| unsafe { set(surface) }).is_some()
    }

    pub fn running(&self) -> bool {
        // SAFETY: as in info.
        unsafe { (self.running)() != 0 }
    }

    /// Where the engine's log lines go; None: nowhere. An engine may only write files of its own.
    pub fn set_log(&self, log: Option<Log>) {
        // SAFETY: as in info; `logged` is given back the function it is handed here.
        unsafe {
            match log {
                Some(log) => (self.set_log)(Some(logged), log as *mut c_void),
                None => (self.set_log)(None, ptr::null_mut()),
            }
        }
    }

    /// Whether the engine reads the disc image in place: 0, or its own code for why not. None: it can't
    /// say (or the path can't be given to it).
    pub fn probe_disc(&self, image: &Path) -> Option<i32> {
        let image = CString::new(image.as_os_str().as_encoded_bytes()).ok()?;
        // SAFETY: as in info; the path lives until the call returns.
        self.probe_disc.map(|probe| unsafe { probe(image.as_ptr()) })
    }
}

/// None for null.
unsafe fn text(s: *const c_char) -> Option<String> {
    // SAFETY: the header's strings end with a NUL.
    (!s.is_null()).then(|| unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned())
}

/// The exits still to be reported. An engine is given a number and not a pointer, so that one which
/// reports twice, or after a start it refused, is not heard instead of freeing something again.
struct Exits {
    last: usize,
    waiting: Vec<(usize, OnExit)>,
}

impl Exits {
    fn add(&mut self, on_exit: OnExit) -> usize {
        self.last += 1;
        self.waiting.push((self.last, on_exit));
        self.last
    }

    fn take(&mut self, ticket: usize) -> Option<OnExit> {
        let at = self.waiting.iter().position(|(number, _)| *number == ticket)?;
        Some(self.waiting.swap_remove(at).1)
    }
}

fn exits() -> MutexGuard<'static, Exits> {
    static EXITS: Mutex<Exits> = Mutex::new(Exits { last: 0, waiting: Vec::new() });
    EXITS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

unsafe extern "C" fn exited(code: i32, user: *mut c_void) {
    // (The lock is let go of first: the next game may be started from it.)
    let on_exit = exits().take(user.addr());
    if let Some(on_exit) = on_exit {
        on_exit(i64::from(code));
    }
}

unsafe extern "C" fn logged(level: i32, line: *const c_char, user: *mut c_void) {
    // SAFETY: `user` is the Log set_log handed over with this function.
    let log: Log = unsafe { std::mem::transmute(user) };
    // SAFETY: the header's strings end with a NUL.
    if let Some(line) = unsafe { text(line) } {
        log(level, &line);
    }
}
