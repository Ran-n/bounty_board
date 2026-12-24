/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.491265
+ Revised: 	2026/12/24 19:21:28.310358
*/

//! What installing an update does to the system, behind a trait: files and folders, processes, the pause between
//! tries and the installer's registry entry.

use crate::{
    installed::{UNINSTALL_KEY, found, record_version, refresh_record, swapped},
    process::{Launch, Spawner},
    registry::Registry,
};
use std::{ffi::OsString, io, path::Path, sync::Arc, time::Duration};

/// The steps an update takes on the system.
pub trait UpdateWorld: Send + Sync {
    /// Whether process `pid` has ended, waiting up to `timeout` for it.
    fn wait(&self, pid: u32, timeout: Duration) -> bool;
    fn spawn(&self, launch: &Launch) -> io::Result<()>;
    fn pause(&self, pause: Duration);
    /// Tells Windows' list of installed apps that the app in `folder` is now `version` (when it is the installer's).
    fn record(&self, folder: &Path, version: &str);
    /// At start: the same, when the list names another version than `version`, the one running from `folder`.
    fn refresh(&self, folder: &Path, version: &str) {
        let _ = (folder, version);
    }
    /// Whether the installer's copy in `folder` runs `version` though that version's setup never ran.
    fn swapped(&self, folder: &Path, version: &str) -> bool {
        let _ = (folder, version);
        false
    }
    /// Whether the installer put the app in `folder` for all users.
    fn for_all_users(&self, folder: &Path) -> bool {
        let _ = folder;
        false
    }
    /// Renames `from` to `to`, replacing a file there.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Copies the folder `from`, with everything in it, to the new folder `to`.
    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Deletes a folder with everything in it, or a file.
    fn remove(&self, path: &Path) -> io::Result<()>;
    /// This process's id.
    fn pid(&self) -> u32;
    /// Runs `program` with `arguments` as an administrator, once the user allows it, and waits for it: its exit code.
    fn elevate(&self, program: &Path, arguments: &[OsString]) -> io::Result<u32> {
        let _ = (program, arguments);
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Leaves `path` for Windows to delete at its next restart.
    fn delete_at_restart(&self, path: &Path) -> io::Result<()> {
        let _ = path;
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// The system itself.
pub struct SystemWorld {
    pub spawner: Arc<dyn Spawner>,
    pub registry: Arc<dyn Registry>,
    /// The installer's registry entry (`installed::UNINSTALL_KEY`).
    pub uninstall_key: String,
}

impl SystemWorld {
    pub fn new(spawner: Arc<dyn Spawner>, registry: Arc<dyn Registry>) -> Self {
        Self {
            spawner,
            registry,
            uninstall_key: UNINSTALL_KEY.to_owned(),
        }
    }
}

impl UpdateWorld for SystemWorld {
    #[cfg(windows)]
    fn wait(&self, pid: u32, timeout: Duration) -> bool {
        super::wait::wait_for_exit(pid, timeout, &super::wait::SystemKernel)
    }

    #[cfg(not(windows))]
    fn wait(&self, _pid: u32, _timeout: Duration) -> bool {
        false
    }

    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.spawner.spawn(launch)
    }

    fn pause(&self, pause: Duration) {
        std::thread::sleep(pause);
    }

    fn record(&self, folder: &Path, version: &str) {
        record_version(self.registry.as_ref(), &self.uninstall_key, folder, version);
    }

    fn refresh(&self, folder: &Path, version: &str) {
        refresh_record(self.registry.as_ref(), &self.uninstall_key, folder, version);
    }

    fn swapped(&self, folder: &Path, version: &str) -> bool {
        swapped(self.registry.as_ref(), &self.uninstall_key, folder, version)
    }

    fn for_all_users(&self, folder: &Path) -> bool {
        found(self.registry.as_ref(), &self.uninstall_key, folder)
            .is_some_and(|install| install.all_users)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let destination = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                self.copy_tree(&entry.path(), &destination)?;
            } else {
                std::fs::copy(entry.path(), destination)?;
            }
        }
        Ok(())
    }

    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::copy(from, to).map(drop)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        }
    }

    fn pid(&self) -> u32 {
        std::process::id()
    }

    #[cfg(windows)]
    fn elevate(&self, program: &Path, arguments: &[OsString]) -> io::Result<u32> {
        super::rights::elevate(program, arguments)
    }

    #[cfg(windows)]
    fn delete_at_restart(&self, path: &Path) -> io::Result<()> {
        super::rights::delete_at_restart(path)
    }
}
