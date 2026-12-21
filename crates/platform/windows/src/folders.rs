/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.764876
+ Revised: 	2026/12/21 14:16:45.764876
*/

//! Showing one of the app's own folders (its data, its logs) in Explorer, as the Python app's `os.startfile` did: the
//! shell's "open" on the folder, and Windows' own error when it refuses (the folder isn't there, access denied), so
//! `os_failure_text` words it as Python's `OSError` was.

use bounty_board_settings::ports::FolderOpener;
use std::{io, path::Path, sync::Arc};

const TARGET: &str = "bounty_board::folders";

/// The shell's "open" on a path, behind a trait for the tests: a real one shows a window and takes the keyboard.
pub trait Shell: Send + Sync {
    fn open(&self, path: &Path) -> io::Result<()>;
}

/// [`FolderOpener`] on the shell.
pub struct ExplorerFolders {
    shell: Arc<dyn Shell>,
}

impl ExplorerFolders {
    /// Folders shown through Windows' own shell.
    #[cfg(windows)]
    pub fn system() -> Self {
        Self::new(Arc::new(SystemShell))
    }

    pub fn new(shell: Arc<dyn Shell>) -> Self {
        Self { shell }
    }
}

impl FolderOpener for ExplorerFolders {
    fn open(&self, folder: &Path) -> io::Result<()> {
        self.shell.open(folder).inspect_err(|error| {
            tracing::error!(target: TARGET, "opening {} in Explorer failed: {error}", folder.display());
        })
    }
}

/// `ShellExecuteW` with the default verb, as `os.startfile` calls it.
#[cfg(windows)]
pub struct SystemShell;

#[cfg(windows)]
impl Shell for SystemShell {
    fn open(&self, path: &Path) -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated path that lives through the call; every other pointer is null, as documented.
        let done = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        shell_outcome(done as isize, io::Error::last_os_error)
    }
}

/// What `ShellExecuteW` answered: above 32 it opened; at or below it failed, with the thread's last error, as
/// Python's `os.startfile` raises it.
pub fn shell_outcome(answer: isize, last_error: impl FnOnce() -> io::Error) -> io::Result<()> {
    if answer > 32 {
        Ok(())
    } else {
        Err(last_error())
    }
}
