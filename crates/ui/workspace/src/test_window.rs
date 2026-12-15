/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.765764
+ Revised: 	2026/12/15 10:34:29.964641
*/

//! Keeps the window of a `--test-driver` run off the user's screen.
//!
//! The rendered tests start the real application while the user keeps working, so its window is
//! cloaked by DWM: it is still composed and painted, so `PrintWindow` captures and posted messages
//! work as before, but it never shows on the screen, in the taskbar or in Alt+Tab, and never takes
//! the foreground. Set [`SHOW_WINDOW_ENV`] to `1` to watch a run.

/// Set to `1` to see the application's window while the rendered tests drive it.
pub const SHOW_WINDOW_ENV: &str = "BOUNTY_BOARD_SHOW_TEST_WINDOW";

/// Who drives this run: the UI test driver (`--test-driver`), or a person at the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    TestDriver,
    Person,
}

/// `--test-driver` on the command line reads as the test driver running the window.
impl From<bool> for Runner {
    fn from(test_driver: bool) -> Self {
        if test_driver {
            Self::TestDriver
        } else {
            Self::Person
        }
    }
}

/// Whether a test-driver run keeps its window hidden (see [`SHOW_WINDOW_ENV`]).
pub fn hidden(runner: Runner, show: Option<&std::ffi::OsStr>) -> bool {
    runner == Runner::TestDriver && show.is_none_or(|value| value != "1")
}

/// Whether the window takes the keyboard: a test driver's must not take it from whoever is at the machine.
pub fn takes_focus(runner: Runner) -> bool {
    runner == Runner::Person
}

/// Cloaks every top-level window this thread creates from now on, when the run asks for it.
pub fn hide_if_asked(runner: Runner) {
    if !hidden(runner, std::env::var_os(SHOW_WINDOW_ENV).as_deref()) {
        return;
    }
    if let Err(error) = platform::hide_windows_of_this_thread() {
        tracing::error!(target: "bounty_board::window", %error, "Test window could not be hidden");
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            CWPSTRUCT, CallNextHookEx, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, SWP_NOACTIVATE,
            SetWindowLongPtrW, SetWindowsHookExW, WH_CALLWNDPROC, WINDOWPOS, WM_CREATE,
            WM_SHOWWINDOW, WM_WINDOWPOSCHANGING, WS_CHILD, WS_EX_NOACTIVATE,
        },
    };

    /// Cloaks each top-level window of this thread as it is shown, before its first frame
    /// reaches the screen, and keeps it from ever becoming the active
    /// window, so the keyboard stays with whoever is at the machine. The hook stays for the life
    /// of the process.
    pub fn hide_windows_of_this_thread() -> Result<(), String> {
        // SAFETY: a hook procedure in this module, for this thread only.
        let hook = unsafe {
            SetWindowsHookExW(
                WH_CALLWNDPROC,
                Some(watch),
                std::ptr::null_mut(),
                GetCurrentThreadId(),
            )
        };
        if hook.is_null() {
            return Err(format!(
                "SetWindowsHookEx failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    unsafe extern "system" fn watch(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // A non-negative code carries a message about to reach a window procedure.
        if code >= 0 {
            // SAFETY: for WH_CALLWNDPROC, `lparam` points to the CWPSTRUCT of the message.
            let message = unsafe { &*(lparam as *const CWPSTRUCT) };
            // SAFETY: a window handle Windows is delivering a message to.
            let style = unsafe { GetWindowLongPtrW(message.hwnd, GWL_STYLE) } as u32;
            if style & WS_CHILD == 0 {
                hide(message);
            }
        }
        // SAFETY: passes the message on, as every hook must.
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    /// What a top-level window of a hidden run gets for `message`: cloaked as it is shown (DWM
    /// refuses a window still in `WM_CREATE` with `E_HANDLE`, and nothing reaches the screen
    /// before it is shown), never activated by being created, shown or moved.
    fn hide(message: &CWPSTRUCT) {
        let showing = message.message == WM_SHOWWINDOW && message.wParam != 0;
        if message.message == WM_CREATE {
            never_activate(message.hwnd);
        }
        if showing && let Err(error) = cloak(message.hwnd) {
            tracing::error!(target: "bounty_board::window", %error, "Test window could not be cloaked");
        }
        if message.message == WM_WINDOWPOSCHANGING {
            // SAFETY: for WM_WINDOWPOSCHANGING, `lParam` points to the WINDOWPOS the window
            // procedure receives next; flags set here are the ones Windows applies.
            let position = unsafe { &mut *(message.lParam as *mut WINDOWPOS) };
            position.flags |= SWP_NOACTIVATE;
        }
    }

    /// Showing the window (GPUI does it with `SetWindowPlacement`) or clicking it must not make
    /// it the foreground window.
    fn never_activate(hwnd: HWND) {
        // SAFETY: a window handle of this thread; only its extended style changes.
        unsafe {
            let extended = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, extended | WS_EX_NOACTIVATE as isize);
        }
    }

    fn cloak(hwnd: HWND) -> Result<(), String> {
        let on: i32 = 1;
        // SAFETY: a window handle of this thread and a BOOL of the size given.
        let result = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_CLOAK as u32,
                (&raw const on).cast(),
                size_of::<i32>() as u32,
            )
        };
        if result < 0 {
            return Err(format!(
                "DwmSetWindowAttribute(DWMWA_CLOAK) failed: {result:#x}"
            ));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    /// Rendered tests exist for Windows only; elsewhere the window is left as it is.
    pub fn hide_windows_of_this_thread() -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Runner, hidden};
    use std::ffi::OsStr;

    #[test]
    fn unit_only_a_test_driver_run_hides_its_window_unless_asked_to_show_it() {
        assert!(hidden(Runner::TestDriver, None));
        assert!(hidden(Runner::TestDriver, Some(OsStr::new("0"))));
        assert!(!hidden(Runner::TestDriver, Some(OsStr::new("1"))));
        assert!(!hidden(Runner::Person, None));
    }
}
