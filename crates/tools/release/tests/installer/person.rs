/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 17:41:58.921129
+ Revised: 	2026/12/21 18:28:47.533316
*/

//! A person's run of an installed program on folders of its own: a scratch data folder and profile, every proxy
//! variable pointing at 127.0.0.1:9 where nothing listens, so no request leaves this PC. Its window is found by the
//! process's id and closed with a posted message; the AppUserModelID's key a person's start writes is deleted
//! afterwards when it wasn't there before.

use std::{
    path::Path,
    process::{Child, Command, ExitStatus},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_SUCCESS, HWND, LPARAM},
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegDeleteTreeW, RegOpenKeyExW,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    },
};

/// The key a person's start writes (`start/app_id.rs`), under `HKEY_CURRENT_USER`.
const APP_ID_KEY: &str = r"Software\Classes\AppUserModelId\com.breren.BountyBoard";
/// The line the window writes once it is open, unlicensed and in sight.
const LICENCE_SCREEN: &str = "window ready hidden=false licensed=false";
const WAIT: Duration = Duration::from_secs(120);
const PAUSE: Duration = Duration::from_millis(50);

/// A person's run of the installed program, on folders of its own, ended when dropped.
struct Person {
    child: Child,
    home: tempfile::TempDir,
}

impl Person {
    fn start(program: &Path) -> Self {
        let home = tempfile::tempdir().expect("a scratch home");
        let profile = home.path().join("profile");
        std::fs::create_dir_all(&profile).expect("a profile");
        let mut command = Command::new(program);
        command
            .env("BOUNTY_BOARD_HOME", home.path().join("data"))
            .env("LOCALAPPDATA", &profile)
            .env("APPDATA", &profile)
            .env_remove("NO_PROXY")
            .env_remove("LOG_LEVEL");
        for proxy in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
            command.env(proxy, "http://127.0.0.1:9");
        }
        let child = command.spawn().expect("the installed program starts");
        Self { child, home }
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.home.path().join("data").join("logs").join(name))
            .unwrap_or_default()
    }

    fn wait_for_log(&self, text: &str) {
        let since = Instant::now();
        while !self.file("bounty_board.log").contains(text) {
            assert!(since.elapsed() < WAIT, "{}", self.file("bounty_board.log"));
            std::thread::sleep(PAUSE);
        }
    }

    fn window(&self) -> HWND {
        let since = Instant::now();
        loop {
            if let Some(window) = shown_window_of(self.child.id()) {
                return window;
            }
            assert!(since.elapsed() < WAIT, "no window in sight");
            std::thread::sleep(PAUSE);
        }
    }

    fn exit(&mut self) -> ExitStatus {
        let since = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("its state") {
                return status;
            }
            assert!(since.elapsed() < WAIT, "still running");
            std::thread::sleep(PAUSE);
        }
    }
}

impl Drop for Person {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// The search of [`shown_window_of`].
struct Search {
    process: u32,
    found: Option<HWND>,
}

/// A top-level window of `process` in sight.
fn shown_window_of(process: u32) -> Option<HWND> {
    let mut search = Search {
        process,
        found: None,
    };
    // SAFETY: the callback reads `search` only during this call.
    unsafe { EnumWindows(Some(visit), (&raw mut search) as LPARAM) };
    search.found
}

unsafe extern "system" fn visit(window: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the `Search` `shown_window_of` passed, alive for the enumeration.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut process = 0;
    // SAFETY: a window handle Windows gave; `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, &raw mut process) };
    // SAFETY: as above.
    if process == search.process && unsafe { IsWindowVisible(window) } != 0 {
        search.found = Some(window);
        return 0;
    }
    1
}

/// The AppUserModelID's key as it was before the test: deleted when the test ends if it wasn't there.
struct AppIdKey {
    was_there: bool,
}

impl AppIdKey {
    fn now() -> Self {
        Self {
            was_there: key_exists(APP_ID_KEY),
        }
    }
}

impl Drop for AppIdKey {
    fn drop(&mut self) {
        if !self.was_there && key_exists(APP_ID_KEY) {
            let path = wide(APP_ID_KEY);
            // SAFETY: a NUL-ended path under the user's own hive.
            let deleted = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
            assert_eq!(
                deleted, ERROR_SUCCESS,
                "the AppUserModelID's key could not be deleted"
            );
        }
    }
}

fn key_exists(path: &str) -> bool {
    let path = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: a NUL-ended path; `key` is a valid place for the handle, closed below.
    let opened =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &raw mut key) };
    if opened != ERROR_SUCCESS {
        return false;
    }
    // SAFETY: the handle opened above, closed once.
    unsafe { RegCloseKey(key) };
    true
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A person's run of `program`: the licence screen in sight, then its cross, and a clean end.
pub fn runs_and_quits_cleanly(program: &Path) {
    let _key = AppIdKey::now();
    let mut person = Person::start(program);
    person.wait_for_log(LICENCE_SCREEN);
    // SAFETY: a window of the process this test started.
    let posted = unsafe { PostMessageW(person.window(), WM_CLOSE, 0, 0) };
    assert_ne!(posted, 0, "the close was posted");
    let status = person.exit();
    let log = person.file("bounty_board.log");
    assert!(status.success(), "{status}; {log}");
    assert!(
        log.contains("resources released") && log.contains("Bounty Board stopped after "),
        "{log}"
    );
    only_the_network_failed(&person.file("bounty_board-errors.log"), &log);
}

/// The log of warnings and errors `errors` holds nothing but requests the proxy refused, each a warning, as Python logs
/// an update check that couldn't reach the forges: no error, no panic. `log` is the whole log, said when it fails.
fn only_the_network_failed(errors: &str, log: &str) {
    for line in errors.lines() {
        assert!(
            line.contains("[WARNING ] ") && line.contains("Io: connection refused"),
            "only a request that could not leave this PC may be a warning: {line}\nthe log:\n{log}"
        );
    }
}
