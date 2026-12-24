/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:52:59.706357
+ Revised: 	2026/12/24 19:21:28.901107
*/

//! What the setup update tests run on (`setup_updates.rs`): the newer setup kept as the app keeps it, a real process of
//! the installed program (a copy of Windows' `ping.exe`, which runs without a window for as long as it is told), the
//! world that names it as the closing copy, and the setup's finished log.

use super::{
    compile::{compiler, setup_around, setup_that_fails, stand_in},
    support::{TEST_KEY, uninstall_values},
};
use bounty_board_update::{
    install::SETUP_LOG,
    names::{SETUP_KEPT, TARGET},
};
use bounty_board_windows::{
    installed::Install,
    packaged::{EXECUTABLE, Packaged},
    process::{Launch, SystemSpawner},
    registry::WinRegistry,
    update::{SystemWorld, UpdateWorld, WindowsUpdateInstaller},
};
use std::{
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Arc,
    time::{Duration, Instant},
};

pub const NEWER: &str = "9.8.8";
/// The version of the setup whose install fails.
const FAILS: &str = "9.8.9";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The newer setup kept as the app keeps a prepared one: `<updates>/<version>/bounty-board-setup.exe`.
pub fn kept_setup(updates: &Path) -> PathBuf {
    let setup = setup_around(&compiler().expect("Inno Setup"), &stand_in(NEWER), NEWER);
    keep(&setup, updates)
}

/// The same for a setup whose install fails part-way ([`setup_that_fails`]).
pub fn kept_failing_setup(updates: &Path) -> PathBuf {
    let setup = setup_that_fails(&compiler().expect("Inno Setup"), &stand_in(FAILS), FAILS);
    keep(&setup, updates)
}

fn keep(setup: &Path, updates: &Path) -> PathBuf {
    let folder = updates.join(NEWER);
    fs::create_dir_all(&folder).unwrap();
    let kept = folder.join(SETUP_KEPT);
    fs::copy(setup, &kept).unwrap();
    kept
}

/// A process of the installed program, running until it is killed (at the latest when dropped).
pub struct Running(Child);

impl Running {
    /// The install's `bounty-board.exe` made a long-running program and started.
    pub fn from(app: &Path) -> Self {
        let program = app.join(EXECUTABLE);
        let ping = Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\PING.EXE");
        fs::copy(ping, &program).unwrap();
        let child = Command::new(&program)
            .args(["-n", "120", "127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        Self(child)
    }

    pub fn pid(&self) -> u32 {
        self.0.id()
    }

    pub fn end(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.end();
    }
}

/// The real files, registry and starts, the test install's entry, and `pid` as the closing copy's process.
struct Closing {
    real: SystemWorld,
    pid: u32,
}

impl UpdateWorld for Closing {
    fn wait(&self, pid: u32, timeout: Duration) -> bool {
        self.real.wait(pid, timeout)
    }
    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.real.spawn(launch)
    }
    fn pause(&self, pause: Duration) {
        self.real.pause(pause);
    }
    fn record(&self, folder: &Path, version: &str) {
        self.real.record(folder, version);
    }
    fn swapped(&self, folder: &Path, version: &str) -> bool {
        self.real.swapped(folder, version)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.real.rename(from, to)
    }
    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.real.copy_tree(from, to)
    }
    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.real.copy_file(from, to)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.real.remove(path)
    }
    fn pid(&self) -> u32 {
        self.pid
    }
}

/// The updater of the installed copy, found as the app finds it (the record's `InstallLocation`, with its `\`).
pub fn updater(app: &Path, closing: u32, wait: Duration) -> WindowsUpdateInstaller {
    let location = PathBuf::from(&uninstall_values().unwrap()["InstallLocation"]);
    assert!(
        location.display().to_string().ends_with('\\'),
        "{}",
        location.display()
    );
    let world = Closing {
        real: SystemWorld {
            spawner: Arc::new(SystemSpawner),
            registry: Arc::new(WinRegistry::new()),
            uninstall_key: TEST_KEY.to_owned(),
        },
        pid: closing,
    };
    let packaged = Packaged::new(Some(TARGET), Some(app.join(EXECUTABLE)));
    WindowsUpdateInstaller::new(packaged, Arc::new(world))
        .with_install(Some(Install {
            location,
            all_users: false,
        }))
        .with_setup_wait(wait)
}

/// The setup's log once it has closed it.
pub fn finished_log(updates: &Path) -> String {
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
