/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.207891
+ Revised: 	2026/12/24 19:21:28.943205
*/

//! What the installer tests share: the script compiled under test-only names, installing and uninstalling it, and
//! reading what that left. Nothing here touches a real install: its own AppId, mutex, Start menu name, folder and a
//! Run key of its own under `HKCU\Software\BountyBoardTests`.

use super::compile::{compiler, setup_exe};
use bounty_board_windows::registry::{Hive, RegKey, Registry, ScratchKey, WinRegistry, is_missing};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

pub const TEST_NAME: &str = "Bounty Board Installer Test";
pub const TEST_ID: &str = "{0B0A7DB0-7E57-4E57-8E57-0B0A7DB0A7D0}";
pub const TEST_MUTEX: &str = "BountyBoard.Test.Installer";
pub const TEST_RUN_VALUE: &str = "BountyBoardInstallerTest";
/// The AppUserModelID the script gives a build with a test AppId: its uninstall deletes this id's key, never the
/// real app's.
pub const TEST_APP_USER_MODEL_ID: &str = "com.breren.BountyBoard.test";
pub const TEST_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{0B0A7DB0-7E57-4E57-8E57-0B0A7DB0A7D0}_is1";
/// The scratch key the test installs keep their start-at-logon value under, never the real Run key.
pub const SCRATCH: &str = r"Software\BountyBoardTests\Installer";
pub const RUN: &str = "Run";
pub const SILENT: [&str; 3] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
pub const VERSION: &str = "9.8.7";
/// Who Installed apps names as the publisher: the company, as the program's own properties do (`build.rs`).
pub const PUBLISHER: &str = "Breren";
const TIMEOUT: Duration = Duration::from_secs(120);

/// The checkout.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the checkout")
        .to_path_buf()
}

pub fn script() -> PathBuf {
    root().join("installer").join("bounty-board.iss")
}

/// One test at a time: they share the uninstall entry, the Start menu entry and the Run value.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `setup` silently into `folder`, with `extra` options; its exit code.
pub fn install(setup: &Path, folder: &Path, extra: &[&str]) -> i32 {
    let mut command = Command::new(setup);
    command
        .args(SILENT)
        .arg(format!("/DIR={}", folder.display()))
        .args(extra);
    run(command)
}

fn run(mut command: Command) -> i32 {
    let mut child = command.spawn().expect("it starts");
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if let Some(status) = child.try_wait().expect("its state") {
            return status.code().unwrap_or(-1);
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{command:?} took over {} s", TIMEOUT.as_secs());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Runs the uninstaller in `folder` and waits for the folder to go: it finishes from a copy of itself in the
/// temporary folder.
pub fn uninstall(folder: &Path) {
    let uninstaller = folder.join("unins000.exe");
    if !uninstaller.is_file() {
        return;
    }
    let mut command = Command::new(&uninstaller);
    command.args(SILENT);
    let code = run(command);
    let deadline = Instant::now() + Duration::from_secs(30);
    while folder.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(
        code == 0 && !folder.exists(),
        "the uninstaller left {} behind (exit code {code})",
        folder.display()
    );
}

/// An install's folder, uninstalled (and the scratch Run key deleted) when dropped.
pub struct Installed {
    pub folder: PathBuf,
    pub run_key: ScratchKey,
    _scratch: tempfile::TempDir,
}

impl Installed {
    /// A scratch folder for an install, the test's Run key made; refused when an earlier run left the test's entry.
    pub fn place() -> Self {
        assert!(
            uninstall_values().is_none() && uninstall_values_in(Hive::LocalMachine).is_none(),
            "a test install is left from an earlier run: uninstall {TEST_NAME} first"
        );
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let run_key = ScratchKey {
            base: SCRATCH.to_owned(),
        };
        run_key
            .create(Hive::CurrentUser, RUN)
            .expect("the test's Run key");
        Self {
            folder: long_form(scratch.path()).join("Bounty Board"),
            run_key,
            _scratch: scratch,
        }
    }

    pub fn app(&self) -> PathBuf {
        self.folder.join("app")
    }

    pub fn run_value(&self) -> Option<String> {
        match self
            .run_key
            .registry()
            .read(RegKey::user(RUN), TEST_RUN_VALUE)
        {
            Ok(value) => Some(value),
            Err(error) if is_missing(&error) => None,
            Err(error) => panic!("the Run value can't be read: {error}"),
        }
    }

    pub fn set_run_value(&self, command: &str) {
        self.run_key
            .registry()
            .write(RegKey::user(RUN), TEST_RUN_VALUE, command)
            .expect("the Run value is written");
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        uninstall(&self.folder);
    }
}

/// The test install's entry under Installed apps, for this user: its folder, version, name and publisher.
pub fn uninstall_values() -> Option<BTreeMap<String, String>> {
    uninstall_values_in(Hive::CurrentUser)
}

/// The same in `hive`: Windows' own for an install for all users.
pub fn uninstall_values_in(hive: Hive) -> Option<BTreeMap<String, String>> {
    let registry = WinRegistry::new();
    let mut values = BTreeMap::new();
    for name in [
        "InstallLocation",
        "DisplayVersion",
        "DisplayName",
        "Publisher",
    ] {
        match registry.read(RegKey::new(hive, TEST_KEY), name) {
            Ok(value) => values.insert(name.to_owned(), value),
            Err(error) if is_missing(&error) => return None,
            Err(error) => panic!("the entry can't be read: {error}"),
        };
    }
    Some(values)
}

/// Every file under `folder`, by its path from there with forward slashes.
pub fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path
                    .strip_prefix(folder)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/");
                files.insert(name, fs::read(&path).expect("a file"));
            }
        }
    }
    files
}

/// The Start menu entry of the test install.
pub fn start_menu_entry() -> PathBuf {
    let appdata = std::env::var_os("APPDATA").expect("APPDATA");
    Path::new(&appdata)
        .join(r"Microsoft\Windows\Start Menu\Programs")
        .join(format!("{TEST_NAME}.lnk"))
}

/// The desktop's entry of the test install.
pub fn desktop_entry() -> PathBuf {
    let desktop = shell(&["[Environment]::GetFolderPath('Desktop')"]);
    Path::new(desktop.trim()).join(format!("{TEST_NAME}.lnk"))
}

/// `folder` with each of its names in full, as Windows' shell writes a shortcut's program: the temporary folder can be
/// named in its short 8.3 form (`C:\Users\RUNNER~1\...` on a GitHub runner, whose user name is longer than eight
/// letters), and a path compared with what the shell read must be the long one. Without the `\\?\` that
/// [`fs::canonicalize`] puts before it, which neither Inno Setup nor the shell write.
pub fn long_form(folder: &Path) -> PathBuf {
    let full = fs::canonicalize(folder).expect("the folder exists");
    let full = full.display().to_string();
    let local = full.strip_prefix(r"\\?\").unwrap_or(&full);
    assert!(
        !local.starts_with("UNC\\"),
        "a scratch folder on a share: {full}"
    );
    PathBuf::from(local)
}

/// A shortcut's program and AppUserModelID, as Windows' shell reads them.
pub fn shortcut(link: &Path) -> (String, String) {
    let folder = link.parent().expect("a folder").display().to_string();
    let name = link
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .into_owned();
    let read = format!(
        "(New-Object -ComObject WScript.Shell).CreateShortcut('{}').TargetPath; (New-Object -ComObject Shell.Application).NameSpace('{folder}').ParseName('{name}').ExtendedProperty('System.AppUserModel.ID')",
        link.display()
    );
    let said = shell(&[&read]);
    let mut lines = said.lines().map(str::trim);
    (
        lines.next().unwrap_or_default().to_owned(),
        lines.next().unwrap_or_default().to_owned(),
    )
}

fn shell(script: &[&str]) -> String {
    let done = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .args(script)
        .output()
        .expect("PowerShell starts");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    String::from_utf8_lossy(&done.stdout).into_owned()
}

/// `(name, text)` pairs as [`tree`] gives them.
pub fn files(pairs: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
    pairs
        .iter()
        .map(|(name, bytes)| ((*name).to_owned(), bytes.as_bytes().to_vec()))
        .collect()
}

/// A test's turn: the setup compiled and a place to install it, uninstalled before the next test's turn.
pub struct Fresh {
    // Dropped in this order: the install goes before the next test may start.
    pub installed: Installed,
    pub setup: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

/// A turn, or `None` (said) where Inno Setup isn't installed.
pub fn fresh() -> Option<Fresh> {
    let iscc = compiler()?;
    let turn = one_at_a_time();
    let setup = setup_exe(&iscc);
    Some(Fresh {
        installed: Installed::place(),
        setup,
        _turn: turn,
    })
}

/// Installs for this user alone, which the setup does only when told; later runs keep it.
pub const ONLY_ME: &str = "/CURRENTUSER";

/// A turn with the setup installed for this user alone.
pub fn fresh_install() -> Option<Fresh> {
    let fresh = fresh()?;
    assert_eq!(
        install(&fresh.setup, &fresh.installed.folder, &[ONLY_ME]),
        0
    );
    Some(fresh)
}
