/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.875360
+ Revised: 	2026/12/23 17:23:06.015327
*/

//! The update's system calls on real folders, with the steps a test changes, as the Python tests monkeypatched
//! `os.replace` and `shutil.copytree` and passed `wait`, `pause` and `record` in.

use super::fakes::{MemoryRegistry, RecordingSpawner, locked};
use crate::{
    process::{Launch, Spawner},
    update::{SystemWorld, UpdateWorld},
};
use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

type Rename =
    Box<dyn Fn(&Path, &Path, &dyn Fn() -> io::Result<()>) -> io::Result<()> + Send + Sync>;
type CopyTree = Box<dyn Fn(&Path, &Path) -> io::Result<()> + Send + Sync>;

type Elevate = Box<dyn Fn(&Path, &[OsString]) -> io::Result<u32> + Send + Sync>;

/// The real files, with the steps a test changes: waiting, starting, pausing, recording, renaming and copying.
pub(super) struct TestWorld {
    pub real: SystemWorld,
    pub spawner: Arc<RecordingSpawner>,
    pub waited: Mutex<bool>,
    pub pauses: Mutex<Vec<Duration>>,
    pub recorded: Mutex<Vec<(PathBuf, String)>>,
    pub refreshed: Mutex<Vec<(PathBuf, String)>>,
    /// Gets the real rename to call, or not.
    pub rename: Option<Rename>,
    pub copy_tree: Option<CopyTree>,
    pub pid: u32,
    /// What the elevated run answers; none is Windows that knows no such thing.
    pub elevate: Option<Elevate>,
    pub at_restart: Mutex<Vec<PathBuf>>,
}

impl TestWorld {
    pub fn new(spawner: Arc<RecordingSpawner>) -> Self {
        Self {
            real: SystemWorld::new(spawner.clone(), MemoryRegistry::new()),
            spawner,
            waited: Mutex::new(true),
            pauses: Mutex::new(Vec::new()),
            recorded: Mutex::new(Vec::new()),
            refreshed: Mutex::new(Vec::new()),
            rename: None,
            copy_tree: None,
            pid: 4242,
            elevate: None,
            at_restart: Mutex::new(Vec::new()),
        }
    }

    /// The old app never quits: the wait for it runs out.
    pub fn never_quitting(self) -> Self {
        *locked(&self.waited) = false;
        self
    }
}

impl UpdateWorld for TestWorld {
    fn wait(&self, _pid: u32, _timeout: Duration) -> bool {
        *locked(&self.waited)
    }

    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.spawner.spawn(launch)
    }

    fn pause(&self, pause: Duration) {
        locked(&self.pauses).push(pause);
    }

    fn record(&self, folder: &Path, version: &str) {
        locked(&self.recorded).push((folder.to_path_buf(), version.to_owned()));
    }

    fn refresh(&self, folder: &Path, version: &str) {
        locked(&self.refreshed).push((folder.to_path_buf(), version.to_owned()));
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let real = || self.real.rename(from, to);
        match &self.rename {
            Some(rename) => rename(from, to, &real),
            None => real(),
        }
    }

    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()> {
        match &self.copy_tree {
            Some(copy) => copy(from, to),
            None => self.real.copy_tree(from, to),
        }
    }

    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()> {
        match &self.copy_tree {
            Some(copy) => copy(from, to),
            None => self.real.copy_file(from, to),
        }
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.real.remove(path)
    }

    fn pid(&self) -> u32 {
        self.pid
    }

    fn elevate(&self, program: &Path, arguments: &[OsString]) -> io::Result<u32> {
        match &self.elevate {
            Some(elevate) => elevate(program, arguments),
            None => Err(io::ErrorKind::Unsupported.into()),
        }
    }

    fn delete_at_restart(&self, path: &Path) -> io::Result<()> {
        locked(&self.at_restart).push(path.to_path_buf());
        Ok(())
    }
}
