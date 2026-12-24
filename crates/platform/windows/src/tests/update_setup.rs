/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:19:00.018645
+ Revised: 	2026/12/24 19:21:27.207841
*/

//! An installed copy's update through its setup (`update/setup.rs`): the copy found by the installer's record, the
//! note written before the setup starts, the switches it is given, and a setup that can't start leaving nothing.

use super::{
    fakes::{MemoryRegistry, RecordingSpawner},
    update_world::TestWorld,
};
use crate::{
    installed::{Install, UNINSTALL_KEY, found},
    packaged::{EXECUTABLE, Packaged, UPDATED_ENV},
    registry::{Hive, RegKey},
    update::{
        WindowsUpdateInstaller,
        setup::{SETUP_WAIT, setup_arguments},
    },
};
use bounty_board_update::{
    Reopen, UpdateInstaller, UpdateProblem,
    install::{SETUP_LOG, SETUP_NOTE},
    names::{Build, SETUP_KEPT, TARGET},
};
use std::{fs, io, path::Path, sync::Arc, time::Duration};

#[test]
fn unit_only_the_installers_copy_is_found_and_for_whom_it_is() {
    let registry = MemoryRegistry::new();
    let place = r"C:\Users\ana\AppData\Local\Programs\Bounty Board\";
    let app = Path::new(place).join("app");
    assert_eq!(
        found(registry.as_ref(), UNINSTALL_KEY, &app),
        None,
        "no record"
    );
    registry.set(RegKey::user(UNINSTALL_KEY), "InstallLocation", place);
    assert_eq!(
        found(
            registry.as_ref(),
            UNINSTALL_KEY,
            Path::new(r"c:\users\ANA\appdata\local\programs\bounty board\APP\")
        ),
        Some(Install {
            location: Path::new(place).to_path_buf(),
            all_users: false
        }),
        "the same folder in other letters"
    );
    assert_eq!(
        found(registry.as_ref(), UNINSTALL_KEY, Path::new(r"D:\portable")),
        None
    );
    // A second copy, for all users, beside this user's own: each is told by its folder.
    let shared = r"C:\Program Files\Bounty Board\";
    let entry = RegKey::new(Hive::LocalMachine, UNINSTALL_KEY);
    registry.set(entry, "InstallLocation", shared);
    let shared = Path::new(shared);
    assert_eq!(
        found(registry.as_ref(), UNINSTALL_KEY, &shared.join("app")),
        Some(Install {
            location: shared.to_path_buf(),
            all_users: true
        })
    );
}

#[test]
fn unit_the_setup_is_told_to_install_silently_where_the_copy_is() {
    // As the record names it, with a `\` at the end.
    let arguments = setup_arguments(
        Path::new(r"C:\Apps\Bounty Board\"),
        Path::new(r"D:\data\updates"),
        (SETUP_WAIT, 4242),
        Reopen::Window,
    );
    assert_eq!(
        arguments,
        [
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            r"/DIR=C:\Apps\Bounty Board",
            "/WAITFORAPP=120",
            "/WAITPID=4242",
            "/CURRENTUSER",
            r"/LOG=D:\data\updates\setup.log",
            r"/NOTE=D:\data\updates\setup-note.json",
            "/REOPEN=1",
        ]
    );
}

/// An installed copy in `<tmp>/Bounty Board/app` and a setup of 1.0.1 prepared in `<tmp>/data/updates/1.0.1`.
struct Installed {
    root: tempfile::TempDir,
    spawner: Arc<RecordingSpawner>,
    installer: WindowsUpdateInstaller,
}

impl Installed {
    fn new(spawner: Arc<RecordingSpawner>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("Bounty Board").join("app");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join(EXECUTABLE), "MZ 1.0.0").unwrap();
        let prepared = root.path().join("data").join("updates").join("1.0.1");
        fs::create_dir_all(&prepared).unwrap();
        fs::write(prepared.join(SETUP_KEPT), "MZ setup 1.0.1").unwrap();
        let packaged = Packaged::new(Some(TARGET), Some(app.join(EXECUTABLE)));
        let installer =
            WindowsUpdateInstaller::new(packaged, Arc::new(TestWorld::new(spawner.clone())))
                .with_install(Some(Install {
                    location: root.path().join("Bounty Board"),
                    all_users: false,
                }))
                .with_setup_wait(Duration::from_secs(5));
        Self {
            root,
            spawner,
            installer,
        }
    }

    fn updates(&self) -> std::path::PathBuf {
        self.root.path().join("data").join("updates")
    }

    fn start(&self) -> Result<(), bounty_board_update::UpdateError> {
        let app = self.root.path().join("Bounty Board").join("app");
        self.installer.start(
            &self.updates().join("1.0.1").join(SETUP_KEPT),
            &app,
            "1.0.0",
        )
    }
}

#[test]
fn test_an_installed_copy_starts_its_setup_after_writing_the_note() {
    let installed = Installed::new(RecordingSpawner::new());
    assert_eq!(installed.installer.build(), Build::Setup);
    installed.start().unwrap();
    let note: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(installed.updates().join(SETUP_NOTE)).unwrap())
            .unwrap();
    assert_eq!(
        note,
        serde_json::json!({"version": "1.0.1", "from": "1.0.0"})
    );
    let [launch] = &installed.spawner.starts()[..] else {
        panic!("one start")
    };
    assert_eq!(
        launch.program,
        installed.updates().join("1.0.1").join(SETUP_KEPT)
    );
    let arguments: Vec<String> = launch
        .args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let location = installed.root.path().join("Bounty Board");
    assert_eq!(
        arguments,
        setup_arguments(
            &location,
            &installed.updates(),
            (Duration::from_secs(5), 4242),
            Reopen::Window
        )
    );
    let env = launch.env.clone().unwrap_or_default();
    assert!(
        env.contains(&(UPDATED_ENV.to_owned(), "1.0.0".to_owned())),
        "the reopened app tells of the update"
    );
}

#[test]
fn test_the_copy_is_left_for_the_setup_to_replace() {
    let installed = Installed::new(RecordingSpawner::new());
    installed.start().unwrap();
    let app = installed.root.path().join("Bounty Board").join("app");
    assert_eq!(
        fs::read_to_string(app.join(EXECUTABLE)).unwrap(),
        "MZ 1.0.0",
        "the setup replaces it, later"
    );
    assert!(
        !installed.updates().join(SETUP_LOG).exists(),
        "the setup writes its own log"
    );
}

#[test]
fn regression_a_setup_that_cant_start_leaves_no_note_and_the_copy_as_it_was() {
    let installed = Installed::new(RecordingSpawner::failing(io::ErrorKind::NotFound));
    let error = installed.start().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Start, "{error}");
    assert!(!installed.updates().join(SETUP_NOTE).exists());
}

#[test]
fn regression_a_note_that_cant_be_written_starts_nothing() {
    let installed = Installed::new(RecordingSpawner::new());
    fs::create_dir_all(installed.updates().join(SETUP_NOTE)).unwrap(); // a folder where the note goes
    let error = installed.start().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Disk, "{error}");
    assert!(installed.spawner.starts().is_empty());
}

#[test]
fn test_a_portable_program_prepared_for_an_installed_copy_is_swapped_as_before() {
    let installed = Installed::new(RecordingSpawner::new());
    let prepared = installed.updates().join("1.0.1").join(EXECUTABLE);
    fs::write(&prepared, "MZ 1.0.1").unwrap();
    let app = installed.root.path().join("Bounty Board").join("app");
    installed.installer.start(&prepared, &app, "1.0.0").unwrap();
    assert_eq!(
        fs::read_to_string(app.join(EXECUTABLE)).unwrap(),
        "MZ 1.0.1"
    );
    assert!(!installed.updates().join(SETUP_NOTE).exists());
}

#[test]
fn unit_a_portable_copy_takes_the_portable_build() {
    let installer = WindowsUpdateInstaller::new(
        Packaged::new(Some(TARGET), None),
        Arc::new(TestWorld::new(RecordingSpawner::new())),
    );
    assert_eq!(installer.build(), Build::Portable);
}

/// Inno Setup stops before anything of ours runs when it can't open its log, and the app never came back.
#[test]
fn regression_a_log_that_cant_be_deleted_is_not_asked_for_again() {
    let installed = Installed::new(RecordingSpawner::new());
    fs::create_dir_all(installed.updates().join(SETUP_LOG)).unwrap(); // a folder where the log goes
    installed.start().unwrap();
    let [launch] = &installed.spawner.starts()[..] else {
        panic!("one start")
    };
    let given = |start: &str| {
        launch
            .args
            .iter()
            .any(|arg| arg.to_string_lossy().starts_with(start))
    };
    assert!(!given("/LOG=") && given("/NOTE="), "{:?}", launch.args);
}

#[test]
fn regression_an_earlier_setups_log_is_deleted_first() {
    let installed = Installed::new(RecordingSpawner::new());
    let log = installed.updates().join(SETUP_LOG);
    fs::write(&log, "an earlier setup's").unwrap();
    installed.start().unwrap();
    assert!(!log.exists());
}

/// The running version's own setup, run once for a copy an older updater swapped: no update for the app to tell of.
#[test]
fn test_a_swapped_copys_own_setup_opens_it_as_it_was_and_tells_of_no_update() {
    for (reopen, told) in [
        (Reopen::Window, "/REOPEN=1"),
        (Reopen::Tray, "/REOPEN=tray"),
    ] {
        let installed = Installed::new(RecordingSpawner::new());
        let setup = installed.updates().join("1.0.1").join(SETUP_KEPT);
        installed
            .installer
            .catch_up(&setup, "1.0.1", reopen)
            .unwrap();
        let [launch] = &installed.spawner.starts()[..] else {
            panic!("one start")
        };
        assert_eq!(launch.args.last().unwrap(), told);
        assert_eq!(launch.env_value(UPDATED_ENV), None);
    }
}

#[test]
fn unit_a_portable_copy_has_no_setup_to_catch_up_with() {
    let installer = WindowsUpdateInstaller::new(
        Packaged::new(Some(TARGET), None),
        Arc::new(TestWorld::new(RecordingSpawner::new())),
    );
    assert!(!installer.swapped("1.0.1"));
    let error = installer
        .catch_up(Path::new("setup.exe"), "1.0.1", Reopen::Window)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Start);
}

#[test]
fn test_a_setup_for_a_copy_that_isnt_installed_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("app");
    fs::create_dir(&app).unwrap();
    let program = app.join(EXECUTABLE);
    fs::write(&program, b"MZ old").unwrap();
    let setup = root.path().join("updates").join("1.2.0").join(SETUP_KEPT);
    let world = Arc::new(TestWorld::new(RecordingSpawner::new()));
    let packaged = Packaged::new(Some(TARGET), Some(program.clone()));
    let installer = WindowsUpdateInstaller::new(packaged, world.clone());
    let error = installer.start(&setup, &app, "1.1.0").unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Start, "{error}");
    assert!(world.spawner.starts().is_empty());
    assert_eq!(fs::read(&program).unwrap(), b"MZ old");
}
