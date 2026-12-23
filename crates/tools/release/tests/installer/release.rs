/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 17:41:58.953091
+ Revised: 	2026/12/23 17:35:14.134610
*/

//! The release build itself, installed under the test-only names: over a 0.19 install, started from its install
//! folder as a person starts it, installed again over itself, updated by its silent setup, which opens it again, and
//! uninstalled. The start is on a scratch data folder
//! and profile, every proxy variable pointing at 127.0.0.1:9 where nothing listens, so no request leaves this PC; with
//! no licence the window opens on the licence screen, in sight, and its cross quits it through every shutdown step
//! with no error in its log (its only warnings: requests the dead proxy refused).

use super::{
    compile::{compiler, old_setup_exe, setup_around},
    person::{reopens_the_app, runs_and_quits_cleanly},
    support::{fresh, install, start_menu_entry, uninstall, uninstall_values},
};
use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_update::{Reopen, install::SETUP_NOTE, names::current_version};
use bounty_board_windows::{
    ScratchPc,
    packaged::EXECUTABLE,
    update::setup::{SETUP_WAIT, setup_arguments},
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// The installed program in `app` answers the version its uninstall entry shows, which is this build's.
fn answers_its_version(app: &Path) {
    let pc = ScratchPc::new();
    let answer = Command::new(app.join(EXECUTABLE))
        .env(SCRATCH_PC_ENV, pc.run())
        .arg("--version")
        .output()
        .expect("it runs");
    assert!(answer.status.success(), "{answer:?}");
    let shown = uninstall_values().expect("the entry")["DisplayVersion"].clone();
    assert_eq!(
        String::from_utf8_lossy(&answer.stdout).trim(),
        format!("Bounty Board {shown}")
    );
    assert_eq!(shown, current_version());
}

/// The release build `BOUNTY_BOARD_INSTALLER_TEST_BINARY` names.
fn release_binary() -> PathBuf {
    std::env::var_os("BOUNTY_BOARD_INSTALLER_TEST_BINARY")
        .map(PathBuf::from)
        .expect("the release build to install")
}

#[test]
#[ignore = "needs a release build named in BOUNTY_BOARD_INSTALLER_TEST_BINARY, and shows its window"]
fn entry_point_the_release_upgrades_a_0_19_install_starts_as_a_person_and_uninstalls() {
    let fresh = fresh().expect("Inno Setup is installed");
    let iscc = compiler().expect("Inno Setup");
    let setup = setup_around(&iscc, &release_binary(), current_version());
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    assert_eq!(install(&old_setup_exe(&iscc), &installed.folder, &[]), 0);
    assert_eq!(
        uninstall_values().expect("0.19's entry")["DisplayVersion"],
        "0.19.0"
    );
    assert_eq!(install(&setup, &installed.folder, &[]), 0, "the upgrade");
    assert!(!app.join("pythonw.exe").exists(), "no 0.x file is left");
    answers_its_version(&app);
    runs_and_quits_cleanly(&app.join(EXECUTABLE));
    assert_eq!(
        install(&setup, &installed.folder, &[]),
        0,
        "installed again over itself"
    );
    answers_its_version(&app);
    runs_and_quits_cleanly(&app.join(EXECUTABLE));
    let updates = tempfile::tempdir().expect("a scratch updates folder");
    let note = updates.path().join(SETUP_NOTE);
    std::fs::write(&note, "{}").expect("the note");
    let mut update = Command::new(&setup);
    update.args(setup_arguments(
        &installed.folder,
        updates.path(),
        (SETUP_WAIT, 0),
        Reopen::Window,
    ));
    reopens_the_app(update);
    assert!(!note.exists(), "the update finished");
    answers_its_version(&app);
    uninstall(&installed.folder);
    assert!(uninstall_values().is_none() && !start_menu_entry().exists());
}
