/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.875360
+ Revised: 	2026/12/24 19:21:27.311676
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
    /// Windows refuses to leave a deletion to its next restart.
    pub keeps_at_restart: bool,
    /// The installer put the app there for all users.
    pub all_users: bool,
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
            keeps_at_restart: false,
            all_users: false,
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

    fn for_all_users(&self, _: &Path) -> bool {
        self.all_users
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
        if self.keeps_at_restart {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        locked(&self.at_restart).push(path.to_path_buf());
        Ok(())
    }
}

/// A world that answers only what it must, as the 0.x bridge's tests have it.
struct Bare;

impl UpdateWorld for Bare {
    fn wait(&self, _: u32, _: Duration) -> bool {
        false
    }

    fn spawn(&self, _: &Launch) -> io::Result<()> {
        Ok(())
    }

    fn pause(&self, _: Duration) {}

    fn record(&self, _: &Path, _: &str) {}

    fn rename(&self, _: &Path, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn copy_tree(&self, _: &Path, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn copy_file(&self, _: &Path, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn remove(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn pid(&self) -> u32 {
        1
    }
}

#[test]
fn unit_a_world_that_knows_no_installer_or_administrator_says_so() {
    let path = Path::new("app");
    Bare.refresh(path, "1.1.0");
    assert!(!Bare.swapped(path, "1.1.0") && !Bare.for_all_users(path));
    let refused = [
        Bare.elevate(path, &[]).map(drop),
        Bare.delete_at_restart(path),
    ];
    for answer in refused {
        assert_eq!(answer.unwrap_err().kind(), io::ErrorKind::Unsupported);
    }
}
