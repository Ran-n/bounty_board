/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.414375
+ Revised: 	2026/12/21 14:48:09.386354
*/

//! Crash hooks: a panic on any thread is logged with its place and backtrace, then passed on to the hook that was
//! there before (`tests/bootstrap/test_crash_hooks.py`).

use super::{install, installed, uninstall};
use bounty_board_core::log_capture::logs_at;
use std::{
    panic::catch_unwind,
    sync::{Arc, Mutex, PoisonError},
};

/// The panic hook is the process's: one test at a time sets it.
static HOOK: Mutex<()> = Mutex::new(());

/// What the hook set before ours was handed: each panic's message.
type Seen = Arc<Mutex<Vec<String>>>;

/// Set a hook that writes down each panic's message, as the original a test's `install` finds.
fn recording() -> Seen {
    let seen: Seen = Arc::default();
    let into = seen.clone();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned());
        into.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message.unwrap_or_default());
    }));
    seen
}

/// Panic with `message` on a thread called `name`; what was logged meanwhile on that thread.
fn panic_on(name: &str, message: &'static str) -> String {
    let thread = std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            let (outcome, log) = logs_at(tracing::Level::WARN, || {
                catch_unwind(|| std::panic::panic_any(message))
            });
            assert!(outcome.is_err(), "it panicked");
            log
        })
        .expect("a thread");
    thread.join().expect("the panic was caught")
}

fn saw(seen: &Seen, message: &str) -> bool {
    let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.iter().any(|one| one == message)
}

/// Run `test` with the hook to itself, the default one put back after it.
fn alone(test: impl FnOnce()) {
    let _alone = HOOK.lock().unwrap_or_else(PoisonError::into_inner);
    uninstall();
    test();
    uninstall();
    drop(std::panic::take_hook());
}

#[test]
fn test_a_thread_crash_is_logged_with_its_traceback() {
    alone(|| {
        let seen = recording();
        install();
        let log = panic_on("bounty-board-test", "boom");
        assert!(
            log.contains("uncaught exception in thread bounty-board-test: boom at ")
                && log.contains("crash_hooks"),
            "with its place and backtrace: {log}"
        );
        assert!(log.contains("ERROR"), "{log}");
        assert!(saw(&seen, "boom"), "passed on");
    });
}

#[test]
fn test_sys_excepthook_logs_and_calls_the_original() {
    alone(|| {
        let seen = recording();
        install();
        let log = panic_on("main", "bad");
        assert!(log.contains("uncaught exception: bad at "), "{log}");
        assert!(!log.contains("in thread"), "{log}");
        assert!(saw(&seen, "bad"));
    });
}

#[test]
fn test_install_twice_keeps_the_real_originals() {
    alone(|| {
        let seen = recording();
        install();
        install();
        uninstall();
        assert!(!installed());
        let log = panic_on("bounty-board-test", "after both");
        assert_eq!(log, "", "no hook of ours is left");
        assert!(saw(&seen, "after both"), "the real original is back");
    });
}

#[test]
fn test_uninstall_restores_the_originals() {
    alone(|| {
        let seen = recording();
        install();
        assert!(installed());
        assert!(panic_on("bounty-board-test", "while set").contains("while set"));
        uninstall();
        assert!(!installed());
        assert_eq!(panic_on("bounty-board-test", "once back"), "");
        assert!(saw(&seen, "while set") && saw(&seen, "once back"));
    });
}

#[test]
fn test_uninstalling_without_installing_changes_nothing() {
    alone(|| {
        let seen = recording();
        uninstall();
        assert_eq!(panic_on("bounty-board-test", "untouched"), "");
        assert!(saw(&seen, "untouched"), "the hook there was is still there");
    });
}
