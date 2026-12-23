/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:05.464323
+ Revised: 	2026/12/22 02:54:17.489375
*/

//! A real 0.19 copy beside this app: the last Python release, built from the `python` branch at its release commit
//! (`fd6a6c2`) by its own `scripts/build_windows.py` in a checkout named in `BOUNTY_BOARD_0X_TEST_BUILD` (its
//! `build\windows`, its `dist` zip and its own `installer\bounty-board.iss`), its release key swapped for the test key
//! (`signature::test_keys`) in `adapters/release_signing.py`, never the real one. Its installer is compiled here under
//! the test-only names, so nothing touches a real install; its copy runs on a scratch data folder and profile, every
//! proxy variable pointing at 127.0.0.1:9 (and only this computer let through, for the local feed).
//!
//! The two tests that use it show the windows of the runs and are opt-in, on that checkout and on this app's release
//! build (`BOUNTY_BOARD_INSTALLER_TEST_BINARY`): the 1.0 installer upgrading the 0.19 install (this file), and the
//! 0.19 copy updating itself through the bridge (`bridge.rs`). Run alone:
//!
//! `cargo test -p bounty-board-release --test installer -- --ignored --test-threads=1 zero_nineteen:: bridge::`

use super::{
    compile,
    folders::{APP_CODE, Folders},
    logged,
    processes::Leftovers,
    support::{fresh, install, tree, uninstall, uninstall_values},
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
const ZIP: &str = "bounty-board-0.19.0-windows.zip";

/// The 0.19 checkout `BOUNTY_BOARD_0X_TEST_BUILD` names, built.
fn old_checkout() -> PathBuf {
    let named = std::env::var_os("BOUNTY_BOARD_0X_TEST_BUILD")
        .expect("BOUNTY_BOARD_0X_TEST_BUILD names the 0.19 build");
    let checkout = PathBuf::from(named);
    assert!(
        checkout.join("build/windows/bounty-board.exe").is_file(),
        "{} is built",
        checkout.display()
    );
    checkout
}

/// The release build `BOUNTY_BOARD_INSTALLER_TEST_BINARY` names.
fn release_binary() -> PathBuf {
    std::env::var_os("BOUNTY_BOARD_INSTALLER_TEST_BINARY")
        .map(PathBuf::from)
        .expect("the release build to install")
}

/// The `pythonw.exe` the 0.19 build ships beside the app, as its zip holds it.
fn old_launcher(into: &Path) -> PathBuf {
    let zip = fs::File::open(old_checkout().join("dist").join(ZIP)).expect("the 0.19 zip");
    let mut archive = zip::ZipArchive::new(zip).expect("a zip");
    let mut launcher = archive.by_name("pythonw.exe").expect("its pythonw.exe");
    let mut bytes = Vec::new();
    launcher.read_to_end(&mut bytes).expect("read");
    let path = into.join("pythonw.exe");
    fs::write(&path, bytes).expect("the launcher");
    path
}

/// 0.19's own installer script compiled around its own build, under the test-only names.
fn real_old_setup(iscc: &Path) -> PathBuf {
    let checkout = old_checkout();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("installer-{}-0.19", std::process::id()));
    fs::create_dir_all(&out).expect("the output folder");
    let shown = |path: &Path| path.display().to_string();
    let args = vec![
        "/Q".to_owned(),
        "/DAppVersion=0.19.0".to_owned(),
        format!("/DBuildDir={}", shown(&checkout.join(r"build\windows"))),
        format!("/DLauncher={}", shown(&old_launcher(&out))),
        format!(
            "/DIconFile={}",
            shown(&checkout.join(r"build\installer\bounty-board.ico"))
        ),
        format!("/O{}", shown(&out)),
        shown(&checkout.join(r"installer\bounty-board.iss")),
    ];
    compile::compile_with(iscc, args);
    let setup = out.join("bounty-board-0.19.0-windows-setup.exe");
    assert!(setup.is_file(), "{} was written", setup.display());
    setup
}

/// The real 0.19 installed into `folder` by its own installer (under the test-only names); its app folder is `app`.
pub fn installed_0_19(folder: &Path, app: &Path) {
    let iscc = compile::compiler().expect("Inno Setup");
    assert_eq!(install(&real_old_setup(&iscc), folder, &[]), 0);
    assert!(
        app.join("pythonw.exe").is_file() && app.join(APP_CODE).is_file(),
        "{:?}",
        tree(app).keys()
    );
    assert_eq!(
        uninstall_values().expect("0.19's entry")["DisplayVersion"],
        "0.19.0"
    );
}

#[test]
#[ignore = "needs the 0.19 build in BOUNTY_BOARD_0X_TEST_BUILD and the release build in BOUNTY_BOARD_INSTALLER_TEST_BINARY; shows the app's window"]
fn entry_point_the_release_setup_upgrades_a_real_0_19_install_and_takes_its_data_over() {
    let fresh = fresh().expect("Inno Setup is installed");
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let folders = Folders::left_by_0x();
    let _left = (
        Leftovers(installed.folder.clone()),
        Leftovers(folders.data.clone()),
    );
    installed_0_19(&installed.folder, &app);
    let opened = folders.run_0x(&app, "open", None);
    assert_eq!(
        opened["version"], "0.19.0",
        "the 0.19 copy opened its data folder"
    );
    let iscc = compile::compiler().expect("Inno Setup");
    let version = bounty_board_update::names::current_version();
    let setup = compile::setup_around(&iscc, &release_binary(), version);
    assert_eq!(install(&setup, &installed.folder, &[]), 0, "the upgrade");
    assert_eq!(
        tree(&app).keys().collect::<Vec<_>>(),
        ["bounty-board.exe"],
        "no 0.x file is left"
    );
    let program = app.join("bounty-board.exe");
    let mut run = folders
        .command(&program, None)
        .spawn()
        .expect("the upgraded app starts");
    folders.quits_when_its_cross_is_clicked(&program, &[]);
    assert!(run.wait().expect("it ended").success());
    logged::assert_taken_over(&folders.data);
    uninstall(&installed.folder);
    assert!(uninstall_values().is_none());
}
