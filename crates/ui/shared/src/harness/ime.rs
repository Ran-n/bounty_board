/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 11:58:52.966869
+ Revised: 	2026/12/21 12:37:02.222646
*/

//! An input method's own switch, turned for one `desktop_real` test: on, in the language's own letters (Hiragana for
//! Japanese), whatever mode the user left it in, and back as it was when the test ends (passed or failed). Asked of
//! the window's input method window, which answers another process's `WM_IME_CONTROL`. The `KANJI` key would only
//! flip the switch: where the user's input method starts on, it would turn it off, and the test would type plain
//! letters.

use super::App;
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::Ime::{
            IMC_SETCONVERSIONMODE, IMC_SETOPENSTATUS, IME_CMODE_FULLSHAPE, IME_CMODE_KATAKANA,
            IME_CMODE_NATIVE, IME_CMODE_ROMAN, ImmGetDefaultIMEWnd,
        },
        WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_IME_CONTROL},
    },
};

/// `IMC_GETCONVERSIONMODE` and `IMC_GETOPENSTATUS`, which `windows-sys` leaves out.
const IMC_GETCONVERSIONMODE: usize = 0x0001;
const IMC_GETOPENSTATUS: usize = 0x0005;
/// How long the input method window may take to answer.
const ANSWER_WAIT: u32 = 2000;
/// How long the switch may take to turn.
const TURN_WAIT: Duration = Duration::from_secs(5);
/// How often the switch is looked at while waiting.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// The input method of a window, turned on for a test; dropping it turns it back as it was.
pub struct InputMethodOn<'a> {
    app: &'a App,
    /// Whether it was on, and in which mode.
    before: (usize, usize),
}

impl App {
    /// Turn this window's input method on, typing in the language's own letters, and wait until it is. Needs the
    /// window's input language to be one with an input method (`input_language`). For `desktop_real` tests only.
    pub fn input_method_on(&self) -> InputMethodOn<'_> {
        let ime = ime_window(self);
        let before = (
            ask(ime, IMC_GETOPENSTATUS, 0),
            ask(ime, IMC_GETCONVERSIONMODE, 0),
        );
        let on = InputMethodOn { app: self, before };
        // The language's own letters, full width, not Katakana, typed in romaji; the rest of the mode as it was.
        let wanted = IME_CMODE_NATIVE | IME_CMODE_FULLSHAPE | IME_CMODE_ROMAN;
        let native = (before.1 as u32 | wanted) & !IME_CMODE_KATAKANA;
        if let Err(failure) = turn(ime, (1, native as isize)) {
            panic!("{failure}");
        }
        on
    }
}

impl InputMethodOn<'_> {
    /// Turn the input method off now, failing when it won't; dropped later, it is set back as it was.
    pub fn off(&self) {
        let ime = ime_window(self.app);
        let mode = ask(ime, IMC_GETCONVERSIONMODE, 0) as isize;
        if let Err(failure) = turn(ime, (0, mode)) {
            panic!("{failure}");
        }
    }
}

impl Drop for InputMethodOn<'_> {
    fn drop(&mut self) {
        let (open, mode) = self.before;
        let back = turn(ime_window(self.app), (open as isize, mode as isize));
        if let Err(failure) = back {
            // A drop during a failed test must not panic again: the failure is told on stderr, as tests tell theirs.
            eprintln!("the input method was not set back as it was: {failure}");
        }
    }
}

/// The window's input method window, which takes the input method's commands.
fn ime_window(app: &App) -> HWND {
    // SAFETY: a window of the process this test started.
    let ime = unsafe { ImmGetDefaultIMEWnd(app.window()) };
    assert!(!ime.is_null(), "the window has no input method window");
    ime
}

/// Set the switch and the mode, `(open, mode)`, then wait until the switch says so.
fn turn(ime: HWND, (open, mode): (isize, isize)) -> Result<(), String> {
    send(ime, IMC_SETCONVERSIONMODE as usize, mode)?;
    send(ime, IMC_SETOPENSTATUS as usize, open)?;
    let deadline = Instant::now() + TURN_WAIT;
    while ask(ime, IMC_GETOPENSTATUS, 0) != open as usize {
        if Instant::now() >= deadline {
            return Err(format!(
                "the input method would not turn {}",
                if open == 0 { "off" } else { "on" }
            ));
        }
        std::thread::sleep(LOOK_EVERY);
    }
    Ok(())
}

/// What the input method answers to `command`; failing when it doesn't answer.
fn ask(ime: HWND, command: usize, value: isize) -> usize {
    send(ime, command, value).unwrap_or_else(|failure| panic!("{failure}"))
}

fn send(ime: HWND, command: usize, value: isize) -> Result<usize, String> {
    let mut answer = 0;
    // SAFETY: the input method window of a window this test started; `answer` outlives the call.
    let sent = unsafe {
        SendMessageTimeoutW(
            ime,
            WM_IME_CONTROL,
            command,
            value,
            SMTO_ABORTIFHUNG,
            ANSWER_WAIT,
            &raw mut answer,
        )
    };
    if sent == 0 {
        return Err(format!(
            "the input method did not answer: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(answer)
}
