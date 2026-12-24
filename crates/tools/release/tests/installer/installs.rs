/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.012059
+ Revised: 	2026/12/24 21:17:49.895630
*/

//! Installing, refusing to while the app runs, installing again and uninstalling.

use super::app_id::{
    TestAppIdKey, app_id_key, app_id_key_listing, scratch_app_id_key, scratch_app_id_key_exists,
};
use super::support::{
    ONLY_ME, PUBLISHER, TEST_APP_USER_MODEL_ID, TEST_MUTEX, TEST_NAME, VERSION, desktop_entry,
    files, fresh, fresh_install, install, shortcut, start_menu_entry, tree, uninstall,
    uninstall_values,
};
use bounty_board_core::APP_USER_MODEL_ID;
use bounty_board_windows::{installed::RunningMark, packaged::EXECUTABLE, update::previous_of};
use std::{collections::BTreeMap, fs, path::Path};

/// What Windows lists of the copy in `folder`.
fn entry_of(folder: &Path) -> BTreeMap<String, String> {
    let location = format!("{}\\", folder.display());
    let expected = [
        ("DisplayName", TEST_NAME),
        ("DisplayVersion", VERSION),
        ("InstallLocation", location.as_str()),
        ("Publisher", PUBLISHER),
    ];
    expected
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn test_an_install_puts_the_app_below_its_uninstaller_and_registers_it() {
    let Some(fresh) = fresh() else { return };
    let installed = &fresh.installed;
    assert_eq!(
        install(
            &fresh.setup,
            &installed.folder,
            &[ONLY_ME, "/TASKS=desktopicon"]
        ),
        0
    );
    assert_eq!(
        tree(&installed.app()),
        files(&[("bounty-board.exe", "MZ 9.8.7")])
    );
    assert!(
        installed.folder.join("unins000.exe").is_file()
            && !installed.app().join("unins000.exe").exists()
    );
    assert_eq!(uninstall_values(), Some(entry_of(&installed.folder)));
    let program = installed.app().join(EXECUTABLE).display().to_string();
    let desktop = desktop_entry();
    for entry in [start_menu_entry(), desktop.clone()] {
        assert_eq!(
            shortcut(&entry),
            (program.clone(), TEST_APP_USER_MODEL_ID.to_owned()),
            "{}",
            entry.display()
        );
    }
    uninstall(&installed.folder);
    assert!(!start_menu_entry().exists() && !desktop.exists() && uninstall_values().is_none());
}

#[test]
fn unit_a_test_install_has_an_app_user_model_id_of_its_own() {
    // Its uninstall deletes that id's key: with the real one it would delete the installed app's.
    assert_ne!(TEST_APP_USER_MODEL_ID, APP_USER_MODEL_ID);
    assert_eq!(TEST_APP_USER_MODEL_ID, format!("{APP_USER_MODEL_ID}.test"));
}

#[test]
fn unit_the_app_user_model_id_keys_are_where_windows_reads_them() {
    assert_eq!(
        scratch_app_id_key(TEST_APP_USER_MODEL_ID),
        r"Software\BountyBoardTests\Installer\HKCU\Software\Classes\AppUserModelId\com.breren.BountyBoard.test"
    );
    assert_eq!(
        app_id_key(APP_USER_MODEL_ID),
        r"Software\Classes\AppUserModelId\com.breren.BountyBoard"
    );
}

#[test]
fn test_uninstalling_deletes_its_app_user_model_id_key_and_never_the_real_apps() {
    let Some(fresh) = fresh_install() else { return };
    // Only read: whatever the real app registered must be there, unchanged, afterwards.
    let real = app_id_key_listing(APP_USER_MODEL_ID);
    let _key = TestAppIdKey::make();
    assert!(scratch_app_id_key_exists(TEST_APP_USER_MODEL_ID));
    uninstall(&fresh.installed.folder);
    assert!(
        !scratch_app_id_key_exists(TEST_APP_USER_MODEL_ID),
        "the uninstaller left {}",
        scratch_app_id_key(TEST_APP_USER_MODEL_ID)
    );
    assert_eq!(
        app_id_key_listing(APP_USER_MODEL_ID),
        real,
        "the real app's key changed"
    );
}

#[test]
fn test_setup_refuses_while_the_app_is_running() {
    let Some(fresh) = fresh() else { return };
    let mut mark = RunningMark::named(TEST_MUTEX);
    assert!(mark.hold());
    let code = install(&fresh.setup, &fresh.installed.folder, &[ONLY_ME]);
    mark.release();
    assert_ne!(code, 0);
    assert!(!fresh.installed.app().exists() && uninstall_values().is_none());
}

#[test]
fn test_installing_again_replaces_an_updated_app_with_a_clean_folder() {
    let Some(fresh) = fresh_install() else { return };
    let app = fresh.installed.app();
    fs::write(app.join("left-by-a-newer-version.dll"), "stale").unwrap();
    fs::write(app.join("bounty-board.exe.previous"), "MZ older").unwrap();
    let previous = previous_of(&app);
    fs::create_dir_all(&previous).unwrap();
    fs::write(previous.join("bounty-board.exe"), "MZ older").unwrap();
    assert_eq!(install(&fresh.setup, &fresh.installed.folder, &[]), 0);
    assert_eq!(tree(&app), files(&[("bounty-board.exe", "MZ 9.8.7")]));
    assert!(!previous.exists());
}

#[test]
fn test_uninstalling_removes_the_updated_app_its_entry_and_its_start_at_logon() {
    let Some(fresh) = fresh_install() else { return };
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    fs::write(
        app.join("added-by-an-update.dll"),
        "not in the installer's list",
    )
    .unwrap();
    fs::create_dir_all(previous_of(&app)).unwrap();
    fs::write(previous_of(&app).join("bounty-board.exe"), "MZ older").unwrap();
    let data = installed.folder.parent().unwrap().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("bounty_board.db"), "the user's events").unwrap();
    installed.set_run_value(&format!(
        "\"{}\" --minimized",
        app.join(EXECUTABLE).display()
    ));
    uninstall(&installed.folder);
    assert!(!installed.folder.exists());
    assert!(
        uninstall_values().is_none()
            && installed.run_value().is_none()
            && !start_menu_entry().exists()
    );
    assert_eq!(
        fs::read(data.join("bounty_board.db")).unwrap(),
        b"the user's events"
    );
}

#[test]
fn test_uninstalling_keeps_the_start_at_logon_of_a_copy_elsewhere() {
    let Some(fresh) = fresh_install() else { return };
    let installed = &fresh.installed;
    let unzipped = installed
        .folder
        .parent()
        .unwrap()
        .join("unzipped")
        .join(EXECUTABLE);
    let elsewhere = format!("\"{}\" --minimized", unzipped.display());
    installed.set_run_value(&elsewhere);
    uninstall(&installed.folder);
    assert!(!installed.folder.exists());
    assert_eq!(installed.run_value(), Some(elsewhere));
}
