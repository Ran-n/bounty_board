/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 18:35:21.432035
+ Revised: 	2026/12/24 21:17:49.855218
*/

//! The install nobody chose a mode for: for all users, in Program Files, its entry Windows' own, updated in place as the
//! app's administrator helper starts its setup (`update/all_users.rs`), and uninstalled whole. Opt-in: it needs
//! administrator rights, which a run on a person's PC would have to ask them for; the release workflow's runner has them.

use super::{
    compile::{compiler, setup_around, stand_in},
    setup_world::{NEWER, Running},
    support::{
        Fresh, ONLY_ME, SILENT, TEST_KEY, TEST_NAME, VERSION, fresh, install, uninstall,
        uninstall_values, uninstall_values_in,
    },
};
use bounty_board_update::install::{SETUP_LOG, SETUP_NOTE};
use bounty_board_windows::{
    installed::{self, Install, SETUP_VERSION},
    packaged::EXECUTABLE,
    process::SystemSpawner,
    registry::{Hive, RegKey, Registry, WinRegistry},
    update::{
        SystemWorld,
        all_users::{reopen, setup_arguments},
        elevated::DONE,
        previous_of,
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

/// `variable`'s folder, such as `C:\\Program Files`.
fn known(variable: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(variable).expect(variable))
}

/// Uninstalls it whatever the test did.
struct ForAll(PathBuf);

impl Drop for ForAll {
    fn drop(&mut self) {
        uninstall(&self.0);
    }
}

/// Whether this process may write where every user's programs are. Asked first: without those rights the setup would
/// put a Windows prompt in front of whoever is at the PC.
fn is_administrator() -> bool {
    let probe = known("ProgramFiles").join(format!("{TEST_NAME} probe"));
    fs::create_dir(&probe)
        .and_then(|()| fs::remove_dir(&probe))
        .is_ok()
}

/// Runs `setup` with no mode given, as a person who only clicks through it does; its log, once it has succeeded.
fn silently(setup: &Path) -> String {
    let log = setup.with_extension("log");
    let ended = Command::new(setup)
        .args(SILENT)
        .arg(format!("/LOG={}", log.display()))
        .status()
        .expect("it starts");
    let said = fs::read_to_string(&log).expect("its log");
    assert!(ended.success(), "{ended}: {said}");
    said
}

fn all_users_entry(name: &str) -> String {
    WinRegistry::new()
        .read(RegKey::new(Hive::LocalMachine, TEST_KEY), name)
        .expect("the entry")
}

/// A setup of its own, and where it installs for all users: nothing is there yet, and nothing is left there afterwards.
fn administered() -> (Fresh, ForAll) {
    assert!(is_administrator(), "run it as an administrator");
    let fresh = fresh().expect("Inno Setup is installed");
    let folder = known("ProgramFiles").join(TEST_NAME);
    assert!(
        !folder.exists(),
        "{} is left from an earlier run",
        folder.display()
    );
    (fresh, ForAll(folder))
}

fn all_users_shortcut() -> PathBuf {
    known("ProgramData")
        .join(r"Microsoft\Windows\Start Menu\Programs")
        .join(format!("{TEST_NAME}.lnk"))
}

/// Holds the copy in `folder` against what an install for all users is; the install as the app finds it.
fn installed_for_all_users(folder: &Path) -> Install {
    let app = folder.join("app");
    assert_eq!(fs::read(app.join(EXECUTABLE)).unwrap(), b"MZ 9.8.7");
    let entry = uninstall_values_in(Hive::LocalMachine).expect("the entry");
    assert_eq!(entry["DisplayVersion"], VERSION);
    assert!(uninstall_values().is_none(), "none of this user's own");
    assert!(all_users_shortcut().is_file());
    let install = installed::found(&WinRegistry::new(), TEST_KEY, &app).expect("the app finds it");
    let expected = Install {
        location: folder.join(""),
        all_users: true,
    };
    assert_eq!(install, expected);
    install
}

/// Updates `install` with `setup` as the app's administrator helper does, while a copy still runs; the setup's log.
fn update_while_it_runs(install: &Install, setup: &Path) -> String {
    let folder = &install.location;
    let app = folder.join("app");
    let closing = Running::from(&app);
    let pid = closing.pid();
    let arguments = setup_arguments(folder, (Duration::from_secs(60), pid));
    let mut update = Command::new(setup).args(arguments).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        all_users_entry("DisplayVersion"),
        VERSION,
        "it waits for the copy"
    );
    drop(closing);
    // What the closing app leaves opens it once the setup has ended, with this process's rights.
    let system = SystemWorld::new(Arc::new(SystemSpawner), Arc::new(WinRegistry::new()));
    let waiting = [
        app.join(EXECUTABLE).into_os_string(),
        folder.join(SETUP_LOG).into_os_string(),
        pid.to_string().into(),
    ];
    assert_eq!(reopen(&waiting, &system), DONE);
    assert!(update.wait().unwrap().success());
    fs::read_to_string(folder.join(SETUP_LOG)).expect("its log")
}

/// Holds the copy in `folder` against `program`, the newer one, installed over it by the setup that wrote `log`.
fn updated_in_place(folder: &Path, program: &Path, log: &str) {
    assert_eq!(
        fs::read(folder.join("app").join(EXECUTABLE)).unwrap(),
        fs::read(program).unwrap(),
        "{log}"
    );
    assert_eq!(all_users_entry("DisplayVersion"), NEWER);
    assert_eq!(all_users_entry(SETUP_VERSION), NEWER);
    assert!(uninstall_values().is_none(), "no second copy: {log}");
    assert!(
        !log.contains("reopen"),
        "an administrator opens nothing: {log}"
    );
    assert!(!previous_of(&folder.join(EXECUTABLE)).exists(), "{log}");
    assert!(!folder.join(SETUP_NOTE).exists());
}

/// Holds both copies against the version they were installed at.
fn neither_changed(own: &Path, all_users: &Path) {
    for (hive, place) in [(Hive::CurrentUser, own), (Hive::LocalMachine, all_users)] {
        let entry = uninstall_values_in(hive).expect("its entry");
        assert_eq!(entry["DisplayVersion"], VERSION);
        assert_eq!(entry["InstallLocation"], format!("{}\\", place.display()));
        assert_eq!(
            fs::read(place.join("app").join(EXECUTABLE)).unwrap(),
            b"MZ 9.8.7"
        );
    }
}

/// Starts `setup` as a 1.1 copy in `own` does, its note and log in `updates`; the log, once it has refused.
fn refused(setup: &Path, own: &Path, updates: &Path) -> String {
    let (log, note) = (updates.join(SETUP_LOG), updates.join(SETUP_NOTE));
    fs::write(&note, "{}").unwrap();
    let told = [
        format!("/LOG={}", log.display()),
        format!("/NOTE={}", note.display()),
        "/WAITFORAPP=5".to_owned(),
        "/REOPEN=1".to_owned(),
    ];
    let told: Vec<&str> = told.iter().map(String::as_str).collect();
    assert_ne!(install(setup, own, &told), 0);
    assert!(note.exists(), "the old copy tells of it");
    fs::read_to_string(&log).expect("its log")
}

#[test]
#[ignore = "needs administrator rights: the release workflow's runner has them"]
fn entry_point_an_install_with_no_mode_is_for_all_users_and_updates_in_place() {
    let (fresh, copy) = administered();
    let folder = &copy.0;
    silently(&fresh.setup);
    let install = installed_for_all_users(folder);

    // A real program, which ends at once: Explorer keeps a stand-in that can't run open behind an error box.
    // Copied out of System32, where Inno Setup's 32-bit compiler is given another file.
    let scratch = tempfile::tempdir().unwrap();
    let newer = scratch.path().join("newer.exe");
    fs::copy(known("SystemRoot").join(r"System32\PING.EXE"), &newer).unwrap();
    let setup = setup_around(&compiler().expect("Inno Setup"), &newer, NEWER);
    let log = update_while_it_runs(&install, &setup);
    updated_in_place(folder, &newer, &log);

    // A setup run again by hand, no mode given, stays where it is.
    silently(&setup);
    assert!(uninstall_values().is_none());
    uninstall(folder);
    assert!(uninstall_values_in(Hive::LocalMachine).is_none() && !all_users_shortcut().exists());
}

/// A 1.1 copy starts the new setup without saying it is for one user. Where the PC has a copy for all users too, Setup
/// picks that mode, and would have moved that install into the user's own folder.
#[test]
#[ignore = "needs administrator rights: the release workflow's runner has them"]
fn regression_an_old_copy_for_one_user_beside_one_for_all_users_changes_neither() {
    let (fresh, copy) = administered();
    let folder = &copy.0;
    let own = &fresh.installed.folder;
    assert_eq!(install(&fresh.setup, own, &[ONLY_ME]), 0);
    assert_eq!(install(&fresh.setup, folder, &["/ALLUSERS"]), 0);
    let setup = setup_around(&compiler().expect("Inno Setup"), &stand_in(NEWER), NEWER);
    let updates = tempfile::tempdir().unwrap();
    let log = refused(&setup, own, updates.path());
    assert!(log.contains("on a PC with one for all users"), "{log}");
    let opened = own.join("app").join(EXECUTABLE);
    assert!(
        log.contains(&format!("reopen {}", opened.display())),
        "it tried the old copy, a stand-in that can't run: {log}"
    );
    neither_changed(own, folder);
    // The app's own updater says the mode, and only that copy changes.
    assert_eq!(install(&setup, own, &[ONLY_ME, "/WAITFORAPP=5"]), 0);
    let version = |hive| uninstall_values_in(hive).unwrap()["DisplayVersion"].clone();
    assert_eq!(version(Hive::CurrentUser), NEWER);
    assert_eq!(version(Hive::LocalMachine), VERSION);
}
