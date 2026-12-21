/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:01.932911
+ Revised: 	2026/12/21 14:48:08.700631
*/

//! A failure to start, said where the person can see it (`adapters/windows/startup_error.py` and
//! `tell_start_failed` in `__main__.py`). A release build has no console, so when nothing reads its error output (it
//! was started from a shortcut, Explorer or the logon entry) an error box titled with the app says it instead; a run
//! whose error output is read (a terminal, a script, a test) gets no box that would wait.

use std::io::{self, Write};

const TARGET: &str = "bounty_board::startup";
/// The box's title.
pub const TITLE: &str = "Bounty Board";
/// An error box, brought to the front (`MB_ICONERROR | MB_SETFOREGROUND`).
pub const FLAGS: u32 = 0x10 | 0x1_0000;

/// Why a run ended before its window was there: the log has `reason`, and the person is told `told` (translated;
/// `None` says the reason is in the log folder). A failure once the window exists is a panic, which the crash hook logs
/// and no box follows, as Python showed none once its window existed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub reason: String,
    pub told: Option<String>,
}

impl Failure {
    /// A failure to start whose reason is in the log.
    pub fn start(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            told: None,
        }
    }
}

/// Shows a start-up failure in a box; `Err` says why it couldn't be shown.
pub trait ErrorBox {
    fn show(&self, text: &str) -> Result<(), String>;
}

/// Windows' own message box.
pub struct WindowsBox;

#[cfg(windows)]
impl ErrorBox for WindowsBox {
    fn show(&self, text: &str) -> Result<(), String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;
        show_with(text, |text, title, flags| {
            // SAFETY: both strings are live, NUL-terminated UTF-16 buffers for the whole call; no owner window.
            unsafe { MessageBoxW(std::ptr::null_mut(), text, title, flags) }
        })
    }
}

#[cfg(not(windows))]
impl ErrorBox for WindowsBox {
    fn show(&self, _text: &str) -> Result<(), String> {
        Err("this system has no message box".to_owned())
    }
}

/// Ask `message_box` (Windows' `MessageBoxW`, given the text, the title and [`FLAGS`]) for the box; it answers 0
/// when it couldn't show one.
pub fn show_with(
    text: &str,
    message_box: impl Fn(*const u16, *const u16, u32) -> i32,
) -> Result<(), String> {
    let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(TITLE));
    if message_box(text.as_ptr(), title.as_ptr(), FLAGS) == 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    Ok(())
}

/// Show `text` in `error_box`; a box that can't be shown is logged with the text instead.
pub fn show(error_box: &dyn ErrorBox, text: &str) {
    if let Err(error) = error_box.show(text) {
        tracing::error!(target: TARGET, "the start-up error could not be shown ({error}): {text}");
    }
}

/// Write `message` to the error output, and show `told` (or `message`) in a box when nothing reads that output.
pub fn report(message: &str, told: Option<&str>) {
    report_to(message, told, error_output_is_read(), &WindowsBox);
}

/// [`report`], with whether the error output is read and the box to show it in.
pub fn report_to(message: &str, told: Option<&str>, read: Reading, error_box: &dyn ErrorBox) {
    if let Err(error) = writeln!(io::stderr(), "{message}") {
        tracing::debug!(target: TARGET, %error, "the error output could not be written");
    }
    if read == Reading::Unread {
        show(error_box, told.unwrap_or(message));
    }
}

/// Whether anything reads the error output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// A console, a file or a pipe: a run from a terminal, a script or a test.
    Read,
    /// Nothing: a release build started from a shortcut, Explorer or the logon entry.
    Unread,
}

/// Whether the error output leads anywhere: a console, a file or a pipe.
pub fn error_output_is_read() -> Reading {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        if io::stderr().as_raw_handle().is_null() {
            return Reading::Unread;
        }
    }
    Reading::Read
}

#[cfg(test)]
pub(crate) mod tests;
