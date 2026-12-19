/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.688002
+ Revised: 	2026/12/15 20:49:53.688002
*/

//! This app's one-program update and writing to the app folder (`tests/adapters/windows/test_update_install.py`).

use super::{
    fakes::{MemoryRegistry, RecordingSpawner, locked},
    update_world::TestWorld,
};
use crate::{
    packaged::{Packaged, UPDATED_ENV, WAIT_PID_ENV},
    process::Launch,
    update::{DETACHED, SystemWorld, WindowsUpdateInstaller, can_write, previous_of},
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_update::{UpdateInstaller, UpdateProblem, names::TARGET};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};
use tracing::Level;

/// Opens `path` so that it can't be deleted or renamed while the handle lives.
pub(super) fn held(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .unwrap()
}

/// A release build in a scratch folder, its program `MZ old`, and a prepared new version beside it.
struct Install {
    root: tempfile::TempDir,
}

impl Install {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("Bounty Board")).unwrap();
        fs::write(
            root.path().join("Bounty Board").join("bounty-board.exe"),
            b"MZ old",
        )
        .unwrap();
        let prepared = root.path().join("updates").join("0.17.0");
        fs::create_dir_all(&prepared).unwrap();
        fs::write(prepared.join("bounty-board.exe"), b"MZ new").unwrap();
        Self { root }
    }

    fn app(&self) -> PathBuf {
        self.root.path().join("Bounty Board")
    }

    fn program(&self) -> PathBuf {
        self.app().join("bounty-board.exe")
    }

    fn prepared(&self) -> PathBuf {
        self.root
            .path()
            .join("updates")
            .join("0.17.0")
            .join("bounty-board.exe")
    }

    fn installer(&self, world: Arc<TestWorld>) -> WindowsUpdateInstaller {
        WindowsUpdateInstaller::new(Packaged::new(Some(TARGET), Some(self.program())), world)
    }
}

#[test]
fn test_the_installer_starts_the_helper_for_this_process() {
    let install = Install::new();
    let mut world = TestWorld::new(RecordingSpawner::new());
    world.pid = 77;
    let world = Arc::new(world);
    install
        .installer(world.clone())
        .start(&install.prepared(), &install.app(), "0.16.1")
        .unwrap();
    let [start] = world.spawner.starts().try_into().unwrap();
    assert_eq!(start.env_value(WAIT_PID_ENV), Some("77"));
    assert_eq!(start.env_value(UPDATED_ENV), Some("0.16.1"));
    assert_eq!(start.argv(), [install.program().display().to_string()]);
    assert_eq!(
        (start.cwd.as_deref(), start.flags),
        (Some(install.app().as_path()), DETACHED)
    );
    assert_eq!(fs::read(install.program()).unwrap(), b"MZ new");
    assert_eq!(
        fs::read(previous_of(&install.program())).unwrap(),
        b"MZ old"
    );
    assert_eq!(
        *locked(&world.recorded),
        [(install.app(), "0.17.0".to_owned())]
    );
}

#[test]
fn test_a_helper_windows_wont_start_is_an_update_error() {
    let install = Install::new();
    let world = Arc::new(TestWorld::new(RecordingSpawner::failing(
        io::ErrorKind::PermissionDenied,
    )));
    let error = install
        .installer(world)
        .start(&install.prepared(), &install.app(), "0.16.1")
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Start);
    assert_eq!(
        fs::read(install.program()).unwrap(),
        b"MZ old",
        "the old program is put back"
    );
    assert!(!previous_of(&install.program()).exists());
}

#[test]
fn unit_a_copy_that_fails_puts_the_old_program_back() {
    let install = Install::new();
    let mut world = TestWorld::new(RecordingSpawner::new());
    world.copy_tree = Some(Box::new(|_, to| {
        fs::write(to, b"MZ ha")?;
        Err(io::Error::other("No space left on device"))
    }));
    let world = Arc::new(world);
    let error = install
        .installer(world.clone())
        .start(&install.prepared(), &install.app(), "0.16.1")
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Copy);
    assert_eq!(fs::read(install.program()).unwrap(), b"MZ old");
    assert!(world.spawner.starts().is_empty() && locked(&world.recorded).is_empty());
}

#[test]
fn unit_a_program_held_open_is_busy_and_left_in_place() {
    let install = Install::new();
    let mut world = TestWorld::new(RecordingSpawner::new());
    world.rename = Some(Box::new(|_, _, _| Err(io::Error::from_raw_os_error(32))));
    let world = Arc::new(world);
    let error = install
        .installer(world.clone())
        .start(&install.prepared(), &install.app(), "0.16.1")
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Busy);
    assert_eq!(fs::read(install.program()).unwrap(), b"MZ old");
}

#[test]
fn unit_an_old_program_left_aside_is_replaced_or_stops_the_update() {
    let install = Install::new();
    let previous = previous_of(&install.program());
    fs::write(&previous, b"MZ ancient").unwrap();
    let world = Arc::new(TestWorld::new(RecordingSpawner::new()));
    install
        .installer(world)
        .start(&install.prepared(), &install.app(), "0.16.1")
        .unwrap();
    assert_eq!(fs::read(&previous).unwrap(), b"MZ old");
    let _handle = held(&previous);
    let world = Arc::new(TestWorld::new(RecordingSpawner::new()));
    let error = install
        .installer(world)
        .start(&install.prepared(), &install.app(), "0.17.0")
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Busy);
}

#[test]
fn test_from_source_there_is_no_app_folder_to_replace() {
    let world = Arc::new(TestWorld::new(RecordingSpawner::new()));
    let installer = WindowsUpdateInstaller::new(
        Packaged::new(None, Some(std::env::current_exe().unwrap())),
        world,
    );
    assert_eq!(installer.app_folder(), None);
    assert!(installer.leftovers().is_empty());
}

#[test]
fn test_packaged_the_app_folder_is_the_executables_and_a_leftover_is_found() {
    let install = Install::new();
    let installer = install.installer(Arc::new(TestWorld::new(RecordingSpawner::new())));
    assert_eq!(installer.app_folder(), Some(install.app()));
    assert!(installer.leftovers().is_empty());
    fs::create_dir(previous_of(&install.app())).unwrap();
    assert_eq!(
        installer.leftovers(),
        [install.root.path().join("Bounty Board.previous")]
    );
    fs::write(previous_of(&install.program()), b"MZ old").unwrap();
    assert_eq!(installer.leftovers().len(), 2);
}

#[test]
fn test_can_write_a_writable_folder_and_leaves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let installer = Install::new().installer(Arc::new(TestWorld::new(RecordingSpawner::new())));
    assert!(installer.can_write(folder.path()));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

fn icacls(folder: &Path, arguments: &[&str]) {
    let status = Command::new("icacls")
        .arg(folder)
        .args(arguments)
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "icacls {arguments:?}");
}

#[test]
fn test_can_write_is_false_where_windows_refuses() {
    let root = tempfile::tempdir().unwrap();
    let locked_folder = root.path().join("locked");
    fs::create_dir(&locked_folder).unwrap();
    let user = std::env::var("USERNAME").unwrap();
    icacls(&locked_folder, &["/deny", &format!("{user}:(W)")]);
    let (writable, logs) = logs_at(Level::WARN, || can_write(&locked_folder));
    icacls(&locked_folder, &["/remove:d", &user]);
    assert!(!writable);
    assert!(logs.contains("can't be written"), "{logs}");
}

#[test]
fn test_can_write_is_false_for_a_folder_that_isnt_there() {
    let root = tempfile::tempdir().unwrap();
    assert!(!can_write(&root.path().join("gone")));
}

#[test]
fn unit_the_system_world_does_the_real_steps() {
    let root = tempfile::tempdir().unwrap();
    let world = SystemWorld::new(RecordingSpawner::new(), MemoryRegistry::new());
    use crate::update::UpdateWorld;
    let mut child = super::update_wait::sleeper(0);
    assert!(world.wait(child.id(), Duration::from_secs(10)));
    child.wait().unwrap();
    world.pause(Duration::from_millis(1));
    let file = root.path().join("a");
    fs::write(&file, b"x").unwrap();
    world.copy_file(&file, &root.path().join("b")).unwrap();
    world
        .rename(&root.path().join("b"), &root.path().join("c"))
        .unwrap();
    world.remove(&root.path().join("c")).unwrap();
    assert_eq!(world.pid(), std::process::id());
    world
        .spawn(&Launch::new("x", Vec::<String>::new(), 0))
        .unwrap();
}
