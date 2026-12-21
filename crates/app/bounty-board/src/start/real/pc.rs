/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.614666
+ Revised: 	2026/12/21 14:48:07.984325
*/

//! What a start asks of Windows itself: the installer's mark, the wait for the version an update replaced, the web
//! windows' processes, the logon entry, the AppUserModelID and the system's language.

use crate::{
    crash_hooks,
    failure::{self, Reading},
    logging,
    start::{APP_ID_KEY, carry_over_logon, register_app_id},
};
use bounty_board_ui_workspace::Runner;
use bounty_board_windows::{
    RegistryAutostart, RunningMark,
    installed::RUNNING_MUTEX,
    system_locale::{self, system_locale_tag},
    update::{self, Kernel, SystemKernel, wait_for_exit},
};
use std::io;

const TARGET: &str = "bounty_board::startup";

/// The mark a run of `runner` holds: a UI test's has a name of its own, so Setup never takes it for the user's app.
pub fn mark_name(runner: Runner) -> String {
    match runner {
        Runner::Person => RUNNING_MUTEX.to_owned(),
        Runner::TestDriver => format!("{RUNNING_MUTEX}.test-{}", std::process::id()),
    }
}

/// The installer's mark (`AppMutex`), held from the lock to the last shutdown step. Without it the app still runs;
/// only the installer can't tell (logged).
pub struct Mark(RunningMark);

impl Mark {
    pub fn hold(runner: Runner) -> Self {
        let mut mark = RunningMark::named(&mark_name(runner));
        mark.hold();
        Self(mark)
    }

    pub fn release(mut self) {
        self.0.release();
    }
}

/// Wait for the version an update replaced, process `pid`, to quit: it holds the instance lock until it has.
pub fn wait_for_old(pid: u32) {
    wait_for_old_on(pid, &SystemKernel);
}

/// [`wait_for_old`] on `kernel`.
pub fn wait_for_old_on(pid: u32, kernel: &dyn Kernel) {
    tracing::info!(target: TARGET, "waiting for the version this update replaced (process {pid}) to quit");
    if !wait_for_exit(pid, update::WAIT, kernel) {
        let waited = update::WAIT.as_secs();
        tracing::warn!(target: TARGET, "process {pid} is still running after {waited} s: starting anyway");
    }
}

/// A web window's process: its log lines go to its error output, which the app writes to the window's log file.
pub fn web_window(mode: &'static str) -> i32 {
    let subscriber = tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_ansi(false)
        .with_env_filter(logging::filter("info"))
        .finish();
    if let Err(error) = tracing::subscriber::set_global_default(subscriber) {
        let said = format!("the window's log could not be set up: {error}");
        failure::report_to(&said, None, Reading::Read, &failure::WindowsBox);
    }
    crash_hooks::install();
    run_window(mode)
}

#[cfg(windows)]
fn run_window(mode: &'static str) -> i32 {
    bounty_board_sign_in::child::main(mode)
}

#[cfg(not(windows))]
fn run_window(mode: &'static str) -> i32 {
    tracing::error!(target: TARGET, "no {mode} window off Windows");
    2
}

/// What a person's start tells Windows once: the 0.x logon entry carried over to this program, and the app's
/// AppUserModelID, without which its toasts may be dropped. Each refusal is logged, and the app still starts.
pub fn settle() {
    match (RegistryAutostart::system(), program_folder()) {
        (Ok(autostart), Ok(folder)) => carry_over_logon(&autostart, &folder),
        (Err(error), _) | (_, Err(error)) => {
            tracing::error!(target: TARGET, "the start-at-logon entry could not be brought in line with the setting: {error}");
        }
    }
    if let Err(error) = register_app_id(APP_ID_KEY) {
        tracing::warn!(target: TARGET, "the app's id could not be registered: Windows may not show its notifications ({error})");
    }
}

/// The folder this program is in, which a 0.x logon entry names.
fn program_folder() -> io::Result<std::path::PathBuf> {
    let program = std::env::current_exe()?;
    program
        .parent()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| io::Error::other(format!("{} is in no folder", program.display())))
}

/// This PC's language, as a locale tag (`es_ES`); empty when Windows names none.
pub fn system_tag() -> String {
    system_locale_tag(&system_locale::System)
}

/// Speak the language of the system's locale `tag`: what is said before the settings were read (Python's
/// `tell_start_failed`).
pub fn speak_the_systems(tag: &str) {
    bounty_board_i18n::configure(Some(tag).filter(|tag| !tag.is_empty()));
    bounty_board_i18n::choose(bounty_board_i18n::SYSTEM);
}
