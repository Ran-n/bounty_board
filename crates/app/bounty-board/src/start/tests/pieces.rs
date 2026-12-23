/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.673767
+ Revised: 	2026/12/21 16:53:03.797716
*/

//! The real pieces a start is made of: what an update hands it, the installer's mark and the wait for the old copy.

use crate::{
    options::{Options, Start},
    paths::DataFolder,
    start::{
        Handed, Real, World,
        real::pc::{Mark, mark_name, wait_for_old_on},
    },
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_ui_workspace::{Opening, Runner};
use bounty_board_windows::{installed::RUNNING_MUTEX, update::Kernel};
use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// The environment is the process's: one test at a time changes it.
static ENVIRONMENT: Mutex<()> = Mutex::new(());

const HANDED: [&str; 3] = [
    "BOUNTY_BOARD_WAIT_PID",
    "BOUNTY_BOARD_UPDATED_FROM",
    "BOUNTY_BOARD_MINIMIZED",
];

/// What [`Handed::take`] finds when the environment holds `values`; afterwards, whether each is still there.
fn handed(values: &[(&str, &str)]) -> (Handed, Vec<bool>) {
    let _alone = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
    for (name, value) in values {
        // SAFETY: the tests that change these variables hold ENVIRONMENT; nothing else reads them.
        unsafe { std::env::set_var(name, value) };
    }
    let taken = Handed::take(Instant::now());
    let left = HANDED.map(|name| std::env::var_os(name).is_some());
    (taken, left.to_vec())
}

#[test]
fn regression_the_packaged_logon_launcher_starts_hidden() {
    // A 0.x logon entry starts the program with BOUNTY_BOARD_MINIMIZED=1, not --minimized.
    let (taken, left) = handed(&[("BOUNTY_BOARD_MINIMIZED", "1")]);
    assert_eq!(taken.start, Start::Minimized);
    assert_eq!(
        left, [false; 3],
        "a second window would start minimized too"
    );
}

#[test]
fn test_the_version_an_update_replaced_reaches_the_window_once() {
    let (taken, left) = handed(&[
        ("BOUNTY_BOARD_UPDATED_FROM", "0.16.1"),
        ("BOUNTY_BOARD_WAIT_PID", " 4242 "),
    ]);
    assert_eq!(taken.updated_from.as_deref(), Some("0.16.1"));
    assert_eq!(taken.wait_pid, Some(4242));
    assert_eq!(taken.not_a_pid, None);
    assert_eq!(
        left, [false; 3],
        "a second window would say it was updated too, or wait"
    );
}

#[test]
fn test_a_normal_start_says_nothing_about_an_update() {
    let (taken, _) = handed(&[]);
    assert_eq!(
        (taken.updated_from, taken.wait_pid, taken.start),
        (None, None, Start::Shown)
    );
}

/// A process id that wasn't one was warned about before any log was open, so it went nowhere: the new version
/// skipped the wait, could find the old copy's lock and quit, and nothing said why. It is said once the log is.
#[test]
fn regression_a_wait_pid_that_is_not_a_process_id_is_said_in_the_log() {
    let (taken, left) = handed(&[("BOUNTY_BOARD_WAIT_PID", "abc")]);
    assert_eq!(
        (taken.wait_pid, taken.not_a_pid.as_deref()),
        (None, Some("abc"))
    );
    assert_eq!(left, [false; 3], "taken out all the same");
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let data = DataFolder::at(scratch.path().to_owned()).expect("a data folder");
    let mut real = Real::new(Options::default(), &taken, Ok(())).on(data);
    let ((), log) = logs_at(tracing::Level::WARN, || real.write_header());
    assert!(
        log.contains(
            "BOUNTY_BOARD_WAIT_PID is not a process id: \"abc\": not waiting for the version an update replaced"
        ),
        "{log}"
    );
    let ((), quiet) = logs_at(tracing::Level::WARN, || {
        Real::new(Options::default(), &Handed::nothing(Instant::now()), Ok(())).write_header();
    });
    assert!(!quiet.contains("process id"), "{quiet}");
}

#[test]
fn test_minimized_starts_hidden() {
    let opening = |start| {
        let options = Options {
            start,
            ..Options::default()
        };
        Real::new(options, &Handed::nothing(Instant::now()), Ok(()))
            .launch()
            .opening
    };
    assert_eq!(opening(Start::Minimized), Opening::InTray);
    assert_eq!(opening(Start::Shown), Opening::Shown);
}

/// A kernel whose process is still there after any wait.
struct Running;

impl Kernel for Running {
    fn open(&self, _pid: u32) -> Result<isize, u32> {
        Ok(7)
    }
    fn wait(&self, _handle: isize, _timeout: Duration) -> bool {
        false
    }
    fn close(&self, _handle: isize) {}
}

#[test]
fn entry_point_an_old_copy_that_never_quits_is_said_and_the_start_goes_on() {
    let ((), log) = logs_at(tracing::Level::INFO, || wait_for_old_on(4242, &Running));
    assert!(
        log.contains("waiting for the version this update replaced (process 4242) to quit"),
        "{log}"
    );
    assert!(
        log.contains("process 4242 is still running after 60 s: starting anyway"),
        "{log}"
    );
}

#[test]
fn unit_a_test_run_never_holds_the_installers_mark() {
    assert_eq!(mark_name(Runner::Person), RUNNING_MUTEX);
    assert_eq!(
        mark_name(Runner::TestDriver),
        format!("BountyBoard.Running.test-{}", std::process::id())
    );
}

/// Whether a mutex called `name` exists.
fn exists(name: &str) -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenMutexW};
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated name that outlives the call.
    let handle = unsafe { OpenMutexW(SYNCHRONIZE, 0, name.as_ptr()) };
    if handle.is_null() {
        return false;
    }
    // SAFETY: the handle just opened.
    unsafe { CloseHandle(handle) };
    true
}

/// A person's mark is the same code under the installer's name (`unit_the_name_is_the_installers`); the test never
/// takes the real one, which Setup would read as the user's app running.
#[test]
fn lifecycle_a_test_run_never_holds_the_installers_mark() {
    let name = mark_name(Runner::TestDriver);
    let mark = Mark::hold(Runner::TestDriver);
    assert!(exists(&name));
    mark.release();
    assert!(!exists(&name));
}

#[test]
fn unit_the_name_is_the_installers() {
    let script = include_str!("../../../../../../installer/bounty-board.iss");
    assert!(script.contains(&format!("#define AppMutex \"{RUNNING_MUTEX}\"")));
}
