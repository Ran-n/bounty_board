/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.842688
+ Revised: 	2026/12/15 10:34:28.965075
*/

//! Starting the app, finding its window, and reading what it logged.

use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GWL_STYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible, PostMessageW, SendMessageW, WS_CHILD,
    },
};

/// `CREATE_NO_WINDOW`: a development build is a console program, and no console window may open on the
/// user's screen.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const EXE: &str = env!("CARGO_BIN_EXE_bounty-board");
pub const MAIN_LOG: &str = "logs/bounty_board.log";
const WINDOW_WAIT: Duration = Duration::from_secs(30);
const EXIT_WAIT: Duration = Duration::from_secs(15);

/// A running copy of the app, on a data folder of its own that goes with it.
pub struct App {
    pub child: Child,
    pub home: tempfile::TempDir,
}

/// The folder scratch folders are made in, under the shared `Public` profile.
const SCRATCH_ROOT: &str = "bounty-board-tests";

/// A new scratch folder outside the user's profile, deleted when dropped.
///
/// The system temporary folder is inside the profile on Windows (`C:\Users\<name>\AppData\Local\Temp`), so
/// its path names the user, and the app shows and logs its data folder. The shared `Public` profile is
/// writable by every user and names nobody.
pub fn scratch() -> tempfile::TempDir {
    let public = std::env::var_os("PUBLIC")
        .map(PathBuf::from)
        .filter(|public| public.is_dir());
    let root = public
        .expect("PUBLIC names the shared profile folder")
        .join(SCRATCH_ROOT);
    std::fs::create_dir_all(&root).expect("the scratch root");
    let scratch = tempfile::tempdir_in(&root).expect("a scratch folder");
    let shown = scratch.path().to_string_lossy().to_lowercase();
    for term in personal_terms() {
        assert!(
            !shown.contains(&term),
            "the scratch folder {shown} would show who runs the tests"
        );
    }
    scratch
}

/// What would identify whoever runs the tests: their account name and their profile folder's.
fn personal_terms() -> Vec<String> {
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let folder = profile
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    [std::env::var("USERNAME").ok(), folder]
        .into_iter()
        .flatten()
        .map(|term| term.to_lowercase())
        .filter(|term| !term.is_empty())
        .collect()
}

/// Start the app in a new scratch data folder with `arguments` and `environment`.
pub fn start(arguments: &[&str], environment: &[(&str, &str)]) -> App {
    let home = scratch();
    let child = start_in(home.path(), arguments, environment);
    App { child, home }
}

/// The app's command, run without a console window.
pub fn command() -> Command {
    let mut command = Command::new(EXE);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Start another copy on `home`.
pub fn start_in(home: &Path, arguments: &[&str], environment: &[(&str, &str)]) -> Child {
    let mut command = self::command();
    command
        .arg("--test-driver")
        .args(arguments)
        .env("BOUNTY_BOARD_HOME", home)
        .env_remove("LOG_LEVEL")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, value) in environment {
        command.env(name, value);
    }
    command.spawn().expect("the app starts")
}

impl App {
    pub fn log(&self) -> String {
        read_log(self.home.path())
    }

    /// The app's top-level window, once it has one.
    pub fn window(&self) -> HWND {
        let deadline = Instant::now() + WINDOW_WAIT;
        loop {
            if let Some(window) = window_of(self.child.id()) {
                return window;
            }
            assert!(
                Instant::now() < deadline,
                "no window after {WINDOW_WAIT:?}; log:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// How the app ended, once it has.
    pub fn exit(&mut self) -> ExitStatus {
        wait_exit(&mut self.child, &self.home)
    }

    /// Wait until the log holds `text`.
    pub fn wait_for_log(&self, text: &str) {
        let deadline = Instant::now() + WINDOW_WAIT;
        while !self.log().contains(text) {
            assert!(
                Instant::now() < deadline,
                "the log never said {text:?}:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // A failed test must not leave the app running.
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn read_log(home: &Path) -> String {
    std::fs::read_to_string(home.join(MAIN_LOG)).unwrap_or_default()
}

pub fn wait_exit(child: &mut Child, home: &tempfile::TempDir) -> ExitStatus {
    let deadline = Instant::now() + EXIT_WAIT;
    loop {
        if let Some(status) = child.try_wait().expect("the process can be asked") {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "still running after {EXIT_WAIT:?}; log:\n{}",
            read_log(home.path())
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Post a message to the window, as a click or a key would.
pub fn post(window: HWND, message: u32) {
    // SAFETY: a window handle the app owns; a message without pointers.
    assert_ne!(unsafe { PostMessageW(window, message, 0, 0) }, 0, "posted");
}

/// Send a message and wait for the window's answer, as Windows does for the session's end.
pub fn send(window: HWND, message: u32, wparam: WPARAM) -> isize {
    // SAFETY: a window handle the app owns; a message without pointers.
    unsafe { SendMessageW(window, message, wparam, 0) }
}

struct Search {
    process: u32,
    found: Option<HWND>,
}

fn window_of(process: u32) -> Option<HWND> {
    let mut search = Search {
        process,
        found: None,
    };
    // SAFETY: the callback reads `search` only during this call.
    unsafe { EnumWindows(Some(visit), (&raw mut search) as LPARAM) };
    search.found
}

unsafe extern "system" fn visit(window: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the `Search` `window_of` passed, alive for the enumeration.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut process = 0;
    // SAFETY: a window handle Windows gave; `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, &raw mut process) };
    // SAFETY: as above.
    let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32;
    // SAFETY: as above.
    let visible = unsafe { IsWindowVisible(window) } != 0;
    if process == search.process
        && visible
        && style & WS_CHILD == 0
        && title(window) == "Bounty Board"
    {
        search.found = Some(window);
        return 0;
    }
    1
}

pub fn title(window: HWND) -> String {
    let mut text = [0u16; 128];
    // SAFETY: the buffer's length is given.
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

/// Where the baselines are kept.
pub fn baselines() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("baselines")
}
