/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:12:17.844323
+ Revised: 	2026/12/23 08:43:48.511375
*/

//! An installed copy updated through the new version's setup, as the app starts it while it closes
//! (`update/setup.rs`): the setup waits for the closing copy, installs over it as a fresh install would, deletes the
//! note and opens the app again; a copy that never closes makes it stop before changing anything, the note kept.

use super::{
    compile::{compiler, setup_around, stand_in},
    support::{
        TEST_KEY, TEST_MUTEX, VERSION, files, fresh_install, start_menu_entry, tree,
        uninstall_values,
    },
};
use bounty_board_update::{
    UpdateInstaller,
    install::{SETUP_LOG, SETUP_NOTE},
    names::{Build, SETUP_KEPT, TARGET},
};
use bounty_board_windows::{
    installed::RunningMark,
    packaged::{EXECUTABLE, Packaged},
    process::SystemSpawner,
    registry::WinRegistry,
    update::{SystemWorld, WindowsUpdateInstaller},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

const NEWER: &str = "9.8.8";

/// The newer setup kept as the app keeps a prepared one: `<updates>/<version>/bounty-board-setup.exe`.
fn kept_setup(updates: &Path) -> PathBuf {
    let setup = setup_around(&compiler().expect("Inno Setup"), &stand_in(NEWER), NEWER);
    let folder = updates.join(NEWER);
    fs::create_dir_all(&folder).unwrap();
    let kept = folder.join(SETUP_KEPT);
    fs::copy(setup, &kept).unwrap();
    kept
}

/// The updater of the installed copy in `location`, on the real files and registry under the test install's entry.
fn updater(location: &Path, wait: Duration) -> WindowsUpdateInstaller {
    let program = location.join("app").join(EXECUTABLE);
    let world = SystemWorld {
        spawner: Arc::new(SystemSpawner),
        registry: Arc::new(WinRegistry::new()),
        uninstall_key: TEST_KEY.to_owned(),
    };
    WindowsUpdateInstaller::new(Packaged::new(Some(TARGET), Some(program)), Arc::new(world))
        .with_install_location(Some(location.to_path_buf()))
        .with_setup_wait(wait)
}

/// The setup's log once it has closed it.
fn finished_log(updates: &Path) -> String {
    let log = updates.join(SETUP_LOG);
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        let text = fs::read_to_string(&log).unwrap_or_default();
        if text.contains("Log closed.") {
            return text;
        }
        assert!(Instant::now() < deadline, "the setup never ended: {text}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn test_an_installed_copy_updates_through_its_setup_once_it_closes() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let updates = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates");
    let kept = kept_setup(&updates);
    let updater = updater(&installed.folder, Duration::from_secs(60));
    assert_eq!(updater.build(), Build::Setup);
    let mut running = RunningMark::named(TEST_MUTEX);
    assert!(running.hold());
    updater.start(&kept, &app, VERSION).unwrap();
    assert!(
        updates.join(SETUP_NOTE).is_file(),
        "the note is written before the setup runs"
    );
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        uninstall_values().unwrap()["DisplayVersion"],
        VERSION,
        "it waits for the copy"
    );
    running.release();
    let log = finished_log(&updates);
    assert_eq!(
        uninstall_values().unwrap()["DisplayVersion"],
        NEWER,
        "{log}"
    );
    assert_eq!(tree(&app), files(&[("bounty-board.exe", "MZ 9.8.8")]));
    assert!(
        start_menu_entry().is_file(),
        "its shortcut, as a fresh install leaves it"
    );
    assert!(installed.folder.join("unins000.exe").is_file());
    assert!(!updates.join(SETUP_NOTE).exists(), "{log}");
    // The stand-in is no real program, so opening it fails: the setup tried, on the installed one.
    let reopened = format!("reopen {}", app.join(EXECUTABLE).display());
    assert!(log.contains(&reopened), "{log}");
}

#[test]
fn test_a_copy_that_never_closes_stops_the_setup_before_it_changes_anything() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let updates = installed
        .folder
        .parent()
        .unwrap()
        .join("data")
        .join("updates");
    let kept = kept_setup(&updates);
    let mut running = RunningMark::named(TEST_MUTEX);
    assert!(running.hold());
    updater(&installed.folder, Duration::from_secs(2))
        .start(&kept, &app, VERSION)
        .unwrap();
    let log = finished_log(&updates);
    running.release();
    assert!(log.contains("the closing copy is still running"), "{log}");
    assert!(!log.contains("reopen"), "the copy still runs: {log}");
    assert_eq!(uninstall_values().unwrap()["DisplayVersion"], VERSION);
    assert_eq!(tree(&app), files(&[("bounty-board.exe", "MZ 9.8.7")]));
    assert!(
        updates.join(SETUP_NOTE).is_file(),
        "the next start tells of it"
    );
}
