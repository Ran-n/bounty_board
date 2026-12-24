/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.390359
+ Revised: 	2026/12/24 19:21:28.992873
*/

//! The 1.0 installer over a 0.19 install (the same AppId), and the installed release build itself.

use super::{
    compile::{compiler, old_setup_exe, setup_around},
    support::{
        ONLY_ME, PUBLISHER, VERSION, files, fresh, install, start_menu_entry, tree, uninstall,
        uninstall_values,
    },
};
use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_update::names::current_version;
use bounty_board_windows::ScratchPc;
use bounty_board_windows::packaged::EXECUTABLE;
use std::{path::Path, process::Command};

/// The start-at-logon value a 0.x copy built by Flet saved for the app in `app`.
fn legacy_logon(app: &Path) -> String {
    let code = format!(
        "import os,subprocess;os.environ['BOUNTY_BOARD_MINIMIZED']='1';subprocess.Popen([r'{}'])",
        app.join(EXECUTABLE).display()
    );
    format!("\"{}\" -c \"{code}\"", app.join("pythonw.exe").display())
}

#[test]
fn unit_installing_over_a_0_19_install_upgrades_it_in_place_and_keeps_its_start_at_logon() {
    let Some(fresh) = fresh() else { return };
    let old = old_setup_exe(&compiler().expect("Inno Setup"));
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    assert_eq!(install(&old, &installed.folder, &[]), 0);
    assert!(app.join("pythonw.exe").is_file() && app.join("data").join("app.so").is_file());
    assert_eq!(uninstall_values().unwrap()["DisplayVersion"], "0.19.0");
    installed.set_run_value(&legacy_logon(&app));
    assert_eq!(install(&fresh.setup, &installed.folder, &[]), 0);
    assert_eq!(
        tree(&app),
        files(&[("bounty-board.exe", "MZ 9.8.7")]),
        "no 0.x file is left"
    );
    let values = uninstall_values().unwrap();
    assert_eq!(
        values["DisplayVersion"], VERSION,
        "the same entry, now 1.0's"
    );
    assert_eq!(
        values["Publisher"], PUBLISHER,
        "0.x named the person; 1.0 names Breren, as the program's own properties do"
    );
    assert_eq!(
        values["InstallLocation"],
        format!("{}\\", installed.folder.display())
    );
    let now = format!("\"{}\" --minimized", app.join(EXECUTABLE).display());
    assert_eq!(
        installed.run_value(),
        Some(now),
        "start at logon still starts the app"
    );
    assert!(start_menu_entry().is_file());
    uninstall(&installed.folder);
    assert!(
        uninstall_values().is_none()
            && !start_menu_entry().exists()
            && installed.run_value().is_none()
    );
}

#[test]
fn unit_installing_keeps_the_0x_start_at_logon_of_a_copy_elsewhere() {
    // The carry-over rewrites only this install's 0.x value: an unzipped 0.x copy's is its own.
    let Some(fresh) = fresh() else { return };
    let installed = &fresh.installed;
    let unzipped = installed.folder.parent().unwrap().join("unzipped");
    let elsewhere = legacy_logon(&unzipped);
    installed.set_run_value(&elsewhere);
    assert_eq!(install(&fresh.setup, &installed.folder, &[ONLY_ME]), 0);
    assert_eq!(installed.run_value(), Some(elsewhere));
}

#[test]
#[ignore = "needs a release build named in BOUNTY_BOARD_INSTALLER_TEST_BINARY (the release workflow sets it)"]
fn entry_point_the_installed_release_answers_the_version_its_entry_shows() {
    let binary = std::env::var_os("BOUNTY_BOARD_INSTALLER_TEST_BINARY")
        .expect("the release build to install");
    let fresh = fresh().expect("Inno Setup is installed");
    let setup = setup_around(
        &compiler().expect("Inno Setup"),
        Path::new(&binary),
        current_version(),
    );
    let installed = &fresh.installed;
    for _ in 0..2 {
        // Installing again over itself works too.
        assert_eq!(
            install(&setup, &installed.folder, &[ONLY_ME, "/TASKS=desktopicon"]),
            0
        );
        let pc = ScratchPc::new();
        let answer = Command::new(installed.app().join(EXECUTABLE))
            .env(SCRATCH_PC_ENV, pc.run())
            .arg("--version")
            .output()
            .unwrap();
        assert!(answer.status.success(), "{answer:?}");
        let shown = uninstall_values().unwrap()["DisplayVersion"].clone();
        assert_eq!(
            String::from_utf8_lossy(&answer.stdout).trim(),
            format!("Bounty Board {shown}")
        );
        assert_eq!(shown, current_version());
    }
}
