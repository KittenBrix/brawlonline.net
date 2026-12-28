//! Android: what system.txt reads of the device (host/system.rs), from the system's properties and libc.

use crate::host::system::DisplayLike;
use std::ffi::{CStr, CString};

/// A system property ("ro.build.version.release"). None: not set, or not for an app to read.
fn property(name: &str) -> Option<String> {
    let name = CString::new(name).ok()?;
    let mut value = [0u8; libc::PROP_VALUE_MAX as usize + 1];
    // SAFETY: a buffer of the size the call asks for, which it ends with a NUL.
    unsafe { libc::__system_property_get(name.as_ptr(), value.as_mut_ptr().cast()) };
    let value = CStr::from_bytes_until_nul(&value).ok()?.to_string_lossy().into_owned();
    Some(value).filter(|value| !value.is_empty())
}

/// "16".
pub fn os_version() -> Option<String> {
    property("ro.build.version.release")
}

/// "Android 16 (samsung SM-S928U)".
pub fn operating_system() -> String {
    let device: Vec<String> = ["ro.product.manufacturer", "ro.product.model"].into_iter().filter_map(property).collect();
    let mut text = format!("Android {}", os_version().unwrap_or_default()).trim_end().to_owned();
    if !device.is_empty() {
        text.push_str(&format!(" ({})", device.join(" ")));
    }
    text
}

/// The chip ("QTI SM8650").
pub fn cpus() -> (Option<String>, usize) {
    let chip: Vec<String> = ["ro.soc.manufacturer", "ro.soc.model"].into_iter().filter_map(property).collect();
    let count = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    (Some(chip.join(" ")).filter(|chip| !chip.is_empty()), count)
}

pub fn total_memory() -> f64 {
    // SAFETY: two questions about the system.
    let (pages, size) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
    (pages.max(0) as f64) * (size.max(0) as f64)
}

pub fn power_state() -> Option<String> {
    None
}

/// "America/Los_Angeles".
pub fn zone_name() -> String {
    property("persist.sys.timezone").unwrap_or_default()
}

pub fn displays(_window: Option<isize>) -> Option<(Vec<DisplayLike>, Option<DisplayLike>)> {
    None
}
