/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 12:00:42.769415
+ Revised: 	2026/12/23 19:14:01.184578
*/

//! The screens and window frames as Windows tells them: what gpui keeps to itself.

use super::{Screen, TARGET};
use bounty_board_settings::{Border, Frame};
use windows_sys::Win32::Foundation::{LPARAM, RECT, TRUE};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MONITORINFOF_PRIMARY, WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW,
};

/// Windows' DPI at 100 %.
const BASE_DPI: f64 = 96.0;

/// The frame Windows gives a window of gpui's kind (a title bar, borders to resize it by) on a screen of `scale`.
pub fn border_at(scale: f64) -> Border {
    let mut rect = RECT::default();
    let dpi = dpi_of(scale);
    // SAFETY: a rectangle that outlives the call.
    let adjusted = unsafe {
        AdjustWindowRectExForDpi(&raw mut rect, WS_OVERLAPPEDWINDOW, 0, WS_EX_APPWINDOW, dpi)
    };
    if adjusted == 0 {
        let error = std::io::Error::last_os_error();
        tracing::warn!(target: TARGET, %error, "the window's frame at {scale}x is unknown: none counted");
        return Border::default();
    }
    Border::split(rect.right - rect.left, rect.bottom - rect.top, scale)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a screen's DPI is a small positive whole number"
)]
fn dpi_of(scale: f64) -> u32 {
    (scale * BASE_DPI).round() as u32
}

/// Every connected screen as Windows lists it, gpui's names not yet beside them.
pub fn listed() -> Vec<Screen> {
    let mut found: Vec<Screen> = Vec::new();
    let gathered = LPARAM::try_from(std::ptr::from_mut(&mut found).addr()).unwrap_or_default();
    // SAFETY: the callback only runs within the call, while `found` is borrowed for it.
    if unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(gather),
            gathered,
        )
    } == 0
    {
        let error = std::io::Error::last_os_error();
        tracing::warn!(target: TARGET, %error, "Windows didn't list the monitors");
    }
    found
}

/// Adds the monitor `handle` to the list `gathered` points at (`listed`'s).
unsafe extern "system" fn gather(handle: HMONITOR, _: HDC, _: *mut RECT, gathered: LPARAM) -> i32 {
    // SAFETY: `listed` passes its list, borrowed for the call this runs in.
    let found = unsafe {
        &mut *std::ptr::with_exposed_provenance_mut::<Vec<Screen>>(gathered.cast_unsigned())
    };
    if let Some(screen) = screen(handle) {
        found.push(screen);
    }
    TRUE
}

/// The monitor `handle`, in its own scale; `None` (logged) when Windows doesn't describe it.
fn screen(handle: HMONITOR) -> Option<Screen> {
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
        ..MONITORINFO::default()
    };
    let (mut dpi, mut unused) = (0, 0);
    // SAFETY: a monitor Windows just listed, and answers that outlive the calls.
    let described = unsafe { GetMonitorInfoW(handle, &raw mut info) } != 0
        && unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut unused) }
            == 0;
    if !described {
        tracing::warn!(target: TARGET, "a monitor Windows listed can't be described: passed over");
        return None;
    }
    let scale = f64::from(dpi) / BASE_DPI;
    let scaled = |rect: &RECT| Frame {
        left: f64::from(rect.left) / scale,
        top: f64::from(rect.top) / scale,
        width: f64::from(rect.right - rect.left) / scale,
        height: f64::from(rect.bottom - rect.top) / scale,
    };
    Some(Screen {
        area: scaled(&info.rcMonitor),
        work: scaled(&info.rcWork),
        scale,
        border: border_at(scale),
        main: info.dwFlags & MONITORINFOF_PRIMARY != 0,
        display: None,
    })
}
