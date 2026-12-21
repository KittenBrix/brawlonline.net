//! What system.txt (the bug report's and the logs zip's) reads of the PC: the CPUs, the memory, the
//! date's zone name and the screens.
//!
//! Windows: the CPU's name is the registry's ProcessorNameString as it is (trailing spaces kept,
//! as libuv reads it) and the count Windows' processors; the memory is GlobalMemoryStatusEx's
//! total; the screens are Windows' monitors in their order, each with its DIP size (pixels over
//! the scale, rounded up: Chromium's enclosing rectangle), its scale and its refresh rate. The
//! zone name is Windows' (ICU, which a JavaScript date uses, names some zones otherwise).

/// A screen as `ppo-main`'s `DisplayLike` takes it.
pub use ppo_main::drawing_info::DisplayLike;

/// A length in DIPs, as Chromium's ScreenWin gets it: the pixel span `[origin, origin + pixels)` in
/// the virtual screen scaled down and enclosed (`gfx::ScaleToEnclosingRect`), so the length
/// depends on where the span starts: a 1920 x 1080 screen at pixel (3640, 139) at 150 % is
/// 1281 x 721 DIPs, its 1020 high work area 681.
pub fn dip_length(origin: i32, pixels: i32, scale: f64) -> f64 {
    let snap = |v: f64, up: bool| {
        // (A quotient a hair off a whole number by rounding is that number.)
        if (v - v.round()).abs() < 1e-9 {
            v.round()
        } else if up {
            v.ceil()
        } else {
            v.floor()
        }
    };
    let start = snap(f64::from(origin) / scale, false);
    let end = snap(f64::from(origin + pixels) / scale, true);
    end - start
}

#[cfg(windows)]
mod platform {
    use super::{dip_length, DisplayLike};
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFO,
        MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows::Win32::System::SystemInformation::{GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO};
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    /// `os.cpus()`: the first one's model and how many there are.
    pub fn cpus() -> (Option<String>, usize) {
        let mut info = SYSTEM_INFO::default();
        // SAFETY: one out value.
        unsafe { GetSystemInfo(&mut info) };
        let mut buffer = [0u16; 256];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: a buffer and its size in bytes.
        let read = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
                &HSTRING::from("ProcessorNameString"),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        let model = read.is_ok().then(|| {
            let len = (size as usize / 2).saturating_sub(1).min(buffer.len());
            String::from_utf16_lossy(&buffer[..len]).trim_end_matches('\0').to_string()
        });
        (model, info.dwNumberOfProcessors as usize)
    }

    /// `os.totalmem()`.
    pub fn total_memory() -> f64 {
        let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: one out value with its size set.
        match unsafe { GlobalMemoryStatusEx(&mut status) } {
            Ok(()) => status.ullTotalPhys as f64,
            Err(_) => 0.0,
        }
    }

    /// The zone's name for now, standard or daylight, as Windows names it.
    pub fn zone_name() -> String {
        let mut info = TIME_ZONE_INFORMATION::default();
        // SAFETY: one out value.
        let which = unsafe { GetTimeZoneInformation(&mut info) };
        let name: &[u16] = if which == 2 { &info.DaylightName } else { &info.StandardName };
        let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        String::from_utf16_lossy(&name[..len])
    }

    fn display(monitor: HMONITOR) -> Option<DisplayLike> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: a MONITORINFOEXW with its size set; plain queries.
        unsafe {
            if !GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
                return None;
            }
            let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let scale = f64::from(dpi_x) / 96.0;
            let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
            let frequency = EnumDisplaySettingsW(PCWSTR(info.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool().then(|| f64::from(mode.dmDisplayFrequency));
            let r: RECT = info.monitorInfo.rcMonitor;
            // An id of the screen's device name (a hash: the id is only compared).
            let device_len = info.szDevice.iter().position(|c| *c == 0).unwrap_or(info.szDevice.len());
            let id = info.szDevice[..device_len].iter().fold(2_166_136_261u32, |h, c| (h ^ u32::from(*c)).wrapping_mul(16_777_619));
            Some(DisplayLike { id: f64::from(id), width: dip_length(r.left, r.right - r.left, scale), height: dip_length(r.top, r.bottom - r.top, scale), scale_factor: scale, display_frequency: frequency })
        }
    }

    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> windows::core::BOOL {
        let list = &mut *(list.0 as *mut Vec<HMONITOR>);
        list.push(monitor);
        true.into()
    }

    /// Every display, and the display of `window` (the first visible window's).
    pub fn displays(window: Option<isize>) -> Option<(Vec<DisplayLike>, Option<DisplayLike>)> {
        let mut monitors: Vec<HMONITOR> = Vec::new();
        // SAFETY: the callback fills the list given as its LPARAM, during the call.
        let listed = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut monitors as *mut Vec<HMONITOR> as isize)) };
        if !listed.as_bool() {
            return None;
        }
        let all: Vec<DisplayLike> = monitors.into_iter().filter_map(display).collect();
        // SAFETY: a window handle of this process (or nothing).
        let own = window.and_then(|hwnd| display(unsafe { MonitorFromWindow(HWND(hwnd as *mut std::ffi::c_void), MONITOR_DEFAULTTONEAREST) }));
        Some((all, own))
    }
}

#[cfg(target_os = "linux")]
mod platform {
    pub use crate::linux::system::{cpus, displays, total_memory, zone_name};
}

#[cfg(target_os = "macos")]
mod platform {
    pub use crate::mac::system::{cpus, displays, total_memory, zone_name};
}

// iOS and iPadOS: the sysctls Darwin has there too. The CPU line names the device's model
// ("iPad12,1", the iPad 9th generation): iOS has no CPU brand string, and the model says which chip.
#[cfg(target_os = "ios")]
mod platform {
    use super::DisplayLike;
    use std::ffi::CString;

    /// `sysctlbyname` of a string value.
    pub(super) fn sysctl_string(name: &str) -> Option<String> {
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

    /// "iPadOS 17.6.1 (iPad12,1)" or "iOS 18.2 (iPhone15,2)": the version as Settings shows it
    /// (`kern.osproductversion`), else the Darwin kernel's ("iPadOS (Darwin 23.6.0)").
    pub fn operating_system() -> String {
        let model = device_model();
        let name = if model.as_deref().is_some_and(|m| m.starts_with("iPad")) { "iPadOS" } else { "iOS" };
        let version = sysctl_string("kern.osproductversion")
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
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos", target_os = "ios")))]
mod platform {
    // Not built. `os.cpus()` and `os.totalmem()` would read /proc or sysctl as libuv does.
    use super::DisplayLike;

    pub fn cpus() -> (Option<String>, usize) {
        (None, std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1))
    }

    pub fn total_memory() -> f64 {
        0.0
    }

    pub fn zone_name() -> String {
        iana_time_zone_name()
    }

    fn iana_time_zone_name() -> String {
        std::env::var("TZ").unwrap_or_default()
    }

    pub fn displays(_window: Option<isize>) -> Option<(Vec<DisplayLike>, Option<DisplayLike>)> {
        None
    }
}

pub use platform::{cpus, displays, total_memory, zone_name};
#[cfg(target_os = "ios")]
pub use platform::{operating_system, power_state};

/// `new Date().toString()`.
pub fn date_string() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0);
    ppo_main::setup::js_date_string(now, &zone_name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dip_length_is_the_enclosing_span_of_the_scaled_pixels() {
        // A 150 % screen at pixel (3640, 139), 1920 x 1080, its work area 1020 high: 1281 x 721,
        // work area height 681 (recorded reference).
        assert_eq!(dip_length(3640, 1920, 1.5), 1281.0);
        assert_eq!(dip_length(139, 1080, 1.5), 721.0);
        assert_eq!(dip_length(139, 1020, 1.5), 681.0);
        // The same screen at the origin would be 1280 x 720.
        assert_eq!(dip_length(0, 1920, 1.5), 1280.0);
        assert_eq!(dip_length(-2560, 2560, 1.0), 2560.0);
        assert_eq!(dip_length(0, 2560, 1.0), 2560.0);
    }

    /// The answers recorded on one PC (four screens, one at 150 %), as reference.
    #[cfg(windows)]
    #[test]
    #[ignore = "answers of one PC: run by hand on it"]
    fn the_pc_s_answers_are_the_ones_recorded_on_it() {
        assert_eq!(cpus(), (Some("AMD Ryzen 7 9800X3D 8-Core Processor           ".to_string()), 16));
        assert_eq!(total_memory(), 68_274_200_576.0);
        // The launcher is per-monitor DPI aware (Tauri's manifest); a test program is not, and
        // Windows would give it every screen at 96 DPI.
        // SAFETY: changes this thread's own DPI awareness.
        unsafe {
            use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let (all, _) = displays(None).unwrap();
        let shown: Vec<String> = all.iter().map(|d| format!("{}x{}@{}:{:?}", d.width, d.height, d.scale_factor, d.display_frequency)).collect();
        assert_eq!(shown, ["2560x1440@1:Some(144.0)", "1080x2560@1:Some(75.0)", "2560x1440@1:Some(240.0)", "1281x721@1.5:Some(60.0)"]);
        assert!(["Eastern Standard Time", "Eastern Daylight Time"].contains(&zone_name().as_str()));
    }

    #[test]
    fn the_date_s_text_ends_with_the_zone_s_name() {
        let text = date_string();
        assert!(text.ends_with(&format!("({})", zone_name())), "{text}");
        assert!(text.contains(" GMT"), "{text}");
    }
}
