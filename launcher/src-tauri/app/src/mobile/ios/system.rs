//! iOS and iPadOS: the sysctls Darwin has there too. The CPU line names the device's model
//! ("iPad12,1", the iPad 9th generation): iOS has no CPU brand string, and the model says which chip.

use crate::host::system::DisplayLike;
use std::ffi::CString;

/// `sysctlbyname` of a string value.
fn sysctl_string(name: &str) -> Option<String> {
    let name = CString::new(name).ok()?;
    let mut size: libc::size_t = 0;
    // SAFETY: the size query (no buffer), then a buffer of that size.
    unsafe {
        if libc::sysctlbyname(name.as_ptr(), std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 || size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size];
        if libc::sysctlbyname(name.as_ptr(), buffer.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) != 0 {
            return None;
        }
        buffer.truncate(size);
        while buffer.last() == Some(&0) {
            buffer.pop();
        }
        Some(String::from_utf8_lossy(&buffer).into_owned()).filter(|s| !s.is_empty())
    }
}

/// `sysctlbyname` of a number (any integer width the kernel gives).
fn sysctl_number(name: &str) -> Option<u64> {
    let name = CString::new(name).ok()?;
    let mut value = [0u8; 8];
    let mut size: libc::size_t = value.len();
    // SAFETY: an 8-byte buffer and its size.
    let read = unsafe { libc::sysctlbyname(name.as_ptr(), value.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) };
    match (read, size) {
        (0, 4) => Some(u64::from(u32::from_ne_bytes([value[0], value[1], value[2], value[3]]))),
        (0, 8) => Some(u64::from_ne_bytes(value)),
        _ => None,
    }
}

/// The device's model ("iPad12,1"; `hw.machine` on iOS, where `hw.model` is the board).
pub fn device_model() -> Option<String> {
    sysctl_string("hw.machine")
}

/// "17.6.1".
pub fn os_version() -> Option<String> {
    sysctl_string("kern.osproductversion")
}

/// "iPadOS 17.6.1 (iPad12,1)" or "iOS 18.2 (iPhone15,2)": the version as Settings shows it
/// (`kern.osproductversion`), else the Darwin kernel's ("iPadOS (Darwin 23.6.0)").
pub fn operating_system() -> String {
    let model = device_model();
    let name = if model.as_deref().is_some_and(|m| m.starts_with("iPad")) { "iPadOS" } else { "iOS" };
    let version = os_version()
        .or_else(|| sysctl_string("kern.osrelease").map(|darwin| format!("(Darwin {darwin})")))
        .unwrap_or_default();
    let mut text = if version.is_empty() { name.to_string() } else { format!("{name} {version}") };
    if let Some(model) = model {
        text.push_str(&format!(" ({model})"));
    }
    text
}

pub fn cpus() -> (Option<String>, usize) {
    let count = sysctl_number("hw.ncpu")
        .map(|n| n as usize)
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
    (device_model(), count)
}

pub fn total_memory() -> f64 {
    sysctl_number("hw.memsize").unwrap_or(0) as f64
}

/// What can hold the device's speed down: its thermal state (`NSProcessInfo.thermalState`, iOS
/// slows a hot device from "serious" on) and Low Power Mode. "thermal nominal, Low Power Mode off".
pub fn power_state() -> Option<String> {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    let class = AnyClass::get(c"NSProcessInfo")?;
    // SAFETY: +[NSProcessInfo processInfo] and two property reads of it.
    let (thermal, low_power) = unsafe {
        let info: *mut AnyObject = msg_send![class, processInfo];
        if info.is_null() {
            return None;
        }
        let thermal: isize = msg_send![info, thermalState];
        let low_power: Bool = msg_send![info, isLowPowerModeEnabled];
        (thermal, low_power.as_bool())
    };
    let thermal = match thermal {
        0 => "nominal",
        1 => "fair",
        2 => "serious",
        3 => "critical",
        _ => "unknown",
    };
    Some(format!("thermal {thermal}, Low Power Mode {}", if low_power { "on" } else { "off" }))
}

pub fn zone_name() -> String {
    std::env::var("TZ").unwrap_or_default()
}

pub fn displays(_window: Option<isize>) -> Option<(Vec<DisplayLike>, Option<DisplayLike>)> {
    None
}
