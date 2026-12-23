/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 16:10:37.472260
+ Revised: 	2026/12/22 16:10:37.472260
*/

//! The Yes/No box the newer-data offer asks in: Windows' own, titled with the app, brought to the front.

use crate::failure;

/// A Yes/No box with a question mark, brought to the front (`MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND`).
pub const QUESTION_FLAGS: u32 = 0x4 | 0x20 | 0x1_0000;
/// What Windows' box answers when Yes is clicked (`IDYES`).
pub const YES: i32 = 6;

/// Asks the person a Yes/No question; `Err` says why it couldn't be asked.
pub trait Question {
    fn ask(&self, text: &str) -> Result<bool, String>;
}

/// Windows' own Yes/No box.
pub struct WindowsQuestion;

#[cfg(windows)]
impl Question for WindowsQuestion {
    fn ask(&self, text: &str) -> Result<bool, String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;
        ask_with(text, |text, title, flags| {
            // SAFETY: both strings are live, NUL-terminated UTF-16 buffers for the whole call; no owner window.
            unsafe { MessageBoxW(std::ptr::null_mut(), text, title, flags) }
        })
    }
}

#[cfg(not(windows))]
impl Question for WindowsQuestion {
    fn ask(&self, _text: &str) -> Result<bool, String> {
        Err("this system has no message box".to_owned())
    }
}

/// Ask `message_box` (Windows' `MessageBoxW`, given the text, the title and [`QUESTION_FLAGS`]); it answers 0 when it
/// couldn't show the box, [`YES`] when Yes was clicked.
pub fn ask_with(
    text: &str,
    message_box: impl Fn(*const u16, *const u16, u32) -> i32,
) -> Result<bool, String> {
    let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(failure::TITLE));
    match message_box(text.as_ptr(), title.as_ptr(), QUESTION_FLAGS) {
        0 => Err(std::io::Error::last_os_error().to_string()),
        answer => Ok(answer == YES),
    }
}
