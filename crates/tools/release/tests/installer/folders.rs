/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:05.392199
+ Revised: 	2026/12/22 03:11:15.354654
*/

//! A person's folders for the 0.19 tests (`zero_nineteen.rs`, `bridge.rs`): the data folder the last 0.x left and a
//! profile of their own under the shared `Public` profile, and the runs on them, the 0.19 copy's and this app's.
//! Nothing a run asks of the network leaves this PC: every proxy variable points at 127.0.0.1:9, and only what a test
//! lets through reaches this computer.

use super::{check, logged, person::shown_window_of, processes};
use bounty_board_core::{SCRATCH_PC_ENV, SCRATCH_SERVICE_PREFIX};
use bounty_board_windows::ScratchPc;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

pub const WAIT: Duration = Duration::from_secs(120);
/// A proxy that answers nothing: every request of a run fails at once.
const NOWHERE: &str = "http://127.0.0.1:9";
/// The line this app's window writes once it is open, unlicensed and in sight.
const LICENCE_SCREEN: &str = "window ready hidden=false licensed=false";
/// Where a 0.19 build keeps its own code.
pub const APP_CODE: &str = r"data\flutter_assets\app\app.zip";

/// A folder of this run's own under the shared `Public` profile, which names nobody (the app shows its data folder).
fn public_scratch() -> tempfile::TempDir {
    let root =
        PathBuf::from(std::env::var_os("PUBLIC").expect("PUBLIC")).join("bounty-board-tests");
    fs::create_dir_all(&root).expect("the scratch root");
    tempfile::tempdir_in(root).expect("a scratch folder")
}

/// The zip `code` unpacked into `folder`, once.
fn unpacked(code: &Path, folder: &Path) -> PathBuf {
    if !folder.exists() {
        let mut archive =
            zip::ZipArchive::new(fs::File::open(code).expect("the 0.19 code")).expect("a zip");
        archive.extract(folder).expect("the 0.19 code unpacked");
    }
    folder.to_path_buf()
}

/// A person's folders: the data folder the last 0.x left (its cross quitting the app, so the test can close it) and a
/// profile of its own.
pub struct Folders {
    /// The scratch PC every run on these folders is on: its registry and credentials are the run's own.
    pub pc: ScratchPc,
    pub data: PathBuf,
    pub profile: PathBuf,
    _scratch: tempfile::TempDir,
}

impl Folders {
    pub fn left_by_0x() -> Self {
        let scratch = public_scratch();
        let (data, profile) = (scratch.path().join("data"), scratch.path().join("profile"));
        fs::create_dir_all(&profile).expect("a profile");
        logged::left_by_0x(&data, check::VERSIONS[5]);
        let path = data.join("settings.json");
        let mut settings: Value =
            serde_json::from_slice(&fs::read(&path).expect("the settings")).expect("JSON");
        settings["close_to_tray"] = Value::Bool(false);
        fs::write(
            &path,
            serde_json::to_string_pretty(&settings).expect("JSON"),
        )
        .expect("the settings");
        Self {
            pc: ScratchPc::new(),
            data,
            profile,
            _scratch: scratch,
        }
    }

    /// A run of `program` on these folders, as a person's: nothing it asks of the network leaves this PC, but what
    /// `local` lets reach this computer.
    pub fn command(&self, program: &Path, local: Option<&str>) -> Command {
        let mut command = Command::new(program);
        command
            .env("BOUNTY_BOARD_HOME", &self.data)
            .env("LOCALAPPDATA", &self.profile)
            .env("APPDATA", &self.profile)
            .env_remove("LOG_LEVEL")
            .env_remove("NO_PROXY")
            .env(SCRATCH_PC_ENV, self.pc.run())
            // The 0.19 Python app (a `pythonw.exe` here) keeps its secrets in python-keyring, which doesn't honour the
            // switch: its keyring is none at all, so it reads no secret of the user's, and nothing it stores is kept.
            .env("PYTHON_KEYRING_BACKEND", "keyring.backends.null.Keyring");
        for proxy in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
            command.env(proxy, NOWHERE);
        }
        if let Some(local) = local {
            command.env("NO_PROXY", local);
        }
        command
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.data.join(r"logs\bounty_board.log")).unwrap_or_default()
    }

    /// Wait until the log holds `text`.
    pub fn wait_for_log(&self, text: &str) {
        let since = Instant::now();
        while !self.log().contains(text) {
            assert!(
                since.elapsed() < WAIT,
                "the log never said {text:?}:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The 0.19 copy installed in `app` run without its window on these folders, as `driver_0x.py` says for `mode`,
    /// its release feed the one at `feed` (on this computer, let past the dead proxy) when there is one; what it said.
    ///
    /// Its code runs as the copy's own window runs it: unpacked from the build's `app.zip` (Flet unpacks it before it
    /// starts the app), so the code finds its own files, such as the migrations it compares the database with.
    pub fn run_0x(&self, app: &Path, mode: &str, feed: Option<&str>) -> Value {
        let scratch = self.data.parent().expect("the scratch");
        let driver = scratch.join("driver_0x.py");
        fs::write(&driver, include_str!("driver_0x.py")).expect("the driver");
        let result = driver.with_extension("json");
        let paths = [
            unpacked(&app.join(APP_CODE), &scratch.join("0x-code")),
            app.join("site-packages"),
        ];
        let paths = paths.map(|path| path.display().to_string());
        let mut command = self.command(&app.join("pythonw.exe"), feed.map(|_| "127.0.0.1"));
        command
            .args([driver.as_os_str(), result.as_os_str()])
            .arg(mode)
            .env("PYTHONHOME", app)
            .env("PYTHONPATH", paths.join(";"))
            .env("PYTHONNOUSERSITE", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1");
        if let Some(feed) = feed {
            command.env("BOUNTY_BOARD_RELEASES_URL", feed);
        }
        let status = command.status().expect("the 0.19 copy's Python starts");
        let said: Value =
            serde_json::from_slice(&fs::read(&result).expect("what it did")).expect("JSON");
        assert!(
            status.success() && said.get("error").is_none(),
            "{status}: {said}\n{}",
            self.log()
        );
        said
    }

    /// This app's run of `program`, started by someone else: its licence screen in sight and each of `lines` in its
    /// log, then its cross, and a clean end.
    pub fn quits_when_its_cross_is_clicked(&self, program: &Path, lines: &[&str]) {
        let pid = processes::started(program, WAIT);
        for line in [LICENCE_SCREEN].iter().chain(lines) {
            self.wait_for_log(line);
        }
        let window = shown_window_of(pid).expect("its window in sight");
        // SAFETY: a window of a process this test's runs started.
        let posted = unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
        assert_ne!(posted, 0, "the close was posted");
        assert_eq!(processes::exit_code(pid, WAIT), 0, "{}", self.log());
        assert!(
            self.log()
                .contains(&format!("credential service {SCRATCH_SERVICE_PREFIX}"))
                && !self.log().contains("credential service bounty_board,"),
            "the run named places other than its scratch PC's: {}",
            self.log()
        );
        assert!(
            self.log().contains("Bounty Board stopped after "),
            "{}",
            self.log()
        );
    }
}
