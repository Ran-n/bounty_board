/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.394507
+ Revised: 	2026/12/15 20:49:54.394507
*/

//! Waiting for a process to end: the helper waits for the old app, the new version for the one it replaced.

use super::TARGET;
use std::time::Duration;

/// The kernel calls the wait makes, behind a trait so a test can refuse them.
pub trait Kernel {
    /// A handle to wait on process `pid`, or Windows' error code.
    fn open(&self, pid: u32) -> Result<isize, u32>;
    /// Whether the process ended within `timeout`.
    fn wait(&self, handle: isize, timeout: Duration) -> bool;
    fn close(&self, handle: isize);
}

/// Windows' answer when there is no such process: it has already ended.
const INVALID_PARAMETER: u32 = 87;

/// Whether process `pid` is gone, waiting up to `timeout` for it. Being refused a look at it says nothing about it
/// having ended, so that counts as still running.
pub fn wait_for_exit(pid: u32, timeout: Duration, kernel: &dyn Kernel) -> bool {
    match kernel.open(pid) {
        Ok(handle) => {
            let ended = kernel.wait(handle, timeout);
            kernel.close(handle);
            ended
        }
        Err(INVALID_PARAMETER) => true,
        Err(error) => {
            tracing::error!(target: TARGET, "could not watch process {pid} (error {error})");
            false
        }
    }
}

/// The real kernel.
#[cfg(windows)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemKernel;

#[cfg(windows)]
impl Kernel for SystemKernel {
    fn open(&self, pid: u32) -> Result<isize, u32> {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        // SAFETY: asks only for the right to wait on the process.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32);
        }
        Ok(handle as isize)
    }

    fn wait(&self, handle: isize, timeout: Duration) -> bool {
        use windows_sys::Win32::{
            Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject,
        };
        let millis = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the handle came from OpenProcess and is still open.
        unsafe { WaitForSingleObject(handle as _, millis) == WAIT_OBJECT_0 }
    }

    fn close(&self, handle: isize) {
        // SAFETY: the handle came from OpenProcess and is closed once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(handle as _) };
    }
}
