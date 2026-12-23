/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.923093
+ Revised: 	2026/12/23 15:00:26.472655
*/

//! The installer compiled for the tests: this script around a stand-in program, and the 0.19 one around a stand-in
//! 0.x build, both under the test-only names.

use super::app_id::APP_ID_KEYS;
use super::support::{
    RUN, SCRATCH, TEST_ID, TEST_MUTEX, TEST_NAME, TEST_RUN_VALUE, VERSION, root, script,
};
use bounty_board_release::package::inno::{Installer, system_compiler};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

/// Inno Setup's compiler, or `None` (said on the test's output) where it isn't installed; on CI, whose runner has it,
/// that fails instead, so these tests never pass there without running.
pub fn compiler() -> Option<PathBuf> {
    match system_compiler() {
        Ok(found) => Some(found),
        Err(why) => {
            assert!(std::env::var_os("CI").is_none(), "{why}");
            eprintln!("skipped: {why}");
            None
        }
    }
}

/// The defines that give a compile the test-only names.
fn test_names() -> Vec<String> {
    vec![
        format!("/DAppName={TEST_NAME}"),
        format!("/DAppId={{{TEST_ID}"),
        format!("/DAppMutex={TEST_MUTEX}"),
        format!("/DRunValue={TEST_RUN_VALUE}"),
        format!(r"/DRunKey={SCRATCH}\HKCU\{RUN}"),
        format!(r"/DAppUserModelIdRoot={SCRATCH}\HKCU\{APP_ID_KEYS}"),
    ]
}

/// Runs `iscc` with `args` (the script last), the test names put before the script.
pub fn compile_with(iscc: &Path, mut args: Vec<String>) {
    let script = args.pop().expect("the script");
    args.extend(test_names());
    args.push(script);
    let done = Command::new(iscc)
        .args(&args)
        .output()
        .expect("ISCC starts");
    let said =
        String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{said}");
}

/// The work folder compiles write to, kept for the whole run.
fn work() -> PathBuf {
    let folder =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("installer-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("the work folder");
    folder
}

/// This script compiled around a stand-in program under test-only names, once per run.
pub fn setup_exe(iscc: &Path) -> PathBuf {
    static SETUP: OnceLock<PathBuf> = OnceLock::new();
    SETUP
        .get_or_init(|| setup_around(iscc, &stand_in(VERSION), VERSION))
        .clone()
}

/// A stand-in for the release program: a few bytes naming `version`.
pub fn stand_in(version: &str) -> PathBuf {
    let path = work().join(format!("stand-in-{version}.exe"));
    fs::write(&path, format!("MZ {version}")).expect("the stand-in");
    path
}

/// This script compiled around `binary` as `version`, under test-only names.
pub fn setup_around(iscc: &Path, binary: &Path, version: &str) -> PathBuf {
    compiled(iscc, &script(), binary, version)
}

/// This script with one more file to install, which isn't there: the install fails once the program is in place, as on
/// a full disk, and Inno Setup rolls it back.
pub fn setup_that_fails(iscc: &Path, binary: &Path, version: &str) -> PathBuf {
    let real = script();
    let folder = real.parent().expect("its folder");
    let failing = work().join("failing.iss");
    let text = format!(
        "#include \"{}\"\n[Setup]\nSourceDir={}\n[Files]\nSource: \"{{app}}\\missing.bin\"; DestDir: \"{{app}}\\app\"; Flags: external\n",
        real.display(),
        folder.display()
    );
    fs::write(&failing, text).expect("the failing script");
    compiled(iscc, &failing, binary, version)
}

fn compiled(iscc: &Path, script: &Path, binary: &Path, version: &str) -> PathBuf {
    let dist = work().join(format!("dist-{version}"));
    fs::create_dir_all(&dist).expect("the output folder");
    let icon = root().join("assets").join("icons").join("bounty-board.ico");
    let installer = Installer {
        script,
        binary,
        icon: &icon,
        dist: &dist,
        version,
    };
    compile_with(iscc, installer.arguments());
    let setup = dist.join(installer.setup_name());
    assert!(setup.is_file(), "{} was written", setup.display());
    setup
}

/// The 0.19 installer (its script is `installer/bounty-board-0.x.iss`) around a stand-in 0.x build.
pub fn old_setup_exe(iscc: &Path) -> PathBuf {
    let folder = work().join("0.19");
    let installer = folder.join("installer");
    let build = folder.join("build");
    fs::create_dir_all(build.join("data")).expect("the 0.x build");
    fs::create_dir_all(&installer).expect("the script's folder");
    let old = root().join("installer").join("bounty-board-0.x.iss");
    fs::copy(&old, installer.join("bounty-board.iss")).expect("the 0.19 script");
    fs::copy(
        root().join("installer").join("Galician.isl"),
        installer.join("Galician.isl"),
    )
    .expect("its Galician");
    fs::copy(root().join("LICENSE"), folder.join("LICENSE")).expect("the licence it shows");
    for (path, text) in [
        ("bounty-board.exe", "MZ 0.19.0"),
        ("python312.dll", "dll"),
        ("data/app.so", "code 0.19.0"),
    ] {
        fs::write(build.join(path), text).expect("a 0.x file");
    }
    let launcher = folder.join("pythonw.exe");
    fs::write(&launcher, "pythonw").expect("the 0.x launcher");
    let icon = root().join("assets").join("icons").join("bounty-board.ico");
    let shown = |path: &Path| path.display().to_string();
    let args = vec![
        "/Q".to_owned(),
        "/DAppVersion=0.19.0".to_owned(),
        format!("/DBuildDir={}", shown(&build)),
        format!("/DLauncher={}", shown(&launcher)),
        format!("/DIconFile={}", shown(&icon)),
        format!("/O{}", shown(&folder)),
        shown(&installer.join("bounty-board.iss")),
    ];
    compile_with(iscc, args);
    folder.join("bounty-board-0.19.0-windows-setup.exe")
}
