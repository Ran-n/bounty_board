/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.525132
+ Revised: 	2026/12/16 03:56:14.389316
*/

//! The browser engine in this process, on what only a real window gets: a message the page sends that the window
//! doesn't know, Windows' own close (Alt+F4, the taskbar), a work that panics, and a page address it refuses.

use super::real_windows::{one_at_a_time, released, shown};
use crate::child::view::{Engine, EngineError, Flags, Showing, View, WindowSpec, Work};
use crate::engine::WryEngine;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::Area;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

const TITLE: &str = "Bounty Board engine test";

/// A small frameless page that sends the window a message it doesn't know as it loads.
fn bogus_page(storage: PathBuf) -> WindowSpec {
    WindowSpec {
        title: TITLE.to_owned(),
        html: Some("<p>hi</p><script>window.ipc.postMessage('bogus')</script>".to_owned()),
        url: None,
        area: Area::new(0, 0, 400, 300),
        frameless: true,
        showing: if shown() {
            Showing::Shown
        } else {
            Showing::Cloaked
        },
        background: "#32302f".to_owned(),
        storage,
        on_load: None,
        local_only: true,
    }
}

/// Waits for the page to load and gives its message a moment.
fn loaded(view: &dyn View) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while view.evaluate("document.readyState") != "complete" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(200));
}

/// Runs the window on a thread of its own, as the child's main thread does; what it ended with, and its log.
fn run_window(spec: &WindowSpec, flags: &Flags, work: Work) -> (Result<(), EngineError>, String) {
    logs_at(tracing::Level::WARN, || {
        let logging = tracing::dispatcher::get_default(Clone::clone);
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    tracing::dispatcher::with_default(&logging, || {
                        WryEngine.start(spec, flags, work)
                    })
                })
                .join()
                .expect("the window's thread")
        })
    })
}

#[test]
fn lifecycle_a_message_the_window_does_not_know_is_logged_and_passed_over() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        loaded(view);
        view.destroy();
    });
    let (started, logged) = run_window(
        &bogus_page(folder.path().join("profile")),
        &Flags::default(),
        work,
    );
    started.expect("the window");
    assert!(
        logged.contains("the page sent an unknown message (5 characters)"),
        "{logged}"
    );
    released(folder);
}

#[test]
fn lifecycle_windows_own_close_is_refused_once_then_closes() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        loaded(view);
        let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        // SAFETY: a NUL-terminated title; the window found is this test's, posted to and never touched.
        unsafe {
            let window = FindWindowW(std::ptr::null(), title.as_ptr());
            assert!(!window.is_null(), "the test window");
            // the first only asks (the work would clear the session); the second closes
            PostMessageW(window, WM_CLOSE, 0, 0);
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
    });
    let flags = Flags::default();
    let (started, _) = run_window(&bogus_page(folder.path().join("profile")), &flags, work);
    started.expect("the window");
    assert!(flags.closed.is_set() && flags.asked.is_set());
    released(folder);
}

#[test]
fn lifecycle_a_work_that_panics_is_logged_as_such() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        view.destroy();
        panic!("a bug in the work");
    });
    let (started, logged) = run_window(
        &bogus_page(folder.path().join("profile")),
        &Flags::default(),
        work,
    );
    started.expect("the window");
    assert!(
        logged.contains("the window's work ended with a panic"),
        "{logged}"
    );
    released(folder);
}

#[test]
fn lifecycle_a_page_address_the_engine_refuses_is_logged() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        loaded(view);
        view.load_url("not an address");
        // closed twice at once: the second finds the window gone
        view.destroy();
        view.destroy();
    });
    let flags = Flags::default();
    let (started, logged) = run_window(&bogus_page(folder.path().join("profile")), &flags, work);
    started.expect("the window");
    assert!(
        logged.contains("could not open a page in the window"),
        "{logged}"
    );
    assert!(flags.closed.is_set());
    released(folder);
}
