/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.593213
+ Revised: 	2026/12/15 10:34:28.747843
*/

//! The named mutex that tells the installer the app is running (`AppMutex` in `installer/bounty-board.iss`):
//! Setup and the uninstaller look for it and ask for the app to be closed first. Held from start to the last
//! shutdown step. Without it the app still runs; only the installer can't tell.

/// The installer's `AppMutex`, the same as the 0.x app's.
pub const RUNNING_MUTEX: &str = "BountyBoard.Running";

pub struct RunningMark {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

// SAFETY: a mutex handle may be used and closed from any thread; this one is only closed.
unsafe impl Send for RunningMark {}

impl RunningMark {
    /// Hold the mark; `None` (logged) when Windows refuses it.
    #[cfg(windows)]
    pub fn hold() -> Option<Self> {
        use windows_sys::Win32::System::Threading::CreateMutexW;
        let name: Vec<u16> = RUNNING_MUTEX.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated name that outlives the call; no security attributes; not taken.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            let error = std::io::Error::last_os_error();
            tracing::warn!(target: "bounty_board::instance", %error, mutex = RUNNING_MUTEX, "could not create the running mark: the installer won't know the app is running");
            return None;
        }
        Some(Self { handle })
    }

    #[cfg(not(windows))]
    pub fn hold() -> Option<Self> {
        None
    }

    pub fn release(self) {
        #[cfg(windows)]
        {
            // SAFETY: the handle CreateMutexW gave, closed once (this consumes the mark).
            if unsafe { windows_sys::Win32::Foundation::CloseHandle(self.handle) } == 0 {
                let error = std::io::Error::last_os_error();
                tracing::warn!(target: "bounty_board::instance", %error, "the running mark could not be released");
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{RUNNING_MUTEX, RunningMark};
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenMutexW};

    fn exists() -> bool {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        let name: Vec<u16> = RUNNING_MUTEX.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated name that outlives the call.
        let handle = unsafe { OpenMutexW(SYNCHRONIZE, 0, name.as_ptr()) };
        if handle.is_null() {
            return false;
        }
        // SAFETY: the handle just opened.
        unsafe { CloseHandle(handle) };
        true
    }

    #[test]
    fn lifecycle_the_installer_sees_the_mark_while_it_is_held() {
        let mark = RunningMark::hold().expect("held");
        assert!(exists());
        mark.release();
        // Another copy (a desktop test) may hold its own: only this one's release is checked.
    }

    #[test]
    fn unit_the_name_is_the_installers() {
        let script = include_str!("../../../../installer/bounty-board.iss");
        assert!(script.contains(&format!("#define AppMutex \"{RUNNING_MUTEX}\"")));
    }
}
