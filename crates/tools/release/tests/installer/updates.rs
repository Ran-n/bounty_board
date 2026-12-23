/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.324024
+ Revised: 	2026/12/21 15:07:45.988159
*/

//! An installed copy updated from inside the app: by this app's updater (one program swapped) and by a 0.x copy's
//! helper through the bridge zip (the whole app folder swapped). Both keep the uninstaller and show the new version.

use super::support::{TEST_KEY, VERSION, files, fresh_install, tree, uninstall_values};
use bounty_board_update::{UpdateInstaller, names::TARGET};
use bounty_board_windows::{
    packaged::{EXECUTABLE, Packaged},
    process::{Launch, Spawner},
    registry::WinRegistry,
    update::{FinishJob, SystemWorld, UpdateWorld, WindowsUpdateInstaller, finish, previous_of},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// Starts nothing: records what would have been started.
#[derive(Default)]
struct Starts(Mutex<Vec<PathBuf>>);

impl Spawner for Starts {
    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(launch.program.clone());
        Ok(())
    }
}

impl Starts {
    fn programs(&self) -> Vec<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The real files and registry, the test install's entry, and nothing started.
fn world(starts: &Arc<Starts>) -> SystemWorld {
    SystemWorld {
        spawner: starts.clone(),
        registry: Arc::new(WinRegistry::new()),
        uninstall_key: TEST_KEY.to_owned(),
    }
}

/// `files` written into a new folder `folder`.
fn prepared(folder: &Path, files: &[(&str, &str)]) {
    fs::create_dir_all(folder).unwrap();
    for (name, bytes) in files {
        fs::write(folder.join(name), bytes).unwrap();
    }
}

#[test]
fn test_an_update_from_inside_the_app_keeps_the_uninstaller_and_shows_the_new_version() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let new = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates")
        .join("9.9.0");
    prepared(&new, &[("bounty-board.exe", "MZ 9.9.0")]);
    let starts = Arc::new(Starts::default());
    let program = app.join(EXECUTABLE);
    let packaged = Packaged::new(Some(TARGET), Some(program.clone()));
    let updater = WindowsUpdateInstaller::new(packaged, Arc::new(world(&starts)));
    assert_eq!(updater.app_folder().as_deref(), Some(app.as_path()));
    updater.start(&new.join(EXECUTABLE), &app, VERSION).unwrap();
    assert_eq!(starts.programs(), std::slice::from_ref(&program));
    assert_eq!(
        tree(&app),
        files(&[
            ("bounty-board.exe", "MZ 9.9.0"),
            ("bounty-board.exe.previous", "MZ 9.8.7")
        ])
    );
    assert!(
        installed.folder.join("unins000.exe").is_file()
            && installed.folder.join("unins000.dat").is_file()
    );
    assert_eq!(uninstall_values().unwrap()["DisplayVersion"], "9.9.0");
    assert_eq!(
        updater.leftovers(),
        [previous_of(&program)],
        "the next start deletes the old program"
    );
}

/// The real world, except that the 0.x app the helper waits for is gone at once.
struct Gone(SystemWorld);

impl UpdateWorld for Gone {
    fn wait(&self, _: u32, _: Duration) -> bool {
        true
    }
    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.0.spawn(launch)
    }
    fn pause(&self, pause: Duration) {
        self.0.pause(pause);
    }
    fn record(&self, folder: &Path, version: &str) {
        self.0.record(folder, version);
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.rename(from, to)
    }
    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.copy_tree(from, to)
    }
    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.copy_file(from, to)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.0.remove(path)
    }
    fn pid(&self) -> u32 {
        self.0.pid()
    }
}

/// What a 0.x copy asks its helper: the app folder, the unpacked bridge zip, its version and its process.
fn bridge_job(app: &Path, new: PathBuf, scratch: &Path) -> FinishJob {
    let result_file = scratch.join("result.json");
    FinishJob {
        target: app.to_path_buf(),
        new,
        old_version: VERSION.to_owned(),
        pid: 4242,
        result_file,
    }
}

#[test]
fn unit_an_update_from_a_0x_copy_through_the_bridge_keeps_the_uninstaller_and_shows_the_new_version()
 {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let scratch = installed.folder.parent().unwrap();
    // What a 0.x copy unpacked from the bridge zip, then started the helper in it with.
    let new = scratch
        .join("data")
        .join("updates")
        .join("9.9.0")
        .join("app");
    prepared(
        &new,
        &[
            ("bounty-board.exe", "MZ 9.9.0"),
            ("pythonw.exe", "MZ helper"),
            ("LICENSE", "licence"),
        ],
    );
    let starts = Arc::new(Starts::default());
    assert_eq!(
        finish(&bridge_job(&app, new, scratch), &Gone(world(&starts))),
        0
    );
    assert_eq!(starts.programs(), [app.join(EXECUTABLE)]);
    let expected = files(&[
        ("LICENSE", "licence"),
        ("bounty-board.exe", "MZ 9.9.0"),
        ("pythonw.exe", "MZ helper"),
    ]);
    assert_eq!(tree(&app), expected);
    assert!(
        installed.folder.join("unins000.exe").is_file()
            && installed.folder.join("unins000.dat").is_file()
    );
    assert_eq!(uninstall_values().unwrap()["DisplayVersion"], "9.9.0");
    assert_eq!(
        previous_of(&app).parent(),
        Some(installed.folder.as_path()),
        "the old version is kept inside the install"
    );
}
