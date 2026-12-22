/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:05.313887
+ Revised: 	2026/12/21 22:02:16.220685
*/

//! The processes a 0.19 test's runs leave behind them: a 0.x copy starts its update helper detached, and the helper
//! starts the new version, so neither is the test's child. Each is found by its program's path, inside the test's own
//! scratch folders (nothing else runs from there), waited for, and ended if the test fails before they quit.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
            WaitForSingleObject,
        },
    },
};

const PAUSE: Duration = Duration::from_millis(100);

/// The id and program of every process running now.
fn processes() -> Vec<(u32, PathBuf)> {
    // SAFETY: a snapshot of the processes, closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    assert_ne!(
        snapshot, INVALID_HANDLE_VALUE,
        "the processes can be listed"
    );
    // SAFETY: plain data; Windows fills it in, its size set first.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = u32::try_from(size_of::<PROCESSENTRY32W>()).expect("a small struct");
    let mut found = Vec::new();
    // SAFETY: the snapshot above and an entry of the size it says.
    let mut more = unsafe { Process32FirstW(snapshot, &raw mut entry) } != 0;
    while more {
        if let Some(program) = program_of(entry.th32ProcessID) {
            found.push((entry.th32ProcessID, program));
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &raw mut entry) } != 0;
    }
    // SAFETY: the snapshot's handle, closed once.
    unsafe { CloseHandle(snapshot) };
    found
}

/// The program process `pid` runs, when Windows lets this test ask.
fn program_of(pid: u32) -> Option<PathBuf> {
    let process = Opened::of(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut buffer = [0_u16; 1024];
    let mut length = 1024;
    // SAFETY: a process handle open for the query; `buffer` holds `length` characters.
    let read = unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &raw mut length,
        )
    };
    (read != 0).then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])))
}

/// A process handle, closed when dropped.
struct Opened(HANDLE);

impl Opened {
    fn of(pid: u32, access: u32) -> Option<Self> {
        // SAFETY: opening a process by id; a null handle is "not allowed or gone".
        let handle = unsafe { OpenProcess(access, 0, pid) };
        (!handle.is_null()).then_some(Self(handle))
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: the handle opened in `of`, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// The processes whose program is under `folder`.
fn running_from(folder: &Path) -> Vec<u32> {
    let folder = folder.to_string_lossy().to_lowercase();
    processes()
        .into_iter()
        .filter(|(_, program)| {
            program
                .to_string_lossy()
                .to_lowercase()
                .starts_with(&folder)
        })
        .map(|(pid, _)| pid)
        .collect()
}

/// The process running `program`, once there is one; at most `wait`.
pub fn started(program: &Path, wait: Duration) -> u32 {
    let since = Instant::now();
    loop {
        let found = processes()
            .into_iter()
            .find(|(_, running)| same_path(running, program));
        if let Some((pid, _)) = found {
            return pid;
        }
        assert!(
            since.elapsed() < wait,
            "{} never started",
            program.display()
        );
        std::thread::sleep(PAUSE);
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Process `pid`'s exit code once it has ended; at most `wait`.
pub fn exit_code(pid: u32, wait: Duration) -> u32 {
    let Some(process) = Opened::of(pid, PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION)
    else {
        panic!("process {pid} is gone before its end could be seen")
    };
    let millis = u32::try_from(wait.as_millis()).expect("a short wait");
    // SAFETY: a handle open for waiting.
    let ended = unsafe { WaitForSingleObject(process.0, millis) };
    assert_eq!(
        ended, WAIT_OBJECT_0,
        "process {pid} still runs after {wait:?}"
    );
    let mut code = 0;
    // SAFETY: as above; `code` is a valid place for the answer.
    let read = unsafe { GetExitCodeProcess(process.0, &raw mut code) };
    assert_ne!(read, 0, "the exit code of {pid}");
    code
}

/// Every process still running from `folder` when dropped is ended: what a failed test's runs left.
pub struct Leftovers(pub PathBuf);

impl Drop for Leftovers {
    fn drop(&mut self) {
        for pid in running_from(&self.0) {
            if let Some(process) = Opened::of(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) {
                // SAFETY: a process started from this test's own scratch folder, ended and waited for.
                unsafe {
                    TerminateProcess(process.0, 1);
                    WaitForSingleObject(process.0, 10_000);
                }
                eprintln!(
                    "ended process {pid}, left running from {}",
                    self.0.display()
                );
            }
        }
    }
}
