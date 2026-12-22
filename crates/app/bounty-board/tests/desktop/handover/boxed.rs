/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:05.207863
+ Revised: 	2026/12/22 02:54:16.698454
*/

//! A person's run whose error output leads nowhere, as when the release build is started from a shortcut, Explorer or
//! the logon entry: started with no standard handles at all, so a failed start says why in a box. The box is found by
//! the process's id, read, and closed with a posted message; the process is ended if the test fails before it is.

use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_windows::ScratchPc;
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0},
    System::Threading::{
        CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
        PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOW, TerminateProcess,
        WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetDlgItem, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible, PostMessageW, WM_CLOSE,
    },
};

const WAIT: Duration = Duration::from_secs(60);
/// The class of a dialog box, and the id of a message box's text in it.
const DIALOG: &str = "#32770";
const TEXT: i32 = 0xFFFF;
/// A proxy that answers nothing: every request of the run fails at once.
const NOWHERE: &str = "http://127.0.0.1:9";
/// What a person's run must not inherit from the tests' environment.
const NOT_PASSED_ON: [&str; 4] = [
    "BOUNTY_BOARD_TEST_WORLD",
    "BOUNTY_BOARD_SCRATCH_PC",
    "NO_PROXY",
    "LOG_LEVEL",
];

/// The run, ended when dropped.
pub struct Unread {
    process: HANDLE,
    pid: u32,
    /// The run's log, said when a test fails.
    log: PathBuf,
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

/// This process's environment for a person's run on the data folder `home` and the profile `profile`, as Windows takes
/// it: `name=value` strings, each ended by a NUL, and one more NUL at the end.
fn environment(home: &Path, profile: &Path, pc: &ScratchPc) -> Vec<u16> {
    let mut pairs: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, _)| {
            let name = name.to_string_lossy().to_uppercase();
            !NOT_PASSED_ON.contains(&name.as_str()) && !name.ends_with("_PROXY")
        })
        .collect();
    let set = [
        ("BOUNTY_BOARD_HOME", home),
        ("LOCALAPPDATA", profile),
        ("APPDATA", profile),
    ];
    pairs.extend(set.map(|(name, path)| (OsString::from(name), path.as_os_str().to_owned())));
    pairs.push((OsString::from(SCRATCH_PC_ENV), OsString::from(pc.run())));
    pairs.extend(
        ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"].map(|name| (name.into(), NOWHERE.into())),
    );
    let mut block = Vec::new();
    for (name, value) in pairs {
        let mut pair = name;
        pair.push("=");
        pair.push(value);
        block.extend(wide(&pair));
    }
    block.push(0);
    block
}

impl Unread {
    /// `program` started as a person on `home`, its standard input, output and error none at all.
    pub fn start(program: &OsStr, home: &Path, profile: &Path, pc: &ScratchPc) -> Self {
        let mut line = OsString::from("\"");
        line.push(program);
        line.push("\"");
        let mut line = wide(&line);
        let environment = environment(home, profile, pc);
        // SAFETY: plain data, zero is "none" for every field but the size and the flags set below.
        let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
        startup.cb = u32::try_from(size_of::<STARTUPINFOW>()).expect("a small struct");
        startup.dwFlags = STARTF_USESTDHANDLES;
        // SAFETY: as above; Windows fills it in.
        let mut started: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: NUL-ended UTF-16 command line and environment block, live for the call; null standard handles are
        // what the test asks for; the handles returned are closed below and in `drop`.
        let made = unsafe {
            CreateProcessW(
                std::ptr::null(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
                environment.as_ptr().cast(),
                std::ptr::null(),
                &raw const startup,
                &raw mut started,
            )
        };
        assert_ne!(
            made,
            0,
            "the run starts: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: the thread's handle Windows just gave; only the process's is kept.
        unsafe { CloseHandle(started.hThread) };
        Self {
            process: started.hProcess,
            pid: started.dwProcessId,
            log: home.join(r"logs\bounty_board.log"),
        }
    }

    /// The text of the box the run shows, once it is in sight.
    pub fn box_text(&self) -> String {
        let since = Instant::now();
        loop {
            if let Some(dialog) = self.shown_dialog() {
                // SAFETY: a window of the process this test started.
                let text = unsafe { GetDlgItem(dialog, TEXT) };
                assert!(!text.is_null(), "the box has its text");
                return text_of(text);
            }
            assert!(
                since.elapsed() < WAIT,
                "no box after {WAIT:?}:\n{}",
                self.told()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The run's log so far.
    fn told(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// The run's box, if it is in sight.
    fn shown_dialog(&self) -> Option<HWND> {
        // SAFETY: a window of the process this test started.
        dialog_of(self.pid).filter(|dialog| unsafe { IsWindowVisible(*dialog) } != 0)
    }

    /// The box closed, as its own close button does, which a box with only OK takes as OK (posted again until it is
    /// taken); the run's exit code, once it has ended.
    pub fn answered(&self) -> u32 {
        let since = Instant::now();
        // SAFETY: the process's handle, open until `drop`.
        while unsafe { WaitForSingleObject(self.process, 500) } != WAIT_OBJECT_0 {
            assert!(
                since.elapsed() < WAIT,
                "the run still runs after {WAIT:?}:\n{}",
                self.told()
            );
            if let Some(dialog) = self.shown_dialog() {
                // SAFETY: a window of the process this test started; a message without pointers.
                unsafe { PostMessageW(dialog, WM_CLOSE, 0, 0) };
            }
        }
        let mut code = 0;
        // SAFETY: as above; `code` is a valid place for the answer.
        let read = unsafe { GetExitCodeProcess(self.process, &raw mut code) };
        assert_ne!(read, 0, "its exit code");
        code
    }
}

impl Drop for Unread {
    /// A failed test must not leave the run waiting on its box.
    fn drop(&mut self) {
        // SAFETY: the process's handle, closed once here; ending an ended process changes nothing.
        unsafe {
            if WaitForSingleObject(self.process, 0) != WAIT_OBJECT_0 {
                TerminateProcess(self.process, 1);
            }
            CloseHandle(self.process);
        }
    }
}

fn text_of(window: HWND) -> String {
    let mut buffer = [0_u16; 2048];
    // SAFETY: `buffer` holds as many characters as said.
    let length = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), 2048) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
}

/// The dialog box of process `pid`, if it shows one.
fn dialog_of(pid: u32) -> Option<HWND> {
    struct Search {
        pid: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn each(window: HWND, search: LPARAM) -> i32 {
        // SAFETY: `search` is the `Search` below, alive for the whole enumeration.
        let search = unsafe { &mut *(search as *mut Search) };
        let mut owner = 0;
        // SAFETY: a window Windows enumerates; `owner` is a valid place for its process's id.
        unsafe { GetWindowThreadProcessId(window, &raw mut owner) };
        let mut class = [0_u16; 16];
        // SAFETY: `class` holds as many characters as said.
        let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), 16) };
        let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
        // SAFETY: as above.
        if owner == search.pid && class == DIALOG && unsafe { IsWindowVisible(window) } != 0 {
            search.found = Some(window);
            return 0;
        }
        1
    }
    let mut search = Search { pid, found: None };
    // SAFETY: the callback above reads `search` only while the enumeration runs.
    unsafe { EnumWindows(Some(each), (&raw mut search) as LPARAM) };
    search.found
}
