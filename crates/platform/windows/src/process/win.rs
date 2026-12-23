/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 01:03:13.986667
+ Revised: 	2026/12/16 01:03:13.986667
*/

//! Starting a program through `CreateProcessW` itself, as Python's `Popen(..., close_fds=True)` does: Windows is
//! told to pass no handle on (`std::process::Command` always lets the program inherit every inheritable handle).

use super::{Launch, command_line};
use std::{
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{FromRawHandle, OwnedHandle},
    },
};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
};

/// Starts `launch` and closes this side's handles to it at once: it runs on its own and is never waited for.
pub(super) fn spawn(launch: &Launch) -> io::Result<()> {
    let mut line = terminated(command_line(&wide_argv(launch)))?;
    let cwd = match &launch.cwd {
        Some(cwd) => Some(terminated(cwd.as_os_str().encode_wide().collect())?),
        None => None,
    };
    let env = launch.env.as_deref().map(environment_block).transpose()?;
    let flags = launch.flags | env.as_ref().map_or(0, |_| CREATE_UNICODE_ENVIRONMENT);
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        // SAFETY: STARTUPINFOW is plain data; all zeros is "nothing asked for".
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: plain data, filled in by Windows.
    let mut started: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: every pointer is to a zero-terminated buffer (the environment block to its two zeros) or a structure
    // that lives past the call; the command line is writable, as CreateProcessW requires. Handles are not inherited.
    let created = unsafe {
        CreateProcessW(
            std::ptr::null(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            flags,
            env.as_ref()
                .map_or(std::ptr::null(), |block| block.as_ptr().cast()),
            cwd.as_ref().map_or(std::ptr::null(), |cwd| cwd.as_ptr()),
            &raw const startup,
            &raw mut started,
        )
    };
    if created == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both handles were just opened for this program and are owned by nothing else; dropping closes them.
    drop(unsafe {
        (
            OwnedHandle::from_raw_handle(started.hProcess),
            OwnedHandle::from_raw_handle(started.hThread),
        )
    });
    Ok(())
}

/// The program and its arguments, in UTF-16.
fn wide_argv(launch: &Launch) -> Vec<Vec<u16>> {
    std::iter::once(launch.program.as_os_str())
        .chain(launch.args.iter().map(|arg| arg.as_os_str()))
        .map(|part| part.encode_wide().collect())
        .collect()
}

/// The environment block of `env` as Python's `_winapi` writes it: `name=value` pieces, each ending in a zero,
/// sorted by name whatever its case, a name given twice (in any case) holding its last value, and one more zero
/// at the end. A name with `=` past its first character, and a zero anywhere, are refused in Python's words.
pub fn environment_block(env: &[(String, String)]) -> io::Result<Vec<u16>> {
    let mut entries: Vec<(String, &str, &str)> = Vec::with_capacity(env.len());
    for (key, value) in env {
        if key.contains('\0') || value.contains('\0') {
            return Err(embedded_nul());
        }
        if key.chars().skip(1).any(|letter| letter == '=') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "illegal environment variable name",
            ));
        }
        let upper = key.to_uppercase();
        entries.retain(|(seen, _, _)| *seen != upper);
        entries.push((upper, key, value));
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let mut block: Vec<u16> = entries
        .iter()
        .flat_map(|(_, key, value)| {
            format!("{key}={value}\0")
                .encode_utf16()
                .collect::<Vec<_>>()
        })
        .collect();
    // An empty block is two zeros; otherwise the last piece's zero and one more.
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    Ok(block)
}

/// `text` with its terminating zero, refused when it holds a zero of its own.
fn terminated(text: Vec<u16>) -> io::Result<Vec<u16>> {
    let mut text = no_nul(text)?;
    text.push(0);
    Ok(text)
}

fn no_nul(text: Vec<u16>) -> io::Result<Vec<u16>> {
    if text.contains(&0) {
        return Err(embedded_nul());
    }
    Ok(text)
}

fn embedded_nul() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "embedded null character")
}
