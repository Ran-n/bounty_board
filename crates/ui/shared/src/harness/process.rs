/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.296071
+ Revised: 	2026/12/23 19:11:55.911677
*/

//! The process under test: started, found, asked, and always ended.

use super::{Launch, State, baseline, capture, find, launch::ERRORS, protocol::Protocol, scratch};
use image::RgbImage;
use std::{
    path::Path,
    process::{Child, ExitStatus},
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HWND, UI::HiDpi::GetDpiForWindow};

/// The app's log, in its data folder.
pub const MAIN_LOG: &str = "logs/bounty_board.log";
/// The log of warnings and errors alone, in the app's data folder.
pub const ERRORS_LOG: &str = "logs/bounty_board-errors.log";
/// Long waits: a busy machine is slow, and a test that gives up early reports a bug that isn't there.
const WINDOW_WAIT: Duration = Duration::from_secs(60);
const EXIT_WAIT: Duration = Duration::from_secs(120);
const STATE_WAIT: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(30);

/// The system's look, which a theme that has both follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Dark,
    Light,
}

/// Whether a window is on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Shown,
    Hidden,
}

/// A running window and the data folder it has to itself, which goes with it.
pub struct App {
    child: Child,
    home: tempfile::TempDir,
    protocol: Protocol,
}

impl App {
    /// Start `launch` in a scratch data folder of its own.
    pub fn start(launch: Launch) -> Self {
        Self::start_in(scratch(), launch)
    }

    /// Start `launch` in a data folder the test has filled.
    pub fn start_in(home: tempfile::TempDir, launch: Launch) -> Self {
        let (child, protocol) = spawn(home.path(), launch);
        Self {
            child,
            home,
            protocol,
        }
    }

    /// Start `launch` in a scratch data folder of its own and wait until it has drawn its first frame.
    pub fn drawn(launch: Launch) -> Self {
        let app = Self::start(launch);
        app.wait_for("the first frame", |state| state.frame() > 0);
        app.rest_pointer();
        app
    }

    /// The page of the calling test binary, once it has drawn its first frame ([`Launch::page`]).
    pub fn page(test: &str) -> Self {
        Self::drawn(Launch::page(test))
    }

    /// Start another copy on the same data folder and wait until it has ended by itself.
    pub fn second_launch(&self, launch: Launch) -> ExitStatus {
        let (mut child, _protocol) = spawn(self.home.path(), launch);
        wait_exit(&mut child).unwrap_or_else(|| {
            end(&mut child);
            panic!("the second launch is still running after {EXIT_WAIT:?}")
        })
    }

    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// The window, once there is one. It must be on a display at 100 %: every baseline and every coordinate is.
    pub fn window(&self) -> HWND {
        let deadline = Instant::now() + WINDOW_WAIT;
        loop {
            if let Some(window) = find::window_of(self.child.id()) {
                // SAFETY: a window of the process this test started.
                let dpi = unsafe { GetDpiForWindow(window) };
                assert_eq!(dpi, 96, "the UI tests need a main display at 100 % scale");
                return window;
            }
            assert!(
                Instant::now() < deadline,
                "no window after {WINDOW_WAIT:?}; {}",
                self.told()
            );
            std::thread::sleep(PAUSE);
        }
    }

    /// Whether the window is on the screen (cloaked or not) rather than hidden away, or gone. Unlike [`App::window`]
    /// it doesn't wait: ask it again until it says what the test waits for.
    pub fn shown(&self) -> bool {
        find::any_window_of(self.child.id()).is_some_and(find::is_shown)
    }

    /// Wait until the window is [`shown`](App::shown), or hidden away.
    pub fn wait_until(&self, seen: Seen) {
        let deadline = Instant::now() + WINDOW_WAIT;
        while self.shown() != (seen == Seen::Shown) {
            assert!(
                Instant::now() < deadline,
                "the window was never {seen:?}; {}",
                self.told()
            );
            std::thread::sleep(PAUSE);
        }
    }

    /// Whether the process is still running.
    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// The process's tray icon.
    pub fn tray(&self) -> super::Tray {
        super::Tray::of(self.child.id())
    }

    /// What the window shows now.
    pub fn state(&self) -> State {
        let answer = self.ask(&serde_json::json!({"command": "state"}));
        State::new(answer)
    }

    /// The state once `reached` holds of it; fails naming `what` when it doesn't come.
    pub fn wait_for(&self, what: &str, reached: impl Fn(&State) -> bool) -> State {
        let deadline = Instant::now() + STATE_WAIT;
        loop {
            let state = self.state();
            if reached(&state) {
                return state;
            }
            assert!(
                Instant::now() < deadline,
                "{what} never came; the window says {state:?}; {}",
                self.told()
            );
            std::thread::sleep(PAUSE);
        }
    }

    /// Hand gpui a shortcut such as `ctrl-a` (Ctrl, Shift and Alt can't be posted); a plain key is
    /// [`App::press`]'s.
    pub fn shortcut(&self, keys: &str) {
        self.ask(&serde_json::json!({"command": "key", "keys": keys}));
    }

    /// Make the window's inside this big, and wait until it is drawn so.
    pub fn resize(&self, width: f32, height: f32) {
        self.ask(&serde_json::json!({"command": "resize", "width": width, "height": height}));
        let asked = [f64::from(width), f64::from(height)];
        self.wait_for("the new size", |state| state.size() == asked);
    }

    /// Draw the window in `theme` (an ID of the catalogue), as the system's look asks for it, in `language`, and wait
    /// until a frame drawn so is on its way. Any frame after the one before would not do: one drawn between that and the
    /// look's request is of the old look, and a test reading the page then judged it.
    pub fn look(&self, theme: &str, appearance: Appearance, language: &str) {
        let appearance = match appearance {
            Appearance::Dark => "dark",
            Appearance::Light => "light",
        };
        self.ask(&serde_json::json!({
            "command": "look", "theme": theme, "appearance": appearance, "language": language,
        }));
        self.ask(&serde_json::json!({"command": "presented"}));
    }

    /// Put `text` on the window's own clipboard (never the user's) for the next paste.
    pub fn set_clipboard(&self, text: &str) {
        self.ask(&serde_json::json!({"command": "clipboard", "text": text}));
    }

    /// The next file dialog answers `path` instead of opening; without it the dialog is cancelled.
    pub fn will_save_to(&self, path: &Path) {
        self.ask(&serde_json::json!({"command": "save_to", "path": path}));
    }

    pub(super) fn ask(&self, request: &serde_json::Value) -> serde_json::Value {
        let answer = self.protocol.ask(request);
        answer.unwrap_or_else(|error| panic!("{error}; {}", self.told()))
    }

    /// The window as it looks with everything posted so far, once its pictures are read and it has stopped changing.
    pub fn picture(&self) -> RgbImage {
        // One still being read stands as still as one that is there.
        self.wait_for("every picture read", |state| {
            state.unread_pictures().is_empty()
        });
        capture::settled(self.window(), || {
            self.ask(&serde_json::json!({"command": "presented"}));
        })
    }

    /// Compare the window as it is drawn, once it has stopped changing, with the reviewed baseline `name` of the
    /// crate whose `env!("CARGO_MANIFEST_DIR")` is `crate_folder`.
    pub fn assert_looks(&self, crate_folder: &str, name: &str) {
        baseline::assert_matches(|| self.picture(), &baseline::path(crate_folder, name));
    }

    pub fn log(&self) -> String {
        // Not there yet is an empty log: every wait that needs a line fails by itself when it never comes.
        std::fs::read_to_string(self.home.path().join(MAIN_LOG)).unwrap_or_default()
    }

    /// The app's log of warnings and errors (Python's `data.errors()`): empty when nothing went wrong, or not written yet.
    pub fn errors(&self) -> String {
        std::fs::read_to_string(self.home.path().join(ERRORS_LOG)).unwrap_or_default()
    }

    /// What the process said of itself, for a test that fails: its log and its error output.
    fn told(&self) -> String {
        let errors = std::fs::read_to_string(self.home.path().join(ERRORS)).unwrap_or_default();
        format!("log:\n{}\nerror output:\n{errors}", self.log())
    }

    /// Wait until the log holds `text`.
    pub fn wait_for_log(&self, text: &str) {
        let deadline = Instant::now() + WINDOW_WAIT;
        while !self.log().contains(text) {
            assert!(
                Instant::now() < deadline,
                "the log never said {text:?}; {}",
                self.told()
            );
            std::thread::sleep(PAUSE);
        }
    }

    /// How it ended, once it has.
    pub fn exit(&mut self) -> ExitStatus {
        let status = wait_exit(&mut self.child);
        status.unwrap_or_else(|| panic!("still running after {EXIT_WAIT:?}; {}", self.told()))
    }

    /// Close the window's input, as the end of the test's own process would: the window quits by itself.
    pub fn let_go(&mut self) {
        self.protocol.close();
    }

    /// Close the window as its cross does, and check the process ended well.
    pub fn close(mut self) {
        self.post_close();
        let status = self.exit();
        assert!(status.success(), "{status}; {}", self.told());
    }

    /// [`App::close`], and its data folder for another start ([`App::start_in`]).
    pub fn close_and_keep(mut self) -> tempfile::TempDir {
        self.post_close();
        let status = self.exit();
        assert!(status.success(), "{status}; {}", self.told());
        let spare = super::scratch();
        std::mem::replace(&mut self.home, spare)
    }

    /// The process, for what only Windows tells of it.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for App {
    /// A failed test must not leave the app running.
    fn drop(&mut self) {
        end(&mut self.child);
    }
}

fn spawn(home: &Path, launch: Launch) -> (Child, Protocol) {
    let mut child = launch.on(home).spawn().expect("the app starts");
    let protocol = Protocol::over(&mut child);
    (child, protocol)
}

fn end(child: &mut Child) {
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn wait_exit(child: &mut Child) -> Option<ExitStatus> {
    let deadline = Instant::now() + EXIT_WAIT;
    loop {
        if let Some(status) = child.try_wait().expect("the process can be asked") {
            return Some(status);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(PAUSE);
    }
}
