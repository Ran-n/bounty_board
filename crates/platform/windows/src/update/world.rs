/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.491265
+ Revised: 	2026/12/22 15:48:38.538591
*/

//! What installing an update does to the system, behind a trait: files and folders, processes, the pause between
//! tries and the installer's registry entry.

use crate::{
    installed::{UNINSTALL_KEY, record_version, refresh_record},
    process::{Launch, Spawner},
    registry::Registry,
};
use std::{io, path::Path, sync::Arc, time::Duration};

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
    /// Renames `from` to `to`, replacing a file there.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Copies the folder `from`, with everything in it, to the new folder `to`.
    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Deletes a folder with everything in it, or a file.
    fn remove(&self, path: &Path) -> io::Result<()>;
    /// This process's id.
    fn pid(&self) -> u32;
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
}
