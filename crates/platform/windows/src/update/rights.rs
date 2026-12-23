/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:10:45.716635
+ Revised: 	2026/12/23 18:39:15.078351
*/

//! The two calls only the elevated update makes: running a program with administrator rights, and leaving a deletion
//! to Windows' next restart.

use crate::{process::command_line, registry::wide};
use std::{ffi::OsString, io, os::windows::ffi::OsStrExt, path::Path};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW},
    System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    UI::{
        Shell::{
            SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            ShellExecuteExW,
        },
        WindowsAndMessaging::SW_HIDE,
    },
};

/// Runs `program` with `arguments` as an administrator, Windows asking the user, and waits for it: its exit code.
pub(super) fn elevate(program: &Path, arguments: &[OsString]) -> io::Result<u32> {
    run_and_wait("runas", program, arguments)
}

/// Has the shell do `verb` with `program` and `arguments`, and waits for the process: its exit code.
pub(crate) fn run_and_wait(verb: &str, program: &Path, arguments: &[OsString]) -> io::Result<u32> {
    // SAFETY: this thread's own apartment, which the shell's extensions may need; left below when it was joined.
    let joined =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let code = shell_run(verb, program, arguments);
    if joined {
        // SAFETY: pairs the CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
    code
}

fn shell_run(verb: &str, program: &Path, arguments: &[OsString]) -> io::Result<u32> {
    let units: Vec<Vec<u16>> = arguments
        .iter()
        .map(|argument| argument.encode_wide().collect())
        .collect();
    let mut parameters = command_line(&units);
    parameters.push(0);
    let file = nul_ended(program)?;
    let verb = wide(verb);
    // SAFETY: every field of this plain struct may be zero.
    let mut asked: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    asked.cbSize = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0);
    asked.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    asked.lpVerb = verb.as_ptr();
    asked.lpFile = file.as_ptr();
    asked.lpParameters = parameters.as_ptr();
    asked.nShow = SW_HIDE;
    // SAFETY: the struct and the NUL-ended strings it points at live through the call.
    if unsafe { ShellExecuteExW(&raw mut asked) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if asked.hProcess.is_null() {
        return Err(io::Error::other("Windows gave no process to wait for"));
    }
    let mut code = 0;
    // SAFETY: the handle is this call's own, asked for by SEE_MASK_NOCLOSEPROCESS, and closed once.
    let (read, failure) = unsafe {
        WaitForSingleObject(asked.hProcess, INFINITE);
        let read = GetExitCodeProcess(asked.hProcess, &raw mut code);
        let failure = io::Error::last_os_error();
        CloseHandle(asked.hProcess);
        (read, failure)
    };
    if read == 0 { Err(failure) } else { Ok(code) }
}

/// `path` as Windows takes it. One that holds a NUL is no path: Windows would act on what comes before it.
fn nul_ended(path: &Path) -> io::Result<Vec<u16>> {
    let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    units.push(0);
    Ok(units)
}

/// Leaves `path` for Windows to delete at its next restart; only an administrator may.
pub(super) fn delete_at_restart(path: &Path) -> io::Result<()> {
    let path = nul_ended(path)?;
    // SAFETY: a NUL-ended path; no new name means "delete it".
    if unsafe { MoveFileExW(path.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
