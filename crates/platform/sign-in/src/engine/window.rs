/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.128212
+ Revised: 	2026/12/23 15:00:24.241938
*/

//! The engine's window, made with the Windows API: its class and messages, how it is shown (on screen, cloaked or
//! never), its title bar's drag and close from the page, and the monitors it can go on.

use super::proxy;
use crate::TARGET;
use crate::child::view::{EngineError, Flags, Showing, WindowSpec};
use bounty_board_core::stop::StopSignal;
use bounty_board_entries::Area;
use std::num::NonZeroIsize;
use std::sync::Once;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, TRUE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_SYSTEM_AWARE, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetCursorPos, GetMessageW, HTCAPTION, IDC_ARROW, LoadCursorW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, ShowWindow,
    TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_NCLBUTTONDOWN, WNDCLASSEXW, WS_MINIMIZEBOX,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU,
};
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};

/// Posted to the window when the work has a step for the engine.
pub(super) const WM_TASKS: u32 = WM_APP + 1;
const CLASS: &str = "BountyBoardWebWindow";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Positions in the system's scale, as the app's window has them (asked once; logged when Windows refuses).
pub(super) fn aware_of_dpi() {
    static ONCE: Once = Once::new();
    ONCE.call_once(set_dpi_awareness);
}

/// Asks Windows for the system's scale; a refusal (it was set already) only leaves it as it is, and is logged.
pub(crate) fn set_dpi_awareness() {
    // SAFETY: a constant context; a failure only leaves Windows' default, which is logged.
    if unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE) } == 0 {
        let error = std::io::Error::last_os_error();
        tracing::debug!(target: TARGET, "the window keeps Windows' DPI scaling: {error}");
    }
}

/// The engine's top-level window.
pub(crate) struct Parent(HWND);

impl Parent {
    /// A window for `spec`, not shown yet.
    pub(crate) fn create(spec: &WindowSpec, flags: &Flags) -> Result<Self, EngineError> {
        register_class();
        let class = wide(CLASS);
        let title = wide(&spec.title);
        let style = if spec.frameless {
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX
        } else {
            WS_OVERLAPPEDWINDOW
        };
        let a = spec.area;
        // SAFETY: the class is registered, the texts are NUL-terminated and live through the call.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                style,
                a.left,
                a.top,
                a.width,
                a.height,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(EngineError::new("OSError", std::io::Error::last_os_error()));
        }
        proxy::set_flags(hwnd, flags.clone());
        Ok(Self(hwnd))
    }

    pub(crate) fn hwnd(&self) -> isize {
        self.0 as isize
    }

    /// Shows the window as `showing` says.
    pub(crate) fn show(&self, showing: Showing) {
        match showing {
            Showing::Hidden => {}
            Showing::Shown => {
                // SAFETY: the window is open; the return value is whether it was visible before.
                unsafe { ShowWindow(self.0, SW_SHOWNORMAL) };
            }
            Showing::Cloaked => {
                let cloak = TRUE;
                // SAFETY: the window is open and `cloak` is the BOOL the attribute takes.
                let result = unsafe {
                    DwmSetWindowAttribute(self.0, DWMWA_CLOAK as u32, (&raw const cloak).cast(), 4)
                };
                if result != 0 {
                    tracing::error!(target: TARGET, "the test window could not be cloaked: {result:#x}; left hidden");
                    return;
                }
                // SAFETY: as above.
                unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
            }
        }
    }

    /// Closes a window that never got its web view.
    pub(crate) fn destroy(&self) {
        // SAFETY: the window is open and belongs to this thread.
        if unsafe { DestroyWindow(self.0) } == 0 {
            let error = std::io::Error::last_os_error();
            tracing::error!(target: TARGET, "could not close the window: {error}");
        }
    }
}

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
        // SAFETY: the window stays open while `self` is borrowed.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(register);
}

/// Registers the window class; a refusal (it is registered already) is logged.
pub(crate) fn register() {
    let class = wide(CLASS);
    let info = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(u32::MAX),
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(window_proc),
        // SAFETY: this program's own module and a system cursor.
        hInstance: unsafe { GetModuleHandleW(std::ptr::null()) },
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: `info` is filled in and its class name lives through the call.
    if unsafe { RegisterClassExW(&raw const info) } == 0 {
        let error = std::io::Error::last_os_error();
        tracing::error!(target: TARGET, "could not register the window class: {error}");
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TASKS => {
            proxy::run_tasks();
            0
        }
        WM_CLOSE => {
            // the first try only asks: the work clears the session, then closes the window itself
            if proxy::flags_of(hwnd).is_none_or(|flags| flags.closing()) {
                // SAFETY: the window is open and belongs to this thread.
                unsafe { DestroyWindow(hwnd) };
            }
            0
        }
        WM_DESTROY => {
            if let Some(flags) = proxy::flags_of(hwnd) {
                flags.gone();
            }
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: every other message goes to Windows' default handling with what it came with.
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

/// Runs the window's messages until it is gone, `closed` being set then: wry's cookie read runs messages of its own and
/// can take the `WM_QUIT` meant for this loop.
pub(super) fn run_messages(closed: &StopSignal) {
    // SAFETY: an empty message filled by GetMessageW.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: `message` is this thread's; 0 is WM_QUIT, -1 an error, which also ends the loop.
    while !closed.is_set()
        && unsafe { GetMessageW(&raw mut message, std::ptr::null_mut(), 0, 0) } > 0
    {
        // SAFETY: as GetMessageW filled it.
        unsafe {
            TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
}

/// The page's messages: `close` (its title bar's button) and `drag` (a press on the title bar).
pub(crate) fn ipc_handler(
    hwnd: isize,
    flags: Flags,
) -> impl Fn(wry::http::Request<String>) + 'static {
    move |request| match request.body().as_str() {
        "close" => flags.close_button(),
        "drag" => drag(hwnd as HWND),
        other => {
            tracing::warn!(target: TARGET, "the page sent an unknown message ({} characters)", other.len())
        }
    }
}

/// Lets the user drag the window by its own title bar, as by a system one; a drag the window can't start is logged.
pub(crate) fn drag(hwnd: HWND) {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: `at` is filled by GetCursorPos; the window belongs to this thread.
    let posted = unsafe {
        GetCursorPos(&raw mut at);
        ReleaseCapture();
        let packed = (at.x & 0xFFFF) | ((at.y & 0xFFFF) << 16);
        PostMessageW(
            hwnd,
            WM_NCLBUTTONDOWN,
            HTCAPTION as WPARAM,
            packed as LPARAM,
        )
    };
    if posted == 0 {
        let error = std::io::Error::last_os_error();
        tracing::error!(target: TARGET, "could not start dragging the window: {error}");
    }
}

/// `#rrggbb` as the engine's background colour.
pub(super) fn rgba(colour: &str) -> Option<(u8, u8, u8, u8)> {
    let hex = colour.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let part = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some((part(0)?, part(2)?, part(4)?, 255))
}

/// Every monitor, as a desktop area.
pub(super) fn screens() -> Vec<Area> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> i32 {
        // SAFETY: an empty structure with its size set, as GetMonitorInfoW wants.
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = u32::try_from(size_of::<MONITORINFO>()).unwrap_or(u32::MAX);
        // SAFETY: `found` is the vector `screens` passes, alive through the enumeration.
        let found = unsafe { &mut *(found as *mut Vec<Area>) };
        // SAFETY: a monitor Windows handed over, and the structure above.
        if unsafe { GetMonitorInfoW(monitor, &raw mut info) } != 0 {
            let r = info.rcMonitor;
            found.push(Area::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
        }
        TRUE
    }
    let mut found: Vec<Area> = Vec::new();
    // SAFETY: no device context or clip; the callback gets a pointer to `found`, alive through the call.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(each),
            (&raw mut found) as LPARAM,
        );
    }
    found
}
