/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:13:57.590725
+ Revised: 	2026/12/21 21:13:57.590725
*/

//! The version of Windows the app runs on, as the log's header and the diagnostics name it: what Python's
//! `platform.version()` gives (`10.0.19045`), read with `RtlGetVersion`, which no compatibility shim alters (as
//! `GetVersionExW` is for a program that names no Windows in its manifest).

#[cfg(windows)]
const TARGET: &str = "bounty_board::os_version";

/// `10.0.19045`; `None` when Windows doesn't say (logged) or off Windows.
#[cfg(windows)]
pub fn windows_version() -> Option<String> {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: u32::try_from(size_of::<OSVERSIONINFOW>()).unwrap_or(u32::MAX),
        dwMajorVersion: 0,
        dwMinorVersion: 0,
        dwBuildNumber: 0,
        dwPlatformId: 0,
        szCSDVersion: [0; 128],
    };
    // SAFETY: `info` is a writable OSVERSIONINFOW whose size field says how large it is.
    let status = unsafe { RtlGetVersion(&raw mut info) };
    said(status, &info)
}

#[cfg(windows)]
fn said(
    status: i32,
    info: &windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW,
) -> Option<String> {
    if status != 0 {
        tracing::error!(target: TARGET, "Windows didn't say its version: status {status:#x}");
        return None;
    }
    let (major, minor, build) = (info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber);
    Some(format!("{major}.{minor}.{build}"))
}

/// Off Windows there is no Windows version to tell.
#[cfg(not(windows))]
pub fn windows_version() -> Option<String> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::{said, windows_version};
    use bounty_board_core::log_capture::logs_at;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

    #[test]
    fn unit_the_version_is_three_numbers_from_windows_ten_on() {
        let version = windows_version().expect("Windows says its version");
        let parts: Vec<u32> = version
            .split('.')
            .map(|part| part.parse().expect("a number"))
            .collect();
        assert_eq!(parts.len(), 3, "{version}");
        assert!(parts[0] >= 10 && parts[2] >= 17763, "{version}");
    }

    #[test]
    fn unit_a_version_windows_does_not_give_is_logged_and_none() {
        // SAFETY: OSVERSIONINFOW is plain data, all zeros a valid value.
        let info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
        let (version, log) = logs_at(tracing::Level::ERROR, || said(-1_073_741_823, &info));
        assert_eq!(version, None);
        assert!(
            log.contains("Windows didn't say its version: status 0xc0000001"),
            "{log}"
        );
    }
}
