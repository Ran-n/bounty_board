/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.263194
+ Revised: 	2026/12/20 11:52:11.163113
*/

//! What to start: the app itself, or one page of a crate in its own window.

use crate::driver::PAGE_ENV;
use std::{
    ffi::OsStr,
    fs::File,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

/// `CREATE_NO_WINDOW`: a development build is a console program, and no console window may open on the
/// user's screen.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The clock the window tells the time on, whatever this PC's: the demo stores' own.
const TIME_ZONE: &str = "Europe/Madrid";

/// What the program wrote to its error output, in its data folder.
pub(super) const ERRORS: &str = "stderr.txt";

/// A program to start, its arguments and environment.
pub struct Launch(Command);

impl Launch {
    /// The app's executable (`env!("CARGO_BIN_EXE_bounty-board")`) as a driven window.
    pub fn app(executable: &str) -> Self {
        Self(quiet(executable)).argument("--test-driver")
    }

    /// The page the calling test binary serves from its `#[ignore]`d test `test` (its full path, such as
    /// `probe::page`), under that same name: the binary starts itself again, running only that test.
    pub fn page(test: &str) -> Self {
        let mut command = quiet(std::env::current_exe().expect("the test binary's own path"));
        command
            .args([test, "--exact", "--ignored", "--nocapture"])
            .arg("--test-threads=1")
            .env(PAGE_ENV, test);
        Self(command)
    }

    #[must_use]
    pub fn argument(mut self, argument: impl AsRef<OsStr>) -> Self {
        self.0.arg(argument);
        self
    }

    #[must_use]
    pub fn environment(mut self, name: &str, value: impl AsRef<OsStr>) -> Self {
        self.0.env(name, value);
        self
    }

    /// The command, on the data folder `home`, its error output (a panic's words) kept there in [`ERRORS`].
    pub fn on(mut self, home: &std::path::Path) -> Command {
        let errors = File::options()
            .create(true)
            .append(true)
            .open(home.join(ERRORS));
        self.0.stderr(errors.expect("a file for the error output"));
        self.0.env("BOUNTY_BOARD_HOME", home);
        self.0
    }
}

fn quiet(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .creation_flags(CREATE_NO_WINDOW)
        .env_remove("LOG_LEVEL")
        .env("TZ", TIME_ZONE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    command
}
