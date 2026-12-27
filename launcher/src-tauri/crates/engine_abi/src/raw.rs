//! `engine-abi/ppo_engine.h` as it is in C. tests/header.rs compares the two.

use std::ffi::{c_char, c_void};

pub const ABI: u32 = 1;

/// A flag of [`StartArgs`]: show the touch controls.
pub const TOUCH: u32 = 1;

pub const STARTED: i32 = 0;
pub const BUSY: i32 = 1;
pub const UNAVAILABLE: i32 = 2;
pub const FAILED: i32 = 3;

/// The function a loaded library exports.
pub const GET: &str = "ppo_engine_get";
/// Its type, and that of a static library's `ppo_engine_<backend>`.
pub type GetFn = unsafe extern "C" fn() -> *const Api;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Info {
    pub size: u32,
    pub id: *const c_char,
    pub version: *const c_char,
    pub core: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StartArgs {
    pub size: u32,
    pub surface: *mut c_void,
    pub data_dir: *const c_char,
    pub runtime_dir: *const c_char,
    pub flags: u32,
    pub on_exit: Option<ExitFn>,
    pub user: *mut c_void,
}

pub type ExitFn = unsafe extern "C" fn(code: i32, user: *mut c_void);
pub type LogFn = unsafe extern "C" fn(level: i32, line: *const c_char, user: *mut c_void);

pub type InfoFn = unsafe extern "C" fn() -> *const Info;
pub type StartFn = unsafe extern "C" fn(args: *const StartArgs) -> i32;
pub type StopFn = unsafe extern "C" fn() -> i32;
pub type RunningFn = unsafe extern "C" fn() -> i32;
pub type SetLogFn = unsafe extern "C" fn(log: Option<LogFn>, user: *mut c_void);
pub type ProbeDiscFn = unsafe extern "C" fn(image: *const c_char) -> i32;
pub type SetSurfaceFn = unsafe extern "C" fn(surface: *mut c_void);

/// (Option: a null function in C.)
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Api {
    pub abi: u32,
    pub size: u32,
    pub info: Option<InfoFn>,
    pub start: Option<StartFn>,
    pub stop: Option<StopFn>,
    pub running: Option<RunningFn>,
    pub set_log: Option<SetLogFn>,
    pub probe_disc: Option<ProbeDiscFn>,
    pub set_surface: Option<SetSurfaceFn>,
}
